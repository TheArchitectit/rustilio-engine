// spec: product-core-06, product-core-07
//! Request-owned Q4_0 K/V storage for Qwen3.8 full-attention layers.
//!
//! Each 32-value block has an FP16 signed scale and sixteen packed bytes. The
//! persistent cache never expands to FP32; attention requests bounded decoded
//! rows only while computing a token.
use half::f16;

use crate::{Error, Result};

const BLOCK: usize = 32;
const PACKED: usize = BLOCK / 2;

struct Q4Block {
    delta: f16,
    quants: [u8; PACKED],
}

pub(crate) struct Q4Vector {
    blocks: Vec<Q4Block>,
    values: usize,
}

impl Q4Vector {
    fn quantize(input: &[f32]) -> Result<Self> {
        if input.is_empty()
            || !input.len().is_multiple_of(BLOCK)
            || input.iter().any(|x| !x.is_finite())
        {
            return Err(Error::Shape(
                "Qwen3.8 Q4_0 K/V requires finite whole 32-value blocks",
            ));
        }
        let blocks = input
            .as_chunks::<BLOCK>()
            .0
            .iter()
            .map(|values| {
                let values: &[f32] = values;
                let mut signed_max = 0.0f32;
                let mut abs_max = 0.0f32;
                for &x in values {
                    if x.abs() > abs_max {
                        signed_max = x;
                        abs_max = x.abs();
                    }
                }
                let delta = signed_max / -8.0;
                let stored_delta = f16::from_f32(delta);
                if !stored_delta.is_finite() {
                    return Err(Error::InvalidLogits);
                }
                let inverse = if delta == 0.0 { 0.0 } else { delta.recip() };
                let mut q = [0u8; BLOCK];
                for (slot, &x) in q.iter_mut().zip(values) {
                    *slot = ((x * inverse + 8.5) as i32).clamp(0, 15) as u8;
                }
                let mut quants = [0u8; PACKED];
                for i in 0..PACKED {
                    quants[i] = q[i] | (q[i + PACKED] << 4);
                }
                Ok(Q4Block {
                    delta: stored_delta,
                    quants,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Self {
            blocks,
            values: input.len(),
        })
    }

    fn dequantize(&self) -> Vec<f32> {
        let mut output = Vec::with_capacity(self.values);
        for block in &self.blocks {
            let delta = block.delta.to_f32();
            // Packing stores the first 16 low nibbles and then 16 high nibbles,
            // so decoding must restore that same half-by-half order.
            for packed in &block.quants {
                output.push((i32::from(packed & 0x0f) - 8) as f32 * delta);
            }
            for packed in &block.quants {
                output.push((i32::from(packed >> 4) - 8) as f32 * delta);
            }
        }
        output
    }

    #[cfg(test)]
    fn bytes(&self) -> usize {
        self.blocks.len() * (2 + PACKED)
    }
}

pub(crate) struct Q4Kv {
    key: Q4Vector,
    value: Q4Vector,
}

impl Q4Kv {
    pub(crate) fn quantize(key: &[f32], value: &[f32]) -> Result<Self> {
        Ok(Self {
            key: Q4Vector::quantize(key)?,
            value: Q4Vector::quantize(value)?,
        })
    }

    pub(crate) fn dequantize(&self) -> (Vec<f32>, Vec<f32>) {
        (self.key.dequantize(), self.value.dequantize())
    }

    #[cfg(test)]
    fn bytes(&self) -> usize {
        self.key.bytes() + self.value.bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn q4_zero_and_signed_extremes_round_trip() {
        let zeros = Q4Kv::quantize(&[0.0; 32], &[0.0; 64]).unwrap();
        assert_eq!(zeros.dequantize(), (vec![0.0; 32], vec![0.0; 64]));
        assert_eq!(zeros.bytes(), 3 * (2 + PACKED));

        let input: Vec<_> = (0..32).map(|i| i as f32 - 16.0).collect();
        let decoded = Q4Vector::quantize(&input).unwrap().dequantize();
        let step = 16.0 / 8.0;
        for (original, actual) in input.iter().zip(decoded) {
            assert!((original - actual).abs() <= step * 0.51);
        }
    }

    #[test]
    fn q4_decode_restores_low_half_then_high_half() {
        // One block whose first 16 values sit at the low extreme and whose last
        // 16 sit at the high extreme. Interleaved decoding would swap halves.
        let mut input = vec![0.0f32; BLOCK];
        for (i, slot) in input.iter_mut().enumerate() {
            *slot = if i < PACKED { -8.0 } else { 8.0 };
        }
        let decoded = Q4Vector::quantize(&input).unwrap().dequantize();
        assert_eq!(decoded.len(), BLOCK);
        for (i, value) in decoded.iter().enumerate().take(PACKED) {
            assert!(
                *value < -3.0,
                "index {i} should decode from the low half, got {value}"
            );
        }
        for (i, value) in decoded.iter().enumerate().take(BLOCK).skip(PACKED) {
            assert!(
                *value > 3.0,
                "index {i} should decode from the high half, got {value}"
            );
        }
    }

    #[test]
    fn q4_rejects_partial_or_nonfinite_blocks() {
        assert!(Q4Vector::quantize(&[]).is_err());
        assert!(Q4Vector::quantize(&[0.0; 31]).is_err());
        assert!(Q4Vector::quantize(&[f32::NAN; 32]).is_err());
        assert!(Q4Vector::quantize(&[f32::MAX; 32]).is_err());
    }
}
