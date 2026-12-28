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
        for l in 0..4 {
            let dl = if l < 2 { dl1 } else { dl2 };
            for (j, &magnitude) in ROWS[l].iter().enumerate() {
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

#[test]
fn decode_reproduces_the_reference_bits_exactly() {
    for (name, raw, golden) in [
        ("A structured", block_a(), GOLDEN_A),
        ("B full range", block_b(), GOLDEN_B),
        ("C zero scale", block_c(), GOLDEN_C),
    ] {
        let decoded = decode_iq1_m(&raw).expect("IQ1_M block must decode");
        assert_eq!(decoded.len(), QK_K, "{name}: value count");
        assert_eq!(bits(&decoded), golden.to_vec(), "{name}: decoded bits");
    }
    // The harness stitched the same block scales out of the same `scales` bytes,
    // which is what `iq1_m_groups` reports as `Iq1M::d`.
    for (name, raw, d) in [
        ("A", block_a(), 1.0f32),
        ("B", block_b(), BLOCK_B_D),
        ("C", block_c(), BLOCK_C_D),
    ] {
        let split = iq1_m_groups(&raw).expect("IQ1_M block must split");
        assert_eq!(
            split.d.to_bits(),
            d.to_bits(),
            "{name}: stitched block scale"
        );
    }
}

/// With `d = 0` the group scale is zero and only the sign of `grid[j] + delta`
/// survives, so the reference's `dl * (grid[j] + delta)` yields `-0.0` where that
/// sum is negative and `+0.0` where it is positive. Folding the delta into a
/// pre-scaled value would collapse both to `+0.0`.
#[test]
fn zero_block_scale_keeps_the_reference_signed_zeros() {
    let decoded = decode_iq1_m(&block_c()).expect("IQ1_M block must decode");
    let bits = bits(&decoded);
    assert!(
        bits.iter().all(|&b| b == 0x0000_0000 || b == 0x8000_0000),
        "only signed zeros"
    );
    assert!(bits.contains(&0x0000_0000), "+0.0 present");
    assert!(bits.contains(&0x8000_0000), "-0.0 present");
}

/// The block scale is not a stored half: it is stitched from the four high
/// nibbles of `scales[0..8]`, and every other bit of those bytes is a 3-bit
/// selector. Each case below keeps the selectors at zero, so `dl1 = dl2 = d` and
/// all 256 values must be exactly `d * (grid[0][j] + delta)` — including a
/// subnormal `d`, where a pre-scaled implementation would flush to zero.
#[test]
fn the_block_scale_is_stitched_from_four_scale_nibbles() {
    // Grid row 0 is all -1 and the delta is positive, so every value is
    // `d * -0.875`.
    for (d_bits, d) in [
        (0x3c00u16, 1.0f32),
        (0x3800, 0.5),
        // f16 0x3555 is (1 + 341/1024) / 4, exactly representable in f32; the
        // bits avoid clippy's excessive-precision lint on the decimal form.
        (0x3555, f32::from_bits(0x3eaa_a000)),
        (0x7bff, 65504.0),
        (0x0001, 5.960_464_5e-8), // 2^-24, the smallest subnormal half
    ] {
        let raw = build([0u8; 32], [0u8; 16], scale_bytes(scale_words(d_bits)));
        let split = iq1_m_groups(&raw).expect("IQ1_M block must split");
        assert_eq!(
            split.d.to_bits(),
            d.to_bits(),
            "stitched d for {d_bits:#06x}"
        );
        let decoded = decode_iq1_m(&raw).expect("IQ1_M block must decode");
        let expected = d * -0.875;
        assert_eq!(bits(&decoded), vec![expected.to_bits(); QK_K], "d = {d}");
    }

    // The first two bytes are `qs[0]` and `qs[1]`, not a scale: this block stores
    // zeros there yet decodes to non-zero values because the scale comes from the
    // tail of the block.
    let raw = build([0u8; 32], [0u8; 16], scale_bytes(scale_words(0x3c00)));
    let prologue = u16::from_le_bytes([raw[0], raw[1]]);
    assert_eq!(
        prologue, 0x0000,
        "bytes 0..2 are codes, so they read as 0.0"
    );
    let decoded = decode_iq1_m(&raw).expect("IQ1_M block must decode");
    assert_eq!(
        decoded[0].to_bits(),
        (-0.875f32).to_bits(),
        "a two-byte prologue reader would have produced 0.0 here"
    );
}

/// One 16-bit scale word carries four 3-bit scales in one sub-block pair: bits
/// 0..2 scale the even sub-block's rows 0,1, bits 3..5 its rows 2,3, bits 6..8
/// the odd sub-block's rows 0,1 and bits 9..11 its rows 2,3. Each of the sixteen
/// fields is exercised alone.
#[test]
fn each_three_bit_field_scales_its_own_rows() {
    // Row 0 is all -1, so with `d = 1` a selector of 0 gives -0.875 everywhere
    // and a selector of 7 gives `15 * -0.875 = -13.125`.
    let selectors: [(usize, usize); 16] = {
        let mut out = [(0usize, 0usize); 16];
        for (index, slot) in out.iter_mut().enumerate() {
            *slot = (index / 4, index % 4);
        }
        out
    };
    for (word, field) in selectors {
        let mut words = scale_words(BLOCK_A_D_BITS);
        words[word] |= 7 << (3 * field);
        let raw = build([0u8; 32], [0u8; 16], scale_bytes(words));
        let decoded = decode_iq1_m(&raw).expect("IQ1_M block must decode");
        let ib = 2 * word + usize::from(field >= 2);
        let rows = if field % 2 == 0 { 0..2 } else { 2..4 };
        for sub in 0..8 {
            for l in 0..4 {
                let scaled = sub == ib && rows.contains(&l);
                let expected = if scaled { -13.125f32 } else { -0.875 };
                for j in 0..8 {
                    let at = 32 * sub + 8 * l + j;
                    assert_eq!(
                        decoded[at].to_bits(),
                        expected.to_bits(),
                        "word {word}, field {field}, sub-block {sub}, row {l}, element {j}"
                    );
                }
            }
        }
    }
}

/// The row index is `qs[4*ib + l]` in the low eight bits plus three high bits
/// from the sub-block's two `qh` bytes: `(qh[2*ib] << 8) & 0x700` and
/// `(qh[2*ib] << 4) & 0x700` for rows 0 and 1, the same two shifts of `qh[2*ib+1]`
/// for rows 2 and 3.
#[test]
fn the_row_index_uses_two_qh_bytes_with_separate_masks() {
    let mut qs = [0u8; 32];
    let mut qh = [0u8; 16];
    for ib in 0..8 {
        for l in 0..4 {
            qs[4 * ib + l] = (17 * ib + 5 * l) as u8;
        }
        let (a, b, c, d) = ((ib) % 8, (ib + 1) % 8, (ib + 2) % 8, (ib + 3) % 8);
        qh[2 * ib] = (a as u8) | ((b as u8) << 4);
        qh[2 * ib + 1] = (c as u8) | ((d as u8) << 4);
    }
    let raw = build(qs, qh, scale_bytes(scale_words(BLOCK_A_D_BITS)));
    let decoded = decode_iq1_m(&raw).expect("IQ1_M block must decode");
    for ib in 0..8 {
        let idx = [
            usize::from(qs[4 * ib]) | ((usize::from(qh[2 * ib]) << 8) & 0x700),
            usize::from(qs[4 * ib + 1]) | ((usize::from(qh[2 * ib]) << 4) & 0x700),
            usize::from(qs[4 * ib + 2]) | ((usize::from(qh[2 * ib + 1]) << 8) & 0x700),
            usize::from(qs[4 * ib + 3]) | ((usize::from(qh[2 * ib + 1]) << 4) & 0x700),
        ];
        for (l, &index) in idx.iter().enumerate() {
            assert!(index < NGRID_IQ1S, "index stays inside the table");
            let row = IQ1S_GRID[index].to_le_bytes();
            for (j, &magnitude) in row.iter().enumerate() {
                let expected = f32::from(magnitude as i8) + IQ1S_DELTA;
                let at = 32 * ib + 8 * l + j;
                assert_eq!(
                    decoded[at].to_bits(),
                    expected.to_bits(),
                    "sub-block {ib}, row {l}, index {index}, element {j}"
                );
            }
        }
    }
}

/// The delta sign is bit 3 (rows 0 and 2) and bit 7 (rows 1 and 3) of the same
/// `qh` bytes whose bits 0..2 and 4..6 hold index bits, so a sign bit must flip
/// only its own row and must not touch the index.
#[test]
fn the_delta_sign_bits_are_3_and_7_of_the_two_qh_bytes() {
    let mut qh = [0u8; 16];
    // 0x08 -> row 0 negative, 0x80 -> row 1 negative, 0x88 -> both.
    qh[0] = 0x08;
    qh[1] = 0x00;
    qh[2] = 0x80;
    qh[3] = 0x00;
    qh[4] = 0x00;
    qh[5] = 0x08;
    qh[6] = 0x00;
    qh[7] = 0x80;
    qh[8] = 0x88;
    qh[9] = 0x88;
    let raw = build([0u8; 32], qh, scale_bytes(scale_words(BLOCK_A_D_BITS)));
    let decoded = decode_iq1_m(&raw).expect("IQ1_M block must decode");
    let negative = (-1.125f32).to_bits();
    let positive = (-0.875f32).to_bits();
    let expected = [
        // !l0 l1 l2 l3
        [negative, positive, positive, positive], // ib 0: bit 3 of qh[0]
        [positive, negative, positive, positive], // ib 1: bit 7 of qh[2]
        [positive, positive, negative, positive], // ib 2: bit 3 of qh[5]
        [positive, positive, positive, negative], // ib 3: bit 7 of qh[7]
        [negative, negative, negative, negative], // ib 4: 0x88 on both bytes
        [positive, positive, positive, positive],
        [positive, positive, positive, positive],
        [positive, positive, positive, positive],
    ];
    for (ib, row_bits) in expected.iter().enumerate() {
        for (l, &bits) in row_bits.iter().enumerate() {
            for j in 0..8 {
                assert_eq!(
                    decoded[32 * ib + 8 * l + j].to_bits(),
                    bits,
                    "sub-block {ib}, row {l}, element {j}"
                );
            }
        }
    }
    // The sign bits are not index bits: every group above still reads row 0.
    let groups = iq1_m_groups(&raw).expect("IQ1_M block must split");
    assert!(groups.groups.iter().all(|group| group.grid == 0));
}

/// The item-21 structural split and the full reader must describe the same block:
/// rebuilding values from `iq1_m_groups` (grid row, delta sign bit, per-group
/// scale, stitched block scale) has to reproduce the decoder bit for bit.
#[test]
fn the_item_21_group_split_agrees_with_the_decoder() {
    for raw in [block_a(), block_b(), block_c()] {
        let decoded = decode_iq1_m(&raw).expect("IQ1_M block must decode");
        let split = iq1_m_groups(&raw).expect("IQ1_M block must split");
        let mut rebuilt = Vec::with_capacity(QK_K);
        for group in &split.groups {
            assert!(usize::from(group.grid) < NGRID_IQ1S, "grid index in range");
            let delta = if group.code != 0 {
                -IQ1S_DELTA
            } else {
                IQ1S_DELTA
            };
            for &magnitude in IQ1S_GRID[usize::from(group.grid)].to_le_bytes().iter() {
                rebuilt.push(group.scale * (f32::from(magnitude as i8) + delta));
            }
        }
        assert_eq!(rebuilt.len(), QK_K, "group count times eight");
        assert_eq!(
            bits(&rebuilt),
            bits(&decoded),
            "split and reader must agree"
        );
    }
}

/// The decoder takes `&[u8]`: the packed block is neither consumed nor widened,
/// and repeated decodes agree with the reference bits.
#[test]
fn packed_bytes_are_not_mutated_and_decoding_is_repeatable() {
    let raw = block_b();
    let before = raw;
    let first = decode_iq1_m(&raw).expect("IQ1_M block must decode");
    let second = decode_iq1_m(&raw).expect("IQ1_M block must decode again");
    assert_eq!(raw, before, "packed block must be untouched");
    assert_eq!(bits(&first), bits(&second), "repeat decode must match");
    assert_eq!(
        bits(&first),
        GOLDEN_B.to_vec(),
        "repeat decode must match the reference"
    );
}

/// A row is a whole number of packed blocks: the decoded row is the plain
/// concatenation of its blocks, in order.
#[test]
fn a_two_block_row_decodes_block_by_block() {
    let (a, b) = (block_a(), block_b());
    let mut row = Vec::with_capacity(2 * IQ1_M_BLOCK_BYTES);
    row.extend_from_slice(&a);
    row.extend_from_slice(&b);
    let mut decoded = Vec::new();
    for packed in row.chunks_exact(IQ1_M_BLOCK_BYTES) {
        decoded.extend(decode_iq1_m(packed).expect("row block"));
    }
    assert_eq!(decoded.len(), 2 * QK_K);
    assert_eq!(bits(&decoded[..QK_K]), GOLDEN_A.to_vec(), "first 256");
    assert_eq!(bits(&decoded[QK_K..]), GOLDEN_B.to_vec(), "second 256");
}

/// A short or long block is refused rather than decoded as if it were an IQ1_M
/// super-block, and an IQ1_S-sized block (50 bytes) is refused too: the two
/// layouts differ by exactly the scale prologue.
#[test]
fn block_length_is_enforced() {
    let raw = block_a();
    assert!(
        decode_iq1_m(&raw[..IQ1_M_BLOCK_BYTES - 1]).is_err(),
        "short block"
    );
    assert!(
        decode_iq1_m(&raw[..IQ1_S_BLOCK_BYTES]).is_err(),
        "an IQ1_S-shaped block must not decode as IQ1_M"
    );
    let mut long = raw.to_vec();
    long.push(0);
    assert!(decode_iq1_m(&long).is_err(), "long block");
}

/// The table is shared with IQ1_S, so it is checked here as well: the whole grid,
/// not a sample, since a mistyped row would otherwise only show up on a block
/// that happens to select it.
#[test]
fn the_shared_grid_matches_the_pinned_reference() {
    let bytes = grid_bytes();
    assert_eq!(IQ1S_GRID.len(), NGRID_IQ1S, "row count");
    assert_eq!(bytes.len(), 16384, "2048 rows of eight bytes");
    assert_eq!(
        fnv1a64(&bytes),
        IQ1S_GRID_FNV1A64,
        "grid bytes must match the compiled reference table"
    );
    assert!(
        bytes.iter().all(|&byte| matches!(byte as i8, -1..=1)),
        "the reference grid is ternary"
    );
}
