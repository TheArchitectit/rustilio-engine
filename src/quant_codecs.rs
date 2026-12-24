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
//! `IQ1_S` and `IQ1_M` still stop at the structural split (grid index, delta
//! code, block scale): their 16 KiB `iq1s_grid` lands with queue items 33b/33c.
//!
//! Table bytes are read in the little-endian order the reference sees them in
//! (`(const uint8_t *)(iq2xs_grid + idx)`), which is what [`u64::to_le_bytes`]
//! gives on any host.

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

/// `kmask_iq2xs` from `ggml-common.h:509`: the per-element sign probe.
#[rustfmt::skip]
pub const KMASK_IQ2XS: [u8; 8] = [
    1, 2, 4, 8, 16, 32, 64, 128,
];

/// `ksigns_iq2xs` from `ggml-common.h:513`: a seven-bit sign code maps to an
/// eight-bit mask, one bit per element of the 8-value group.
#[rustfmt::skip]
pub const KSIGNS_IQ2XS: [u8; 128] = [
    0, 129, 130, 3, 132, 5, 6, 135, 136, 9, 10, 139, 12, 141, 142, 15,
    144, 17, 18, 147, 20, 149, 150, 23, 24, 153, 154, 27, 156, 29, 30, 159,
    160, 33, 34, 163, 36, 165, 166, 39, 40, 169, 170, 43, 172, 45, 46, 175,
    48, 177, 178, 51, 180, 53, 54, 183, 184, 57, 58, 187, 60, 189, 190, 63,
    192, 65, 66, 195, 68, 197, 198, 71, 72, 201, 202, 75, 204, 77, 78, 207,
    80, 209, 210, 83, 212, 85, 86, 215, 216, 89, 90, 219, 92, 221, 222, 95,
    96, 225, 226, 99, 228, 101, 102, 231, 232, 105, 106, 235, 108, 237, 238, 111,
    240, 113, 114, 243, 116, 245, 246, 119, 120, 249, 250, 123, 252, 125, 126, 255,
];

/// `iq2xs_grid` from `ggml-common.h:627`: 512 grid rows, eight `int8`
/// magnitudes per row, packed into one `u64` each. The reference reads the row as
/// bytes (`(const uint8_t *)(iq2xs_grid + idx)`), so the byte order is the
/// little-endian order of the stored word, matching `to_le_bytes()`.
#[rustfmt::skip]
pub const IQ2XS_GRID: [u64; 512] = [
    0x0808080808080808, 0x080808080808082b, 0x0808080808081919, 0x0808080808082b08,
    0x0808080808082b2b, 0x0808080808190819, 0x0808080808191908, 0x080808080819192b,
    0x0808080808192b19, 0x08080808082b0808, 0x08080808082b082b, 0x08080808082b1919,
    0x08080808082b2b08, 0x0808080819080819, 0x0808080819081908, 0x080808081908192b,
    0x0808080819082b19, 0x0808080819190808, 0x080808081919082b, 0x0808080819191919,
    0x0808080819192b08, 0x08080808192b0819, 0x08080808192b1908, 0x080808082b080808,
    0x080808082b08082b, 0x080808082b081919, 0x080808082b082b08, 0x080808082b190819,
    0x080808082b191908, 0x080808082b192b19, 0x080808082b2b0808, 0x0808081908080819,
    0x0808081908081908, 0x080808190808192b, 0x0808081908082b19, 0x0808081908190808,
    0x080808190819082b, 0x0808081908191919, 0x0808081908192b08, 0x0808081908192b2b,
    0x08080819082b0819, 0x08080819082b1908, 0x0808081919080808, 0x080808191908082b,
    0x0808081919081919, 0x0808081919082b08, 0x0808081919190819, 0x0808081919191908,
    0x08080819192b0808, 0x08080819192b2b08, 0x080808192b080819, 0x080808192b081908,
    0x080808192b190808, 0x0808082b08080808, 0x0808082b0808082b, 0x0808082b08081919,
    0x0808082b08082b08, 0x0808082b08190819, 0x0808082b08191908, 0x0808082b082b0808,
    0x0808082b19080819, 0x0808082b19081908, 0x0808082b19190808, 0x0808082b19191919,
    0x0808082b2b080808, 0x0808082b2b082b2b, 0x0808190808080819, 0x0808190808081908,
    0x080819080808192b, 0x0808190808082b19, 0x0808190808190808, 0x080819080819082b,
    0x0808190808191919, 0x0808190808192b08, 0x08081908082b0819, 0x08081908082b1908,
    0x0808190819080808, 0x080819081908082b, 0x0808190819081919, 0x0808190819082b08,
    0x0808190819190819, 0x0808190819191908, 0x080819081919192b, 0x08081908192b0808,
    0x080819082b080819, 0x080819082b081908, 0x080819082b190808, 0x0808191908080808,
    0x080819190808082b, 0x0808191908081919, 0x0808191908082b08, 0x0808191908190819,
    0x0808191908191908, 0x08081919082b0808, 0x0808191919080819, 0x0808191919081908,
    0x0808191919190808, 0x08081919192b0819, 0x080819192b080808, 0x0808192b08080819,
    0x0808192b08081908, 0x0808192b08190808, 0x0808192b082b192b, 0x0808192b19080808,
    0x0808192b1908082b, 0x0808192b2b081908, 0x08082b0808080808, 0x08082b080808082b,
    0x08082b0808081919, 0x08082b0808082b08, 0x08082b0808082b2b, 0x08082b0808190819,
    0x08082b0808191908, 0x08082b08082b0808, 0x08082b08082b1919, 0x08082b0819080819,
    0x08082b0819081908, 0x08082b0819190808, 0x08082b0819192b08, 0x08082b082b080808,
    0x08082b082b2b0808, 0x08082b082b2b2b2b, 0x08082b1908080819, 0x08082b1908081908,
    0x08082b1908190808, 0x08082b1919080808, 0x08082b192b080819, 0x08082b192b082b19,
    0x08082b2b08080808, 0x08082b2b082b0808, 0x08082b2b082b2b08, 0x08082b2b2b19192b,
    0x08082b2b2b2b0808, 0x0819080808080819, 0x0819080808081908, 0x081908080808192b,
    0x0819080808082b19, 0x0819080808190808, 0x081908080819082b, 0x0819080808191919,
    0x0819080808192b08, 0x08190808082b0819, 0x08190808082b1908, 0x0819080819080808,
    0x081908081908082b, 0x0819080819081919, 0x0819080819082b08, 0x0819080819190819,
    0x0819080819191908, 0x08190808192b0808, 0x08190808192b2b2b, 0x081908082b080819,
    0x081908082b081908, 0x081908082b190808, 0x0819081908080808, 0x081908190808082b,
    0x0819081908081919, 0x0819081908082b08, 0x0819081908190819, 0x0819081908191908,
    0x08190819082b0808, 0x0819081919080819, 0x0819081919081908, 0x0819081919190808,
    0x081908192b080808, 0x081908192b191908, 0x081908192b19192b, 0x0819082b08080819,
    0x0819082b08081908, 0x0819082b0808192b, 0x0819082b08190808, 0x0819082b19080808,
    0x0819082b192b0808, 0x0819190808080808, 0x081919080808082b, 0x0819190808081919,
    0x0819190808082b08, 0x0819190808190819, 0x0819190808191908, 0x08191908082b0808,
    0x0819190819080819, 0x0819190819081908, 0x0819190819082b19, 0x0819190819190808,
    0x08191908192b1908, 0x081919082b080808, 0x0819191908080819, 0x0819191908081908,
    0x0819191908190808, 0x0819191919080808, 0x0819192b08080808, 0x0819192b08191908,
    0x0819192b19082b19, 0x08192b0808080819, 0x08192b0808081908, 0x08192b0808190808,
    0x08192b080819082b, 0x08192b0819080808, 0x08192b0819191908, 0x08192b082b08192b,
    0x08192b1908080808, 0x08192b1908081919, 0x08192b19192b192b, 0x08192b2b19190819,
    0x08192b2b2b2b2b19, 0x082b080808080808, 0x082b08080808082b, 0x082b080808081919,
    0x082b080808082b08, 0x082b080808082b2b, 0x082b080808190819, 0x082b080808191908,
    0x082b0808082b0808, 0x082b080819080819, 0x082b080819081908, 0x082b080819190808,
    0x082b08082b080808, 0x082b08082b2b0808, 0x082b081908080819, 0x082b081908081908,
    0x082b081908190808, 0x082b081919080808, 0x082b081919082b08, 0x082b0819192b1919,
    0x082b082b08080808, 0x082b082b082b082b, 0x082b082b2b080808, 0x082b082b2b2b2b08,
    0x082b190808080819, 0x082b190808081908, 0x082b190808190808, 0x082b1908082b2b19,
    0x082b190819080808, 0x082b191908080808, 0x082b191919080819, 0x082b19191919082b,
    0x082b19192b192b19, 0x082b192b08080819, 0x082b192b08192b2b, 0x082b192b2b2b192b,
    0x082b2b0808080808, 0x082b2b0808082b08, 0x082b2b0808082b2b, 0x082b2b08082b0808,
    0x082b2b0819191919, 0x082b2b082b082b08, 0x082b2b082b2b082b, 0x082b2b19192b2b08,
    0x082b2b192b190808, 0x082b2b2b08082b08, 0x082b2b2b082b0808, 0x082b2b2b2b08082b,
    0x082b2b2b2b082b08, 0x082b2b2b2b082b2b, 0x1908080808080819, 0x1908080808081908,
    0x190808080808192b, 0x1908080808082b19, 0x1908080808190808, 0x190808080819082b,
    0x1908080808191919, 0x1908080808192b08, 0x19080808082b0819, 0x19080808082b1908,
    0x1908080819080808, 0x190808081908082b, 0x1908080819081919, 0x1908080819082b08,
    0x1908080819082b2b, 0x1908080819190819, 0x1908080819191908, 0x19080808192b0808,
    0x19080808192b1919, 0x190808082b080819, 0x190808082b081908, 0x190808082b190808,
    0x1908081908080808, 0x190808190808082b, 0x1908081908081919, 0x1908081908082b08,
    0x1908081908190819, 0x1908081908191908, 0x19080819082b0808, 0x1908081919080819,
    0x1908081919081908, 0x1908081919190808, 0x190808192b080808, 0x190808192b081919,
    0x190808192b2b082b, 0x1908082b08080819, 0x1908082b08081908, 0x1908082b08190808,
    0x1908082b0819082b, 0x1908082b082b2b19, 0x1908082b19080808, 0x1908190808080808,
    0x190819080808082b, 0x1908190808081919, 0x1908190808082b08, 0x1908190808190819,
    0x1908190808191908, 0x1908190808192b19, 0x19081908082b0808, 0x1908190819080819,
    0x1908190819081908, 0x1908190819190808, 0x190819082b080808, 0x190819082b191908,
    0x1908191908080819, 0x1908191908081908, 0x1908191908190808, 0x19081919082b1908,
    0x1908191919080808, 0x190819192b192b2b, 0x1908192b08080808, 0x1908192b08082b2b,
    0x1908192b19081908, 0x1908192b19190808, 0x19082b0808080819, 0x19082b0808081908,
    0x19082b0808190808, 0x19082b0819080808, 0x19082b0819081919, 0x19082b0819191908,
    0x19082b08192b082b, 0x19082b1908080808, 0x19082b1908190819, 0x19082b1919081908,
    0x19082b1919190808, 0x19082b19192b2b19, 0x19082b2b08081908, 0x1919080808080808,
    0x191908080808082b, 0x1919080808081919, 0x1919080808082b08, 0x1919080808190819,
    0x1919080808191908, 0x19190808082b0808, 0x19190808082b2b08, 0x1919080819080819,
    0x1919080819081908, 0x1919080819190808, 0x191908082b080808, 0x1919081908080819,
    0x1919081908081908, 0x1919081908190808, 0x1919081908191919, 0x1919081919080808,
    0x191908191908082b, 0x1919082b08080808, 0x1919082b19081908, 0x1919082b2b2b2b2b,
    0x1919190808080819, 0x1919190808081908, 0x1919190808190808, 0x19191908082b0819,
    0x1919190819080808, 0x19191908192b0808, 0x191919082b080819, 0x191919082b2b0819,
    0x1919191908080808, 0x1919191908082b08, 0x191919192b080808, 0x191919192b082b08,
    0x1919192b082b0819, 0x1919192b192b2b08, 0x1919192b2b2b0819, 0x19192b0808080808,
    0x19192b0808191908, 0x19192b0819080819, 0x19192b0819190808, 0x19192b082b192b19,
    0x19192b1908192b2b, 0x19192b1919080808, 0x19192b191908082b, 0x19192b2b2b081919,
    0x192b080808080819, 0x192b080808081908, 0x192b080808190808, 0x192b080819080808,
    0x192b080819191908, 0x192b0808192b082b, 0x192b08082b08192b, 0x192b08082b2b2b19,
    0x192b081908080808, 0x192b082b082b1908, 0x192b082b19082b2b, 0x192b082b2b19082b,
    0x192b190808080808, 0x192b19080819192b, 0x192b191908190808, 0x192b191919080808,
    0x192b191919081919, 0x192b19192b2b1908, 0x192b2b0808080819, 0x192b2b08192b2b2b,
    0x192b2b19082b1919, 0x192b2b2b0808192b, 0x192b2b2b19191908, 0x192b2b2b192b082b,
    0x2b08080808080808, 0x2b0808080808082b, 0x2b08080808081919, 0x2b08080808082b08,
    0x2b08080808190819, 0x2b08080808191908, 0x2b080808082b0808, 0x2b080808082b2b2b,
    0x2b08080819080819, 0x2b08080819081908, 0x2b08080819190808, 0x2b0808082b080808,
    0x2b0808082b08082b, 0x2b0808082b2b2b08, 0x2b0808082b2b2b2b, 0x2b08081908080819,
    0x2b08081908081908, 0x2b0808190808192b, 0x2b08081908190808, 0x2b08081919080808,
    0x2b08081919190819, 0x2b08081919192b19, 0x2b08082b08080808, 0x2b08082b082b0808,
    0x2b08082b2b080808, 0x2b08082b2b08082b, 0x2b08082b2b2b0808, 0x2b08082b2b2b2b08,
    0x2b08190808080819, 0x2b08190808081908, 0x2b08190808190808, 0x2b0819080819082b,
    0x2b08190808191919, 0x2b08190819080808, 0x2b081908192b0808, 0x2b0819082b082b19,
    0x2b08191908080808, 0x2b08191919081908, 0x2b0819192b2b1919, 0x2b08192b08192b08,
    0x2b08192b192b2b2b, 0x2b082b0808080808, 0x2b082b0808082b08, 0x2b082b08082b1919,
    0x2b082b0819192b2b, 0x2b082b082b080808, 0x2b082b082b08082b, 0x2b082b082b2b2b08,
    0x2b082b190808192b, 0x2b082b2b082b082b, 0x2b082b2b2b080808, 0x2b082b2b2b082b08,
    0x2b082b2b2b19192b, 0x2b082b2b2b2b2b08, 0x2b19080808080819, 0x2b19080808081908,
    0x2b19080808190808, 0x2b19080819080808, 0x2b1908081919192b, 0x2b1908082b081908,
    0x2b19081908080808, 0x2b190819082b082b, 0x2b190819192b1908, 0x2b19082b1919192b,
    0x2b19082b2b082b19, 0x2b19190808080808, 0x2b19190808081919, 0x2b19190819081908,
    0x2b19190819190808, 0x2b19190819192b08, 0x2b191919082b2b19, 0x2b1919192b190808,
    0x2b1919192b19082b, 0x2b19192b19080819, 0x2b192b0819190819, 0x2b192b082b2b192b,
    0x2b192b1919082b19, 0x2b192b2b08191919, 0x2b192b2b192b0808, 0x2b2b080808080808,
    0x2b2b08080808082b, 0x2b2b080808082b08, 0x2b2b080808082b2b, 0x2b2b0808082b0808,
    0x2b2b0808082b2b2b, 0x2b2b08082b2b0808, 0x2b2b081919190819, 0x2b2b081919192b19,
    0x2b2b08192b2b192b, 0x2b2b082b08080808, 0x2b2b082b0808082b, 0x2b2b082b08082b08,
    0x2b2b082b082b2b2b, 0x2b2b082b2b080808, 0x2b2b082b2b2b0808, 0x2b2b190819080808,
    0x2b2b19082b191919, 0x2b2b192b192b1919, 0x2b2b192b2b192b08, 0x2b2b2b0808082b2b,
    0x2b2b2b08082b0808, 0x2b2b2b08082b082b, 0x2b2b2b08082b2b08, 0x2b2b2b082b2b0808,
    0x2b2b2b082b2b2b08, 0x2b2b2b1908081908, 0x2b2b2b192b081908, 0x2b2b2b192b08192b,
    0x2b2b2b2b082b2b08, 0x2b2b2b2b082b2b2b, 0x2b2b2b2b2b190819, 0x2b2b2b2b2b2b2b2b,
];

/// `dequantize_row_iq2_xs`: 32 groups of eight values. Each 16-bit code in
/// `qs` carries a 9-bit row index into [`IQ2XS_GRID`] and a 7-bit sign code into
/// [`KSIGNS_IQ2XS`]; two groups share each of the eight 4-bit scale nibbles, the
/// low nibble for groups `4k` and `4k + 1` and the high nibble for `4k + 2` and
/// `4k + 3`. The reference is `ggml-quants.c:2516`.
///
/// Per element the reference computes `db * grid[j] * (+-1.0f)`, so the multiply
/// order is kept: `db` is formed first, then the group's table magnitude, then
/// the sign. Negating the product is exact and, with `d = 0`, it reproduces the
/// reference's `-0.0` for the negative half rather than collapsing both halves to
/// `+0.0`.
pub fn decode_iq2_xs(block: &[u8]) -> Result<Vec<f32>> {
    let block = checked(block, IQ2_XS_BLOCK_BYTES)?;
    let d = f16_at(block, 0);
    let qs = &block[2..2 + QK_K / 4];
    let scales = &block[2 + QK_K / 4..];
    let mut out = Vec::with_capacity(QK_K);
    for sub in 0..QK_K / 32 {
        let nibbles = scales[sub];
        // `db[0]` is the low nibble and `db[1]` the high nibble.
        let db = [
            d * (0.5 + f32::from(nibbles & 0x0f)) * 0.25,
            d * (0.5 + f32::from(nibbles >> 4)) * 0.25,
        ];
        for l in 0..4 {
            let code = u16_at(qs, 2 * (4 * sub + l));
            let row = IQ2XS_GRID[usize::from(code & 511)].to_le_bytes();
            let signs = KSIGNS_IQ2XS[usize::from(code >> 9)];
            for (j, &magnitude) in row.iter().enumerate() {
                let value = db[l / 2] * f32::from(magnitude);
                out.push(if signs & KMASK_IQ2XS[j] != 0 {
                    -value
                } else {
                    value
                });
            }
        }
    }
    Ok(out)
}

/// `dequantize_row_iq2_xs` structure: 32 groups of 8 values. Each 16-bit code
/// packs a 9-bit grid row and a 7-bit sign code; two groups share each of the
/// eight 4-bit scale pairs.
///
/// This is the item-21 structural split, kept as a check on the packing. The full
/// reader is [`decode_iq2_xs`].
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
