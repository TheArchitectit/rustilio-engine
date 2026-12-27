// spec: qwen36-vocabulary-head-01
//! Bounded CPU projection through the real packed, untied Qwen3.6 output head.
use std::io::{Read, Seek};

use crate::{
    Cpu, Error, Result, Token,
    gguf::{Index, TensorSpan},
    greedy_id,
    qwen36_block::{BaseDecoderOutput, BaseDecoderSession},
};

const HIDDEN_WIDTH: usize = 2048;
pub const QWEN36_VOCAB: u32 = 248_320;
const ROW_TILE: u32 = 512;

pub struct PreparedLmHead<'a> {
    span: &'a TensorSpan,
}

pub struct VocabOutput {
    pub logits: Vec<f32>,
    pub greedy: Token,
}
pub struct ScoredBaseOutput {
    pub base: BaseDecoderOutput,
    pub vocab: VocabOutput,
}

impl<'a> PreparedLmHead<'a> {
    pub fn bind(index: &'a Index) -> Result<Self> {
        if index.architecture() != Some("qwen35moe") {
            return Err(Error::Shape(
                "Qwen3.6 head requires qwen35moe packed metadata",
            ));
        }
        let span = index
            .tensors
            .get("output.weight")
            .filter(|t| t.shape() == [HIDDEN_WIDTH as u64, u64::from(QWEN36_VOCAB)])
            .ok_or(Error::Shape(
                "Qwen3.6 untied output matrix missing or wrong shape",
            ))?;
        Ok(Self { span })
    }

    pub fn score(&self, source: &mut (impl Read + Seek), hidden: &[f32]) -> Result<VocabOutput> {
        let logits = self.logits(source, hidden)?;
        let greedy = greedy_id(&logits, QWEN36_VOCAB)?;
        Ok(VocabOutput { logits, greedy })
    }

    fn logits(&self, source: &mut (impl Read + Seek), hidden: &[f32]) -> Result<Vec<f32>> {
        if hidden.len() != HIDDEN_WIDTH || hidden.iter().any(|x| !x.is_finite()) {
            return Err(Error::Request(
                "Qwen3.6 head requires one finite terminal hidden row",
            ));
        }
        let mut logits = Vec::with_capacity(QWEN36_VOCAB as usize);
        for first in (0..QWEN36_VOCAB).step_by(ROW_TILE as usize) {
            let count = (QWEN36_VOCAB - first).min(ROW_TILE);
            let scores = self
                .span
                .read_rows(source, u64::from(first), count)?
                .matvec(&Cpu, hidden)?;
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
        session: &mut BaseDecoderSession<'_, '_>,
        source: &mut (impl Read + Seek),
        token: Token,
    ) -> Result<Vec<f32>> {
        session.step_with(source, token, |source, base| {
            self.logits(source, &base.hidden)
        })
    }

    /// Scores before any of the base decoder's forty layer states are written.
    pub fn step(
        &self,
        session: &mut BaseDecoderSession<'_, '_>,
        source: &mut (impl Read + Seek),
        token: Token,
    ) -> Result<ScoredBaseOutput> {
        session.step_with(source, token, |source, base| {
            let vocab = self.score(source, &base.hidden)?;
            Ok(ScoredBaseOutput { base, vocab })
        })
    }
}
