// spec: product-core-06, product-core-08
//! Qwen3.8 2B prefill/decode through the shared greedy runtime.
use std::cell::RefCell;
use std::io::{Read, Seek};
use std::rc::Rc;

use crate::{
    Backend, Error, Generation, ModelSession, ModelSpec, PrefillArm, PreparedModel, Result,
    Runtime, SessionFacts, Token,
    chat_template::{ChatMessage, ChatOptions, ChatPrompt, ChatTemplate},
    gguf::{Index, Metadata},
    kv_cache::KvType,
    packed_decoder::{BaseDecoderSession, PreparedBaseDecoder, QWEN35_VOCAB},
    qwen_chat::{self, ChatIdentity},
    qwen_tokenizer::QwenTokenizer,
    qwen_vocab::END_OF_TEXT_ID,
    qwen35_head::PreparedLmHead,
    residency::{CacheStats, CachedReader, PlacementSet, RangeCache},
};

pub struct FileBackedQwen35<'index, 'backend, F> {
    decoder: PreparedBaseDecoder<'index, 'backend>,
    head: PreparedLmHead<'index, 'backend>,
    spec: ModelSpec,
    chat: Option<ChatTemplate>,
    open: F,
    cache: Rc<RefCell<RangeCache>>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct TextGeneration {
    pub generation: Generation,
    pub text: String,
}

pub struct Qwen35GenerationSession<'session, 'index, 'backend, R: Read + Seek> {
    accepted: Option<BaseDecoderSession<'session, 'index, 'backend>>,
    decoder: &'session PreparedBaseDecoder<'index, 'backend>,
    head: &'session PreparedLmHead<'index, 'backend>,
    source: CachedReader<R>,
    limit: usize,
    /// What opening this request's own source and decoder session cost. Read
    /// once by `Runtime` after prefill and carried on `Generation`.
    facts: SessionFacts,
}

/// The GGUF architecture string of the pack whose chat surface this adapter
/// serves.
const CHAT_ARCHITECTURE: &str = "qwen35";
/// The exact SHA-256 of this adapter's pinned chat template.
const CHAT_TEMPLATE_SHA: &str = "273d8e0e683b885071fb17e08d71e5f2a5ddfb5309756181681de4f5a1822d80";
/// The additional chat stop row of this adapter's dialect.
pub(crate) const CHAT_ADDITIONAL_STOPS: &[Token] = &[END_OF_TEXT_ID];

/// Bind the Qwen chat renderer to a pack this adapter claims: the architecture
/// string and the template pin above are this model's own, and a pack that
/// declares any other pair fails closed.
pub fn bind_chat(index: &Index) -> Result<ChatTemplate> {
    qwen_chat::bind(
        index,
        ChatIdentity {
            architecture: CHAT_ARCHITECTURE,
            template_sha: CHAT_TEMPLATE_SHA,
        },
    )
}

impl<'index, 'backend, F, R> FileBackedQwen35<'index, 'backend, F>
where
    F: Fn() -> Result<R>,
    R: Read + Seek + 'static,
{
    /// Prepare one explicit backend. The caller chooses CPU only for the
    /// independent oracle or CUDA for product inference; there is no fallback.
    pub fn prepare(
        index: &'index Index,
        open: F,
        backend: &'backend dyn Backend,
        max_context: usize,
        kv: KvType,
        cache: Rc<RefCell<RangeCache>>,
    ) -> Result<Self> {
        let placement = crate::packed_decoder::device_placement(
            index,
            backend.prepares_packed_q6k(),
            crate::residency::placement::declared_device_budget()
                .map_err(|error| Error::Backend(error.to_string()))?,
        );
        Self::prepare_with_placement(index, open, backend, max_context, kv, cache, &placement)
    }

    /// The same preparation under a placement the caller derived, so the plan
    /// the caller printed and the weights this load retains are one declaration.
    /// Every tensor outside the device set streams through the tiered source the
    /// sessions already read.
    pub fn prepare_with_placement(
        index: &'index Index,
        open: F,
        backend: &'backend dyn Backend,
        max_context: usize,
        kv: KvType,
        cache: Rc<RefCell<RangeCache>>,
        placement: &PlacementSet,
    ) -> Result<Self> {
        if !(1..=crate::packed_operators::MAX_TEXT_POSITIONS).contains(&max_context) {
            return Err(Error::Request(
                "Qwen3.8 generation context is outside the accepted range",
            ));
        }
        let eos = match index.metadata.get("tokenizer.ggml.eos_token_id") {
            Some(Metadata::U32(id)) if *id < QWEN35_VOCAB => *id,
            _ => return Err(Error::Shape("Qwen3.8 source has no valid primary EOS")),
        };
        // Preparation reads the same tiered source the sessions use, so the
        // RAM/SSD counters include the weight bytes read before the first
        // token instead of starting at zero after the model is built.
        let mut source = CachedReader::new(open()?, Rc::clone(&cache))
            .map_err(|e| Error::Backend(format!("Qwen3.8 prepare source: {e}")))?;
        let head = PreparedLmHead::bind_placed(index, backend, &mut source, placement)?;
        let decoder = PreparedBaseDecoder::prepare_file_backed_placed(
            index,
            &mut source,
            backend,
            kv,
            placement,
        )?;
        Ok(Self {
            decoder,
            head,
            spec: ModelSpec {
                vocab: QWEN35_VOCAB,
                eos,
                max_context,
            },
            open,
            chat: bind_chat(index).ok(),
            cache,
        })
    }

    /// Cumulative tiered-residency counters: hits, misses, bytes and occupancy.
    pub fn residency_stats(&self) -> CacheStats {
        self.cache.borrow().stats()
    }

    /// The backend the prepared decoder streams through, so a caller can take a
    /// per-request counter delta instead of a process-lifetime figure.
    pub fn backend(&self) -> &'backend dyn Backend {
        self.decoder.backend()
    }

    pub fn start_session(&self) -> Result<Qwen35GenerationSession<'_, 'index, 'backend, R>> {
        // The prefill arm is read here and nowhere else: once per session, at
        // construction, so the request cannot change path between its own
        // selection and its own row. A build without `served-reference-path`
        // refuses the variable instead of ignoring it, so the refusal lands
        // before any source, session or device work is done for the request.
        let arm = match std::env::var(PrefillArm::ENV) {
            Ok(value) => PrefillArm::resolve(Some(&value))?,
            Err(std::env::VarError::NotPresent) => PrefillArm::resolve(None)?,
            Err(std::env::VarError::NotUnicode(_)) => {
                return Err(Error::Request(
                    "RUSTILIO_SERVED_PREFILL is not valid UTF-8: it must be `batched` or `reference`",
                ));
            }
        };
        self.start_session_with(arm)
    }

    /// One session with its arm already resolved. The measurement build selects
    /// the control arm through this constructor; it does not exist in any other
    /// build, so the product path has no setter to steer.
    fn start_session_with(
        &self,
        arm: PrefillArm,
    ) -> Result<Qwen35GenerationSession<'_, 'index, 'backend, R>> {
        // Opening the request's own source is preparation (design Sec. 3.4), so it
        // is timed here and reported as `session_init_ms`, not left inside
        // prompt processing.
        let opened = std::time::Instant::now();
        let source = CachedReader::new((self.open)()?, Rc::clone(&self.cache))
            .map_err(|e| Error::Backend(format!("Qwen3.8 session source: {e}")))?;
        Ok(Qwen35GenerationSession {
            accepted: None,
            decoder: &self.decoder,
            head: &self.head,
            source,
            limit: self.spec.max_context,
            facts: SessionFacts {
                alloc_bytes: 0,
                source_open_us: opened.elapsed().as_micros() as u64,
                init_us: 0,
                arm: Some(arm),
            },
        })
    }

    /// The served control arm (`served-reference-path`): a session whose prefill
    /// runs the named entry point without consulting the environment. The parity
    /// control uses it so the pair it compares is two arms, not one environment.
    #[cfg(feature = "served-reference-path")]
    pub fn start_session_arm(
        &self,
        arm: PrefillArm,
    ) -> Result<Qwen35GenerationSession<'_, 'index, 'backend, R>> {
        self.start_session_with(arm)
    }

    /// Raw completion: no template, implicit specials or sampling.
    pub fn generate_text(
        &self,
        tokenizer: &QwenTokenizer,
        prompt: &str,
        max_new: usize,
    ) -> Result<TextGeneration> {
        let ids = tokenizer.encode(prompt)?;
        let generation = Runtime::generate_prepared(self, &ids, max_new)?;
        let text = tokenizer.decode(&generation.tokens)?;
        Ok(TextGeneration { generation, text })
    }

    pub fn generate_chat(
        &self,
        tokenizer: &QwenTokenizer,
        messages: &[ChatMessage<'_>],
        options: ChatOptions,
        max_new: usize,
    ) -> Result<TextGeneration> {
        let prompt = self.chat_prompt(tokenizer, messages, options)?;
        self.generate_chat_prompt(tokenizer, &prompt, max_new)
    }

    pub(crate) fn chat_prompt(
        &self,
        tokenizer: &QwenTokenizer,
        messages: &[ChatMessage<'_>],
        options: ChatOptions,
    ) -> Result<ChatPrompt> {
        let chat = self.chat.as_ref().ok_or(Error::Shape(
            "this Qwen3.8 index has no supported chat template",
        ))?;
        chat.prompt(tokenizer, messages, options)
    }

    pub(crate) fn generate_chat_prompt(
        &self,
        tokenizer: &QwenTokenizer,
        prompt: &ChatPrompt,
        max_new: usize,
    ) -> Result<TextGeneration> {
        let generation = self.observe_chat_prompt(tokenizer, prompt, max_new, |_| Ok(()))?;
        let text = tokenizer.decode(&generation.tokens)?;
        Ok(TextGeneration { generation, text })
    }

    pub(crate) fn observe_chat_prompt<E: From<Error>>(
        &self,
        tokenizer: &QwenTokenizer,
        prompt: &ChatPrompt,
        max_new: usize,
        observe: impl FnMut(Token) -> std::result::Result<(), E>,
    ) -> std::result::Result<Generation, E> {
        if tokenizer.encode("<|im_end|>")? != [self.spec.eos]
            || tokenizer.encode("<|endoftext|>")? != CHAT_ADDITIONAL_STOPS
        {
            return Err(Error::Shape("Qwen3.8 tokenizer disagrees with chat stop ids").into());
        }
        Runtime::generate_prepared_observed(
            self,
            &prompt.ids,
            max_new,
            CHAT_ADDITIONAL_STOPS,
            observe,
        )
    }
}

impl<F, R> PreparedModel for FileBackedQwen35<'_, '_, F>
where
    F: Fn() -> Result<R>,
    R: Read + Seek + 'static,
{
    fn spec(&self) -> ModelSpec {
        self.spec
    }

    fn start(&self) -> Result<Box<dyn ModelSession + '_>> {
        Ok(Box::new(self.start_session()?))
    }
}

impl<R: Read + Seek> Qwen35GenerationSession<'_, '_, '_, R> {
    pub fn len(&self) -> usize {
        self.accepted.as_ref().map_or(0, BaseDecoderSession::len)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn positions(&self) -> Option<Vec<usize>> {
        self.accepted.as_ref().map(BaseDecoderSession::positions)
    }

    pub fn recurrent_at(&self, layer: usize) -> Option<(&[f32], &[f32])> {
        self.accepted.as_ref()?.recurrent_at(layer)
    }

    pub fn kv_at(&self, layer: usize, pos: usize) -> Option<(Vec<f32>, Vec<f32>)> {
        self.accepted.as_ref()?.kv_at(layer, pos)
    }

    fn prefill_logits(&mut self, prompt: &[Token], batched: bool) -> Result<Vec<f32>> {
        if self.accepted.is_some()
            || prompt.is_empty()
            || prompt.len() > self.limit
            || prompt.iter().any(|&t| t >= QWEN35_VOCAB)
        {
            return Err(Error::Request(
                "invalid Qwen3.8 prefill phase, shape or token",
            ));
        }
        let (&last, prefix) = prompt
            .split_last()
            .ok_or(Error::Request("empty Qwen3.8 prompt"))?;
        // The per-request session allocation is preparation, not prompt
        // processing: it is timed and measured here, before the first prompt
        // token, and reported as `session_init_ms` / `session_alloc_bytes`.
        let started = std::time::Instant::now();
        let mut candidate = self.decoder.start(self.limit)?;
        self.facts.init_us = started.elapsed().as_micros() as u64;
        self.facts.alloc_bytes = candidate.alloc_bytes() as u64;
        if batched {
            if !prefix.is_empty() {
                candidate.prefill_batch(&mut self.source, prefix)?;
            }
        } else {
            for &id in prefix {
                candidate.step_token(&mut self.source, id)?;
            }
        }
        let logits = self
            .head
            .step_logits(&mut candidate, &mut self.source, last)?;
        self.accepted = Some(candidate);
        Ok(logits)
    }

    /// Token-at-a-time prompt prefill. This is the parity reference for the
    /// batched path; its per-token full forward is the behaviour under test.
    pub fn prefill_reference(&mut self, prompt: &[Token]) -> Result<Vec<f32>> {
        self.prefill_logits(prompt, false)
    }

    // spec: product-accelerator-18
    /// Batched-prompt prefill: the base decoder and its projections stream each
    /// weight tile once per prompt block rather than once per token, while the
    /// per-layer state still advances one position at a time.
    pub fn prefill_batched(&mut self, prompt: &[Token]) -> Result<Vec<f32>> {
        self.prefill_logits(prompt, true)
    }
}

impl<R: Read + Seek> ModelSession for Qwen35GenerationSession<'_, '_, '_, R> {
    // spec: product-accelerator-18
    /// The one entry point the served surface reaches prefill through. The arm
    /// selected for this session decides the path; `Some(Batched)` is what a
    /// release build always selects, and `Some(Reference)` exists only in a
    /// `served-reference-path` build.
    fn prefill(&mut self, prompt: &[Token]) -> Result<Vec<f32>> {
        match self.facts.arm {
            Some(PrefillArm::Batched) | None => self.prefill_batched(prompt),
            Some(PrefillArm::Reference) => self.prefill_reference(prompt),
        }
    }

    fn session_facts(&self) -> SessionFacts {
        self.facts
    }

    fn decode(&mut self, token: Token) -> Result<Vec<f32>> {
        let session = self
            .accepted
            .as_mut()
            .ok_or(Error::Request("Qwen3.8 decode requires successful prefill"))?;
        self.head.step_logits(session, &mut self.source, token)
    }
}
