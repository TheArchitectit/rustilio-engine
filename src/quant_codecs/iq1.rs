use super::*;

/// `dequantize_row_iq1_s`: 32 groups of eight values. Each 32-value sub-block
/// takes one 3-bit scale and one delta sign from its 16-bit `qh` word, and four
/// 11-bit grid rows from `qs[8 bits] | (((qh >> 3l) & 7) << 8)`. Per element the
/// reference computes `dl * (grid[j] + delta)` with `delta = +/-0.125`, so the
/// multiply order is kept: the delta is added to the signed table value first,
/// then the group scale is applied. With `d = 0` that order reproduces the
/// reference's `-0.0`, which folding the delta into a pre-scaled value would
/// lose.
pub fn decode_iq1_s(block: &[u8]) -> Result<Vec<f32>> {
    let block = checked(block, IQ1_S_BLOCK_BYTES)?;
    let d = f16_at(block, 0);
    let qs = &block[2..2 + QK_K / 8];
    let qh = &block[2 + QK_K / 8..];
    let mut out = Vec::with_capacity(QK_K);
    for sub in 0..QK_K / 32 {
        let high = u16_at(qh, 2 * sub);
        // Bits 12..14 are the 3-bit scale, bit 15 is the delta sign.
        let dl = d * (2.0 * f32::from((high >> 12) & 7) + 1.0);
        let delta = if high & 0x8000 != 0 {
            -IQ1S_DELTA
        } else {
            IQ1S_DELTA
        };
        for l in 0..4 {
            // Bits 3l..3l+2 of the same word carry the row's high three bits,
            // so every index stays inside the 2048 rows by construction.
            let index = usize::from(qs[4 * sub + l]) | (usize::from((high >> (3 * l)) & 7) << 8);
            let row = IQ1S_GRID[index].to_le_bytes();
            for &magnitude in row.iter() {
                out.push(dl * (f32::from(magnitude as i8) + delta));
            }
        }
    }
    Ok(out)
}

/// `dequantize_row_iq1_s` structure: one 3-bit scale, one delta sign bit and
/// four 11-bit grid rows per 32-value sub-block.
///
/// This is the item-21 structural split, kept as a check on the packing; the full
/// reader is [`decode_iq1_s`], and `tests/iq1_s_decoder.rs` checks that the two
/// agree.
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
///
/// This is the item-21 structural split, kept as a check on the packing; the full
/// reader is [`decode_iq1_m`], and `tests/iq1_m_decoder.rs` checks that the two
/// agree.
pub struct Iq1M {
    pub d: f32,
    pub groups: [IqGroup; QK_K / 8],
}

/// The IQ1_M block has no scale field: `d` is stitched out of the four high
/// nibbles of the eight `scales` bytes (`iq1m_scale_t`, `ggml-common.h:441`), so
/// a reader that expects the two-byte scale prologue of the other IQ codecs
/// misreads the last eight bytes as codes. Returns the four 16-bit scale words
/// and the stitched block scale.
fn iq1_m_scale(block: &[u8]) -> ([u16; 4], f32) {
    let scales = &block[QK_K / 8 + QK_K / 16..];
    let mut sc = [0u16; 4];
    for (index, slot) in sc.iter_mut().enumerate() {
        *slot = u16_at(scales, 2 * index);
    }
    let bits = (sc[0] >> 12) | ((sc[1] >> 8) & 0x00f0) | ((sc[2] >> 4) & 0x0f00) | (sc[3] & 0xf000);
    (sc, f16_to_f32(bits))
}

pub fn iq1_m_groups(block: &[u8]) -> Result<Iq1M> {
    let block = checked(block, IQ1_M_BLOCK_BYTES)?;
    let qs = &block[..QK_K / 8];
    let qh = &block[QK_K / 8..QK_K / 8 + QK_K / 16];
    let (sc, d) = iq1_m_scale(block);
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

/// `dequantize_row_iq1_m`: 32 groups of eight values, from the same 16 KiB
/// [`IQ1S_GRID`] and the same `+/-0.125` delta rule as [`decode_iq1_s`], but with
/// two 3-bit scales per 32-value sub-block instead of one: rows 0 and 1 are
/// scaled by `dl1` and rows 2 and 3 by `dl2`. The block has no `d` field, so the
/// scale comes from `iq1_m_scale`'s four stitched nibbles, and the delta sign
/// bits are bit 3 (rows 0, 2) and bit 7 (rows 1, 3) of the sub-block's two `qh`
/// bytes, which also carry the rows' high three index bits as `(qh << 8) & 0x700`
/// and `(qh << 4) & 0x700`. The multiply order is the reference's:
/// `dl * (grid[j] + delta)`, so `d = 0` keeps the reference's `-0.0`.
pub fn decode_iq1_m(block: &[u8]) -> Result<Vec<f32>> {
    let block = checked(block, IQ1_M_BLOCK_BYTES)?;
    let qs = &block[..QK_K / 8];
    let qh = &block[QK_K / 8..QK_K / 8 + QK_K / 16];
    let (sc, d) = iq1_m_scale(block);
    let mut out = Vec::with_capacity(QK_K);
    for ib in 0..QK_K / 32 {
        let word = sc[ib / 2];
        let shift = 6 * (ib % 2);
        let dl1 = d * (2.0 * f32::from((word >> shift) & 7) + 1.0);
        let dl2 = d * (2.0 * f32::from((word >> (shift + 3)) & 7) + 1.0);
        let (low, high) = (qh[2 * ib], qh[2 * ib + 1]);
        // Bits 0..2 and 4..6 of each `qh` byte are index bits, bit 3 is the
        // delta sign of the first row that byte serves and bit 7 the second.
        let idx = [
            u16::from(qs[4 * ib]) | ((u16::from(low) << 8) & 0x700),
            u16::from(qs[4 * ib + 1]) | ((u16::from(low) << 4) & 0x700),
            u16::from(qs[4 * ib + 2]) | ((u16::from(high) << 8) & 0x700),
            u16::from(qs[4 * ib + 3]) | ((u16::from(high) << 4) & 0x700),
        ];
        let delta = [
            signed_delta(low & 0x08),
            signed_delta(low & 0x80),
            signed_delta(high & 0x08),
            signed_delta(high & 0x80),
        ];
        for l in 0..4 {
            let dl = if l < 2 { dl1 } else { dl2 };
            let row = IQ1S_GRID[usize::from(idx[l])].to_le_bytes();
            for &magnitude in row.iter() {
                out.push(dl * (f32::from(magnitude as i8) + delta[l]));
            }
        }
    }
    Ok(out)
}

/// `+IQ1S_DELTA` when the sign bit is clear, `-IQ1S_DELTA` when it is set.
fn signed_delta(sign_bit: u8) -> f32 {
    if sign_bit != 0 {
        -IQ1S_DELTA
    } else {
        IQ1S_DELTA
    }
}

/// Delta magnitude the IQ1 reference loops apply to every element.
pub const IQ1S_DELTA: f32 = 0.125;
