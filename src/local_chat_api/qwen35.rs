// spec: product-loopback-01, product-loopback-04
//! Explicit-CUDA Qwen3.8 loopback chat; there is no CPU serving fallback.
use super::{
    ANSWER, Answer, ChatBackend, ChatMessage, ChatPrompt, Error, Failure, LoopbackChat,
    PreparedModel, QwenTokenizer, SafeText, StreamAnswer, StreamFailure, Token, contains_marker,
    longest_marker, marker_prefix_hold, open_verified_pack,
};
use crate::{
    chat_template::ChatTemplate,
    cuda::Cuda,
    gguf::{Index, MAX_HEADER_BYTES},
    packed_generate::FileBackedQwen35,
    qwen_vocab::TEXT_IDS,
    residency::{RangeCache, TierPlan},
};
use std::cell::RefCell;
use std::io::{Read, Seek};
use std::rc::Rc;

pub const QWEN35_MODEL_ID: &str = "qwen3.8-2b-q6_k";

pub struct Qwen35Answer<'a, 'i, 'b, F> {
    pub model: &'a FileBackedQwen35<'i, 'b, F>,
    pub tokenizer: &'a QwenTokenizer,
}

/// One process-cumulative residency line after a request, on the same stream
/// as the plan, only when the cache observed a read.
fn report_residency<F, R>(model: &FileBackedQwen35<'_, '_, F>)
where
    F: Fn() -> crate::Result<R>,
    R: Read + Seek + 'static,
{
    let stats = model.residency_stats();
    if stats.hits + stats.misses > 0 {
        println!("{}", stats.line());
    }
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
        report_residency(self.model);
        Ok(Answer {
            text: output.text,
            prompt_tokens: prompt.ids.len(),
            completion_tokens: output.generation.tokens.len(),
            stop: output.generation.stop,
        })
    }

    fn stream(
        &self,
        messages: &[ChatMessage<'_>],
        max_new: usize,
        emit: &mut dyn FnMut(&str) -> std::io::Result<()>,
    ) -> Result<StreamAnswer, StreamFailure> {
        let prompt = self.prompt(messages)?;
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
        report_residency(self.model);
        Ok(StreamAnswer {
            prompt_tokens: prompt.ids.len(),
            completion_tokens: generation.tokens.len(),
            stop: generation.stop,
        })
    }
}

/// Serve only the pinned Qwen3.8 artifact through an explicitly selected GPU.
pub fn serve_verified_qwen35(
    pack: &std::path::Path,
    tokenizer: &std::path::Path,
    port: u16,
    settings: super::Settings,
    device: usize,
) -> crate::Result<()> {
    const PACK_SIZE: u64 = 1_606_323_584;
    const PACK_SHA: &str = "0c9fc69b74d8be52ee28c388518f31787b65be35d3db882a66a0d548eba8d4df";
    fn input(error: std::io::Error) -> Error {
        Error::Backend(format!("Qwen3.8 local chat setup: {error}"))
    }
    let max_context = settings.context;
    let open = open_verified_pack(pack, PACK_SIZE, PACK_SHA)?;
    let tokenizer_path = tokenizer.to_path_buf();
    let server = LoopbackChat::bind_qwen35(port, settings).map_err(input)?;
    println!(
        "Qwen3.8 CUDA chat ready: http://127.0.0.1:{}/v1/chat/completions",
        server.port()
    );
    // The prepared model owns `Rc`/`RefCell` state and is not `Send`, so it is
    // built and held entirely inside the inference worker thread; only the
    // `Send` pack opener crosses the thread boundary.
    super::serve::serve_responsive(&server, move |server, requests| {
        fn setup(error: Error) -> std::io::Error {
            std::io::Error::other(format!("Qwen3.8 local chat setup: {error:?}"))
        }
        let tokenizer = QwenTokenizer::load(&tokenizer_path).map_err(setup)?;
        let mut pack = open().map_err(setup)?;
        let mut prefix = Vec::new();
        (&mut pack)
            .take(MAX_HEADER_BYTES as u64)
            .read_to_end(&mut prefix)?;
        let index = Index::parse_prefix(&prefix, PACK_SIZE).map_err(setup)?;
        ChatTemplate::bind(&index).map_err(setup)?;
        // The declared plan is emitted from the header index, before the backend
        // exists and before the first weight byte is read.
        let cache = Rc::new(RefCell::new(RangeCache::from_env()));
        let artifact_bytes = index.tensors.values().map(|t| t.nbytes()).sum();
        println!(
            "{}",
            TierPlan::for_run(artifact_bytes, &cache.borrow()).line()
        );
        let gpu = Cuda::new(device).map_err(setup)?;
        let model = FileBackedQwen35::prepare(&index, open, &gpu, max_context, settings.kv, cache)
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
        super::serve::inference_loop(server, &backend, requests);
        Ok(())
    })
    .map_err(input)
}
