// spec: inkling2-full-output-head-01, inkling2-sampled-output-head-01
//! Isolated Inkling-2-Mini CPU-layout output operators for the external GGUF.
//!
//! Inputs are caller-supplied output-depth states, not a coda or generation session.
use super::swa::{dot, finite, rms};
use crate::{
    Backend, Error, Matrix, Result, Token,
    gguf::{Index, Kind, MAX_ROW_ELEMENTS, Metadata, TensorSpan},
    greedy_id,
};
use half::bf16;
use std::io::{Read, Seek};

const H: usize = 2304;
const PADDED_ROWS: u32 = 201_024;
const VOCAB: u32 = 200_058;
const BLOCK_SIZE: u32 = 6;
const TILE: u32 = (MAX_ROW_ELEMENTS / H) as u32;
const EPS: f32 = 1e-6;
const SOFTCAP: f32 = 30.0;

pub struct OutputHead<'a> {
    query: &'a TensorSpan,
    norm: &'a TensorSpan,
    rows: &'a TensorSpan,
}

pub struct VocabularyScores {
    pub logits: Vec<f32>,
    pub greedy: Token,
}

pub struct OutputDepth {
    pub depth_weights: [f32; 5],
    pub mixed: Vec<f32>,
    pub normalized: Vec<f32>,
}

impl<'a> OutputHead<'a> {
    pub fn bind(index: &'a Index) -> Result<Self> {
        let meta = |name| index.metadata.get(name);
        if index.architecture() != Some("inkling2_loop")
            || meta("inkling2_loop.vocab_size") != Some(&Metadata::U32(PADDED_ROWS))
            || meta("inkling2_loop.vocab_size_unpadded") != Some(&Metadata::U32(VOCAB))
            || meta("inkling2_loop.attn_res.block_size") != Some(&Metadata::U32(BLOCK_SIZE))
            || meta("inkling2_loop.block_count") != Some(&Metadata::U32(24))
            || meta("inkling2_loop.attention.layer_norm_rms_epsilon") != Some(&Metadata::F32(EPS))
            || meta("inkling2_loop.final_logit_softcapping") != Some(&Metadata::F32(SOFTCAP))
        {
            return Err(Error::Shape(
                "Inkling output-head metadata does not match Mini",
            ));
        }
        let tensor = |name, kind, shape: &[u64]| {
            index
                .tensors
                .get(name)
                .filter(|t| t.kind() == kind && t.shape() == shape)
                .ok_or(Error::Shape(
                    "missing or invalid Inkling output-head tensor",
                ))
        };
        Ok(Self {
            query: tensor("output_res_query.weight", Kind::F32, &[H as u64])?,
            norm: tensor("output_norm.weight", Kind::F32, &[H as u64])?,
            rows: tensor(
                "output.weight",
                Kind::Q8_0,
                &[H as u64, u64::from(PADDED_ROWS)],
            )?,
        })
    }

    /// Four committed depth-boundary snapshots in physical order, then the current state.
    pub fn mix(
        &self,
        file: &mut (impl Read + Seek),
        bank: [&[f32]; 4],
        current: &[f32],
    ) -> Result<OutputDepth> {
        let [a, b, c, d] = bank;
        let states = [a, b, c, d, current];
        for state in states {
            check_state(state)?;
        }
        let query = self.query.read_rows(file, 0, 1)?.into_weights();
        let norm = self.norm.read_rows(file, 0, 1)?.into_weights();
        let (depth_weights, mixed) = depth_mix(states, &query)?;
        let mut normalized = mixed.clone();
        rms(&mut normalized, Some(&norm), EPS)?;
        Ok(OutputDepth {
            depth_weights,
            mixed,
            normalized,
        })
    }

    /// Scores all unpadded token IDs with bounded per-read weight storage.
    /// No scores or greedy ID are returned on an incomplete projection.
    pub fn score_all(
        &self,
        file: &mut (impl Read + Seek),
        backend: &dyn Backend,
        normalized: &[f32],
    ) -> Result<VocabularyScores> {
        check_state(normalized)?;
        collect_vocabulary_scores(|first, count| {
            self.score_span(file, backend, normalized, first, count)
        })
    }

    /// Scores a bounded contiguous span of unpadded token IDs in row order.
    pub fn score_span(
        &self,
        file: &mut (impl Read + Seek),
        backend: &dyn Backend,
        normalized: &[f32],
        first: Token,
        count: u32,
    ) -> Result<Vec<f32>> {
        check_state(normalized)?;
        if count == 0 || count > TILE || first >= VOCAB || count > VOCAB - first {
            return Err(Error::Request(
                "Inkling output span exceeds unpadded vocabulary or tile limit",
            ));
        }
        let mut weights = self
            .rows
            .read_rows(file, u64::from(first), count)?
            .into_weights();
        // The upstream non-compact CPU import expands Q8_0 and stores BF16 before scoring.
        for x in &mut weights {
            *x = bf16::from_f32(*x).to_f32();
        }
        if weights.iter().any(|x| !x.is_finite()) {
            return Err(Error::InvalidLogits);
        }
        let matrix = Matrix::new(count, H as u32, &weights)?;
        let mut scores = backend.matvec(matrix, normalized)?;
        if scores.len() != count as usize || scores.iter().any(|x| !x.is_finite()) {
            return Err(Error::InvalidLogits);
        }
        let inv_cap = SOFTCAP.recip();
        for score in &mut scores {
            *score = SOFTCAP * (*score * inv_cap).tanh();
        }
        Ok(scores)
    }
}

fn collect_vocabulary_scores(
    mut score_tile: impl FnMut(Token, u32) -> Result<Vec<f32>>,
) -> Result<VocabularyScores> {
    let mut logits = Vec::with_capacity(VOCAB as usize);
    for first in (0..VOCAB).step_by(TILE as usize) {
        let count = TILE.min(VOCAB - first);
        logits.extend(score_tile(first, count)?);
    }
    let greedy = greedy_id(&logits, VOCAB)?;
    Ok(VocabularyScores { logits, greedy })
}

fn check_state(state: &[f32]) -> Result<()> {
    if state.len() != H || state.iter().any(|x| !x.is_finite()) {
        return Err(Error::Request(
            "Inkling output requires a finite 2304-value activation",
        ));
    }
    Ok(())
}

pub(super) fn depth_mix<const N: usize>(
    states: [&[f32]; N],
    query: &[f32],
) -> Result<([f32; N], Vec<f32>)> {
    let mut bank = states.map(<[f32]>::to_vec);
    let scale = (H as f32).sqrt().recip();
    let mut scores = [0.0; N];
    for (score, state) in scores.iter_mut().zip(&mut bank) {
        rms(state, None, EPS)?;
        *score = scale * dot(state, query);
    }
    finite(&scores)?;
    let peak = scores.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let exp = scores.map(|v| (v - peak).exp());
    let total = exp.iter().sum::<f32>();
    let weights = exp.map(|v| v / total);
    let mut mixed = vec![0.0; H];
    for (state, w) in bank.into_iter().zip(weights) {
        for (out, value) in mixed.iter_mut().zip(state) {
            *out += w * value;
        }
    }
    finite(&mixed)?;
    Ok((weights, mixed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn complete_vocabulary_visits_contiguous_tiles_and_favors_the_lower_tied_id() {
        // Input fixture: the full vocabulary's score table. The closure below
        // slices that table; it fabricates no collaborator result and returns
        // the data the function is defined over.
        let mut fixture = vec![0.0_f32; 200_058];
        fixture[454] = 30.0;
        fixture[455] = 30.0;
        let mut called = Vec::new();
        let scores = collect_vocabulary_scores(|first, count| {
            called.push((first, count));
            Ok(fixture[first as usize..(first + count) as usize].to_vec())
        })
        .unwrap();
        assert_eq!(called.len(), 440);
        assert_eq!(called[0], (0, 455));
        assert_eq!(called[439], (199_745, 313));
        assert!(
            called
                .windows(2)
                .all(|w| w[0].1 == 455 && w[0].0 + w[0].1 == w[1].0)
        );
        assert_eq!(scores.logits.len(), 200_058);
        assert_eq!(&scores.logits[453..457], &[0.0, 30.0, 30.0, 0.0]);
        assert_eq!(scores.greedy, 454);
    }

    #[test]
    fn vocabulary_tile_failure_stops_before_the_next_tile_without_a_result() {
        let mut called = Vec::new();
        let res = collect_vocabulary_scores(|first, count| {
            called.push((first, count));
            if first == 910 {
                return Err(Error::Backend("controlled tile failure".into()));
            }
            Ok(vec![0.0; count as usize])
        });
        assert!(matches!(res, Err(Error::Backend(_))));
        assert_eq!(called, [(0, 455), (455, 455), (910, 455)]);
    }
}
