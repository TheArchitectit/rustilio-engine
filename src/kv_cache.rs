// spec: product-core-06, product-core-07
//! Request-owned K/V storage for Qwen3.8 full-attention layers.
//!
//! The type is a runtime setting with the llama.cpp cache types (F16, Q8_0,
//! Q5_1, Q5_0, Q4_1, Q4_0); Q4_0 is the default. Every type stores 32-value
//! blocks; the persistent cache never expands to FP32, and attention decodes
//! one block at a time while it computes a token.
use half::f16;

use crate::{Error, Result};

const BLOCK: usize = 32;
const PACKED: usize = BLOCK / 2;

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

struct Block8 {
    delta: f16,
    quants: [i8; BLOCK],
}

struct Block5 {
    delta: f16,
    offset: f16,
    quants: [u8; BLOCK],
}

struct Block5_0 {
    delta: f16,
    high: [u8; 4],
    quants: [u8; PACKED],
}

struct Block4 {
    delta: f16,
    offset: f16,
    quants: [u8; PACKED],
}

struct Block4_0 {
    delta: f16,
    quants: [u8; PACKED],
}

enum Storage {
    F16(Vec<f16>),
    Q8(Vec<Block8>),
    Q5(Vec<Block5>),
    Q5_0(Vec<Block5_0>),
    Q4(Vec<Block4>),
    Q4_0(Vec<Block4_0>),
}

pub(crate) struct KvVector {
    storage: Storage,
    values: usize,
}

fn signed_max(values: &[f32]) -> f32 {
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

/// Q4_0 dot fused into the read: each packed byte is the two values 32 apart.
fn q4_0_dot(blocks: &[Block4_0], q: &[f32]) -> f32 {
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

/// Q4_0 group dot: one nibble decode feeds every query sharing the head.
fn q4_0_dot_group(blocks: &[Block4_0], qs: &[&[f32]], out: &mut [f32]) {
    out.fill(0.0);
    let mut sums = vec![0.0f32; qs.len()];
    for (b, block) in blocks.iter().enumerate() {
        let delta = block.delta.to_f32();
        sums.fill(0.0);
        for (i, &packed) in block.quants.iter().enumerate() {
            let low = (i32::from(packed & 0x0f) - 8) as f32;
            let high = (i32::from(packed >> 4) - 8) as f32;
            for (q, sum) in qs.iter().zip(sums.iter_mut()) {
                let q = &q[b * BLOCK..(b + 1) * BLOCK];
                *sum += low * q[i] + high * q[i + PACKED];
            }
        }
        for (total, &sum) in out.iter_mut().zip(&sums) {
            *total += delta * sum;
        }
    }
}

/// Q4_0 group accumulate: one nibble decode feeds every sharing output.
fn q4_0_add_scaled_group(blocks: &[Block4_0], weights: &[f32], outs: &mut [&mut [f32]]) {
    let mut scales = vec![0.0f32; weights.len()];
    for (b, block) in blocks.iter().enumerate() {
        let delta = block.delta.to_f32();
        for (scale, &weight) in scales.iter_mut().zip(weights) {
            *scale = delta * weight;
        }
        for (i, &packed) in block.quants.iter().enumerate() {
            let low = (i32::from(packed & 0x0f) - 8) as f32;
            let high = (i32::from(packed >> 4) - 8) as f32;
            for (out, &scale) in outs.iter_mut().zip(&scales) {
                out[b * BLOCK + i] += scale * low;
                out[b * BLOCK + i + PACKED] += scale * high;
            }
        }
    }
}

/// Q4_0 accumulate fused the same way, one scale per block.
fn q4_0_add_scaled(blocks: &[Block4_0], weight: f32, out: &mut [f32]) {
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

fn stored(delta: f32) -> Result<f16> {
    let value = f16::from_f32(delta);
    if value.is_finite() {
        Ok(value)
    } else {
        Err(Error::InvalidLogits)
    }
}

impl KvVector {
    fn quantize(kind: KvType, input: &[f32]) -> Result<Self> {
        if input.is_empty()
            || !input.len().is_multiple_of(BLOCK)
            || input.iter().any(|x| !x.is_finite())
        {
            return Err(Error::Shape(
                "Qwen3.8 K/V requires finite whole 32-value blocks",
            ));
        }
        let blocks = input.as_chunks::<BLOCK>().0;
        let storage = match kind {
            KvType::F16 => {
                let halves: Vec<f16> = blocks
                    .iter()
                    .flat_map(|b| b.iter().map(|&x| f16::from_f32(x)))
                    .collect();
                if halves.iter().any(|x| !x.is_finite()) {
                    return Err(Error::InvalidLogits);
                }
                Storage::F16(halves)
            }
            KvType::Q8_0 => Storage::Q8(
                blocks
                    .iter()
                    .map(|values| {
                        let delta = signed_max(values) / -127.0;
                        let stored_delta = stored(delta)?;
                        let inverse = if delta == 0.0 { 0.0 } else { delta.recip() };
                        let quants = std::array::from_fn(|i| {
                            (values[i] * inverse).round().clamp(-127.0, 127.0) as i8
                        });
                        Ok(Block8 {
                            delta: stored_delta,
                            quants,
                        })
                    })
                    .collect::<Result<Vec<_>>>()?,
            ),
            KvType::Q5_1 => Storage::Q5(
                blocks
                    .iter()
                    .map(|values| {
                        let min = values.iter().copied().fold(f32::INFINITY, f32::min);
                        let max = values.iter().copied().fold(f32::NEG_INFINITY, f32::max);
                        let delta = (max - min) / 31.0;
                        let stored_delta = stored(delta)?;
                        let stored_offset = stored(min)?;
                        let inverse = if delta == 0.0 { 0.0 } else { delta.recip() };
                        let quants = std::array::from_fn(|i| {
                            ((values[i] - min) * inverse).round().clamp(0.0, 31.0) as u8
                        });
                        Ok(Block5 {
                            delta: stored_delta,
                            offset: stored_offset,
                            quants,
                        })
                    })
                    .collect::<Result<Vec<_>>>()?,
            ),
            KvType::Q5_0 => Storage::Q5_0(
                blocks
                    .iter()
                    .map(|values| {
                        let delta = signed_max(values) / -16.0;
                        let stored_delta = stored(delta)?;
                        let inverse = if delta == 0.0 { 0.0 } else { delta.recip() };
                        let q: [u8; BLOCK] = std::array::from_fn(|i| {
                            ((values[i] * inverse).round().clamp(-16.0, 15.0) as i32 + 16) as u8
                        });
                        let mut high = [0u8; 4];
                        let mut quants = [0u8; PACKED];
                        for (i, packed) in quants.iter_mut().enumerate() {
                            *packed = (q[2 * i] & 0x0f) | ((q[2 * i + 1] & 0x0f) << 4);
                        }
                        for (j, slot) in q.iter().enumerate() {
                            high[j / 8] |= (slot >> 4) << (j % 8);
                        }
                        Ok(Block5_0 {
                            delta: stored_delta,
                            high,
                            quants,
                        })
                    })
                    .collect::<Result<Vec<_>>>()?,
            ),
            KvType::Q4_1 => Storage::Q4(
                blocks
                    .iter()
                    .map(|values| {
                        let min = values.iter().copied().fold(f32::INFINITY, f32::min);
                        let max = values.iter().copied().fold(f32::NEG_INFINITY, f32::max);
                        let delta = (max - min) / 15.0;
                        let stored_delta = stored(delta)?;
                        let stored_offset = stored(min)?;
                        let inverse = if delta == 0.0 { 0.0 } else { delta.recip() };
                        let q: [u8; BLOCK] = std::array::from_fn(|i| {
                            ((values[i] - min) * inverse).round().clamp(0.0, 15.0) as u8
                        });
                        let mut quants = [0u8; PACKED];
                        for i in 0..PACKED {
                            quants[i] = q[i] | (q[i + PACKED] << 4);
                        }
                        Ok(Block4 {
                            delta: stored_delta,
                            offset: stored_offset,
                            quants,
                        })
                    })
                    .collect::<Result<Vec<_>>>()?,
            ),
            KvType::Q4_0 => Storage::Q4_0(
                blocks
                    .iter()
                    .map(|values| {
                        let delta = signed_max(values) / -8.0;
                        let stored_delta = stored(delta)?;
                        let inverse = if delta == 0.0 { 0.0 } else { delta.recip() };
                        let mut q = [0u8; BLOCK];
                        for (slot, value) in q.iter_mut().zip(values) {
                            *slot = ((value * inverse + 8.5) as i32).clamp(0, 15) as u8;
                        }
                        let mut quants = [0u8; PACKED];
                        for i in 0..PACKED {
                            quants[i] = q[i] | (q[i + PACKED] << 4);
                        }
                        Ok(Block4_0 {
                            delta: stored_delta,
                            quants,
                        })
                    })
                    .collect::<Result<Vec<_>>>()?,
            ),
        };
        Ok(Self {
            storage,
            values: input.len(),
        })
    }

    fn block(&self, index: usize, out: &mut [f32; BLOCK]) {
        match &self.storage {
            Storage::F16(values) => {
                for (slot, half) in out.iter_mut().zip(&values[index * BLOCK..]) {
                    *slot = half.to_f32();
                }
            }
            Storage::Q8(blocks) => {
                let delta = blocks[index].delta.to_f32();
                for (slot, &q) in out.iter_mut().zip(&blocks[index].quants) {
                    *slot = f32::from(q) * delta;
                }
            }
            Storage::Q5(blocks) => {
                let delta = blocks[index].delta.to_f32();
                let offset = blocks[index].offset.to_f32();
                for (slot, &q) in out.iter_mut().zip(&blocks[index].quants) {
                    *slot = f32::from(q) * delta + offset;
                }
            }
            Storage::Q5_0(blocks) => {
                let block = &blocks[index];
                let delta = block.delta.to_f32();
                for (j, packed) in block.quants.iter().enumerate() {
                    for (half, q) in [packed & 0x0f, packed >> 4].into_iter().enumerate() {
                        let at = 2 * j + half;
                        let high = (block.high[at / 8] >> (at % 8)) & 1;
                        out[at] = (f32::from(q | (high << 4)) - 16.0) * delta;
                    }
                }
            }
            Storage::Q4(blocks) => {
                let block = &blocks[index];
                let delta = block.delta.to_f32();
                let offset = block.offset.to_f32();
                for (i, packed) in block.quants.iter().enumerate() {
                    out[i] = f32::from(packed & 0x0f) * delta + offset;
                    out[i + PACKED] = f32::from(packed >> 4) * delta + offset;
                }
            }
            Storage::Q4_0(blocks) => {
                let block = &blocks[index];
                let delta = block.delta.to_f32();
                for (i, packed) in block.quants.iter().enumerate() {
                    out[i] = (i32::from(packed & 0x0f) - 8) as f32 * delta;
                    out[i + PACKED] = (i32::from(packed >> 4) - 8) as f32 * delta;
                }
            }
        }
    }

    fn dequantize(&self) -> Vec<f32> {
        let mut output = vec![0.0; self.values];
        for (index, row) in output.as_chunks_mut::<BLOCK>().0.iter_mut().enumerate() {
            self.block(index, row);
        }
        output
    }

    /// `sum(q[i] * values[start + i])` for every query, one decode per block.
    fn dot_group(&self, start: usize, qs: &[&[f32]], out: &mut [f32]) {
        if start % BLOCK == 0 && qs.iter().all(|q| q.len().is_multiple_of(BLOCK)) {
            if let Storage::Q4_0(blocks) = &self.storage {
                let first = start / BLOCK;
                q4_0_dot_group(&blocks[first..first + qs[0].len() / BLOCK], qs, out);
                return;
            }
        }
        let mut block = [0.0f32; BLOCK];
        out.fill(0.0);
        let mut at = start;
        let mut consumed = 0;
        while consumed < qs[0].len() {
            let first = at % BLOCK;
            self.block(at / BLOCK, &mut block);
            let take = (BLOCK - first).min(qs[0].len() - consumed);
            for (q, total) in qs.iter().zip(out.iter_mut()) {
                for i in 0..take {
                    *total += block[first + i] * q[consumed + i];
                }
            }
            at += take;
            consumed += take;
        }
    }

    /// `out[i] += weight * values[start + i]` for every output, one decode.
    fn add_group(&self, start: usize, weights: &[f32], outs: &mut [&mut [f32]]) {
        if start % BLOCK == 0 && outs.iter().all(|out| out.len().is_multiple_of(BLOCK)) {
            if let Storage::Q4_0(blocks) = &self.storage {
                let first = start / BLOCK;
                q4_0_add_scaled_group(&blocks[first..first + outs[0].len() / BLOCK], weights, outs);
                return;
            }
        }
        let mut block = [0.0f32; BLOCK];
        let mut at = start;
        let mut consumed = 0;
        while consumed < outs[0].len() {
            let first = at % BLOCK;
            self.block(at / BLOCK, &mut block);
            let take = (BLOCK - first).min(outs[0].len() - consumed);
            for (weight, out) in weights.iter().zip(outs.iter_mut()) {
                for i in 0..take {
                    out[consumed + i] += weight * block[first + i];
                }
            }
            at += take;
            consumed += take;
        }
    }

    /// `sum(q[i] * values[start + i])` decoded one block at a time.
    fn dot(&self, start: usize, q: &[f32]) -> f32 {
        if start % BLOCK == 0 && q.len().is_multiple_of(BLOCK) {
            if let Storage::Q4_0(blocks) = &self.storage {
                let first = start / BLOCK;
                return q4_0_dot(&blocks[first..first + q.len() / BLOCK], q);
            }
        }
        let mut block = [0.0f32; BLOCK];
        let mut total = 0.0f32;
        let mut at = start;
        let mut consumed = 0;
        while consumed < q.len() {
            let first = at % BLOCK;
            self.block(at / BLOCK, &mut block);
            let take = (BLOCK - first).min(q.len() - consumed);
            for i in 0..take {
                total += block[first + i] * q[consumed + i];
            }
            at += take;
            consumed += take;
        }
        total
    }

    /// `out[i] += weight * values[start + i]`, decoded one block at a time.
    fn add_scaled(&self, start: usize, weight: f32, out: &mut [f32]) {
        if start % BLOCK == 0 && out.len().is_multiple_of(BLOCK) {
            if let Storage::Q4_0(blocks) = &self.storage {
                let first = start / BLOCK;
                q4_0_add_scaled(&blocks[first..first + out.len() / BLOCK], weight, out);
                return;
            }
        }
        let mut block = [0.0f32; BLOCK];
        let mut at = start;
        let mut consumed = 0;
        while consumed < out.len() {
            let first = at % BLOCK;
            self.block(at / BLOCK, &mut block);
            let take = (BLOCK - first).min(out.len() - consumed);
            for i in 0..take {
                out[consumed + i] += weight * block[first + i];
            }
            at += take;
            consumed += take;
        }
    }

    #[cfg(test)]
    fn bytes(&self) -> usize {
        match &self.storage {
            Storage::F16(values) => values.len() * 2,
            Storage::Q8(blocks) => blocks.len() * (2 + BLOCK),
            Storage::Q5(blocks) => blocks.len() * (4 + BLOCK),
            Storage::Q5_0(blocks) => blocks.len() * (2 + 4 + PACKED),
            Storage::Q4(blocks) => blocks.len() * (4 + PACKED),
            Storage::Q4_0(blocks) => blocks.len() * (2 + PACKED),
        }
    }
}

pub(crate) struct Q4Kv {
    key: KvVector,
    value: KvVector,
}

impl Q4Kv {
    pub(crate) fn quantize(kind: KvType, key: &[f32], value: &[f32]) -> Result<Self> {
        Ok(Self {
            key: KvVector::quantize(kind, key)?,
            value: KvVector::quantize(kind, value)?,
        })
    }

    pub(crate) fn dequantize(&self) -> (Vec<f32>, Vec<f32>) {
        (self.key.dequantize(), self.value.dequantize())
    }

    /// One decoded block, every query head that shares its key head.
    pub(crate) fn key_dot_group(&self, start: usize, qs: &[&[f32]], out: &mut [f32]) {
        self.key.dot_group(start, qs, out)
    }

    /// One decoded block, every output that shares its value head.
    pub(crate) fn value_add_group(&self, start: usize, weights: &[f32], outs: &mut [&mut [f32]]) {
        self.value.add_group(start, weights, outs)
    }

    pub(crate) fn key_dot(&self, start: usize, q: &[f32]) -> f32 {
        self.key.dot(start, q)
    }

    pub(crate) fn value_add(&self, start: usize, weight: f32, out: &mut [f32]) {
        self.value.add_scaled(start, weight, out)
    }

    #[cfg(test)]
    fn bytes(&self) -> usize {
        self.key.bytes() + self.value.bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TYPES: [KvType; 6] = [
        KvType::F16,
        KvType::Q8_0,
        KvType::Q5_1,
        KvType::Q5_0,
        KvType::Q4_1,
        KvType::Q4_0,
    ];

    fn step(kind: KvType) -> f32 {
        match kind {
            KvType::F16 => 0.005,
            KvType::Q8_0 => 16.0 / 127.0 * 0.51,
            KvType::Q5_1 => 32.0 / 31.0 * 0.51,
            KvType::Q5_0 => 0.51,
            KvType::Q4_1 => 32.0 / 15.0 * 0.51,
            KvType::Q4_0 => 16.0 / 8.0 * 0.51,
        }
    }

    #[test]
    fn q4_zero_and_signed_extremes_round_trip() {
        let zeros = Q4Kv::quantize(KvType::Q4_0, &[0.0; 32], &[0.0; 64]).unwrap();
        assert_eq!(zeros.dequantize(), (vec![0.0; 32], vec![0.0; 64]));
        assert_eq!(zeros.bytes(), 3 * (2 + PACKED));

        let input: Vec<_> = (0..32).map(|i| i as f32 - 16.0).collect();
        let decoded = KvVector::quantize(KvType::Q4_0, &input)
            .unwrap()
            .dequantize();
        let step = 16.0 / 8.0;
        for (original, actual) in input.iter().zip(decoded) {
            assert!((original - actual).abs() <= step * 0.51);
        }
    }

    #[test]
    fn q4_decode_restores_low_half_then_high_half() {
        let mut input = vec![0.0f32; BLOCK];
        for (i, slot) in input.iter_mut().enumerate() {
            *slot = if i < PACKED { -8.0 } else { 8.0 };
        }
        let decoded = KvVector::quantize(KvType::Q4_0, &input)
            .unwrap()
            .dequantize();
        for (i, value) in decoded.iter().enumerate().take(PACKED) {
            assert!(
                *value < -3.0,
                "index {i} decodes from the low half, got {value}"
            );
        }
        for (i, value) in decoded.iter().enumerate().take(BLOCK).skip(PACKED) {
            assert!(
                *value > 3.0,
                "index {i} decodes from the high half, got {value}"
            );
        }
    }

    #[test]
    fn every_type_round_trips_within_its_block_step() {
        let input: Vec<_> = (0..96).map(|i| (i as f32 * 0.37).sin() * 7.5).collect();
        for kind in TYPES {
            let decoded = KvVector::quantize(kind, &input).unwrap().dequantize();
            assert_eq!(decoded.len(), input.len(), "{}", kind.name());
            for (original, actual) in input.iter().zip(&decoded) {
                assert!(
                    (original - actual).abs() <= step(kind),
                    "{}: {original} != {actual}",
                    kind.name()
                );
            }
        }
    }

    #[test]
    fn every_type_keeps_a_monotonic_row_in_order() {
        let input: Vec<_> = (0..64).map(|i| i as f32 * 0.5 - 16.0).collect();
        for kind in TYPES {
            let decoded = KvVector::quantize(kind, &input).unwrap().dequantize();
            for pair in decoded.windows(2) {
                assert!(pair[0] <= pair[1], "{}", kind.name());
            }
        }
    }

    #[test]
    fn every_type_computes_the_same_dot_as_its_decoded_row() {
        let key: Vec<_> = (0..96)
            .map(|i| ((i * 7) % 31) as f32 * 0.25 - 3.0)
            .collect();
        let q: Vec<_> = (0..16).map(|i| i as f32 * 0.1 - 0.8).collect();
        let value: Vec<_> = (0..96).map(|i| i as f32 * 0.01).collect();
        for kind in TYPES {
            let kv = Q4Kv::quantize(kind, &key, &value).unwrap();
            let (decoded_key, _) = kv.dequantize();
            let expected: f32 = q.iter().zip(&decoded_key[40..56]).map(|(a, b)| a * b).sum();
            assert!(
                (kv.key_dot(40, &q) - expected).abs() <= 1e-5,
                "{}",
                kind.name()
            );
            let mut out = [0.0f32; 8];
            kv.value_add(45, 0.5, &mut out);
            let (_, decoded_value) = kv.dequantize();
            for (i, slot) in out.iter().enumerate() {
                assert!(
                    (*slot - 0.5 * decoded_value[45 + i]).abs() <= 1e-6,
                    "{}",
                    kind.name()
                );
            }
        }
    }

    #[test]
    fn every_type_rejects_partial_or_nonfinite_blocks() {
        for kind in TYPES {
            assert!(KvVector::quantize(kind, &[]).is_err());
            assert!(KvVector::quantize(kind, &[0.0; 31]).is_err());
            assert!(KvVector::quantize(kind, &[f32::NAN; 32]).is_err());
            assert!(KvVector::quantize(kind, &[f32::MAX; 32]).is_err());
        }
    }

    #[test]
    fn names_parse_only_the_accepted_types() {
        for kind in TYPES {
            assert_eq!(KvType::parse(kind.name()), Some(kind));
        }
        assert_eq!(KvType::parse("Q6_K"), None);
        assert_eq!(KvType::parse("q4_0"), None);
    }
}
