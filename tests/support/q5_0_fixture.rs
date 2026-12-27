//! Q5_0 (GGUF tensor type 6) fixture builder for `tests/gguf_q5_0.rs`.
//!
//! The tensor is two rows of four 22-byte blocks (32 values each). Every block
//! uses the same 5-bit levels but one of eight distinct half-precision scales,
//! so a row read is pinned to both the right 88-byte offset and the right `d`:
//! a seek to row 0 yields different weights, and no scale is the identity.
//!
//! Byte-exact reference: candle-core 0.11.1 `BlockQ5_0::to_float` (the decoder
//! `src/gguf.rs` reads through). Values are `d * (q - 16)` where `q0 = 1`
//! (low nibble 1, high bit 0) and `q1 = 18` (low nibble 2, high bit 1), i.e.
//! the levels -15 and 2.
#![allow(dead_code)]

use rustilio_engine::gguf::Index;

/// Half-precision bit patterns for the eight per-block scales, in row order.
pub const SCALE_BITS: [u16; 8] = [
    0x3800, 0x4000, 0x3400, 0x4400, 0x3000, 0x4800, 0x3e00, 0x4200,
];
/// The same scales as exact `f32` values: 0.5, 2.0, 0.25, 4.0, 0.125, 8.0, 1.5,
/// 3.0. Every product with the integer levels is exactly representable, so the
/// reference comparison uses plain `assert_eq!`, never a tolerance.
pub const SCALES: [f32; 8] = [0.5, 2.0, 0.25, 4.0, 0.125, 8.0, 1.5, 3.0];
const LEVELS: [f32; 2] = [-15.0, 2.0];

#[derive(Clone, Copy)]
struct Entry<'a> {
    name: &'a str,
    shape: &'a [u64],
    kind: u32,
    offset: u64,
}

fn s(dst: &mut Vec<u8>, text: &str) {
    dst.extend_from_slice(&(text.len() as u64).to_le_bytes());
    dst.extend_from_slice(text.as_bytes());
}

fn header(tensors: &[Entry<'_>], alignment: u32) -> Vec<u8> {
    let mut result = b"GGUF\x03\0\0\0".to_vec();
    result.extend_from_slice(&(tensors.len() as u64).to_le_bytes());
    result.extend_from_slice(&1u64.to_le_bytes());
    s(&mut result, "general.alignment");
    result.extend_from_slice(&4u32.to_le_bytes());
    result.extend_from_slice(&alignment.to_le_bytes());
    for t in tensors {
        s(&mut result, t.name);
        result.extend_from_slice(&(t.shape.len() as u32).to_le_bytes());
        for d in t.shape {
            result.extend_from_slice(&d.to_le_bytes());
        }
        result.extend_from_slice(&t.kind.to_le_bytes());
        result.extend_from_slice(&t.offset.to_le_bytes());
    }
    let pad_to = alignment.max(1) as usize;
    result.resize(result.len().div_ceil(pad_to) * pad_to, 0);
    result
}

fn block(scale_bits: u16) -> [u8; 22] {
    let mut block = [0x21u8; 22];
    block[0..2].copy_from_slice(&scale_bits.to_le_bytes());
    // qh: high bits 16..=31 set, low bits clear; the 0x21 qs bytes supply the
    // low nibbles 1 (q0) and 2 (q1).
    block[2..6].copy_from_slice(&0xffff_0000u32.to_le_bytes());
    block
}

pub struct Fixture {
    pub index: Index,
    pub bytes: Vec<u8>,
}

/// Build the `[128, 2]` Q5_0 tensor (`nbytes` 176) with eight distinct blocks.
pub fn fixture() -> Fixture {
    let entry = Entry {
        name: "ple",
        shape: &[128, 2],
        kind: 6,
        offset: 0,
    };
    let prefix = header(&[entry], 32);
    let mut bytes = prefix.clone();
    for bits in SCALE_BITS {
        bytes.extend_from_slice(&block(bits));
    }
    let logical = prefix.len() as u64 + 8 * 22;
    let index = Index::parse_prefix(&prefix, logical).unwrap();
    Fixture { index, bytes }
}

/// Reference weights for one 128-element row: blocks 0..4 are row 0, 4..8 row 1.
pub fn expected_row(row: usize) -> Vec<f32> {
    SCALES[row * 4..row * 4 + 4]
        .iter()
        .flat_map(|&d| {
            let low = [LEVELS[0] * d; 16];
            let high = [LEVELS[1] * d; 16];
            low.into_iter().chain(high)
        })
        .collect()
}
