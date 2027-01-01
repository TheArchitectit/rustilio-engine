// completion audit wiring (2027-01-01): requirements this file proves.
// spec: recover-packed-dense-04, recover-packed-dense-05
//   recover-packed-dense-04 - A replay row must match the declared tensor length
//   recover-packed-dense-05 - IQ and K-quant replay preserves tables and scales

//! Queue item 32 — Q4_K packed-row decode proof against independent GGML values.
//!
//! The three blocks below and every expected `f32` bit pattern were produced by
//! calling `dequantize_row_q4_K` from the pinned GGML source (`llama.cpp`
//! `b10488-11-g1deefcca3`: `ggml/src/ggml-quants.c:1529`, with `get_scale_min_k4`
//! at `:880`) in a throwaway C harness, not by this crate. So the proof is
//! bit-for-bit against the reference, and it is cross-checked a second time
//! against Candle's independent port of the same loop.
//!
//! No model file, no device, no weight download, no `.devgate/` scanner.

use rustilio_engine::quant_codecs::{
    K_SCALE_SIZE, Q4_K_BLOCK_BYTES, QK_K, decode_q4_k, q4_k_scale_min,
};

fn hex_block(text: &str) -> [u8; Q4_K_BLOCK_BYTES] {
    assert_eq!(text.len(), 2 * Q4_K_BLOCK_BYTES, "packed block hex length");
    let mut raw = [0u8; Q4_K_BLOCK_BYTES];
    for (slot, pair) in raw.iter_mut().zip(text.as_bytes().chunks(2)) {
        *slot =
            u8::from_str_radix(std::str::from_utf8(pair).expect("ascii"), 16).expect("hex byte");
    }
    raw
}

fn bits(values: &[f32]) -> Vec<u32> {
    values.iter().map(|value| value.to_bits()).collect()
}

/// `d = 1.0`, `dmin = 0.25`, every code byte `0xAB`, and a `scales[]` vector that
/// puts the `j >= 4` branch through its high two bits.
fn block_a() -> [u8; Q4_K_BLOCK_BYTES] {
    hex_block(concat!(
        "003c0034c142830491a2530415263748abababababababababababababababab",
        "abababababababababababababababababababababababababababababababab",
        "abababababababababababababababababababababababababababababababab",
        "abababababababababababababababababababababababababababababababab",
        "abababababababababababababababab",
    ))
}

/// Full-range pseudo-random codes and scale bytes, `d = 0.03125`,
/// `dmin = 0.0048828125`. Every six-bit scale and min field is free.
fn block_b() -> [u8; Q4_K_BLOCK_BYTES] {
    hex_block(concat!(
        "00200019e85748ebd7fe4f76eefd7ee125cb34317dd9b033fc2e133c244cdfce",
        "73b192676bdfae898a54b1b252921d644117701dd9652c5f98facfa80058db7a",
        "8ffdce53c76b2ab526206d1e2e9e19105d63ac0935f1a88b34c68b14dc64d726",
        "ab490a3f23f7a6e1c2ec298a0aaa15bc79afe8f5917d24b7d0924780b870d3d2",
        "c795462b7f83220d5eb8e5f6e6b61168",
    ))
}

/// `d = 0`, `dmin = 2.0`, random scale bytes: the reference collapses to exactly
/// `-dmin * m`, which pins the min term on its own.
fn block_c() -> [u8; Q4_K_BLOCK_BYTES] {
    hex_block(concat!(
        "00000040fda4edac7cb3f4ffe7defffefa84a162c2c20d14b14760cd49951c0f",
        "082abf587088cb2aff2dbe03379b1a6596505dce9ece09c0cd939cb9a521983b",
        "a4f67bc44c94c7d61b79faef93279691321c193a7ada056ce9dfd8a501ad1467",
        "40c2373028a0c38237c536dbefb312bdcee8d5a656e60118052b14915d399093",
        "dc8ef39c04acbf2e531172c74b3f8ee9",
    ))
}

/// Reference output of `dequantize_row_q4_K` for `block_a()`, as raw bits.
const GOLDEN_A: [u32; QK_K] = [
    0x40d80000, 0x40d80000, 0x40d80000, 0x40d80000, 0x40d80000, 0x40d80000, 0x40d80000, 0x40d80000,
    0x40d80000, 0x40d80000, 0x40d80000, 0x40d80000, 0x40d80000, 0x40d80000, 0x40d80000, 0x40d80000,
    0x40d80000, 0x40d80000, 0x40d80000, 0x40d80000, 0x40d80000, 0x40d80000, 0x40d80000, 0x40d80000,
    0x40d80000, 0x40d80000, 0x40d80000, 0x40d80000, 0x40d80000, 0x40d80000, 0x40d80000, 0x40d80000,
    0x41380000, 0x41380000, 0x41380000, 0x41380000, 0x41380000, 0x41380000, 0x41380000, 0x41380000,
    0x41380000, 0x41380000, 0x41380000, 0x41380000, 0x41380000, 0x41380000, 0x41380000, 0x41380000,
    0x41380000, 0x41380000, 0x41380000, 0x41380000, 0x41380000, 0x41380000, 0x41380000, 0x41380000,
    0x41380000, 0x41380000, 0x41380000, 0x41380000, 0x41380000, 0x41380000, 0x41380000, 0x41380000,
    0x41e20000, 0x41e20000, 0x41e20000, 0x41e20000, 0x41e20000, 0x41e20000, 0x41e20000, 0x41e20000,
    0x41e20000, 0x41e20000, 0x41e20000, 0x41e20000, 0x41e20000, 0x41e20000, 0x41e20000, 0x41e20000,
    0x41e20000, 0x41e20000, 0x41e20000, 0x41e20000, 0x41e20000, 0x41e20000, 0x41e20000, 0x41e20000,
    0x41e20000, 0x41e20000, 0x41e20000, 0x41e20000, 0x41e20000, 0x41e20000, 0x41e20000, 0x41e20000,
    0x421c0000, 0x421c0000, 0x421c0000, 0x421c0000, 0x421c0000, 0x421c0000, 0x421c0000, 0x421c0000,
    0x421c0000, 0x421c0000, 0x421c0000, 0x421c0000, 0x421c0000, 0x421c0000, 0x421c0000, 0x421c0000,
    0x421c0000, 0x421c0000, 0x421c0000, 0x421c0000, 0x421c0000, 0x421c0000, 0x421c0000, 0x421c0000,
    0x421c0000, 0x421c0000, 0x421c0000, 0x421c0000, 0x421c0000, 0x421c0000, 0x421c0000, 0x421c0000,
    0x440fb000, 0x440fb000, 0x440fb000, 0x440fb000, 0x440fb000, 0x440fb000, 0x440fb000, 0x440fb000,
    0x440fb000, 0x440fb000, 0x440fb000, 0x440fb000, 0x440fb000, 0x440fb000, 0x440fb000, 0x440fb000,
    0x440fb000, 0x440fb000, 0x440fb000, 0x440fb000, 0x440fb000, 0x440fb000, 0x440fb000, 0x440fb000,
    0x440fb000, 0x440fb000, 0x440fb000, 0x440fb000, 0x440fb000, 0x440fb000, 0x440fb000, 0x440fb000,
    0x43538000, 0x43538000, 0x43538000, 0x43538000, 0x43538000, 0x43538000, 0x43538000, 0x43538000,
    0x43538000, 0x43538000, 0x43538000, 0x43538000, 0x43538000, 0x43538000, 0x43538000, 0x43538000,
    0x43538000, 0x43538000, 0x43538000, 0x43538000, 0x43538000, 0x43538000, 0x43538000, 0x43538000,
    0x43538000, 0x43538000, 0x43538000, 0x43538000, 0x43538000, 0x43538000, 0x43538000, 0x43538000,
    0x43d42000, 0x43d42000, 0x43d42000, 0x43d42000, 0x43d42000, 0x43d42000, 0x43d42000, 0x43d42000,
    0x43d42000, 0x43d42000, 0x43d42000, 0x43d42000, 0x43d42000, 0x43d42000, 0x43d42000, 0x43d42000,
    0x43d42000, 0x43d42000, 0x43d42000, 0x43d42000, 0x43d42000, 0x43d42000, 0x43d42000, 0x43d42000,
    0x43d42000, 0x43d42000, 0x43d42000, 0x43d42000, 0x43d42000, 0x43d42000, 0x43d42000, 0x43d42000,
    0x429e0000, 0x429e0000, 0x429e0000, 0x429e0000, 0x429e0000, 0x429e0000, 0x429e0000, 0x429e0000,
    0x429e0000, 0x429e0000, 0x429e0000, 0x429e0000, 0x429e0000, 0x429e0000, 0x429e0000, 0x429e0000,
    0x429e0000, 0x429e0000, 0x429e0000, 0x429e0000, 0x429e0000, 0x429e0000, 0x429e0000, 0x429e0000,
    0x429e0000, 0x429e0000, 0x429e0000, 0x429e0000, 0x429e0000, 0x429e0000, 0x429e0000, 0x429e0000,
];

/// Reference output of `dequantize_row_q4_K` for `block_b()`.
const GOLDEN_B: [u32; QK_K] = [
    0x3fc0d000, 0x40586800, 0x3f98d000, 0x3e834000, 0x40803400, 0x40306800, 0xbd660000, 0x3f61a000,
    0x406c6800, 0x408a3400, 0x3f61a000, 0x406c6800, 0x3f98d000, 0x406c6800, 0x40943400, 0x408a3400,
    0x3f61a000, 0x3e834000, 0x3f11a000, 0x40086800, 0x40586800, 0x40943400, 0x408a3400, 0x40306800,
    0x40446800, 0x3f98d000, 0x3e834000, 0x3f11a000, 0x3f11a000, 0x3f11a000, 0x40803400, 0x3f98d000,
    0x3e550000, 0x40005000, 0x3ec68000, 0x3ec68000, 0x3f8da000, 0x400bd000, 0x3fe9a000, 0x3ec68000,
    0x4022d000, 0x3e550000, 0x3ce80000, 0x3ec68000, 0x3e550000, 0x3f114000, 0x400bd000, 0x40005000,
    0x3f8da000, 0x3fe9a000, 0x3fbba000, 0x3f6d4000, 0x3f6d4000, 0x400bd000, 0x3fd2a000, 0x3fa4a000,
    0x3fa4a000, 0x3f3f4000, 0x3fe9a000, 0x3fe9a000, 0x3f3f4000, 0x3fbba000, 0x3ce80000, 0x3f6d4000,
    0x3cd40000, 0x3ecd4000, 0xbd160000, 0x3f46a000, 0x3f06a000, 0x3e8d4000, 0x3f36a000, 0x3f66a000,
    0x3eed4000, 0x3f16a000, 0x3f66a000, 0x3eed4000, 0xbd160000, 0x3eed4000, 0x3f26a000, 0x3f16a000,
    0x3f66a000, 0x3f46a000, 0x3f56a000, 0x3e1a8000, 0x3ecd4000, 0x3f26a000, 0x3f16a000, 0x3e8d4000,
    0x3ead4000, 0xbd160000, 0x3f46a000, 0x3f56a000, 0x3f56a000, 0x3f56a000, 0x3f06a000, 0xbd160000,
    0x3f9b2000, 0x3e510000, 0x400e1000, 0x3e510000, 0x40878800, 0x3ff12000, 0x3f0a4000, 0x3fc62000,
    0x40391000, 0x409d0800, 0x40799000, 0x404e9000, 0xbe070000, 0x3fc62000, 0x40878800, 0x400e1000,
    0x40239000, 0x409d0800, 0x40799000, 0x3fc62000, 0x40799000, 0x3ff12000, 0x3f0a4000, 0x40641000,
    0x3f0a4000, 0x3f0a4000, 0x3ff12000, 0x3e510000, 0x3f0a4000, 0x40391000, 0x3e510000, 0x3e510000,
    0x40c4a800, 0x3fa6a000, 0x40b52800, 0x4086a800, 0x40115000, 0x3eaa8000, 0x406e5000, 0x40a5a800,
    0x3fe4a000, 0x40305000, 0x40a5a800, 0x3fe4a000, 0x40b52800, 0x3fe4a000, 0x404f5000, 0x40305000,
    0x40a5a800, 0x4086a800, 0x40962800, 0x40e3a800, 0x3fa6a000, 0x404f5000, 0x40305000, 0x3eaa8000,
    0x3f514000, 0x40b52800, 0x4086a800, 0x40962800, 0x40962800, 0x40962800, 0x40115000, 0x40b52800,
    0x3f7aa000, 0x3f9a5000, 0x40072800, 0xbe1d8000, 0x3f06a000, 0x404fa800, 0x40072800, 0x3fd45000,
    0x3f06a000, 0x40242800, 0x3fd45000, 0x3d950000, 0x4032a800, 0x3f9a5000, 0x4032a800, 0x3e994000,
    0x40072800, 0x3f40a000, 0xbe1d8000, 0x3f06a000, 0x3e994000, 0x404fa800, 0x40072800, 0x40412800,
    0x40242800, 0x40412800, 0x3e994000, 0x3fd45000, 0xbe1d8000, 0x40072800, 0x3d950000, 0x4015a800,
    0x40036800, 0x405d6800, 0x3fe8d000, 0x3f8ed000, 0x3e368000, 0x403f6800, 0x3f61a000, 0x3fcad000,
    0xbd660000, 0x3ed34000, 0x3fcad000, 0xbd660000, 0x3fe8d000, 0xbd660000, 0x3f25a000, 0x3ed34000,
    0x3fcad000, 0x3f8ed000, 0x3facd000, 0x40216800, 0x405d6800, 0x3f25a000, 0x3ed34000, 0x403f6800,
    0x404e6800, 0x3fe8d000, 0x3f8ed000, 0x3facd000, 0x3facd000, 0x3facd000, 0x3e368000, 0x3fe8d000,
    0x4026d000, 0x40705000, 0x40a92800, 0x40b56800, 0x4057d000, 0x4026d000, 0x3f314000, 0x40846800,
    0x409ce800, 0x4057d000, 0x3fbaa000, 0x403f5000, 0x40846800, 0x4026d000, 0x409ce800, 0x409ce800,
    0x4090a800, 0x4057d000, 0x3fbaa000, 0x3f314000, 0x4026d000, 0x403f5000, 0x3f314000, 0xbd960000,
    0x3feba000, 0x40846800, 0x40a92800, 0x40b56800, 0x40a92800, 0x40846800, 0x3e9e8000, 0x400e5000,
];

/// Reference output of `dequantize_row_q4_K` for `block_c()`.
const GOLDEN_C: [u32; QK_K] = [
    0xc2f00000, 0xc2f00000, 0xc2f00000, 0xc2f00000, 0xc2f00000, 0xc2f00000, 0xc2f00000, 0xc2f00000,
    0xc2f00000, 0xc2f00000, 0xc2f00000, 0xc2f00000, 0xc2f00000, 0xc2f00000, 0xc2f00000, 0xc2f00000,
    0xc2f00000, 0xc2f00000, 0xc2f00000, 0xc2f00000, 0xc2f00000, 0xc2f00000, 0xc2f00000, 0xc2f00000,
    0xc2f00000, 0xc2f00000, 0xc2f00000, 0xc2f00000, 0xc2f00000, 0xc2f00000, 0xc2f00000, 0xc2f00000,
    0xc2cc0000, 0xc2cc0000, 0xc2cc0000, 0xc2cc0000, 0xc2cc0000, 0xc2cc0000, 0xc2cc0000, 0xc2cc0000,
    0xc2cc0000, 0xc2cc0000, 0xc2cc0000, 0xc2cc0000, 0xc2cc0000, 0xc2cc0000, 0xc2cc0000, 0xc2cc0000,
    0xc2cc0000, 0xc2cc0000, 0xc2cc0000, 0xc2cc0000, 0xc2cc0000, 0xc2cc0000, 0xc2cc0000, 0xc2cc0000,
    0xc2cc0000, 0xc2cc0000, 0xc2cc0000, 0xc2cc0000, 0xc2cc0000, 0xc2cc0000, 0xc2cc0000, 0xc2cc0000,
    0xc2d00000, 0xc2d00000, 0xc2d00000, 0xc2d00000, 0xc2d00000, 0xc2d00000, 0xc2d00000, 0xc2d00000,
    0xc2d00000, 0xc2d00000, 0xc2d00000, 0xc2d00000, 0xc2d00000, 0xc2d00000, 0xc2d00000, 0xc2d00000,
    0xc2d00000, 0xc2d00000, 0xc2d00000, 0xc2d00000, 0xc2d00000, 0xc2d00000, 0xc2d00000, 0xc2d00000,
    0xc2d00000, 0xc2d00000, 0xc2d00000, 0xc2d00000, 0xc2d00000, 0xc2d00000, 0xc2d00000, 0xc2d00000,
    0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000,
    0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000,
    0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000,
    0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000,
    0xc2700000, 0xc2700000, 0xc2700000, 0xc2700000, 0xc2700000, 0xc2700000, 0xc2700000, 0xc2700000,
    0xc2700000, 0xc2700000, 0xc2700000, 0xc2700000, 0xc2700000, 0xc2700000, 0xc2700000, 0xc2700000,
    0xc2700000, 0xc2700000, 0xc2700000, 0xc2700000, 0xc2700000, 0xc2700000, 0xc2700000, 0xc2700000,
    0xc2700000, 0xc2700000, 0xc2700000, 0xc2700000, 0xc2700000, 0xc2700000, 0xc2700000, 0xc2700000,
    0xc2b40000, 0xc2b40000, 0xc2b40000, 0xc2b40000, 0xc2b40000, 0xc2b40000, 0xc2b40000, 0xc2b40000,
    0xc2b40000, 0xc2b40000, 0xc2b40000, 0xc2b40000, 0xc2b40000, 0xc2b40000, 0xc2b40000, 0xc2b40000,
    0xc2b40000, 0xc2b40000, 0xc2b40000, 0xc2b40000, 0xc2b40000, 0xc2b40000, 0xc2b40000, 0xc2b40000,
    0xc2b40000, 0xc2b40000, 0xc2b40000, 0xc2b40000, 0xc2b40000, 0xc2b40000, 0xc2b40000, 0xc2b40000,
    0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000,
    0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000,
    0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000,
    0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000,
    0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000,
    0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000,
    0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000,
    0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000, 0xc2fc0000,
];

/// `ggml-common.h`: `2 * sizeof(ggml_half) + K_SCALE_SIZE + QK_K / 2`.
#[test]
fn packed_block_geometry_matches_the_pinned_layout() {
    assert_eq!(QK_K, 256);
    assert_eq!(K_SCALE_SIZE, 12);
    assert_eq!(Q4_K_BLOCK_BYTES, 144);
    assert_eq!(Q4_K_BLOCK_BYTES, 2 * 2 + K_SCALE_SIZE + QK_K / 2);
    assert_eq!(block_a().len(), Q4_K_BLOCK_BYTES);
}

/// The six-bit unpacking, read straight off the reference formula. Block A's
/// `scales[]` is `C1 42 83 04 91 A2 53 04 15 26 37 48`, so the eight pairs are
/// the ones asserted here — including `j >= 4`, where the top two bits of
/// `scales[j - 4]` and `scales[j]` supply bits 4 and 5 of scale and min.
#[test]
fn six_bit_scale_and_min_packing_is_the_reference_formula() {
    let raw = block_a();
    let scales: [u8; K_SCALE_SIZE] = raw[4..4 + K_SCALE_SIZE].try_into().expect("twelve bytes");
    assert_eq!(
        scales,
        [
            0xc1, 0x42, 0x83, 0x04, 0x91, 0xa2, 0x53, 0x04, 0x15, 0x26, 0x37, 0x48
        ]
    );
    let expected: [(u8, u8); 8] = [
        (1, 17),
        (2, 34),
        (3, 19),
        (4, 4),
        (53, 33),
        (22, 34),
        (39, 19),
        (8, 4),
    ];
    for (j, (sc, m)) in expected.iter().enumerate() {
        assert_eq!(q4_k_scale_min(j, &scales), (*sc, *m), "sub-block {j}");
    }
}

/// `x = d * sc * q - dmin * m` with `d = 1.0`, `dmin = 0.25` and codes 11 (low
/// nibble) / 10 (high nibble). Every sub-block is constant, so the eight first
/// values below are the whole block.
#[test]
fn structured_block_follows_the_reference_arithmetic() {
    let raw = block_a();
    let decoded = decode_q4_k(&raw).expect("Q4_K block must decode");
    assert_eq!(decoded.len(), QK_K);
    let scales: [u8; K_SCALE_SIZE] = raw[4..4 + K_SCALE_SIZE].try_into().expect("twelve");
    for sub in 0..8 {
        let (sc, m) = q4_k_scale_min(sub, &scales);
        let code = if sub % 2 == 0 { 11.0 } else { 10.0 };
        let expected = f32::from(sc) * code - 0.25 * f32::from(m);
        let group = &decoded[32 * sub..32 * (sub + 1)];
        assert!(
            group
                .iter()
                .all(|&value| value.to_bits() == expected.to_bits()),
            "sub-block {sub} must be {expected}"
        );
    }
    // Spelled out for the reader: 11*1-4.25, 10*2-8.5, 11*3-4.75, 10*4-1,
    // 11*53-8.25, 10*22-8.5, 11*39-4.75, 10*8-1.
    let firsts: Vec<f32> = (0..8).map(|sub| decoded[32 * sub]).collect();
    assert_eq!(
        firsts,
        [6.75, 11.5, 28.25, 39.0, 574.75, 211.5, 424.25, 79.0]
    );
}

/// The three golden blocks decode to the pinned reference bits exactly: no
/// tolerance, no `approximately`.
#[test]
fn decode_reproduces_the_reference_bits_exactly() {
    for (name, raw, golden) in [
        ("A structured", block_a(), GOLDEN_A),
        ("B full range", block_b(), GOLDEN_B),
        ("C zero scale", block_c(), GOLDEN_C),
    ] {
        let decoded = decode_q4_k(&raw).expect("Q4_K block must decode");
        assert_eq!(decoded.len(), QK_K, "{name}: value count");
        assert_eq!(bits(&decoded), golden.to_vec(), "{name}: decoded bits");
    }
}

/// With `d = 0` the scale term vanishes and only `-dmin * m` survives, so block C
/// is a direct read of the min half of the packing.
#[test]
fn zero_super_scale_leaves_only_the_min_term() {
    let raw = block_c();
    let decoded = decode_q4_k(&raw).expect("Q4_K block must decode");
    let scales: [u8; K_SCALE_SIZE] = raw[4..4 + K_SCALE_SIZE].try_into().expect("twelve");
    for sub in 0..8 {
        let (_, m) = q4_k_scale_min(sub, &scales);
        let expected = -2.0 * f32::from(m);
        let group = &decoded[32 * sub..32 * (sub + 1)];
        assert!(
            group.iter().all(|&value| value == expected),
            "sub-block {sub} must be {expected}"
        );
    }
}

/// The decoder takes `&[u8]`: the packed block is neither consumed nor widened,
/// and repeated decodes agree. That is what lets the row kernel keep the 144-byte
/// block and never persist an FP32 copy.
#[test]
fn packed_bytes_are_not_mutated_and_decoding_is_repeatable() {
    let raw = block_b();
    let before = raw;
    let first = decode_q4_k(&raw).expect("Q4_K block must decode");
    let second = decode_q4_k(&raw).expect("Q4_K block must decode again");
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
    let head = decode_q4_k(&a).expect("first block");
    let tail = decode_q4_k(&b).expect("second block");

    let mut row = Vec::with_capacity(2 * Q4_K_BLOCK_BYTES);
    row.extend_from_slice(&a);
    row.extend_from_slice(&b);
    let mut decoded = Vec::new();
    for block in row.as_chunks::<Q4_K_BLOCK_BYTES>().0 {
        decoded.extend(decode_q4_k(block).expect("row block"));
    }

    assert_eq!(decoded.len(), 2 * QK_K);
    assert_eq!(bits(&decoded[..QK_K]), GOLDEN_A.to_vec(), "first 256");
    assert_eq!(bits(&decoded[QK_K..]), GOLDEN_B.to_vec(), "second 256");
    let mut expected = head;
    expected.extend(tail);
    assert_eq!(decoded, expected);
}

/// A short or long block is refused rather than decoded as if it were a Q4_K
/// super-block.
#[test]
fn block_length_is_enforced() {
    let raw = block_a();
    assert!(
        decode_q4_k(&raw[..Q4_K_BLOCK_BYTES - 1]).is_err(),
        "short block"
    );
    let mut long = raw.to_vec();
    long.push(0);
    assert!(decode_q4_k(&long).is_err(), "long block");
}

/// Candle's `BlockQ4K::to_float` is a separate transcription of the same
/// reference loop; on these blocks it has to land on the same bits as both the
/// C reference and the in-tree decoder.
#[cfg(feature = "gguf")]
#[test]
fn candle_port_agrees_with_the_reference_bits() {
    use candle_core::Device;
    use candle_core::quantized::{GgmlDType, ggml_file::qtensor_from_ggml};

    let cpu = Device::Cpu;
    for (name, raw, golden) in [
        ("A structured", block_a(), GOLDEN_A),
        ("B full range", block_b(), GOLDEN_B),
        ("C zero scale", block_c(), GOLDEN_C),
    ] {
        let row = qtensor_from_ggml(GgmlDType::Q4K, &raw, vec![QK_K], &cpu)
            .expect("candle must accept the block")
            .dequantize(&cpu)
            .expect("candle must dequantize the block")
            .to_vec1::<f32>()
            .expect("one row");
        assert_eq!(bits(&row), golden.to_vec(), "{name}: candle bits");
        assert_eq!(
            bits(&row),
            bits(&decode_q4_k(&raw).expect("decode")),
            "{name}: candle vs in-tree"
        );
    }
}
