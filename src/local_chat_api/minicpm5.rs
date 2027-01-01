// spec: minicpm5-packed-moe-03, product-efficiency-17
//! CPU loopback chat over the identity-gated MiniCPM5 graph. There is no
//! device path in this partition; the stock-device reproduction is the lead's.
use super::{
    Answer, ChatBackend, ChatMessage, Error, Failure, LoopbackChat, StreamAnswer, StreamFailure,
    Token,
};
use crate::{
    Runtime,
    gguf::Index,
    minicpm5_chat::{ChatOptions, MiniCpm5Chat, MiniCpm5Tokenizer},
    minicpm5_graph::{Identity, PreparedMiniCpm5, cached_source, verify_identity},
    residency::CacheStats,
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
    }
}

impl ChatBackend for MiniCpm5Answer<'_, '_, '_> {
    fn count_prompt(&self, messages: &[ChatMessage<'_>]) -> Result<usize, Failure> {
        self.render(messages).map(|prompt| prompt.ids.len())
    }

    fn complete(&self, messages: &[ChatMessage<'_>], max_new: usize) -> Result<Answer, Failure> {
        let prompt = self.prompt(messages)?;
        let before = self.model.residency_stats();
        let generation = self
            .model
            .generate(&prompt.ids, max_new)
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
        let generation = Runtime::generate_prepared_observed(
            self.model,
            &prompt.ids,
            max_new,
            &[],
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

/// Serve only the pinned MiniCPM5 publisher pack on the CPU backend through the
/// loopback server. Identity is verified before the graph binds.
pub fn serve_verified_minicpm5(
    pack: &std::path::Path,
    tokenizer: &std::path::Path,
    port: u16,
    max_context: usize,
    max_new: usize,
) -> crate::Result<()> {
    fn input(error: std::io::Error) -> Error {
        Error::Backend(format!("MiniCPM5 local chat setup: {error}"))
    }
    let identity: Identity = verify_identity(pack)?;
    let tokenizer = MiniCpm5Tokenizer::load(tokenizer)?;
    let index = Index::inspect(pack)?;
    let chat = MiniCpm5Chat::bind(&index)?;
    let backend = crate::Cpu;
    let cache = crate::residency::served_cache()?;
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
    // The declared staging tier, printed where the identity is: 0 means this
    // process declared no SSD pair, not that the tier tried and failed.
    println!("MiniCPM5 SSD tier: backing_bytes={ssd_backing_bytes}");
    loop {
        server.serve_one(&answer).map_err(input)?;
    }
}
