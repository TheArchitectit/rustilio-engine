// completion audit wiring (2027-01-01): requirements this file proves.
// spec: recover-packed-dense-05
//   recover-packed-dense-05 - IQ and K-quant replay preserves tables and scales

//! Queue item 33b — IQ1_S scalar decoder against independent GGML values.
//!
//! The three blocks below and every expected `f32` bit pattern were produced by
//! calling `dequantize_row_iq1_s` from the pinned GGML source (`llama.cpp`
//! `b10488-11-g1deefcca3`: `ggml/src/ggml-quants.c:2650`) in a throwaway C
//! harness, not by this crate. The 16 KiB `iq1s_grid` the decoder reads is pinned
//! the same way: its 16384 bytes are hashed (FNV-1a 64) by the C harness from the
//! `ggml-common.h` data it compiled, and the in-tree copy must hash the same.
//!
//! No model file, no device, no weight download, no `.devgate/` scanner.

use rustilio_engine::quant_codecs::{
    IQ1_S_BLOCK_BYTES, IQ1S_DELTA, IQ1S_GRID, NGRID_IQ1S, QK_K, decode_iq1_s, iq1_s_groups,
};

/// FNV-1a 64 of the `iq1s_grid` bytes as the reference reads them: 2048 rows of
/// eight bytes, each row in the little-endian order of the stored word.
const IQ1S_GRID_FNV1A64: u64 = 0x6703_ed86_3501_ae2e;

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

fn block(hex: &str) -> [u8; IQ1_S_BLOCK_BYTES] {
    assert_eq!(hex.len(), 2 * IQ1_S_BLOCK_BYTES, "packed block hex length");
    let mut raw = [0u8; IQ1_S_BLOCK_BYTES];
    for (slot, pair) in raw.iter_mut().zip(hex.as_bytes().chunks(2)) {
        *slot =
            u8::from_str_radix(std::str::from_utf8(pair).expect("ascii"), 16).expect("hex byte");
    }
    raw
}

fn bits(values: &[f32]) -> Vec<u32> {
    values.iter().map(|value| value.to_bits()).collect()
}

fn block_a() -> [u8; IQ1_S_BLOCK_BYTES] {
    block(BLOCK_A_HEX)
}

fn block_b() -> [u8; IQ1_S_BLOCK_BYTES] {
    block(BLOCK_B_HEX)
}

fn block_c() -> [u8; IQ1_S_BLOCK_BYTES] {
    block(BLOCK_C_HEX)
}

const BLOCK_A_HEX: &str = concat!(
    "003c000102030001020300010203000102030001020300010203000102030001",
    "020300000090002000b0004000d0006000f0",
);

/// Reference output of `dequantize_row_iq1_s` for `BLOCK_A_HEX`.
const GOLDEN_A: [u32; QK_K] = [
    0xbf600000, 0xbf600000, 0xbf600000, 0xbf600000, 0xbf600000, 0xbf600000, 0xbf600000, 0xbf600000,
    0x3f900000, 0xbf600000, 0xbf600000, 0xbf600000, 0xbf600000, 0xbf600000, 0xbf600000, 0xbf600000,
    0x3e000000, 0x3e000000, 0xbf600000, 0xbf600000, 0xbf600000, 0xbf600000, 0xbf600000, 0xbf600000,
    0xbf600000, 0x3f900000, 0xbf600000, 0xbf600000, 0xbf600000, 0xbf600000, 0xbf600000, 0xbf600000,
    0xc0580000, 0xc0580000, 0xc0580000, 0xc0580000, 0xc0580000, 0xc0580000, 0xc0580000, 0xc0580000,
    0x40280000, 0xc0580000, 0xc0580000, 0xc0580000, 0xc0580000, 0xc0580000, 0xc0580000, 0xc0580000,
    0xbec00000, 0xbec00000, 0xc0580000, 0xc0580000, 0xc0580000, 0xc0580000, 0xc0580000, 0xc0580000,
    0xc0580000, 0x40280000, 0xc0580000, 0xc0580000, 0xc0580000, 0xc0580000, 0xc0580000, 0xc0580000,
    0xc08c0000, 0xc08c0000, 0xc08c0000, 0xc08c0000, 0xc08c0000, 0xc08c0000, 0xc08c0000, 0xc08c0000,
    0x40b40000, 0xc08c0000, 0xc08c0000, 0xc08c0000, 0xc08c0000, 0xc08c0000, 0xc08c0000, 0xc08c0000,
    0x3f200000, 0x3f200000, 0xc08c0000, 0xc08c0000, 0xc08c0000, 0xc08c0000, 0xc08c0000, 0xc08c0000,
    0xc08c0000, 0x40b40000, 0xc08c0000, 0xc08c0000, 0xc08c0000, 0xc08c0000, 0xc08c0000, 0xc08c0000,
    0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000,
    0x40c40000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000,
    0xbf600000, 0xbf600000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000,
    0xc0fc0000, 0x40c40000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000,
    0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000,
    0x41220000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000,
    0x3f900000, 0x3f900000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000,
    0xc0fc0000, 0x41220000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000, 0xc0fc0000,
    0xc1460000, 0xc1460000, 0xc1460000, 0xc1460000, 0xc1460000, 0xc1460000, 0xc1460000, 0xc1460000,
    0x411a0000, 0xc1460000, 0xc1460000, 0xc1460000, 0xc1460000, 0xc1460000, 0xc1460000, 0xc1460000,
    0xbfb00000, 0xbfb00000, 0xc1460000, 0xc1460000, 0xc1460000, 0xc1460000, 0xc1460000, 0xc1460000,
    0xc1460000, 0x411a0000, 0xc1460000, 0xc1460000, 0xc1460000, 0xc1460000, 0xc1460000, 0xc1460000,
    0xc1360000, 0xc1360000, 0xc1360000, 0xc1360000, 0xc1360000, 0xc1360000, 0xc1360000, 0xc1360000,
    0x416a0000, 0xc1360000, 0xc1360000, 0xc1360000, 0xc1360000, 0xc1360000, 0xc1360000, 0xc1360000,
    0x3fd00000, 0x3fd00000, 0xc1360000, 0xc1360000, 0xc1360000, 0xc1360000, 0xc1360000, 0xc1360000,
    0xc1360000, 0x416a0000, 0xc1360000, 0xc1360000, 0xc1360000, 0xc1360000, 0xc1360000, 0xc1360000,
    0xc1870000, 0xc1870000, 0xc1870000, 0xc1870000, 0xc1870000, 0xc1870000, 0xc1870000, 0xc1870000,
    0x41520000, 0xc1870000, 0xc1870000, 0xc1870000, 0xc1870000, 0xc1870000, 0xc1870000, 0xc1870000,
    0xbff00000, 0xbff00000, 0xc1870000, 0xc1870000, 0xc1870000, 0xc1870000, 0xc1870000, 0xc1870000,
    0xc1870000, 0x41520000, 0xc1870000, 0xc1870000, 0xc1870000, 0xc1870000, 0xc1870000, 0xc1870000,
];

const BLOCK_B_HEX: &str = concat!(
    "bcd853d53f06ae0c82459913d5d414ea38b31f91abe2ba082e61e54fc130a066",
    "644f5eaf68a2ba28f425366e20b0d226ecb3",
);

/// Reference output of `dequantize_row_iq1_s` for `BLOCK_B_HEX`.
const GOLDEN_B: [u32; QK_K] = [
    0x44550c00, 0xc425b400, 0x44550c00, 0xc425b400, 0xc425b400, 0xc425b400, 0x44550c00, 0xc425b400,
    0xc425b400, 0x44550c00, 0xc425b400, 0x42bd6000, 0x44550c00, 0x42bd6000, 0x42bd6000, 0x42bd6000,
    0x44550c00, 0x44550c00, 0x44550c00, 0x42bd6000, 0xc425b400, 0x42bd6000, 0xc425b400, 0x42bd6000,
    0x42bd6000, 0x42bd6000, 0x44550c00, 0x44550c00, 0x44550c00, 0xc425b400, 0x42bd6000, 0xc425b400,
    0x44550c00, 0x44550c00, 0x44550c00, 0x44550c00, 0xc425b400, 0xc425b400, 0x44550c00, 0x44550c00,
    0x44550c00, 0x44550c00, 0x42bd6000, 0xc425b400, 0x44550c00, 0x42bd6000, 0xc425b400, 0x42bd6000,
    0x44550c00, 0x44550c00, 0xc425b400, 0x42bd6000, 0x44550c00, 0xc425b400, 0x42bd6000, 0x44550c00,
    0x42bd6000, 0xc425b400, 0xc425b400, 0x42bd6000, 0x42bd6000, 0x42bd6000, 0x42bd6000, 0x44550c00,
    0xc2bd6000, 0xc4550c00, 0xc2bd6000, 0xc2bd6000, 0xc2bd6000, 0x4425b400, 0x4425b400, 0xc2bd6000,
    0xc2bd6000, 0xc2bd6000, 0x4425b400, 0xc4550c00, 0x4425b400, 0xc4550c00, 0xc2bd6000, 0xc4550c00,
    0xc4550c00, 0xc2bd6000, 0xc2bd6000, 0x4425b400, 0xc2bd6000, 0xc2bd6000, 0x4425b400, 0xc2bd6000,
    0xc2bd6000, 0xc4550c00, 0xc4550c00, 0x4425b400, 0xc2bd6000, 0x4425b400, 0xc4550c00, 0xc2bd6000,
    0xc2bd6000, 0xc2bd6000, 0x4425b400, 0xc4550c00, 0xc2bd6000, 0xc2bd6000, 0xc2bd6000, 0xc2bd6000,
    0xc2bd6000, 0x4425b400, 0x4425b400, 0x4425b400, 0xc4550c00, 0xc2bd6000, 0xc2bd6000, 0xc4550c00,
    0xc2bd6000, 0x4425b400, 0xc4550c00, 0xc4550c00, 0xc2bd6000, 0xc4550c00, 0xc2bd6000, 0xc4550c00,
    0x4425b400, 0xc2bd6000, 0xc2bd6000, 0xc4550c00, 0xc4550c00, 0x4425b400, 0x4425b400, 0xc2bd6000,
    0xc50a7b00, 0xc50a7b00, 0xc50a7b00, 0x44d76a00, 0x44d76a00, 0xc50a7b00, 0x44d76a00, 0xc50a7b00,
    0xc3763000, 0xc3763000, 0xc50a7b00, 0x44d76a00, 0xc50a7b00, 0x44d76a00, 0xc3763000, 0xc50a7b00,
    0xc50a7b00, 0xc3763000, 0xc3763000, 0xc50a7b00, 0xc3763000, 0xc50a7b00, 0x44d76a00, 0x44d76a00,
    0xc3763000, 0xc3763000, 0xc50a7b00, 0x44d76a00, 0xc3763000, 0xc50a7b00, 0xc50a7b00, 0xc50a7b00,
    0x43049000, 0x44952200, 0xc467fc00, 0x43049000, 0xc467fc00, 0xc467fc00, 0x44952200, 0x44952200,
    0x43049000, 0xc467fc00, 0x43049000, 0x43049000, 0x43049000, 0x43049000, 0x43049000, 0x43049000,
    0xc467fc00, 0x43049000, 0x43049000, 0xc467fc00, 0x43049000, 0x44952200, 0x44952200, 0x44952200,
    0x44952200, 0x44952200, 0x43049000, 0x43049000, 0x43049000, 0x43049000, 0x44952200, 0x44952200,
    0xc2bd6000, 0xc4550c00, 0xc2bd6000, 0xc2bd6000, 0xc2bd6000, 0xc2bd6000, 0x4425b400, 0xc2bd6000,
    0xc2bd6000, 0xc4550c00, 0xc2bd6000, 0x4425b400, 0xc2bd6000, 0xc4550c00, 0xc4550c00, 0x4425b400,
    0xc2bd6000, 0xc4550c00, 0xc2bd6000, 0x4425b400, 0x4425b400, 0xc2bd6000, 0xc2bd6000, 0xc2bd6000,
    0x4425b400, 0xc2bd6000, 0xc2bd6000, 0x4425b400, 0xc2bd6000, 0xc4550c00, 0x4425b400, 0xc2bd6000,
    0xc467fc00, 0xc467fc00, 0x43049000, 0x44952200, 0xc467fc00, 0xc467fc00, 0x43049000, 0x43049000,
    0x44952200, 0x43049000, 0x44952200, 0x44952200, 0x43049000, 0xc467fc00, 0xc467fc00, 0x43049000,
    0xc467fc00, 0x43049000, 0x43049000, 0x44952200, 0x43049000, 0x44952200, 0xc467fc00, 0xc467fc00,
    0x43049000, 0x43049000, 0x43049000, 0xc467fc00, 0x43049000, 0x43049000, 0x43049000, 0x44952200,
];

const BLOCK_C_HEX: &str = concat!(
    "0000000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d",
    "1e1f00000080000000800000008000000080",
);

/// Reference output of `dequantize_row_iq1_s` for `BLOCK_C_HEX`.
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

/// The whole grid, not a sample: a mistyped row would otherwise only show up on a
/// block that happens to select it. The four rows quoted from the header head are
/// also checked literally, and every row must be ternary (the reference grid holds
/// only `-1`, `0` and `+1`).
#[test]
fn grid_table_bytes_match_the_pinned_reference() {
    assert_eq!(NGRID_IQ1S, 2048, "NGRID_IQ1S from ggml-common.h:1131");
    assert_eq!(IQ1S_GRID.len(), NGRID_IQ1S, "row count");
    let bytes = grid_bytes();
    assert_eq!(bytes.len(), 16384, "2048 rows of eight bytes");
    assert_eq!(
        fnv1a64(&bytes),
        IQ1S_GRID_FNV1A64,
        "grid bytes must match the compiled reference table"
    );
    assert_eq!(IQ1S_GRID[0], 0xffff_ffff_ffff_ffff, "row 0 is all -1");
    assert_eq!(
        IQ1S_GRID[1], 0xffff_ffff_ffff_ff01,
        "row 1 is +1 then seven -1"
    );
    assert_eq!(IQ1S_GRID[2], 0xffff_ffff_ffff_0000, "row 2 is 0,0,-1x6");
    assert_eq!(IQ1S_GRID[3], 0xffff_ffff_ffff_01ff, "row 3 is -1,+1,-1x6");
    assert_eq!(IQ1S_GRID[2047], 0x0101_0101_0101_0101, "row 2047 is all +1");
    assert!(
        bytes.iter().all(|&byte| matches!(byte as i8, -1..=1)),
        "the reference grid is ternary"
    );
}

/// Block A walks the 3-bit scale field and the delta sign with the four low grid
/// rows, so its arithmetic is hand-derivable twice over: from the literals below
/// and from the row patterns alone.
#[test]
fn structured_block_follows_the_reference_arithmetic() {
    let decoded = decode_iq1_s(&block_a()).expect("IQ1_S block must decode");
    assert_eq!(decoded.len(), QK_K, "value count");

    // Sub-block 0: dl = 2*0 + 1 = 1, delta = +0.125.
    assert_eq!(&decoded[0..8], &[-0.875; 8], "row 0, delta +");
    assert_eq!(
        &decoded[8..16],
        &[
            1.125, -0.875, -0.875, -0.875, -0.875, -0.875, -0.875, -0.875
        ],
        "row 1 = +1 then -1 x7"
    );
    assert_eq!(
        &decoded[16..24],
        &[0.125, 0.125, -0.875, -0.875, -0.875, -0.875, -0.875, -0.875],
        "row 2 = 0,0 then -1 x6"
    );
    assert_eq!(
        &decoded[24..32],
        &[
            -0.875, 1.125, -0.875, -0.875, -0.875, -0.875, -0.875, -0.875
        ],
        "row 3 = -1,+1 then -1 x6"
    );

    // Sub-block 1: dl = 3, delta = -0.125.
    assert_eq!(&decoded[32..40], &[-3.375; 8], "row 0, delta -");
    assert_eq!(
        &decoded[40..48],
        &[
            2.625, -3.375, -3.375, -3.375, -3.375, -3.375, -3.375, -3.375
        ],
        "row 1, delta -"
    );
    assert_eq!(
        &decoded[48..56],
        &[
            -0.375, -0.375, -3.375, -3.375, -3.375, -3.375, -3.375, -3.375
        ],
        "row 2, delta -"
    );
    assert_eq!(
        &decoded[56..64],
        &[
            -3.375, 2.625, -3.375, -3.375, -3.375, -3.375, -3.375, -3.375
        ],
        "row 3, delta -"
    );

    // The same claim without the literals: every sub-block is
    // `dl * (grid[j] + delta)` with `dl = 2*sub + 1` and the delta sign
    // alternating, over the same four rows.
    const ROWS: [[i8; 8]; 4] = [
        [-1, -1, -1, -1, -1, -1, -1, -1],
        [1, -1, -1, -1, -1, -1, -1, -1],
        [0, 0, -1, -1, -1, -1, -1, -1],
        [-1, 1, -1, -1, -1, -1, -1, -1],
    ];
    for sub in 0..8 {
        let dl = (2 * sub + 1) as f32;
        let delta = if sub % 2 == 1 {
            -IQ1S_DELTA
        } else {
            IQ1S_DELTA
        };
        for (l, row) in ROWS.iter().enumerate() {
            for (j, &magnitude) in row.iter().enumerate() {
                let expected = dl * (f32::from(magnitude) + delta);
                let at = 32 * sub + 8 * l + j;
                assert_eq!(
                    decoded[at].to_bits(),
                    expected.to_bits(),
                    "sub-block {sub}, row {l}, element {j}"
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
        let decoded = decode_iq1_s(&raw).expect("IQ1_S block must decode");
        assert_eq!(decoded.len(), QK_K, "{name}: value count");
        assert_eq!(bits(&decoded), golden.to_vec(), "{name}: decoded bits");
    }
}

/// With `d = 0` the group scale is zero and only the sign of `grid[j] + delta`
/// survives, so the reference's `dl * (grid[j] + delta)` yields `-0.0` where that
/// sum is negative and `+0.0` where it is positive. Folding the delta into a
/// pre-scaled value would collapse both to `+0.0`.
#[test]
fn zero_block_scale_keeps_the_reference_signed_zeros() {
    let decoded = decode_iq1_s(&block_c()).expect("IQ1_S block must decode");
    let bits = bits(&decoded);
    assert!(
        bits.iter().all(|&b| b == 0x0000_0000 || b == 0x8000_0000),
        "only signed zeros"
    );
    assert!(bits.contains(&0x0000_0000), "+0.0 present");
    assert!(bits.contains(&0x8000_0000), "-0.0 present");
}

/// The row index is exactly `qs[l]` in the low eight bits plus bits `3l..3l+2` of
/// the sub-block's `qh` word in the next three, so the four groups of a sub-block
/// must read the four rows the construction names.
#[test]
fn the_row_index_is_the_low_byte_plus_three_qh_bits() {
    let mut raw = [0u8; IQ1_S_BLOCK_BYTES];
    raw[..2].copy_from_slice(&0x3c00u16.to_le_bytes()); // d = 1.0
    raw[2..34].fill(0xa5);
    let high = (1u16 << 0) | (2 << 3) | (3 << 6) | (4 << 9); // scale 0, delta +
    raw[34..36].copy_from_slice(&high.to_le_bytes());
    let decoded = decode_iq1_s(&raw).expect("IQ1_S block must decode");
    for sub in 0..8 {
        let word = u16::from_le_bytes([raw[34 + 2 * sub], raw[35 + 2 * sub]]);
        let dl = 2.0 * f32::from((word >> 12) & 7) + 1.0;
        let delta = if word & 0x8000 != 0 {
            -IQ1S_DELTA
        } else {
            IQ1S_DELTA
        };
        for l in 0..4 {
            let index =
                usize::from(raw[2 + 4 * sub + l]) | (usize::from((word >> (3 * l)) & 7) << 8);
            let row = IQ1S_GRID[index].to_le_bytes();
            for (j, &magnitude) in row.iter().enumerate() {
                let expected = dl * (f32::from(magnitude as i8) + delta);
                assert_eq!(
                    decoded[32 * sub + 8 * l + j].to_bits(),
                    expected.to_bits(),
                    "sub-block {sub}, row {l}, index {index}, element {j}"
                );
            }
        }
    }
}

/// The high three bits of the index are three bits, not more: `qs = 0xff` with
/// every `qh` bit set gives index `0xff | 0x700 = 2047`, the last row, which is
/// `0x0101010101010101` (all `+1`). With scale 7 and the delta sign set the whole
/// block is therefore `15 * (1 - 0.125) = 13.125`.
#[test]
fn the_maximum_row_index_stays_inside_the_table() {
    let mut raw = [0u8; IQ1_S_BLOCK_BYTES];
    raw[..2].copy_from_slice(&0x3c00u16.to_le_bytes()); // d = 1.0
    raw[2..34].fill(0xff);
    for sub in 0..8 {
        raw[34 + 2 * sub..36 + 2 * sub].copy_from_slice(&0xffffu16.to_le_bytes());
    }
    let decoded = decode_iq1_s(&raw).expect("IQ1_S block must decode");
    assert_eq!(
        IQ1S_GRID[0xff | (7 << 8)],
        0x0101_0101_0101_0101,
        "index 2047 is the all +1 row"
    );
    assert_eq!(&decoded[..], &[13.125; QK_K], "15 * (1 - 0.125)");
}

/// The item-21 structural split and the full reader must describe the same block:
/// rebuilding values from `iq1_s_groups` (grid row, delta sign bit, group scale)
/// has to reproduce the decoder bit for bit.
#[test]
fn the_item_21_group_split_agrees_with_the_decoder() {
    let raw = block_b();
    let decoded = decode_iq1_s(&raw).expect("IQ1_S block must decode");
    let groups = iq1_s_groups(&raw).expect("IQ1_S block must split");
    let mut rebuilt = Vec::with_capacity(QK_K);
    for group in &groups {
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

/// The decoder takes `&[u8]`: the packed block is neither consumed nor widened,
/// and repeated decodes agree with the reference bits.
#[test]
fn packed_bytes_are_not_mutated_and_decoding_is_repeatable() {
    let raw = block_b();
    let before = raw;
    let first = decode_iq1_s(&raw).expect("IQ1_S block must decode");
    let second = decode_iq1_s(&raw).expect("IQ1_S block must decode again");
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
    let mut row = Vec::with_capacity(2 * IQ1_S_BLOCK_BYTES);
    row.extend_from_slice(&a);
    row.extend_from_slice(&b);
    let mut decoded = Vec::new();
    for packed in row.as_chunks::<IQ1_S_BLOCK_BYTES>().0 {
        decoded.extend(decode_iq1_s(packed).expect("row block"));
    }
    assert_eq!(decoded.len(), 2 * QK_K);
    assert_eq!(bits(&decoded[..QK_K]), GOLDEN_A.to_vec(), "first 256");
    assert_eq!(bits(&decoded[QK_K..]), GOLDEN_B.to_vec(), "second 256");
}

/// A short or long block is refused rather than decoded as if it were an IQ1_S
/// super-block.
#[test]
fn block_length_is_enforced() {
    let raw = block_a();
    assert!(
        decode_iq1_s(&raw[..IQ1_S_BLOCK_BYTES - 1]).is_err(),
        "short block"
    );
    let mut long = raw.to_vec();
    long.push(0);
    assert!(decode_iq1_s(&long).is_err(), "long block");
}
