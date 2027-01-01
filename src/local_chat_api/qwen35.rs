// spec: product-loopback-01, product-loopback-04, product-efficiency-17
//! Explicit-CUDA Qwen3.8 loopback chat; there is no CPU serving fallback.
use super::{
    ANSWER, Answer, ChatBackend, ChatMessage, Error, Failure, LoopbackChat, QwenTokenizer, Request,
    SafeText, Settings, StreamAnswer, StreamFailure, contains_marker, longest_marker,
    marker_prefix_hold, open_verified_pack, served,
};
use crate::{
    PreparedModel, Token,
    chat_template::ChatPrompt,
    cuda::Cuda,
    gguf::{Index, MAX_HEADER_BYTES},
    metrics,
    packed_decoder::{QWEN35_VOCAB, WIDTH},
    packed_generate::{FileBackedQwen35, bind_chat},
    qwen_vocab::TEXT_IDS,
    residency::{RangeCache, TierPlan},
};
use std::cell::RefCell;
use std::io::{self, Read, Seek};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;

pub const QWEN35_MODEL_ID: &str = "qwen3.8-2b-q6_k";

impl LoopbackChat {
    #[cfg(feature = "cuda")]
    pub fn bind_qwen35(port: u16, settings: Settings) -> io::Result<Self> {
        let mut server = Self::bind_named(port, QWEN35_MODEL_ID)?;
        server.output_limit = Some(settings.max_new);
        server.context = settings.context;
        server.demand = super::admission::Demand::for_context(settings.context);
        server.settings_ui = Some(super::settings_ui::Handle::new(settings));
        Ok(server)
    }
}

pub struct Qwen35Answer<'a, 'i, 'b, F> {
    pub model: &'a FileBackedQwen35<'i, 'b, F>,
    pub tokenizer: &'a QwenTokenizer,
}

/// The tied head's operator label (`src/qwen35_head.rs`); its rows are how the
/// served row separates head reads from device transfers.
const HEAD_OP: &str = "token_embd.weight";

/// Counters and residency before one request, so the row reports the interval
/// and not the process lifetime.
struct BeforeRequest {
    cache: crate::residency::CacheStats,
    verified: Option<u64>,
    counters: metrics::Counters,
}

fn before_request<F, R>(model: &FileBackedQwen35<'_, '_, F>) -> BeforeRequest
where
    F: Fn() -> crate::Result<R>,
    R: Read + Seek + 'static,
{
    BeforeRequest {
        cache: model.residency_stats(),
        verified: crate::verified_pack::verified_bytes(),
        counters: model.backend().counters(),
    }
}

/// Everything the served row needs that only the model side can see: the
/// verified-pack bytes this request re-hashed, the RAM tier's delta, the tied
/// head's share and the per-request session construction.
fn served_facts<F, R>(
    model: &FileBackedQwen35<'_, '_, F>,
    generation: &crate::Generation,
    before: &BeforeRequest,
) -> served::ServedFacts
where
    F: Fn() -> crate::Result<R>,
    R: Read + Seek + 'static,
{
    let cache = model.residency_stats().since(&before.cache);
    let mut head = None;
    let ops = metrics::take_ops();
    if metrics::recording() {
        let mut calls = 0u64;
        let mut bytes = 0u64;
        let mut resident = false;
        for row in ops.iter().filter(|row| row.op == HEAD_OP) {
            calls += row.calls;
            bytes += row.packed_bytes;
            resident |= row.kind == "resident";
        }
        head = Some(served::Head {
            resident,
            calls,
            bytes,
        });
    }
    served::ServedFacts {
        prefill_ms: generation.prefill_ms,
        total_ms: generation.total_ms,
        session: generation.session,
        verify_bytes: before
            .verified
            .zip(crate::verified_pack::verified_bytes())
            .map(|(a, b)| b.saturating_sub(a)),
        file_bytes: cache.bytes_read,
        cache_hits: cache.hits,
        cache_misses: cache.misses,
        head,
        counters: metrics::recording().then(|| model.backend().counters().since(&before.counters)),
        backend: Some(served::BackendName::Cuda),
    }
}

/// The cumulative residency line and, beside it, the same request's own delta:
/// both rows come from one shared reporter, gated by `served_recording()`, so a
/// request prints exactly one `residency-request:` row and one
/// `residency: scope=cumulative` row and the delta is never the totals.
fn report_residency<F, R>(model: &FileBackedQwen35<'_, '_, F>, before: &BeforeRequest)
where
    F: Fn() -> crate::Result<R>,
    R: Read + Seek + 'static,
{
    // `request_id()` is the id the listener admitted for this request: the same
    // key the served row prints, so the pair joins that row instead of the
    // unknown. The single-slot inference loop runs one request at a time, so
    // these rows and their PROFILE row are adjacent.
    served::report_request_cache(
        &model.residency_stats(),
        &before.cache,
        &served::request_id(),
    );
}

impl<F, R> Qwen35Answer<'_, '_, '_, F>
where
    F: Fn() -> crate::Result<R>,
    R: Read + Seek + 'static,
{
    fn render_prompt(&self, messages: &[ChatMessage<'_>]) -> Result<ChatPrompt, Failure> {
        self.model
            .chat_prompt(self.tokenizer, messages, ANSWER)
            .map_err(|e| match e {
                Error::Request(msg) => Failure::Invalid(msg),
                _ => Failure::Backend,
            })
    }

    fn prompt(&self, messages: &[ChatMessage<'_>]) -> Result<ChatPrompt, Failure> {
        let prompt = self.render_prompt(messages)?;
        if prompt.ids.len() >= self.model.spec().max_context {
            return Err(Failure::Context);
        }
        Ok(prompt)
    }
}

impl<F, R> ChatBackend for Qwen35Answer<'_, '_, '_, F>
where
    F: Fn() -> crate::Result<R>,
    R: Read + Seek + 'static,
{
    fn count_prompt(&self, messages: &[ChatMessage<'_>]) -> Result<usize, Failure> {
        self.render_prompt(messages).map(|p| p.ids.len())
    }

    fn complete(&self, messages: &[ChatMessage<'_>], max_new: usize) -> Result<Answer, Failure> {
        let prompt = self.prompt(messages)?;
        let before = before_request(self.model);
        let output = self
            .model
            .generate_chat_prompt(self.tokenizer, &prompt, max_new)
            .map_err(|_| Failure::Backend)?;
        let marked = self
            .tokenizer
            .encode(&output.text)
            .map_err(|_| Failure::Backend)?;
        if output
            .generation
            .tokens
            .iter()
            .chain(&marked)
            .any(|&id| !TEXT_IDS.contains(&id))
        {
            return Err(Failure::UnsupportedOutput);
        }
        let markers: Vec<String> = self.tokenizer.control_tokens().collect();
        if contains_marker(&output.text, &markers)
            || marker_prefix_hold(&output.text, &markers, longest_marker(&markers)) != 0
        {
            return Err(Failure::UnsupportedOutput);
        }
        report_residency(self.model, &before);
        Ok(Answer {
            text: output.text,
            prompt_tokens: prompt.ids.len(),
            completion_tokens: output.generation.tokens.len(),
            stop: output.generation.stop,
            facts: served_facts(self.model, &output.generation, &before),
        })
    }

    fn stream(
        &self,
        messages: &[ChatMessage<'_>],
        max_new: usize,
        emit: &mut dyn FnMut(&str) -> std::io::Result<()>,
    ) -> Result<StreamAnswer, StreamFailure> {
        let prompt = self.prompt(messages)?;
        let before = before_request(self.model);
        let mut tokens = Vec::with_capacity(max_new);
        let mut text = SafeText::new(self.tokenizer);
        let generation =
            self.model
                .observe_chat_prompt(self.tokenizer, &prompt, max_new, |id: Token| {
                    if !TEXT_IDS.contains(&id) {
                        return Err(StreamFailure::from(Failure::UnsupportedOutput));
                    }
                    tokens.push(id);
                    text.send(&self.tokenizer.decode(&tokens)?, false, emit)
                })?;
        text.send(&self.tokenizer.decode(&tokens)?, true, emit)?;
        report_residency(self.model, &before);
        Ok(StreamAnswer {
            prompt_tokens: prompt.ids.len(),
            completion_tokens: generation.tokens.len(),
            stop: generation.stop,
            facts: served_facts(self.model, &generation, &before),
        })
    }
}

const PACK_SIZE: u64 = 1_606_323_584;
const PACK_SHA: &str = "0c9fc69b74d8be52ee28c388518f31787b65be35d3db882a66a0d548eba8d4df";

/// Build the prepared model on this (worker) thread, raise `built` once the
/// model exists, then serve inferences from `requests`. A setup error is
/// returned before `built` is raised, so the listener never claims readiness
/// for a bind that failed to prepare.
#[allow(clippy::too_many_arguments)]
fn serve_qwen35_worker<F, R>(
    server: &LoopbackChat,
    tokenizer_path: &std::path::Path,
    open: F,
    max_context: usize,
    settings: super::Settings,
    device: usize,
    requests: Receiver<Request>,
    built: &AtomicBool,
) -> std::io::Result<()>
where
    F: Fn() -> crate::Result<R>,
    R: Read + Seek + 'static,
{
    fn setup(error: Error) -> std::io::Error {
        std::io::Error::other(format!("Qwen3.8 local chat setup: {error:?}"))
    }
    let tokenizer = QwenTokenizer::load(tokenizer_path).map_err(setup)?;
    let mut pack = open().map_err(setup)?;
    let mut prefix = Vec::new();
    (&mut pack)
        .take(MAX_HEADER_BYTES as u64)
        .read_to_end(&mut prefix)?;
    let index = Index::parse_prefix(&prefix, PACK_SIZE).map_err(setup)?;
    bind_chat(&index).map_err(setup)?;
    // The declared plan is emitted from the header index, before the backend
    // exists and before the first weight byte is read. The device set is the
    // placement the loader will use: the retainable tensors filled to the
    // declared device budget, widest first, and every other tensor streamed
    // through the tiers. The plan restates those bytes rather than the
    // all-or-nothing figure, so it never promises device bytes the backend
    // does not keep. Scratch is declared beside the weights because it is a
    // per-call peak, not a weight byte.
    let cache = Rc::new(RefCell::new(RangeCache::from_env()));
    if let Some(path) = settings.ssd_path.as_deref() {
        cache
            .borrow_mut()
            .attach_ssd(std::path::Path::new(path), settings.ssd_bytes)?;
    }
    let artifact_bytes = index.tensors.values().map(|t| t.nbytes()).sum();
    let placement = crate::packed_decoder::device_placement(
        &index,
        crate::cuda::retains_packed_q6k(),
        crate::residency::placement::declared_device_budget()
            .map_err(|error| setup(Error::Backend(error.to_string())))?,
    );
    let plan = TierPlan::for_run(artifact_bytes, &cache.borrow()).with_device(
        placement
            .gpu_bytes(&index)
            .map_err(|error| setup(Error::Backend(error.to_string())))?,
        crate::cuda::packed_call_scratch_bytes(QWEN35_VOCAB, WIDTH as u32),
    );
    println!("{}", plan.line());
    println!(
        "{}",
        placement
            .line(&index)
            .map_err(|error| setup(Error::Backend(error.to_string())))?
    );
    let tuning = crate::CudaTuning {
        decode: match settings.tuning.decode {
            super::settings::KernelSetting::Auto => crate::KernelChoice::Auto,
            super::settings::KernelSetting::Fused => crate::KernelChoice::Fused,
            super::settings::KernelSetting::Split => crate::KernelChoice::Split,
        },
        prefill: match settings.tuning.prefill {
            super::settings::KernelSetting::Auto => crate::KernelChoice::Auto,
            super::settings::KernelSetting::Fused => crate::KernelChoice::Fused,
            super::settings::KernelSetting::Split => crate::KernelChoice::Split,
        },
        chunks: settings.tuning.chunks,
    };
    let gpu = Cuda::with_tuning(device, tuning).map_err(setup)?;
    let model = FileBackedQwen35::prepare_with_placement(
        &index,
        open,
        &gpu,
        max_context,
        settings.kv,
        cache,
        &placement,
    )
    .map_err(setup)?;
    let backend = Qwen35Answer {
        model: &model,
        tokenizer: &tokenizer,
    };
    println!(
        "Qwen3.8 context: {max_context}; output ceiling: {}",
        settings.max_new
    );
    println!("Qwen3.8 KV cache: {} (32-value blocks)", settings.kv.name());
    // The model is built: let the accept loop announce readiness.
    built.store(true, Ordering::Release);
    super::serve::inference_loop(server, &backend, requests);
    Ok(())
}

/// Serve only the pinned Qwen3.8 artifact through an explicitly selected GPU.
pub fn serve_verified_qwen35(
    pack: &std::path::Path,
    tokenizer: &std::path::Path,
    port: u16,
    settings: super::Settings,
    device: usize,
) -> crate::Result<()> {
    fn input(error: std::io::Error) -> Error {
        Error::Backend(format!("Qwen3.8 local chat setup: {error}"))
    }
    let max_context = settings.context;
    let open = open_verified_pack(pack, PACK_SIZE, PACK_SHA)?;
    let tokenizer_path = tokenizer.to_path_buf();
    let server = LoopbackChat::bind_qwen35(port, settings.clone()).map_err(input)?;
    // Announce readiness only once the worker has built the model. The worker
    // raises `built` after the model exists or returns an error, which the
    // accept loop turns into a stop so a bind that never finishes setup is
    // never advertised and the process exits non-zero.
    let built = AtomicBool::new(false);
    let failed = AtomicBool::new(false);
    let announced = AtomicBool::new(false);
    let ready_port = server.port();
    // Bind the shared flags as references so each `move` closure copies the
    // reference (the flag itself stays on this stack for the whole call).
    let built_ref = &built;
    let failed_ref = &failed;
    let announced_ref = &announced;
    super::serve::serve_until(
        &server,
        move |server, requests| match serve_qwen35_worker(
            server,
            &tokenizer_path,
            open,
            max_context,
            settings,
            device,
            requests,
            built_ref,
        ) {
            Ok(()) => Ok(()),
            Err(error) => {
                eprintln!("Qwen3.8 local chat setup failed: {error}");
                failed_ref.store(true, Ordering::Release);
                Err(error)
            }
        },
        move || {
            if failed_ref.load(Ordering::Acquire) {
                return true;
            }
            if built_ref.load(Ordering::Acquire) && !announced_ref.swap(true, Ordering::AcqRel) {
                println!(
                    "Qwen3.8 CUDA chat ready: http://127.0.0.1:{ready_port}/v1/chat/completions"
                );
            }
            false
        },
    )
    .map_err(input)
}
