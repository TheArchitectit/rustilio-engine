// spec: product-core-06, product-core-07
//! Tied Qwen3.8 vocabulary projection through `token_embd.weight`.
use std::io::{Read, Seek};

use crate::{
    Backend, Error, Result, Token,
    gguf::{Index, TensorSpan},
    greedy_id,
    qwen35_block::{BaseDecoderOutput, BaseDecoderSession, QWEN35_VOCAB},
};

const HIDDEN_WIDTH: usize = 2048;
const ROW_TILE: u32 = 512;

pub struct PreparedLmHead<'index, 'backend> {
    span: &'index TensorSpan,
    backend: &'backend dyn Backend,
}

pub struct VocabOutput {
    pub logits: Vec<f32>,
    pub greedy: Token,
}

pub struct ScoredBaseOutput {
    pub base: BaseDecoderOutput,
    pub vocab: VocabOutput,
}

impl<'index, 'backend> PreparedLmHead<'index, 'backend> {
    pub fn bind(index: &'index Index, backend: &'backend dyn Backend) -> Result<Self> {
        if index.architecture() != Some("qwen35") {
            return Err(Error::Shape("Qwen3.8 head requires qwen35 metadata"));
        }
        if index.tensors.contains_key("output.weight") {
            return Err(Error::Shape(
                "Qwen3.8 calibration graph requires its tied head, not output.weight",
            ));
        }
        let span = index
            .tensors
            .get("token_embd.weight")
            .filter(|t| t.shape() == [HIDDEN_WIDTH as u64, u64::from(QWEN35_VOCAB)])
            .ok_or(Error::Shape(
                "Qwen3.8 tied token embedding matrix missing or wrong shape",
            ))?;
        Ok(Self { span, backend })
    }

    pub fn score(&self, source: &mut (impl Read + Seek), hidden: &[f32]) -> Result<VocabOutput> {
        let logits = self.logits(source, hidden)?;
        let greedy = greedy_id(&logits, QWEN35_VOCAB)?;
        Ok(VocabOutput { logits, greedy })
    }

    fn logits(&self, source: &mut (impl Read + Seek), hidden: &[f32]) -> Result<Vec<f32>> {
        if hidden.len() != HIDDEN_WIDTH || hidden.iter().any(|x| !x.is_finite()) {
            return Err(Error::Request(
                "Qwen3.8 head requires one finite terminal hidden row",
            ));
        }
        let mut logits = Vec::with_capacity(QWEN35_VOCAB as usize);
        for first in (0..QWEN35_VOCAB).step_by(ROW_TILE as usize) {
            let count = (QWEN35_VOCAB - first).min(ROW_TILE);
            let scores = if self.span.kind() == crate::gguf::Kind::Q6K
                && self.backend.supports_q6k_q8k()
            {
                let packed = self.span.read_packed_q6k_rows(
                    source,
                    u64::from(first),
                    count,
                )?;
                self.backend.matvec_q6k_q8k(
                    count,
                    HIDDEN_WIDTH as u32,
                    &packed,
                    hidden,
                )?
            } else {
                self.span
                    .read_rows(source, u64::from(first), count)?
                    .matvec(self.backend, hidden)?
            };
            if scores.len() != count as usize || scores.iter().any(|x| !x.is_finite()) {
                return Err(Error::InvalidLogits);
            }
            logits.extend(scores);
        }
        Ok(logits)
    }

    #[cfg(feature = "qwen36-tokenizer")]
    pub(crate) fn step_logits(
        &self,
        session: &mut BaseDecoderSession<'_, '_, '_>,
        source: &mut (impl Read + Seek),
        token: Token,
    ) -> Result<Vec<f32>> {
        session.step_with(source, token, |source, base| {
            self.logits(source, &base.hidden)
        })
    }

    /// Scores before any of the base decoder's 24 layer states are written.
    pub fn step(
        &self,
        session: &mut BaseDecoderSession<'_, '_, '_>,
        source: &mut (impl Read + Seek),
        token: Token,
    ) -> Result<ScoredBaseOutput> {
        session.step_with(source, token, |source, base| {
            let vocab = self.score(source, &base.hidden)?;
            Ok(ScoredBaseOutput { base, vocab })
        })
    }
}
