// spec: qwen36-chat-continuation-01, qwen36-greedy-generation-01
//! Verified raw text adapter; generation and stopping remain in the shared runtime.
use std::io::{Read, Seek};

use crate::{
    Error, Generation, ModelSession, ModelSpec, PreparedModel, Result, Runtime, Token,
    chat_template::{ChatMessage, ChatOptions, ChatPrompt, ChatTemplate},
    gguf::{Index, Metadata},
    qwen_chat::{self, ChatIdentity},
    qwen_tokenizer::QwenTokenizer,
    qwen_vocab::{END_OF_TEXT_ID, QWEN_VOCAB},
    qwen36_block::{BaseDecoderSession, PreparedBaseDecoder},
    qwen36_head::PreparedLmHead,
};

/// The GGUF architecture string of the pack whose chat surface this adapter
/// serves.
const CHAT_ARCHITECTURE: &str = "qwen35moe";
/// The exact SHA-256 of this adapter's pinned chat template.
const CHAT_TEMPLATE_SHA: &str = "55d4931433fe502b794226ee7f4d206a6bdd436ac9f80eb7d8ebb4c639f9ea0c";
/// The additional chat stop row of this adapter's dialect.
pub(crate) const CHAT_ADDITIONAL_STOPS: &[Token] = &[END_OF_TEXT_ID];

pub struct FileBackedQwen36<'i, F> {
    decoder: PreparedBaseDecoder<'i>,
    head: PreparedLmHead<'i>,
    spec: ModelSpec,
    chat: Option<ChatTemplate>,
    open: F,
}

#[derive(Debug, PartialEq, Eq)]
pub struct TextGeneration {
    pub generation: Generation,
    pub text: String,
}

pub struct Qwen36GenerationSession<'s, 'i, R> {
    accepted: Option<BaseDecoderSession<'s, 'i>>,
    decoder: &'s PreparedBaseDecoder<'i>,
    head: &'s PreparedLmHead<'i>,
    source: R,
    limit: usize,
}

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

impl<'i, F, R> FileBackedQwen36<'i, F>
where
    F: Fn() -> Result<R>,
    R: Read + Seek + 'static,
{
    /// The source factory must open independent cursors over the exact object
    /// whose header was indexed. It can return a checked range source or file.
    pub fn prepare(index: &'i Index, open: F, max_context: usize) -> Result<Self> {
        if !(1..=1024).contains(&max_context) {
            return Err(Error::Request(
                "Qwen3.6 CPU generation context must be 1 to 1024",
            ));
        }
        let eos = match index.metadata.get("tokenizer.ggml.eos_token_id") {
            Some(Metadata::U32(id)) if *id < QWEN_VOCAB => *id,
            _ => {
                return Err(Error::Shape(
                    "Qwen3.6 packed source has no valid primary EOS",
                ));
            }
        };
        let head = PreparedLmHead::bind(index)?;
        let decoder = PreparedBaseDecoder::prepare_file_backed_cpu(index, &mut open()?)?;
        Ok(Self {
            decoder,
            head,
            spec: ModelSpec {
                vocab: QWEN_VOCAB,
                eos,
                max_context,
            },
            open,
            chat: bind_chat(index).ok(),
        })
    }

    pub fn start_session(&self) -> Result<Qwen36GenerationSession<'_, 'i, R>> {
        Ok(Qwen36GenerationSession {
            accepted: None,
            decoder: &self.decoder,
            head: &self.head,
            source: (self.open)()?,
            limit: self.spec.max_context,
        })
    }

    /// Raw completion only: no template application, stop-string rules,
    /// chat dialect, special-token insertion or sampling.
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
    /// Generate from typed text chat. Output text is raw generated model text;
    /// this does not split reasoning and visible answer or parse tool calls.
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
            "this Qwen3.6 index has no supported chat template",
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
        // Verify both named tokens resolve to the expected single IDs.
        if tokenizer.encode("<|im_end|>")? != [self.spec.eos]
            || tokenizer.encode("<|endoftext|>")? != CHAT_ADDITIONAL_STOPS
        {
            return Err(Error::Shape("Qwen3.6 tokenizer disagrees with the chat stop ids").into());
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

impl<F, R> PreparedModel for FileBackedQwen36<'_, F>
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

impl<R> Qwen36GenerationSession<'_, '_, R> {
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
    pub fn kv_at(&self, layer: usize, pos: usize) -> Option<(&[f32], &[f32])> {
        self.accepted.as_ref()?.kv_at(layer, pos)
    }
}

impl<R: Read + Seek> ModelSession for Qwen36GenerationSession<'_, '_, R> {
    fn prefill(&mut self, prompt: &[Token]) -> Result<Vec<f32>> {
        if self.accepted.is_some()
            || prompt.is_empty()
            || prompt.len() > self.limit
            || prompt.iter().any(|&t| t >= QWEN_VOCAB)
        {
            return Err(Error::Request(
                "invalid Qwen3.6 prefill phase, shape or token",
            ));
        }
        let (&last, prefix) = prompt
            .split_last()
            .ok_or(Error::Request("empty Qwen3.6 prompt"))?;
        // A failed last-token head read discards the whole private candidate,
        // including any prefix whose base-only forward already succeeded.
        let mut candidate = self.decoder.start(self.limit)?;
        for &id in prefix {
            candidate.step_token(&mut self.source, id)?;
        }
        let logits = self
            .head
            .step_logits(&mut candidate, &mut self.source, last)?;
        self.accepted = Some(candidate);
        Ok(logits)
    }
    fn decode(&mut self, token: Token) -> Result<Vec<f32>> {
        let s = self
            .accepted
            .as_mut()
            .ok_or(Error::Request("Qwen3.6 decode requires successful prefill"))?;
        self.head.step_logits(s, &mut self.source, token)
    }
}
