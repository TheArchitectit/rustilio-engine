//! Block codecs for the request-owned K/V storage.
//!
//! Every cache type stores 32-value blocks; these decoders keep the persistent
//! cache from ever expanding to FP32.
use half::f16;

use crate::{Error, Result};

pub(super) const BLOCK: usize = 32;
pub(super) const PACKED: usize = BLOCK / 2;

/// The accepted cache types, named as llama.cpp names them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KvType {
    F16,
    Q8_0,
    Q5_1,
    Q5_0,
    Q4_1,
    Q4_0,
}

impl KvType {
    pub(crate) fn parse(name: &str) -> Option<Self> {
        match name {
            "F16" => Some(Self::F16),
            "Q8_0" => Some(Self::Q8_0),
            "Q5_1" => Some(Self::Q5_1),
            "Q5_0" => Some(Self::Q5_0),
            "Q4_1" => Some(Self::Q4_1),
            "Q4_0" => Some(Self::Q4_0),
            _ => None,
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::F16 => "F16",
            Self::Q8_0 => "Q8_0",
            Self::Q5_1 => "Q5_1",
            Self::Q5_0 => "Q5_0",
            Self::Q4_1 => "Q4_1",
            Self::Q4_0 => "Q4_0",
        }
    }
}

pub(super) struct Block8 {
    pub(super) delta: f16,
    pub(super) quants: [i8; BLOCK],
}

pub(super) struct Block5 {
    pub(super) delta: f16,
    pub(super) offset: f16,
    pub(super) quants: [u8; BLOCK],
}

pub(super) struct Block5_0 {
    pub(super) delta: f16,
    pub(super) high: [u8; 4],
    pub(super) quants: [u8; PACKED],
}

pub(super) struct Block4 {
    pub(super) delta: f16,
    pub(super) offset: f16,
    pub(super) quants: [u8; PACKED],
}

pub(super) struct Block4_0 {
    pub(super) delta: f16,
    pub(super) quants: [u8; PACKED],
}

pub(super) enum Storage {
    F16(Vec<f16>),
    Q8(Vec<Block8>),
    Q5(Vec<Block5>),
    Q5_0(Vec<Block5_0>),
    Q4(Vec<Block4>),
    Q4_0(Vec<Block4_0>),
}

pub(crate) struct KvVector {
    pub(super) storage: Storage,
    pub(super) values: usize,
}

pub(super) fn signed_max(values: &[f32]) -> f32 {
    let mut signed = 0.0f32;
    let mut abs = 0.0f32;
    for &x in values {
        if x.abs() > abs {
            signed = x;
            abs = x.abs();
        }
    }
    signed
}

/// Q4_0 dot fused into the read: each packed byte is the two values 16 apart.
pub(super) fn q4_0_dot(blocks: &[Block4_0], q: &[f32]) -> f32 {
    let mut total = 0.0f32;
    for (b, block) in blocks.iter().enumerate() {
        let delta = block.delta.to_f32();
        let q = &q[b * BLOCK..(b + 1) * BLOCK];
        let (mut sum0, mut sum1, mut sum2, mut sum3) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
        for i in (0..PACKED).step_by(2) {
            let low = block.quants[i];
            let high = block.quants[i + 1];
            sum0 += (i32::from(low & 0x0f) - 8) as f32 * q[i];
            sum1 += (i32::from(low >> 4) - 8) as f32 * q[i + PACKED];
            sum2 += (i32::from(high & 0x0f) - 8) as f32 * q[i + 1];
            sum3 += (i32::from(high >> 4) - 8) as f32 * q[i + 1 + PACKED];
        }
        total += delta * ((sum0 + sum1) + (sum2 + sum3));
    }
    total
}

/// Q4_0 accumulate fused the same way, one scale per block.
pub(super) fn q4_0_add_scaled(blocks: &[Block4_0], weight: f32, out: &mut [f32]) {
    for (b, block) in blocks.iter().enumerate() {
        let scale = block.delta.to_f32() * weight;
        let out = &mut out[b * BLOCK..(b + 1) * BLOCK];
        for i in (0..PACKED).step_by(2) {
            let low = block.quants[i];
            let high = block.quants[i + 1];
            out[i] += scale * (i32::from(low & 0x0f) - 8) as f32;
            out[i + PACKED] += scale * (i32::from(low >> 4) - 8) as f32;
            out[i + 1] += scale * (i32::from(high & 0x0f) - 8) as f32;
            out[i + 1 + PACKED] += scale * (i32::from(high >> 4) - 8) as f32;
        }
    }
}

pub(super) fn stored(delta: f32) -> Result<f16> {
    let value = f16::from_f32(delta);
    if value.is_finite() {
        Ok(value)
    } else {
        Err(Error::InvalidLogits)
    }
}
