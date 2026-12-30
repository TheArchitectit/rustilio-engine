// spec: product-core-06, product-core-08
//! Qwen3.8 2B prefill/decode through the shared greedy runtime.
use std::cell::RefCell;
use std::io::{Read, Seek};
use std::rc::Rc;

use crate::{
    Backend, Error, Generation, ModelSession, ModelSpec, PreparedModel, Result, Runtime, Token,
    chat_template::{ChatMessage, ChatOptions, ChatPrompt, ChatTemplate},
    gguf::{Index, Metadata},
    kv_cache::KvType,
    packed_decoder::{BaseDecoderSession, PreparedBaseDecoder, QWEN35_VOCAB},
    qwen_chat::{self, ChatIdentity},
    qwen_tokenizer::QwenTokenizer,
    qwen_vocab::END_OF_TEXT_ID,
    qwen35_head::PreparedLmHead,
    residency::{CacheStats, CachedReader, RangeCache},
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
        if !(1..=crate::packed_operators::MAX_TEXT_POSITIONS).contains(&max_context) {
            return Err(Error::Request(
                "Qwen3.8 generation context is outside the accepted range",
            ));
        }
        let eos = match index.metadata.get("tokenizer.ggml.eos_token_id") {
            Some(Metadata::U32(id)) if *id < QWEN35_VOCAB => *id,
            _ => return Err(Error::Shape("Qwen3.8 source has no valid primary EOS")),
        };
        let head = PreparedLmHead::bind_resident(index, backend, &mut open()?)?;
        let decoder = PreparedBaseDecoder::prepare_file_backed(index, &mut open()?, backend, kv)?;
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

    pub fn start_session(&self) -> Result<Qwen35GenerationSession<'_, 'index, 'backend, R>> {
        Ok(Qwen35GenerationSession {
            accepted: None,
            decoder: &self.decoder,
            head: &self.head,
            source: CachedReader::new((self.open)()?, Rc::clone(&self.cache))
                .map_err(|e| Error::Backend(format!("Qwen3.8 session source: {e}")))?,
            limit: self.spec.max_context,
        })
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
        let mut candidate = self.decoder.start(self.limit)?;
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
    fn prefill(&mut self, prompt: &[Token]) -> Result<Vec<f32>> {
        self.prefill_batched(prompt)
    }

    fn decode(&mut self, token: Token) -> Result<Vec<f32>> {
        let session = self
            .accepted
            .as_mut()
            .ok_or(Error::Request("Qwen3.8 decode requires successful prefill"))?;
        self.head.step_logits(session, &mut self.source, token)
    }
}
