// spec: minicpm5-packed-moe-03, product-efficiency-17
//! CPU loopback chat over the identity-gated MiniCPM5 graph, and the device lane
//! beside it. The CPU surface is the test-phase control; the device lane selects
//! one cell explicitly, states what runs there, and never falls back to the CPU
//! backend under its name.
use super::{
    Answer, ChatBackend, ChatMessage, Error, Failure, LoopbackChat, StreamAnswer, StreamFailure,
    device,
};
use crate::{
    Runtime, Token,
    gguf::Index,
    minicpm5_chat::{ChatOptions, MiniCpm5Chat, MiniCpm5Tokenizer},
    minicpm5_graph::{Identity, PreparedMiniCpm5, cached_source, verify_identity},
    residency::{CacheStats, TierPlan},
};

pub const MINICPM5_MODEL_ID: &str = "minicpm5-15b-a2.5b-q4_k_m";

impl LoopbackChat {
    pub fn bind_minicpm5(port: u16, max_new: usize) -> std::io::Result<Self> {
        let mut server = Self::bind_named(port, MINICPM5_MODEL_ID)?;
        server.output_limit = Some(max_new);
        Ok(server)
    }
}

const ANSWER: ChatOptions = ChatOptions {
    enable_thinking: false,
};

pub struct MiniCpm5Answer<'a, 'index, 'backend> {
    pub model: &'a PreparedMiniCpm5<'index, 'backend>,
    pub tokenizer: &'a MiniCpm5Tokenizer,
    pub chat: &'a MiniCpm5Chat,
    /// The backend this adapter runs on, as the served row declares it. A CPU
    /// row prints `cpu`; the device lane prints `cuda`.
    pub backend: super::served::BackendName,
}

fn unsupported_output() -> Failure {
    Failure::UnsupportedOutput
}

impl MiniCpm5Answer<'_, '_, '_> {
    fn render(
        &self,
        messages: &[ChatMessage<'_>],
    ) -> Result<crate::minicpm5_chat::ChatPrompt, Failure> {
        self.chat
            .prompt(self.tokenizer, messages, ANSWER)
            .map_err(|e| match e {
                Error::Request(msg) => Failure::Invalid(msg),
                _ => Failure::Backend,
            })
    }

    fn prompt(
        &self,
        messages: &[ChatMessage<'_>],
    ) -> Result<crate::minicpm5_chat::ChatPrompt, Failure> {
        let prompt = self.render(messages)?;
        if prompt.ids.len() >= self.model.spec().max_context {
            return Err(Failure::Context);
        }
        Ok(prompt)
    }

    fn text(&self, tokens: &[Token]) -> Result<String, Failure> {
        let text = self
            .tokenizer
            .decode(tokens)
            .map_err(|_| Failure::Backend)?;
        if text.contains("<|im_start|>") || text.contains("<|im_end|>") {
            return Err(unsupported_output());
        }
        Ok(text)
    }

    /// This request's RAM-tier delta, its own `scope=request` cache row and the
    /// unchanged cumulative row beside it, from the graph's shared counters.
    /// `request_id()` is the id the listener admitted for this request, so the
    /// row joins its served row instead of printing the unknown.
    fn facts(&self, before: &CacheStats) -> super::served::ServedFacts {
        super::served::request_facts(
            &self.model.residency_stats(),
            before,
            &super::served::request_id(),
        )
        .declared_on(self.backend)
    }
}

impl ChatBackend for MiniCpm5Answer<'_, '_, '_> {
    fn count_prompt(&self, messages: &[ChatMessage<'_>]) -> Result<usize, Failure> {
        self.render(messages).map(|prompt| prompt.ids.len())
    }

    fn complete(&self, messages: &[ChatMessage<'_>], max_new: usize) -> Result<Answer, Failure> {
        let prompt = self.prompt(messages)?;
        let before = self.model.residency_stats();
        let end = self.tokenizer.turn_end_id().map_err(|_| Failure::Backend)?;
        let generation =
            Runtime::generate_prepared_with_stops(self.model, &prompt.ids, max_new, &[end])
                .map_err(|_| Failure::Backend)?;
        let text = self.text(&generation.tokens)?;
        Ok(Answer {
            text,
            prompt_tokens: prompt.ids.len(),
            completion_tokens: generation.tokens.len(),
            stop: generation.stop,
            facts: self.facts(&before),
        })
    }

    fn stream(
        &self,
        messages: &[ChatMessage<'_>],
        max_new: usize,
        emit: &mut dyn FnMut(&str) -> std::io::Result<()>,
    ) -> Result<StreamAnswer, StreamFailure> {
        let prompt = self.prompt(messages)?;
        let before = self.model.residency_stats();
        let mut tokens = Vec::with_capacity(max_new);
        let mut sent = 0usize;
        let end = self.tokenizer.turn_end_id().map_err(|_| Failure::Backend)?;
        let generation = Runtime::generate_prepared_observed(
            self.model,
            &prompt.ids,
            max_new,
            &[end],
            |id: Token| {
                tokens.push(id);
                let text = self
                    .tokenizer
                    .decode(&tokens)
                    .map_err(|_| StreamFailure::from(Failure::Backend))?;
                if text.len() > sent {
                    if !text.is_char_boundary(sent) {
                        return Err(StreamFailure::from(Failure::Backend));
                    }
                    emit(&text[sent..]).map_err(StreamFailure::Write)?;
                    sent = text.len();
                }
                Ok::<(), StreamFailure>(())
            },
        )?;
        Ok(StreamAnswer {
            prompt_tokens: prompt.ids.len(),
            completion_tokens: generation.tokens.len(),
            stop: generation.stop,
            facts: self.facts(&before),
        })
    }
}

impl super::served::ServedFacts {
    /// The same facts with the backend that ran the request declared, so the
    /// served row names the lane instead of a literal in the formatter.
    pub fn declared_on(mut self, backend: super::served::BackendName) -> Self {
        self.backend = Some(backend);
        self
    }
}

/// Serve only the pinned MiniCPM5 publisher pack on the CUDA backend through the
/// loopback server. Identity is verified before the graph binds.
///
/// The lane checks the prepared backend before reporting its composition. The placement
/// set places every weight tensor on the RAM tier, so the device keeps nothing,
/// and the graph-composition line says the projections run on the device while
/// the activations stay on the host. A requested cell that is absent stops the
/// run by name; nothing here falls back to the CPU backend.
#[cfg(feature = "cuda")]
pub fn serve_verified_minicpm5_device(
    pack: &std::path::Path,
    tokenizer: &std::path::Path,
    port: u16,
    max_context: usize,
    max_new: usize,
    device: usize,
) -> crate::Result<()> {
    fn input(error: std::io::Error) -> Error {
        Error::Backend(format!("MiniCPM5 device chat setup: {error}"))
    }
    use crate::cuda::Cuda;
    let identity: Identity = verify_identity(pack)?;
    let tokenizer = MiniCpm5Tokenizer::load(tokenizer)?;
    let index = Index::inspect(pack)?;
    let chat = MiniCpm5Chat::bind(&index)?;
    let cache = crate::residency::served_cache()?;
    let mut source = cached_source(pack, &cache)?;
    // The declared placement: no weight is resident, every tensor streams.
    let candidates: Vec<(&str, u64)> = index
        .tensors
        .iter()
        .map(|(name, span)| (name.as_str(), span.nbytes()))
        .collect();
    let placement = crate::residency::PlacementSet::admit_within(&candidates, 0);
    println!(
        "{}",
        crate::residency::TierPlan::for_run(index.logical_bytes(), &cache.borrow()).line()
    );
    println!(
        "{}",
        placement
            .line(&index)
            .map_err(|error| Error::Backend(error.to_string()))?
    );
    let backing = cache.borrow().ssd_budget();
    // The declared state, from the ceiling the run attached: a zero ceiling is
    // not an exercised tier, so it can never be reported as one.
    let state = if backing == 0 { "disabled" } else { "enabled" };
    println!("residency-tier: state={state} backing_bytes={backing}");
    let gpu =
        Cuda::new(device).map_err(|error| crate::minicpm5_device::absent_cell(device, &error))?;
    // The operator row reads the cell's own capability answers, so it is
    // emitted once the backend exists and before the first weight byte.
    println!(
        "{}",
        crate::minicpm5_device::operator_line(&gpu, crate::minicpm5_device::WeightPath::Decoded)
    );
    let model =
        PreparedMiniCpm5::prepare_with_cache(&index, pack, &mut source, &gpu, max_context, cache)?;
    let projections = model.projection_backend();
    if projections.kind() != crate::BackendKind::Device {
        return Err(Error::Backend(format!(
            "MiniCPM5 device {device} refused: prepared graph requires device projections"
        )));
    }
    println!("{}", crate::minicpm5_device::composition_line());
    use crate::minicpm5_device::{WeightPath, operator_line};
    println!("{}", operator_line(projections, WeightPath::Decoded));
    let answer = MiniCpm5Answer {
        model: &model,
        tokenizer: &tokenizer,
        chat: &chat,
        backend: super::served::BackendName::Cuda,
    };
    let server = LoopbackChat::bind_minicpm5(port, max_new).map_err(input)?;
    println!(
        "MiniCPM5 device chat ready: http://127.0.0.1:{}/v1/chat/completions cell={device}",
        server.port()
    );
    println!(
        "MiniCPM5 identity: {} bytes, sha256 {}",
        identity.bytes, identity.sha256
    );
    loop {
        server.serve_one(&answer).map_err(input)?;
    }
}

/// Serve only the pinned MiniCPM5 publisher pack on the CPU reference backend
/// through the loopback server. Identity is verified before the graph binds.
///
/// A device index is refused here by name: this entry point declares no device
/// backend, and the CUDA arm is `serve_verified_minicpm5_device`. The refusal
/// comes before the artifact is opened, so an index this arm cannot honour reads
/// no model it would never run.
pub fn serve_verified_minicpm5(
    pack: &std::path::Path,
    tokenizer: &std::path::Path,
    port: u16,
    max_context: usize,
    max_new: usize,
    device: Option<usize>,
) -> crate::Result<()> {
    fn input(error: std::io::Error) -> Error {
        Error::Backend(format!("MiniCPM5 local chat setup: {error}"))
    }
    device::require_declared_backend("MiniCPM5", device)?;
    let identity: Identity = verify_identity(pack)?;
    let tokenizer = MiniCpm5Tokenizer::load(tokenizer)?;
    let index = Index::inspect(pack)?;
    let chat = MiniCpm5Chat::bind(&index)?;
    let backend = crate::Cpu;
    let cache = crate::residency::served_cache()?;
    let artifact_bytes = index.tensors.values().map(|span| span.nbytes()).sum();
    println!(
        "{}",
        TierPlan::for_run(artifact_bytes, &cache.borrow()).line()
    );
    let ssd_backing_bytes = cache.borrow().ssd_budget();
    let mut source = cached_source(pack, &cache)?;
    let model = PreparedMiniCpm5::prepare_with_cache(
        &index,
        pack,
        &mut source,
        &backend,
        max_context,
        cache,
    )?;
    let answer = MiniCpm5Answer {
        model: &model,
        tokenizer: &tokenizer,
        chat: &chat,
        backend: device::DECLARED,
    };
    let server = LoopbackChat::bind_minicpm5(port, max_new).map_err(input)?;
    println!(
        "MiniCPM5 CPU chat ready: http://127.0.0.1:{}/v1/chat/completions",
        server.port()
    );
    println!(
        "MiniCPM5 identity: {} bytes, sha256 {}",
        identity.bytes, identity.sha256
    );
    println!(
        "MiniCPM5 SSD tier: backing_bytes={ssd_backing_bytes} tier={}",
        crate::residency::ssd_tier_state(ssd_backing_bytes)
    );
    loop {
        server.serve_one(&answer).map_err(input)?;
    }
}
