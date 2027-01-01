// spec: recover-packed-dense-05
//! Scalar prototypes for the GGML codecs the dense target packs use.
//!
//! Reference is the pinned GGML in `llama.cpp` (`b10488-11-g1deefcca3`):
//! block layouts from `ggml/src/ggml-common.h` and the `dequantize_row_*`
//! reference loops in `ggml/src/ggml-quants.c`.
//!
//! Every function here is a pure function of one block's bytes. There is no
//! model read, no file I/O and no device work, so the prototypes can be
//! checked in an unattended CPU run.
//!
//! `Q2_0`, `Q2_K`, `Q3_K` and `Q4_K` decode end to end because their reference
//! loops use arithmetic only. `Q4_K` is the codec the dense target packs use
//! first; its packed-row proof against the pinned reference values is
//! `tests/q4_k_row_proof.rs`.
//!
//! `IQ2_XS` also decodes end to end (queue item 33a): its reference loop needs
//! only two small tables, [`IQ2XS_GRID`] (4 KiB) and [`KSIGNS_IQ2XS`] (128 B),
//! which now live in the tree with the header line they were copied from. The
//! proof against the pinned reference values is `tests/iq2_xs_decoder.rs`.
//!
//! `IQ1_S` decodes end to end too (queue item 33b): its reference loop needs the
//! 16 KiB [`IQ1S_GRID`] (2048 rows of eight `i8`) and the `+/-0.125` delta rule,
//! and the proof against the pinned reference values is
//! `tests/iq1_s_decoder.rs`. `IQ1_M` (queue item 33c) reuses the same grid with
//! two 3-bit scales per 32-value sub-block and a block scale stitched out of the
//! `scales` bytes, since its layout has no `d` field; the proof is
//! `tests/iq1_m_decoder.rs`.
//!
//! `Q2_0` (queue item 33d) is the only codec of the series with no table: its
//! reference loop is the arithmetic code map `q - 1` into `-1, 0, +1, +2`, and
//! the proof against the pinned reference values is `tests/q2_0_decoder.rs`.
//! It is also the first codec here whose packed row is read through the GGUF
//! index (`Kind::Q2_0`, tag 42): [`decode_q2_0_row`] is the row entry point the
//! index calls, so acceptance and decoding land in the same change.
//!
//! Table bytes are read in the little-endian order the reference sees them in
//! (`(const uint8_t *)(iq2xs_grid + idx)`), which is what [`u64::to_le_bytes`]
//! gives on any host.

use core::mem::size_of;
use rustilio_base::{Error, Result};

/// Super-block length shared by the K-quants and the IQ quants.
pub const QK_K: usize = 256;
/// Block length of `Q2_0`.
pub const QK2_0: usize = 64;

pub const Q2_0_BLOCK_BYTES: usize = size_of::<u16>() + QK2_0 / 4;
pub const Q2_K_BLOCK_BYTES: usize = 2 * size_of::<u16>() + QK_K / 16 + QK_K / 4;
pub const Q3_K_BLOCK_BYTES: usize = QK_K / 8 + QK_K / 4 + 12 + size_of::<u16>();
/// `K_SCALE_SIZE` in `ggml-common.h`: the twelve packed six-bit scale/min bytes.
pub const K_SCALE_SIZE: usize = 12;
pub const Q4_K_BLOCK_BYTES: usize = 2 * size_of::<u16>() + K_SCALE_SIZE + QK_K / 2;
pub const IQ2_XS_BLOCK_BYTES: usize = size_of::<u16>() + QK_K / 8 * size_of::<u16>() + QK_K / 32;
pub const IQ1_S_BLOCK_BYTES: usize = size_of::<u16>() + QK_K / 8 + QK_K / 16;
pub const IQ1_M_BLOCK_BYTES: usize = QK_K / 8 + QK_K / 16 + QK_K / 32;

const SHAPE: &str = "codec block length must match the GGML geometry";

/// One 8-value group of an IQ codec: the table row plus its local scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IqGroup {
    /// Index into the codec's grid table.
    pub grid: u16,
    /// Sign or delta code that the reference loop applies per element.
    pub code: u8,
    /// Per-group multiplier applied after the table lookup.
    pub scale: f32,
}

fn checked(block: &[u8], expected: usize) -> Result<&[u8]> {
    if block.len() != expected {
        return Err(Error::Shape(SHAPE));
    }
    Ok(block)
}

fn f16_at(block: &[u8], offset: usize) -> f32 {
    f16_to_f32(u16::from_le_bytes([block[offset], block[offset + 1]]))
}

fn u16_at(block: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([block[offset], block[offset + 1]])
}

/// IEEE binary16 to binary32, matching `GGML_FP16_TO_FP32` for the finite and
/// non-finite cases the codec blocks can carry.
pub fn f16_to_f32(bits: u16) -> f32 {
    let sign = if bits & 0x8000 != 0 { -1.0 } else { 1.0 };
    let exponent = (bits >> 10) & 0x1f;
    let mantissa = bits & 0x03ff;
    let magnitude = match exponent {
        0 => f32::from(mantissa) * 2f32.powi(-24),
        0x1f if mantissa == 0 => f32::INFINITY,
        0x1f => f32::NAN,
        _ => (1.0 + f32::from(mantissa) / 1024.0) * 2f32.powi(i32::from(exponent) - 15),
    };
    sign * magnitude
}

/// `dequantize_row_q2_0`: `x = ((q - 1) * d)` with 2-bit codes in a 64-value
/// block, so -1, 0, +1, +2 per element.
///
/// The 18-byte block is the `f16` scale followed by 16 code bytes; column `j`
/// takes the two bits at `2 * (j % 4)` of `qs[j / 4]`, low bits first, which is
/// the reference's `(qs[j / 4] >> ((j % 4) * 2)) & 3`.
pub fn decode_q2_0(block: &[u8]) -> Result<Vec<f32>> {
    let block = checked(block, Q2_0_BLOCK_BYTES)?;
    Ok(q2_0_values(block))
}

/// One decoded `Q2_0` block. The caller has already checked the length.
fn q2_0_values(block: &[u8]) -> Vec<f32> {
    let d = f16_at(block, 0);
    let qs = &block[2..];
    let mut out = Vec::with_capacity(QK2_0);
    for j in 0..QK2_0 {
        let q = (qs[j / 4] >> ((j % 4) * 2)) & 0x03;
        out.push((f32::from(q) - 1.0) * d);
    }
    out
}

/// `dequantize_row_q2_0` over a whole packed row: `18` bytes per 64 columns,
/// blocks in emission order, so value `64 * b + j` comes from block `b`.
///
/// This is the entry point the GGUF index uses for `Kind::Q2_0`. It refuses an
/// empty row or a trailing partial block rather than decoding a short row, and
/// it keeps the row packed: bytes in, `f32` out, no state retained.
pub fn decode_q2_0_row(blocks: &[u8]) -> Result<Vec<f32>> {
    if blocks.is_empty() || !blocks.len().is_multiple_of(Q2_0_BLOCK_BYTES) {
        return Err(Error::Shape(SHAPE));
    }
    let mut out = Vec::with_capacity(blocks.len() / Q2_0_BLOCK_BYTES * QK2_0);
    for block in blocks.as_chunks::<Q2_0_BLOCK_BYTES>().0 {
        out.extend(q2_0_values(block));
    }
    Ok(out)
}

/// `dequantize_row_q2_K`: `x = d * sc * q - dmin * m`, 16 sub-blocks of 16
/// values, emitted as two 16-value halves per 2-bit plane.
///
/// `block_q2_K` is `scales[16], qs[64], d, dmin` — unlike `block_q4_K`, the
/// super-block scales trail the codes.
pub fn decode_q2_k(block: &[u8]) -> Result<Vec<f32>> {
    let block = checked(block, Q2_K_BLOCK_BYTES)?;
    let scales = &block[..QK_K / 16];
    let qs = &block[QK_K / 16..QK_K / 16 + QK_K / 4];
    let d = f16_at(block, QK_K / 16 + QK_K / 4);
    let dmin = f16_at(block, QK_K / 16 + QK_K / 4 + 2);
    let mut out = Vec::with_capacity(QK_K);
    let mut is = 0;
    for n in 0..2 {
        let mut shift = 0;
        for _ in 0..4 {
            for half in 0..2 {
                let sc = scales[is];
                is += 1;
                let dl = d * f32::from(sc & 0x0f);
                let ml = dmin * f32::from(sc >> 4);
                let base = n * 32 + half * 16;
                for l in 0..16 {
                    let q = (qs[base + l] >> shift) & 0x03;
                    out.push(dl * f32::from(q) - ml);
                }
            }
            shift += 2;
        }
    }
    Ok(out)
}

/// `dequantize_row_q3_K`: `x = d * (sc - 32) * (q - 4 * !hmask)`.
///
/// The 16 six-bit scales are split across `scales[0..8]` (low nibbles: 0..8 in
/// the low half, 8..16 in the high half) and `scales[8..12]` (the two high bits
/// of scale `4k + b` at bits `2k` of byte `b`).
pub fn decode_q3_k(block: &[u8]) -> Result<Vec<f32>> {
    let block = checked(block, Q3_K_BLOCK_BYTES)?;
    let hmask = &block[..QK_K / 8];
    let qs = &block[QK_K / 8..QK_K / 8 + QK_K / 4];
    let raw = &block[QK_K / 8 + QK_K / 4..QK_K / 8 + QK_K / 4 + 12];
    let d = f16_at(block, Q3_K_BLOCK_BYTES - 2);
    let scales = unpack_q3_k_scales(raw);
    let mut out = Vec::with_capacity(QK_K);
    let mut m: u8 = 1;
    let mut is = 0;
    for n in 0..2 {
        let mut shift = 0;
        for _ in 0..4 {
            for half in 0..2 {
                let dl = d * f32::from(scales[is] - 32);
                is += 1;
                let base = n * 32 + half * 16;
                for l in 0..16 {
                    let q = (qs[base + l] >> shift) & 0x03;
                    // `hmask` holds 32 column bytes only; `m` selects one of the
                    // eight 2-bit planes across both 128-value halves.
                    let penalty = if hmask[half * 16 + l] & m != 0 {
                        0.0
                    } else {
                        4.0
                    };
                    out.push(dl * (f32::from(q) - penalty));
                }
            }
            shift += 2;
            m <<= 1;
        }
    }
    Ok(out)
}

/// The `dequantize_row_q3_K` scale shuffle, kept separate so the packing can
/// be checked without a full decode.
pub fn unpack_q3_k_scales(raw: &[u8]) -> [i8; 16] {
    const KMASK1: u32 = 0x0303_0303;
    const KMASK2: u32 = 0x0f0f_0f0f;
    let word = |offset: usize| {
        u32::from_le_bytes([
            raw[offset],
            raw[offset + 1],
            raw[offset + 2],
            raw[offset + 3],
        ])
    };
    let mut aux = [0u32; 4];
    aux[0] = word(0);
    aux[1] = word(4);
    aux[2] = word(8);
    let tmp = aux[2];
    aux[2] = ((aux[0] >> 4) & KMASK2) | (((tmp >> 4) & KMASK1) << 4);
    aux[3] = ((aux[1] >> 4) & KMASK2) | (((tmp >> 6) & KMASK1) << 4);
    aux[0] = (aux[0] & KMASK2) | ((tmp & KMASK1) << 4); // reference: `tmp >> 0`
    aux[1] = (aux[1] & KMASK2) | (((tmp >> 2) & KMASK1) << 4);
    let mut scales = [0i8; 16];
    for (index, slot) in scales.iter_mut().enumerate() {
        *slot = aux[index / 4].to_le_bytes()[index % 4] as i8;
    }
    scales
}

/// `get_scale_min_k4`: the eight six-bit sub-block scales and mins of a Q4_K
/// super-block, packed into twelve bytes. `scales[0..4]` holds the low six bits
/// of scales 0..4, `scales[4..8]` the low six bits of mins 0..4, and each byte of
/// `scales[8..12]` carries the low nibble of scale `4 + k` and the low nibble of
/// min `4 + k`; the two high bits of `scales[k]` and `scales[4 + k]` supply the
/// top two bits of scale and min `4 + k`.
pub fn q4_k_scale_min(j: usize, scales: &[u8; K_SCALE_SIZE]) -> (u8, u8) {
    const KMASK: u8 = 63;
    if j < 4 {
        (scales[j] & KMASK, scales[j + 4] & KMASK)
    } else {
        (
            (scales[j + 4] & 0x0f) | ((scales[j - 4] >> 6) << 4),
            (scales[j + 4] >> 4) | ((scales[j] >> 6) << 4),
        )
    }
}

/// `dequantize_row_q4_K`: `x = d * sc * q - dmin * m` over eight 32-value
/// sub-blocks. Each 32-byte group of `qs` holds two sub-blocks: sub-block `2n`
/// in the low nibbles and sub-block `2n + 1` in the high nibbles, so the output
/// order is low, high, low, high.
///
/// The block stays packed: 144 bytes in, 256 `f32` out, and no `f32` copy is
/// retained for the next pass. That is the contract the on-device row kernel has
/// to keep, so the proof lives against the same packed layout.
pub fn decode_q4_k(block: &[u8]) -> Result<Vec<f32>> {
    let block = checked(block, Q4_K_BLOCK_BYTES)?;
    let d = f16_at(block, 0);
    let dmin = f16_at(block, 2);
    let scales: &[u8; K_SCALE_SIZE] = block[4..4 + K_SCALE_SIZE]
        .try_into()
        .map_err(|_| Error::Shape(SHAPE))?;
    let qs = &block[4 + K_SCALE_SIZE..];
    let mut out = Vec::with_capacity(QK_K);
    let mut is = 0;
    for group in 0..QK_K / 64 {
        let (sc, m) = q4_k_scale_min(is, scales);
        let (d1, m1) = (d * f32::from(sc), dmin * f32::from(m));
        let (sc, m) = q4_k_scale_min(is + 1, scales);
        let (d2, m2) = (d * f32::from(sc), dmin * f32::from(m));
        let codes = &qs[32 * group..32 * group + 32];
        for &code in codes {
            out.push(d1 * f32::from(code & 0x0f) - m1);
        }
        for &code in codes {
            out.push(d2 * f32::from(code >> 4) - m2);
        }
        is += 2;
    }
    Ok(out)
}

mod grid;
mod iq1;
mod iq2;
pub use grid::*;
pub use iq1::*;
pub use iq2::*;
