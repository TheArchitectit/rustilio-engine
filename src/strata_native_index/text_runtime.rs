//! Raw native Inkling text completion through the shared runtime.
use std::io::{Read, Seek};

use super::{NativeScalarTextBody, NativeTensorReader};
use crate::{
    Error, Generation, ModelSession, ModelSpec, Result, Token, generate_with,
    inkling2_tokenizer::{EOS, Inkling2Tokenizer, VOCAB_SIZE},
};

#[derive(Debug, PartialEq, Eq)]
pub struct NativeScalarTextGeneration {
    pub generation: Generation,
    pub text: String,
}

impl<R: Read + Seek> NativeTensorReader<R> {
    /// Compute raw completion with the pinned native family codec. No chat
    /// template, automatic wrapper IDs, sampling or serving is applied.
    pub fn generate_native_scalar_text(
        &mut self,
        tokenizer: &Inkling2Tokenizer,
        prompt: &str,
        max_new: usize,
        context: u32,
        kv_payload_bytes: u64,
    ) -> Result<NativeScalarTextGeneration> {
        let prompt = tokenizer.encode(prompt)?;
        let generation =
            self.generate_native_scalar_ids(&prompt, max_new, context, kv_payload_bytes)?;
        let text = tokenizer.decode(&generation.tokens)?;
        Ok(NativeScalarTextGeneration { generation, text })
    }

    /// Drive one independent bounded request through shared token selection
    /// and stop handling. Input IDs are already framed by the caller.
    pub fn generate_native_scalar_ids(
        &mut self,
        prompt: &[Token],
        max_new: usize,
        context: u32,
        kv_payload_bytes: u64,
    ) -> Result<Generation> {
        self.observe_native_scalar_ids(prompt, max_new, context, kv_payload_bytes, |_| Ok(()))
    }

    /// Observe each accepted non-stop token ID before it can be fed back.
    /// An observer error ends this request before any further model work.
    /// This observes IDs, not partially decoded text or transport messages.
    pub fn observe_native_scalar_ids<E: From<Error>>(
        &mut self,
        prompt: &[Token],
        max_new: usize,
        context: u32,
        kv_payload_bytes: u64,
        observe: impl FnMut(Token) -> std::result::Result<(), E>,
    ) -> std::result::Result<Generation, E> {
        generate_with(
            ModelSpec {
                vocab: VOCAB_SIZE,
                eos: EOS,
                max_context: context as usize,
            },
            prompt,
            max_new,
            &[],
            || {
                Ok(Box::new(NativeRequest(
                    self.start_native_scalar_text_body(context, kv_payload_bytes)?,
                )))
            },
            observe,
        )
    }
}

struct NativeRequest<'a, R>(NativeScalarTextBody<'a, R>);

impl<R: Read + Seek> ModelSession for NativeRequest<'_, R> {
    fn prefill(&mut self, prompt: &[Token]) -> Result<Vec<f32>> {
        let (&last, prefix) = prompt
            .split_last()
            .ok_or(Error::Request("empty native prompt"))?;
        for &id in prefix {
            self.0.accept_native_prefill_token(id as usize)?;
        }
        self.decode(last)
    }

    fn decode(&mut self, token: Token) -> Result<Vec<f32>> {
        Ok(self.0.prepare_token(token as usize)?.commit().scores)
    }
}
