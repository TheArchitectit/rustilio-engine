// completion audit wiring (2027-01-01): requirements this file proves.
// spec: recover-packed-dense-05
//   recover-packed-dense-05 - IQ and K-quant replay preserves tables and scales

//! Queue item 33c — IQ1_M scalar decoder against independent GGML values.
//!
//! The three blocks below and every expected `f32` bit pattern were produced by
//! calling `dequantize_row_iq1_m` from the pinned GGML source (`llama.cpp`
//! `b10488-11-g1deefcca3`: `ggml/src/ggml-quants.c:2675`) in a throwaway C
//! harness, not by this crate. The decoder reads the same 16 KiB `iq1s_grid` as
//! IQ1_S, so the table is pinned the same way: its 16384 bytes are hashed
//! (FNV-1a 64) by the C harness from the `ggml-common.h` data it compiled, and
//! the in-tree copy must hash the same.
//!
//! IQ1_M is the only codec of the series without a scale field, so the harness
//! also printed `sizeof(block_iq1_m)` and the field offsets the blocks are laid
//! out with (`qs` 0, `qh` 32, `scales` 48, block 56 bytes).
//!
//! No model file, no device, no weight download, no `.devgate/` scanner.

use rustilio_engine::quant_codecs::{
    IQ1_M_BLOCK_BYTES, IQ1_S_BLOCK_BYTES, IQ1S_DELTA, IQ1S_GRID, NGRID_IQ1S, QK_K, decode_iq1_m,
    iq1_m_groups,
};

/// FNV-1a 64 of the `iq1s_grid` bytes as the reference reads them: 2048 rows of
/// eight bytes, each row in the little-endian order of the stored word.
const IQ1S_GRID_FNV1A64: u64 = 0x6703_ed86_3501_ae2e;

/// The block scale the harness stitched out of the `scales` nibbles of the
/// structured block, and the scale it reports for the other two blocks.
const BLOCK_A_D_BITS: u16 = 0x3c00; // 1.0
/// `-0.181640625` = f16 `0xb1d0` widened; written as bits because clippy reads a
/// long decimal as excessive precision for an `f32`.
const BLOCK_B_D: f32 = f32::from_bits(0xbe3a_0000);
const BLOCK_C_D: f32 = 0.0;

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// The table bytes in the order the reference indexes them.
fn grid_bytes() -> Vec<u8> {
    IQ1S_GRID
        .iter()
        .flat_map(|word| word.to_le_bytes())
        .collect()
}

fn block(hex: &str) -> [u8; IQ1_M_BLOCK_BYTES] {
    assert_eq!(hex.len(), 2 * IQ1_M_BLOCK_BYTES, "packed block hex length");
    let mut raw = [0u8; IQ1_M_BLOCK_BYTES];
    for (slot, pair) in raw.iter_mut().zip(hex.as_bytes().chunks(2)) {
        *slot =
            u8::from_str_radix(std::str::from_utf8(pair).expect("ascii"), 16).expect("hex byte");
    }
    raw
}

fn bits(values: &[f32]) -> Vec<u32> {
    values.iter().map(|value| value.to_bits()).collect()
}

fn block_a() -> [u8; IQ1_M_BLOCK_BYTES] {
    block(BLOCK_A_HEX)
}

fn block_b() -> [u8; IQ1_M_BLOCK_BYTES] {
    block(BLOCK_B_HEX)
}

fn block_c() -> [u8; IQ1_M_BLOCK_BYTES] {
    block(BLOCK_C_HEX)
}

/// Assemble a block in the pinned order: `qs[32]`, `qh[16]`, `scales[8]`.
fn build(qs: [u8; 32], qh: [u8; 16], scales: [u8; 8]) -> Vec<u8> {
    let mut raw = Vec::with_capacity(IQ1_M_BLOCK_BYTES);
    raw.extend_from_slice(&qs);
    raw.extend_from_slice(&qh);
    raw.extend_from_slice(&scales);
    assert_eq!(raw.len(), IQ1_M_BLOCK_BYTES);
    raw
}

/// The four 16-bit `scales` words whose stitched nibbles spell `d_bits`, with
/// every 3-bit selector left at zero.
///
/// Inverse of the reference's
/// `(sc[0] >> 12) | ((sc[1] >> 8) & 0x00f0) | ((sc[2] >> 4) & 0x0f00) | (sc[3] & 0xf000)`.
fn scale_words(d_bits: u16) -> [u16; 4] {
    [
        (d_bits & 0x000f) << 12,
        (d_bits & 0x00f0) << 8,
        (d_bits & 0x0f00) << 4,
        d_bits & 0xf000,
    ]
}

fn scale_bytes(words: [u16; 4]) -> [u8; 8] {
    let mut out = [0u8; 8];
    for (index, word) in words.iter().enumerate() {
        out[2 * index..2 * index + 2].copy_from_slice(&word.to_le_bytes());
    }
    out
}

const BLOCK_A_HEX: &str = concat!(
    "0001020300010203000102030001020300010203000102030001020300010203",
    "00008888000088880000888800008888",
    "780cea085cc5ce31",
);

/// Reference output of `dequantize_row_iq1_m` for `BLOCK_A_HEX`.
const GOLDEN_A: [u32; QK_K] = [
    0xbf600000, 0xbf600000, 0xbf600000, 0xbf600000, 0xbf600000, 0xbf600000, 0xbf600000, 0xbf600000,
    0x3f900000, 0xbf600000, 0xbf600000, 0xbf600000, 0xbf600000, 0xbf600000, 0xbf600000, 0xbf600000,
    0x3ff00000, 0x3ff00000, 0xc1520000, 0xc1520000, 0xc1520000, 0xc1520000, 0xc1520000, 0xc1520000,
    0xc1520000, 0x41870000, 0xc1520000, 0xc1520000, 0xc1520000, 0xc1520000, 0xc1520000, 0xc1520000,
    0xc0580000, 0xc0580000, 0xc0580000, 0xc0580000, 0xc0580000, 0xc0580000, 0xc0580000, 0xc0580000,
    0x40280000, 0xc0580000, 0xc0580000, 0xc0580000, 0xc0580000, 0xc0580000, 0xc0580000, 0xc0580000,
    0xbfd00000, 0xbfd00000, 0xc16a0000, 0xc16a0000, 0xc16a0000, 0xc16a0000, 0xc16a0000, 0xc16a0000,
    0xc16a0000, 0x41360000, 0xc16a0000, 0xc16a0000, 0xc16a0000, 0xc16a0000, 0xc16a0000, 0xc16a0000,
    0xc08c0000, 0xc08c0000, 0xc08c0000, 0xc08c0000, 0xc08c0000, 0xc08c0000, 0xc08c0000, 0xc08c0000,
    0x40b40000, 0xc08c0000, 0xc08c0000, 0xc08c0000, 0xc08c0000, 0xc08c0000, 0xc08c0000, 0xc08c0000,
    0x3fb00000, 0x3fb00000, 0xc11a0000, 0xc11a0000, 0xc11a0000, 0xc11a0000, 0xc11a0000, 0xc11a0000,
    0xc11a0000, 0x41460000, 0xc11a0000, 0xc11a0000, 0xc11a0000, 0xc11a0000, 0xc11a0000, 0xc11a0000,
    0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000,
    0x40c40000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000,
    0xbf900000, 0xbf900000, 0xc1220000, 0xc1220000, 0xc1220000, 0xc1220000, 0xc1220000, 0xc1220000,
    0xc1220000, 0x40fc0000, 0xc1220000, 0xc1220000, 0xc1220000, 0xc1220000, 0xc1220000, 0xc1220000,
    0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000,
    0x41220000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000,
    0x3f600000, 0x3f600000, 0xc0c40000, 0xc0c40000, 0xc0c40000, 0xc0c40000, 0xc0c40000, 0xc0c40000,
    0xc0c40000, 0x40fc0000, 0xc0c40000, 0xc0c40000, 0xc0c40000, 0xc0c40000, 0xc0c40000, 0xc0c40000,
    0xc1460000, 0xc1460000, 0xc1460000, 0xc1460000, 0xc1460000, 0xc1460000, 0xc1460000, 0xc1460000,
    0x411a0000, 0xc1460000, 0xc1460000, 0xc1460000, 0xc1460000, 0xc1460000, 0xc1460000, 0xc1460000,
    0xbf200000, 0xbf200000, 0xc0b40000, 0xc0b40000, 0xc0b40000, 0xc0b40000, 0xc0b40000, 0xc0b40000,
    0xc0b40000, 0x408c0000, 0xc0b40000, 0xc0b40000, 0xc0b40000, 0xc0b40000, 0xc0b40000, 0xc0b40000,
    0xc1360000, 0xc1360000, 0xc1360000, 0xc1360000, 0xc1360000, 0xc1360000, 0xc1360000, 0xc1360000,
    0x416a0000, 0xc1360000, 0xc1360000, 0xc1360000, 0xc1360000, 0xc1360000, 0xc1360000, 0xc1360000,
    0x3ec00000, 0x3ec00000, 0xc0280000, 0xc0280000, 0xc0280000, 0xc0280000, 0xc0280000, 0xc0280000,
    0xc0280000, 0x40580000, 0xc0280000, 0xc0280000, 0xc0280000, 0xc0280000, 0xc0280000, 0xc0280000,
    0xc1870000, 0xc1870000, 0xc1870000, 0xc1870000, 0xc1870000, 0xc1870000, 0xc1870000, 0xc1870000,
    0x41520000, 0xc1870000, 0xc1870000, 0xc1870000, 0xc1870000, 0xc1870000, 0xc1870000, 0xc1870000,
    0xbe000000, 0xbe000000, 0xbf900000, 0xbf900000, 0xbf900000, 0xbf900000, 0xbf900000, 0xbf900000,
    0xbf900000, 0x3f600000, 0xbf900000, 0xbf900000, 0xbf900000, 0xbf900000, 0xbf900000, 0xbf900000,
];

const BLOCK_B_HEX: &str = concat!(
    "e7da5bdd5b26a25cae92db61b035643e497ca0f001c75e1f4bc00ad4957f96f8",
    "106026903f9f7eba41b82c67df8074d6",
    "550300d4e11d44b5",
);

/// Reference output of `dequantize_row_iq1_m` for `BLOCK_B_HEX`.
const GOLDEN_B: [u32; QK_K] = [
    0x3fdfc800, 0x3fdfc800, 0xbe7fc000, 0xbe7fc000, 0xbe7fc000, 0x3fdfc800, 0xbe7fc000, 0x3fdfc800,
    0x3fdfc800, 0xc00fdc00, 0xbe7fc000, 0xbe7fc000, 0xbe7fc000, 0x3fdfc800, 0xc00fdc00, 0x3fdfc800,
    0x3f4b7000, 0xbf82c800, 0xbde88000, 0x3f4b7000, 0xbde88000, 0xbde88000, 0x3f4b7000, 0x3f4b7000,
    0x3f4b7000, 0xbf82c800, 0x3f4b7000, 0xbf82c800, 0xbde88000, 0xbde88000, 0xbde88000, 0xbf82c800,
    0xbe7fc000, 0x3fdfc800, 0xbe7fc000, 0x3fdfc800, 0x3fdfc800, 0x3fdfc800, 0xbe7fc000, 0xc00fdc00,
    0xc00fdc00, 0xbe7fc000, 0xc00fdc00, 0xc00fdc00, 0xbe7fc000, 0xbe7fc000, 0xc00fdc00, 0x3fdfc800,
    0xbd8b8000, 0x3ef42000, 0x3ef42000, 0xbd8b8000, 0xbd8b8000, 0xbf1cf000, 0x3ef42000, 0x3ef42000,
    0x3f1cf000, 0xbef42000, 0x3d8b8000, 0x3f1cf000, 0xbef42000, 0x3d8b8000, 0x3d8b8000, 0x3f1cf000,
    0x3cba0000, 0xbe22c000, 0x3e514000, 0xbe22c000, 0x3cba0000, 0x3cba0000, 0xbe22c000, 0xbe22c000,
    0xbe514000, 0xbe514000, 0xbcba0000, 0xbcba0000, 0xbcba0000, 0x3e22c000, 0xbcba0000, 0xbcba0000,
    0xbe22c000, 0x3e514000, 0xbe22c000, 0xbe22c000, 0x3e514000, 0xbe22c000, 0xbe22c000, 0xbe22c000,
    0xbe22c000, 0x3e514000, 0x3e514000, 0x3cba0000, 0xbe22c000, 0x3cba0000, 0x3cba0000, 0x3e514000,
    0xbe22c000, 0x3e514000, 0xbe22c000, 0x3cba0000, 0x3e514000, 0x3cba0000, 0x3cba0000, 0xbe22c000,
    0xbe514000, 0x3e22c000, 0xbcba0000, 0xbe514000, 0xbcba0000, 0xbe514000, 0xbcba0000, 0xbe514000,
    0xbf4b7000, 0x3f82c800, 0xbf4b7000, 0x3f82c800, 0xbf4b7000, 0xbf4b7000, 0xbf4b7000, 0x3f82c800,
    0x3de88000, 0xbf4b7000, 0x3de88000, 0x3de88000, 0x3de88000, 0xbf4b7000, 0x3f82c800, 0x3de88000,
    0xbd8b8000, 0xbd8b8000, 0x3ef42000, 0xbf1cf000, 0xbd8b8000, 0xbd8b8000, 0xbd8b8000, 0x3ef42000,
    0xbd8b8000, 0xbd8b8000, 0xbd8b8000, 0x3ef42000, 0xbd8b8000, 0xbf1cf000, 0xbd8b8000, 0xbd8b8000,
    0x3feb6800, 0x3e514000, 0xbfb71800, 0x3feb6800, 0x3e514000, 0xbfb71800, 0x3feb6800, 0x3feb6800,
    0x3e514000, 0x3e514000, 0x3e514000, 0x3feb6800, 0x3e514000, 0x3e514000, 0x3e514000, 0x3e514000,
    0x40442c00, 0x40442c00, 0x3eae6000, 0x3eae6000, 0x3eae6000, 0x3eae6000, 0x3eae6000, 0x3eae6000,
    0xbeae6000, 0xc0442c00, 0x40189400, 0xc0442c00, 0x40189400, 0xbeae6000, 0x40189400, 0xbeae6000,
    0x40043c00, 0xc02a0400, 0xc02a0400, 0xc02a0400, 0x40043c00, 0x40043c00, 0xc02a0400, 0xc02a0400,
    0xc02a0400, 0xc02a0400, 0xc02a0400, 0x40043c00, 0x40043c00, 0xc02a0400, 0x40043c00, 0xc02a0400,
    0x3feb6800, 0xbfb71800, 0x3feb6800, 0x3feb6800, 0x3feb6800, 0x3feb6800, 0xbfb71800, 0xbfb71800,
    0x3feb6800, 0x3e514000, 0x3e514000, 0xbfb71800, 0x3e514000, 0x3feb6800, 0x3feb6800, 0xbfb71800,
    0xbe514000, 0xbe514000, 0xbe514000, 0x3e22c000, 0x3e22c000, 0x3e22c000, 0x3e22c000, 0x3e22c000,
    0x3cba0000, 0xbe22c000, 0xbe22c000, 0x3cba0000, 0x3e514000, 0x3e514000, 0x3cba0000, 0x3e514000,
    0xbe7fc000, 0xc00fdc00, 0x3fdfc800, 0xc00fdc00, 0xbe7fc000, 0xc00fdc00, 0xbe7fc000, 0xbe7fc000,
    0xbe7fc000, 0xc00fdc00, 0xbe7fc000, 0xbe7fc000, 0xc00fdc00, 0x3fdfc800, 0xc00fdc00, 0xc00fdc00,
    0xbf82c800, 0x3f4b7000, 0xbde88000, 0xbde88000, 0xbf82c800, 0x3f4b7000, 0xbde88000, 0xbf82c800,
    0xbf4b7000, 0x3de88000, 0xbf4b7000, 0x3de88000, 0x3de88000, 0x3de88000, 0x3f82c800, 0xbf4b7000,
];

const BLOCK_C_HEX: &str = concat!(
    "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
    "00008888000088880000888800008888",
    "0000000000000000",
);

/// Reference output of `dequantize_row_iq1_m` for `BLOCK_C_HEX`.
const GOLDEN_C: [u32; QK_K] = [
    0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000,
    0x00000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000,
    0x00000000, 0x00000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000,
    0x80000000, 0x00000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000,
    0x00000000, 0x00000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000,
    0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000,
    0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000,
    0x80000000, 0x80000000, 0x00000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000,
    0x00000000, 0x80000000, 0x00000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000,
    0x80000000, 0x00000000, 0x00000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000,
    0x00000000, 0x00000000, 0x00000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000,
    0x00000000, 0x00000000, 0x80000000, 0x00000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000,
    0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000,
    0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000,
    0x00000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000,
    0x80000000, 0x80000000, 0x00000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000,
    0x80000000, 0x80000000, 0x80000000, 0x00000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000,
    0x00000000, 0x80000000, 0x80000000, 0x00000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000,
    0x80000000, 0x00000000, 0x80000000, 0x00000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000,
    0x00000000, 0x00000000, 0x80000000, 0x00000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000,
    0x80000000, 0x80000000, 0x80000000, 0x00000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000,
    0x80000000, 0x80000000, 0x00000000, 0x00000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000,
    0x00000000, 0x80000000, 0x00000000, 0x00000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000,
    0x80000000, 0x00000000, 0x00000000, 0x00000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000,
    0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000,
    0x80000000, 0x00000000, 0x80000000, 0x80000000, 0x00000000, 0x80000000, 0x80000000, 0x80000000,
    0x00000000, 0x00000000, 0x80000000, 0x80000000, 0x00000000, 0x80000000, 0x80000000, 0x80000000,
    0x00000000, 0x80000000, 0x00000000, 0x80000000, 0x00000000, 0x80000000, 0x80000000, 0x80000000,
    0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000,
    0x00000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000,
    0x80000000, 0x00000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000,
    0x00000000, 0x00000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000,
];

/// IQ1_M is the one IQ codec with no scale prologue: the harness reports a
/// 56-byte block split `qs[32]`, `qh[16]`, `scales[8]`, six bytes longer than
/// IQ1_S's 50 bytes and with `qs` at offset 0. A decoder that assumed a two-byte
/// `d` prologue would shift every field, so the offsets are pinned from both
/// ends: `qs[0]` alone must move the first group, and `scales[7]` alone must move
/// the block scale.
#[test]
fn block_geometry_matches_the_pinned_layout() {
    assert_eq!(QK_K / 8 + QK_K / 16 + QK_K / 32, 56, "32 + 16 + 8 bytes");
    assert_eq!(
        IQ1_M_BLOCK_BYTES, 56,
        "sizeof(block_iq1_m) from the harness"
    );
    assert_eq!(IQ1_S_BLOCK_BYTES, 50, "IQ1_S keeps its 2-byte prologue");
    assert_ne!(
        IQ1_M_BLOCK_BYTES, IQ1_S_BLOCK_BYTES,
        "IQ1_M must not be read as an IQ1_S-shaped block"
    );

    // `qs[0]` is the low byte of sub-block 0's first grid index.
    let base = build(
        [0u8; 32],
        [0u8; 16],
        scale_bytes(scale_words(BLOCK_A_D_BITS)),
    );
    let mut moved = base.clone();
    moved[0] = 0x05;
    let base_values = decode_iq1_m(&base).expect("IQ1_M block must decode");
    let moved_values = decode_iq1_m(&moved).expect("IQ1_M block must decode");
    assert_ne!(
        bits(&base_values[..8]),
        bits(&moved_values[..8]),
        "qs[0] must select the first group's row"
    );
    assert_eq!(
        bits(&base_values[8..]),
        bits(&moved_values[8..]),
        "qs[0] must not move any other group"
    );

    // `scales[7]` is the high nibble of the fourth scale word: it carries d bits
    // 12..15 and no selector bits, so raising it to `0x4` turns the stitched block
    // scale into f16 `0x4c00` = 16.0 and scales the all-row-0 block by sixteen.
    let mut rescale = base.clone();
    rescale[IQ1_M_BLOCK_BYTES - 1] = 0x40;
    let rescale_values = decode_iq1_m(&rescale).expect("IQ1_M block must decode");
    assert_eq!(
        iq1_m_groups(&base).expect("split").d.to_bits(),
        1.0f32.to_bits(),
        "the structured nibbles stitch 1.0"
    );
    assert_eq!(
        iq1_m_groups(&rescale).expect("split").d.to_bits(),
        16.0f32.to_bits(),
        "scales[7] carries d bits 12..15"
    );
    assert_eq!(
        bits(&base_values),
        vec![(-0.875f32).to_bits(); QK_K],
        "1 * (row 0 + delta)"
    );
    assert_eq!(
        bits(&rescale_values),
        vec![(-14.0f32).to_bits(); QK_K],
        "16 * -0.875"
    );
}

/// Block A walks both 3-bit scales and the delta sign with the four low grid
/// rows: `dl1 = 2*ib + 1` for rows 0,1, `dl2 = 2*(7-ib) + 1` for rows 2,3, delta
/// positive on even sub-blocks, block scale stitched to `1.0`. Its arithmetic is
/// therefore hand-derivable twice over: from the literals below and from the row
/// patterns alone.
#[test]
fn structured_block_follows_the_reference_arithmetic() {
    let decoded = decode_iq1_m(&block_a()).expect("IQ1_M block must decode");
    assert_eq!(decoded.len(), QK_K, "value count");
    assert_eq!(
        iq1_m_groups(&block_a()).expect("split").d.to_bits(),
        1.0f32.to_bits(),
        "stitched block scale is 1.0"
    );

    // Sub-block 0: dl1 = 1, dl2 = 15, delta +0.125.
    assert_eq!(&decoded[0..8], &[-0.875; 8], "row 0, dl1");
    assert_eq!(
        &decoded[8..16],
        &[
            1.125, -0.875, -0.875, -0.875, -0.875, -0.875, -0.875, -0.875
        ],
        "row 1, dl1"
    );
    assert_eq!(
        &decoded[16..24],
        &[
            1.875, 1.875, -13.125, -13.125, -13.125, -13.125, -13.125, -13.125
        ],
        "row 2, dl2 = 15"
    );
    assert_eq!(
        &decoded[24..32],
        &[
            -13.125, 16.875, -13.125, -13.125, -13.125, -13.125, -13.125, -13.125
        ],
        "row 3, dl2 = 15"
    );

    // Sub-block 1: dl1 = 3, dl2 = 13, delta -0.125.
    assert_eq!(&decoded[32..40], &[-3.375; 8], "row 0, dl1, delta -");
    assert_eq!(
        &decoded[40..48],
        &[
            2.625, -3.375, -3.375, -3.375, -3.375, -3.375, -3.375, -3.375
        ],
        "row 1, dl1, delta -"
    );
    assert_eq!(
        &decoded[48..56],
        &[
            -1.625, -1.625, -14.625, -14.625, -14.625, -14.625, -14.625, -14.625
        ],
        "row 2, dl2 = 13, delta -"
    );
    assert_eq!(
        &decoded[56..64],
        &[
            -14.625, 11.375, -14.625, -14.625, -14.625, -14.625, -14.625, -14.625
        ],
        "row 3, dl2 = 13, delta -"
    );

    // The same claim without the literals: every sub-block is
    // `dl * (grid[j] + delta)` with `dl = dl1` on rows 0,1 and `dl = dl2` on rows
    // 2,3, over the same four rows.
    const ROWS: [[i8; 8]; 4] = [
        [-1, -1, -1, -1, -1, -1, -1, -1],
        [1, -1, -1, -1, -1, -1, -1, -1],
        [0, 0, -1, -1, -1, -1, -1, -1],
        [-1, 1, -1, -1, -1, -1, -1, -1],
    ];
    for ib in 0..8 {
        let dl1 = (2 * ib + 1) as f32;
        let dl2 = (2 * (7 - ib) + 1) as f32;
        let delta = if ib % 2 == 1 { -IQ1S_DELTA } else { IQ1S_DELTA };
        for (l, row) in ROWS.iter().enumerate() {
            let dl = if l < 2 { dl1 } else { dl2 };
            for (j, &magnitude) in row.iter().enumerate() {
                let expected = dl * (f32::from(magnitude) + delta);
                let at = 32 * ib + 8 * l + j;
                assert_eq!(
                    decoded[at].to_bits(),
                    expected.to_bits(),
                    "sub-block {ib}, row {l}, element {j}"
                );
            }
        }
    }
}

#[path = "iq1_m_decoder/decoding.rs"]
mod decoding;
