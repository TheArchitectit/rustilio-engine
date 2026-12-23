//! Source-bound scalar token entry and output boundaries for native Inkling text packs.

use std::io::{Read, Seek};

use half::f16;

use crate::Result;

use super::expert_rows::SCALAR_HIDDEN as H;
use super::mlp_boundary::rms;
use super::routed_experts::scalar_dense_dot;
use super::{Kind, NativeTensorReader, Tensor, invalid};

const PADDED: usize = 201024;
const VOCAB: usize = 200058;
const CAP: f32 = 30.0;
const EMBED: &str = "model.llm.embed.weight";
const EMBED_NORM: &str = "model.llm.embed_norm.weight";
const HEAD: &str = "model.llm.unembed.weight";
const HEAD_NORM: &str = "model.llm.norm.weight";
const S6_BLOCK_COLS: usize = 256;
const S6_BLOCK_BYTES: usize = 198;
const S6_ROW_BYTES: usize = H / S6_BLOCK_COLS * S6_BLOCK_BYTES;

/// Maximum number of packed, unpadded rows requested per output-head tile.
pub const MAX_NATIVE_HEAD_TILE_ROWS: usize = 128;

#[derive(Debug)]
pub(super) struct TokenProfile {
    head_cap: bool,
}

impl TokenProfile {
    pub(super) fn from_config(config: Option<&serde_json::Value>) -> Option<Self> {
        let c = config?.get("text_config")?;
        (c.get("vocab_size")?.as_u64()? == PADDED as u64
            && c.get("unpadded_vocab_size")?.as_u64()? == VOCAB as u64
            && c.get("hidden_size")?.as_u64()? == H as u64
            && c.get("rms_norm_eps")?.as_f64()? == 1e-6)
            .then(|| Self {
                head_cap: c
                    .get("final_logit_softcapping")
                    .and_then(serde_json::Value::as_f64)
                    == Some(f64::from(CAP)),
            })
    }
}

/// One native text token's decoded row and RMS-normalized embedding.
#[derive(Debug)]
pub struct NativeScalarEmbedding {
    pub raw: Vec<f32>,
    pub normalized: Vec<f32>,
}

/// Soft-capped scores in token-ID order for one caller-supplied boundary.
#[derive(Debug)]
pub struct NativeScalarHead {
    pub normalized: Vec<f32>,
    pub scores: Vec<f32>,
    pub winning_id: usize,
}

impl<R: Read + Seek> NativeTensorReader<R> {
    /// Decode and RMS-normalize a BF16 or Q8_ROW unpadded text token. This
    /// neither tokenizes text nor constructs image embeddings.
    pub fn read_native_text_embedding_scalar(
        &mut self,
        token: usize,
    ) -> Result<NativeScalarEmbedding> {
        if !matches!(self.index.kind, Kind::Text { .. })
            || self.index.scalar_token_profile.is_none()
            || token >= VOCAB
        {
            return Err(invalid(
                "unsupported native text embedding profile or token ID",
            ));
        }
        let t = self.token_tensor(EMBED, EMBED_NORM)?;
        let q8 = match t.format.as_str() {
            "BF16" => false,
            "Q8_ROW" => true,
            _ => return Err(invalid("unsupported native embedding codec")),
        };
        check_extent(t, if q8 { H + 4 } else { 2 * H })?;
        let norm = self.read_fp32(EMBED_NORM, 0, H)?;
        let raw = if q8 {
            self.read_q8_row_fp32(EMBED, token as u64, 0, H)?
        } else {
            self.read_fp32(EMBED, (token * H) as u64, H)?
        };
        let normalized = rms(&raw, &norm)?;
        Ok(NativeScalarEmbedding { raw, normalized })
    }

    /// Apply final RMS and the BF16 or S6_K scalar CPU output head to a
    /// caller-supplied post-depth-mix, pre-RMS hidden vector. Request only
    /// unpadded vocabulary rows, with equal scores favoring the lower ID.
    /// No graph, padding reads, softmax, sampling, decoding, or state updates.
    pub fn eval_native_text_head_scalar(&mut self, input: &[f32]) -> Result<NativeScalarHead> {
        if !matches!(self.index.kind, Kind::Text { .. })
            || !self
                .index
                .scalar_token_profile
                .as_ref()
                .is_some_and(|p| p.head_cap)
        {
            return Err(invalid("unsupported native text head profile"));
        }
        if input.len() != H || input.iter().any(|x| !x.is_finite()) {
            return Err(invalid(
                "native text head requires a finite full hidden vector",
            ));
        }
        let t = self.token_tensor(HEAD, HEAD_NORM)?;
        let width = match t.format.as_str() {
            "BF16" => 2 * H,
            "S6_K" => S6_ROW_BYTES,
            _ => return Err(invalid("unsupported native head codec")),
        };
        check_extent(t, width)?;
        // The immutable reader index proves the full tensor lies in Section 1.
        let start = self.index.header.sections[1].offset + t.offset;
        let norm = self.read_fp32(HEAD_NORM, 0, H)?;
        let normalized = rms(input, &norm)?;
        let mut scores = Vec::with_capacity(VOCAB);
        let mut row = [0.0; H];
        let mut buffer = vec![0; MAX_NATIVE_HEAD_TILE_ROWS * width];
        let mut best = f32::NEG_INFINITY;
        let mut winning_id = 0;
        for first in (0..VOCAB).step_by(MAX_NATIVE_HEAD_TILE_ROWS) {
            let rows = MAX_NATIVE_HEAD_TILE_ROWS.min(VOCAB - first);
            let tile = &mut buffer[..rows * width];
            self.read_exact_at(start + (first * width) as u64, tile)?;
            for packed in tile.chunks_exact(width) {
                if width == S6_ROW_BYTES {
                    decode_s6_trunk_row(packed, &mut row)?;
                } else {
                    for (&bits, out) in packed.as_chunks::<2>().0.iter().zip(&mut row) {
                        *out = f32::from_bits(u32::from(u16::from_le_bytes(bits)) << 16);
                    }
                }
                let raw = scalar_dense_dot(&normalized, &row);
                if !raw.is_finite() {
                    return Err(invalid("non-finite native head dot"));
                }
                let score = CAP * (raw * (1.0 / CAP)).tanh();
                if score > best {
                    best = score;
                    winning_id = scores.len();
                }
                scores.push(score);
            }
        }
        Ok(NativeScalarHead {
            normalized,
            scores,
            winning_id,
        })
    }

    fn token_tensor(&self, name: &str, norm: &str) -> Result<&Tensor> {
        if !self.is_exact_f32_tensor(norm, &[H as u64], H) {
            return Err(invalid("missing or invalid native token RMS tensor"));
        }
        self.index
            .tensors
            .iter()
            .find(|t| t.name == name)
            .ok_or_else(|| invalid("missing native token matrix"))
    }
}

fn check_extent(t: &Tensor, stride: usize) -> Result<()> {
    if t.shape != [PADDED as u64, H as u64] || t.bytes != (PADDED * stride) as u64 {
        return Err(invalid("invalid native token matrix geometry"));
    }
    Ok(())
}

// S6_K trunk dequantizes to F32 before the dense head dot. This does not
// enable S6_K experts or use their Q8_1 arithmetic.
fn decode_s6_trunk_row(packed: &[u8], out: &mut [f32; H]) -> Result<()> {
    debug_assert_eq!(packed.len(), S6_ROW_BYTES);
    for (block, values) in packed
        .as_chunks::<S6_BLOCK_BYTES>()
        .0
        .iter()
        .zip(out.as_chunks_mut::<S6_BLOCK_COLS>().0)
    {
        let base = f16::from_bits(u16::from_le_bytes([block[0], block[1]])).to_f32();
        if !base.is_finite() {
            return Err(invalid("non-finite native S6_K head scale"));
        }
        let payload = &block[6..];
        for (group, lanes) in values.as_chunks_mut::<64>().0.iter_mut().enumerate() {
            let scale = base * (f32::from(block[2 + group]) / 255.0);
            for (i, v) in lanes.iter_mut().enumerate() {
                let lane = group * 64 + i;
                let low = (payload[lane / 2] >> ((lane % 2) * 4)) & 15;
                let high = (payload[128 + lane / 4] >> ((lane % 4) * 2)) & 3;
                *v = (f32::from(low | (high << 4)) - 31.5) * scale;
            }
        }
    }
    Ok(())
}
