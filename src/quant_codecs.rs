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
//! `tests/q4_k_row_proof.rs`. The IQ prototypes stop at the structural split (grid
//! index, sign or delta code, block scale): they pin the bit layout without
//! carrying the 8–16 KiB grid tables into the tree. The table-backed IQ
//! decoders land in queue items 33a–33d.

use crate::{Error, Result};
use core::mem::size_of;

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
fn f16_to_f32(bits: u16) -> f32 {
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
pub fn decode_q2_0(block: &[u8]) -> Result<Vec<f32>> {
    let block = checked(block, Q2_0_BLOCK_BYTES)?;
    let d = f16_at(block, 0);
    let qs = &block[2..];
    let mut out = Vec::with_capacity(QK2_0);
    for j in 0..QK2_0 {
        let q = (qs[j / 4] >> ((j % 4) * 2)) & 0x03;
        out.push((f32::from(q) - 1.0) * d);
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

/// `dequantize_row_iq2_xs` structure: 32 groups of 8 values. Each 16-bit code
/// packs a 9-bit grid row and a 7-bit sign code; two groups share each of the
/// eight 4-bit scale pairs.
pub fn iq2_xs_groups(block: &[u8]) -> Result<[IqGroup; QK_K / 8]> {
    let block = checked(block, IQ2_XS_BLOCK_BYTES)?;
    let d = f16_at(block, 0);
    let qs = &block[2..2 + QK_K / 4];
    let scales = &block[2 + QK_K / 4..];
    Ok(std::array::from_fn(|group| {
        let ib = group / 4;
        let l = group % 4;
        let code = u16_at(qs, 2 * (4 * ib + l));
        let nibble = if l < 2 {
            scales[ib] & 0x0f
        } else {
            scales[ib] >> 4
        };
        IqGroup {
            grid: code & 511,
            code: (code >> 9) as u8,
            scale: d * (0.5 + f32::from(nibble)) * 0.25,
        }
    }))
}

/// `dequantize_row_iq1_s` structure: one 3-bit scale, one delta sign bit and
/// four 11-bit grid rows per 32-value sub-block.
pub fn iq1_s_groups(block: &[u8]) -> Result<[IqGroup; QK_K / 8]> {
    let block = checked(block, IQ1_S_BLOCK_BYTES)?;
    let d = f16_at(block, 0);
    let qs = &block[2..2 + QK_K / 8];
    Ok(std::array::from_fn(|group| {
        let ib = group / 4;
        let l = group % 4;
        let qh = u16_at(block, 2 + QK_K / 8 + 2 * ib);
        IqGroup {
            grid: u16::from(qs[4 * ib + l]) | (((qh >> (3 * l)) & 7) << 8),
            code: u8::from(qh & 0x8000 != 0),
            scale: d * (2.0 * f32::from((qh >> 12) & 7) + 1.0),
        }
    }))
}

/// `dequantize_row_iq1_m` structure: the scale itself is stitched out of the
/// four high nibbles of `scales[0..8]`, and each 32-value sub-block carries two
/// 3-bit scales plus four 11-bit grid rows.
pub struct Iq1M {
    pub d: f32,
    pub groups: [IqGroup; QK_K / 8],
}

pub fn iq1_m_groups(block: &[u8]) -> Result<Iq1M> {
    let block = checked(block, IQ1_M_BLOCK_BYTES)?;
    let qs = &block[..QK_K / 8];
    let qh = &block[QK_K / 8..QK_K / 8 + QK_K / 16];
    let scales = &block[QK_K / 8 + QK_K / 16..];
    let mut sc = [0u16; 4];
    for (index, slot) in sc.iter_mut().enumerate() {
        *slot = u16_at(scales, 2 * index);
    }
    let bits = (sc[0] >> 12) | ((sc[1] >> 8) & 0x00f0) | ((sc[2] >> 4) & 0x0f00) | (sc[3] & 0xf000);
    let d = f16_to_f32(bits);
    let groups = std::array::from_fn(|group| {
        let ib = group / 4;
        let l = group % 4;
        let (low, high) = (qh[2 * ib], qh[2 * ib + 1]);
        let grid = match l {
            0 => u16::from(qs[4 * ib]) | ((u16::from(low) << 8) & 0x700),
            1 => u16::from(qs[4 * ib + 1]) | ((u16::from(low) << 4) & 0x700),
            2 => u16::from(qs[4 * ib + 2]) | ((u16::from(high) << 8) & 0x700),
            _ => u16::from(qs[4 * ib + 3]) | ((u16::from(high) << 4) & 0x700),
        };
        let sign_bit = match l {
            0 => low & 0x08,
            1 => low & 0x80,
            2 => high & 0x08,
            _ => high & 0x80,
        };
        let shift = 6 * (ib % 2) + if l < 2 { 0 } else { 3 };
        IqGroup {
            grid,
            code: u8::from(sign_bit != 0),
            scale: d * (2.0 * f32::from((sc[ib / 2] >> shift) & 7) + 1.0),
        }
    });
    Ok(Iq1M { d, groups })
}

/// Delta magnitude the IQ1 reference loops apply to every element.
pub const IQ1S_DELTA: f32 = 0.125;
