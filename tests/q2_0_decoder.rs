//! Queue item 33d — Q2_0 scalar decoder and packed-row reader.
//!
//! Every expected `f32` bit pattern below was produced by calling
//! `dequantize_row_q2_0` from the pinned GGML source (`llama.cpp`
//! `b10488-11-g1deefcca3`: `ggml/src/ggml-quants.c:439`) in a throwaway C
//! harness, not by this crate. The same harness printed `sizeof(block_q2_0)`,
//! the field offsets (`d` 0, `qs` 2) and the 2.25 bits per weight the layout
//! implies, which is what the geometry test pins.
//!
//! Q2_0 is the only codec of the 33 series with no table: the reference loop is
//! the arithmetic map `((int)q - 1) * d` over four 2-bit codes, so the goldens
//! are the only independent path and they are compared as bits, never by
//! tolerance.
//!
//! The GGUF side is proven here too: tag 42 becomes acceptable in the same
//! change that decodes it, so the reader's rows are compared against the same
//! reference blocks and the row geometry is checked at index time.
//!
//! No model file, no device, no weight download, no `.devgate/` scanner.

use rustilio_engine::quant_codecs::{Q2_0_BLOCK_BYTES, QK2_0, decode_q2_0, decode_q2_0_row};

/// block A (structured, d = 1.0): `d` = f16 `0x3c00`, 64 columns, 18 bytes as printed
/// by the harness from `sizeof(block_q2_0)`.
const BLOCK_A: [u8; Q2_0_BLOCK_BYTES] = [
    0x00, 0x3c, 0x11, 0x48, 0x7f, 0xb6, 0xed, 0x24, 0x5b, 0x92, 0xc9, 0x00, 0x37, 0x6e, 0xa5, 0xdc,
    0x13, 0x4a,
];
/// `dequantize_row_q2_0` bits for [`BLOCK_A`].
const BITS_A: [u32; QK2_0] = [
    0x00000000, 0xbf800000, 0x00000000, 0xbf800000, 0xbf800000, 0x3f800000, 0xbf800000, 0x00000000,
    0x40000000, 0x40000000, 0x40000000, 0x00000000, 0x3f800000, 0x00000000, 0x40000000, 0x3f800000,
    0x00000000, 0x40000000, 0x3f800000, 0x40000000, 0xbf800000, 0x00000000, 0x3f800000, 0xbf800000,
    0x40000000, 0x3f800000, 0x00000000, 0x00000000, 0x3f800000, 0xbf800000, 0x00000000, 0x3f800000,
    0x00000000, 0x3f800000, 0xbf800000, 0x40000000, 0xbf800000, 0xbf800000, 0xbf800000, 0xbf800000,
    0x40000000, 0x00000000, 0x40000000, 0xbf800000, 0x3f800000, 0x40000000, 0x3f800000, 0x00000000,
    0x00000000, 0x00000000, 0x3f800000, 0x3f800000, 0xbf800000, 0x40000000, 0x00000000, 0x40000000,
    0x40000000, 0xbf800000, 0x00000000, 0xbf800000, 0x3f800000, 0x3f800000, 0xbf800000, 0x00000000,
];

/// block B (pseudo-random 18 bytes, LCG seed 20261224): `d` = f16 `0x9585`, 64 columns, 18 bytes as printed
/// by the harness from `sizeof(block_q2_0)`.
const BLOCK_B: [u8; Q2_0_BLOCK_BYTES] = [
    0x85, 0x95, 0x80, 0x8c, 0x85, 0xfc, 0x34, 0x04, 0xc7, 0x60, 0xca, 0x81, 0xf8, 0xf1, 0x01, 0x42,
    0x82, 0x3a,
];
/// `dequantize_row_q2_0` bits for [`BLOCK_B`].
const BITS_B: [u32; QK2_0] = [
    0x3ab0a000, 0x3ab0a000, 0x3ab0a000, 0xbab0a000, 0x3ab0a000, 0xbb30a000, 0x3ab0a000, 0xbab0a000,
    0x80000000, 0x80000000, 0x3ab0a000, 0xbab0a000, 0x3ab0a000, 0xbb30a000, 0xbb30a000, 0xbb30a000,
    0x3ab0a000, 0x80000000, 0xbb30a000, 0x3ab0a000, 0x3ab0a000, 0x80000000, 0x3ab0a000, 0x3ab0a000,
    0xbb30a000, 0x80000000, 0x3ab0a000, 0xbb30a000, 0x3ab0a000, 0x3ab0a000, 0xbab0a000, 0x80000000,
    0xbab0a000, 0xbab0a000, 0x3ab0a000, 0xbb30a000, 0x80000000, 0x3ab0a000, 0x3ab0a000, 0xbab0a000,
    0x3ab0a000, 0xbab0a000, 0xbb30a000, 0xbb30a000, 0x80000000, 0x3ab0a000, 0xbb30a000, 0xbb30a000,
    0x80000000, 0x3ab0a000, 0x3ab0a000, 0x3ab0a000, 0xbab0a000, 0x3ab0a000, 0x3ab0a000, 0x80000000,
    0xbab0a000, 0x3ab0a000, 0x3ab0a000, 0xbab0a000, 0xbab0a000, 0xbab0a000, 0xbb30a000, 0x3ab0a000,
];

/// block C (d = -2.0, codes 0/1 only): `d` = f16 `0xc000`, 64 columns, 18 bytes as printed
/// by the harness from `sizeof(block_q2_0)`.
const BLOCK_C: [u8; Q2_0_BLOCK_BYTES] = [
    0x00, 0xc0, 0x44, 0x44, 0x44, 0x44, 0x44, 0x44, 0x44, 0x44, 0x44, 0x44, 0x44, 0x44, 0x44, 0x44,
    0x44, 0x44,
];
/// `dequantize_row_q2_0` bits for [`BLOCK_C`].
const BITS_C: [u32; QK2_0] = [
    0x40000000, 0x80000000, 0x40000000, 0x80000000, 0x40000000, 0x80000000, 0x40000000, 0x80000000,
    0x40000000, 0x80000000, 0x40000000, 0x80000000, 0x40000000, 0x80000000, 0x40000000, 0x80000000,
    0x40000000, 0x80000000, 0x40000000, 0x80000000, 0x40000000, 0x80000000, 0x40000000, 0x80000000,
    0x40000000, 0x80000000, 0x40000000, 0x80000000, 0x40000000, 0x80000000, 0x40000000, 0x80000000,
    0x40000000, 0x80000000, 0x40000000, 0x80000000, 0x40000000, 0x80000000, 0x40000000, 0x80000000,
    0x40000000, 0x80000000, 0x40000000, 0x80000000, 0x40000000, 0x80000000, 0x40000000, 0x80000000,
    0x40000000, 0x80000000, 0x40000000, 0x80000000, 0x40000000, 0x80000000, 0x40000000, 0x80000000,
    0x40000000, 0x80000000, 0x40000000, 0x80000000, 0x40000000, 0x80000000, 0x40000000, 0x80000000,
];

/// block D (smallest subnormal scale, all codes 3): `d` = f16 `0x0001`, 64 columns, 18 bytes as printed
/// by the harness from `sizeof(block_q2_0)`.
const BLOCK_D: [u8; Q2_0_BLOCK_BYTES] = [
    0x01, 0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
    0xff, 0xff,
];
/// `dequantize_row_q2_0` bits for [`BLOCK_D`].
const BITS_D: [u32; QK2_0] = [
    0x34000000, 0x34000000, 0x34000000, 0x34000000, 0x34000000, 0x34000000, 0x34000000, 0x34000000,
    0x34000000, 0x34000000, 0x34000000, 0x34000000, 0x34000000, 0x34000000, 0x34000000, 0x34000000,
    0x34000000, 0x34000000, 0x34000000, 0x34000000, 0x34000000, 0x34000000, 0x34000000, 0x34000000,
    0x34000000, 0x34000000, 0x34000000, 0x34000000, 0x34000000, 0x34000000, 0x34000000, 0x34000000,
    0x34000000, 0x34000000, 0x34000000, 0x34000000, 0x34000000, 0x34000000, 0x34000000, 0x34000000,
    0x34000000, 0x34000000, 0x34000000, 0x34000000, 0x34000000, 0x34000000, 0x34000000, 0x34000000,
    0x34000000, 0x34000000, 0x34000000, 0x34000000, 0x34000000, 0x34000000, 0x34000000, 0x34000000,
    0x34000000, 0x34000000, 0x34000000, 0x34000000, 0x34000000, 0x34000000, 0x34000000, 0x34000000,
];

/// block E (largest finite scale, codes 0..3): `d` = f16 `0x7bff`, 64 columns, 18 bytes as printed
/// by the harness from `sizeof(block_q2_0)`.
const BLOCK_E: [u8; Q2_0_BLOCK_BYTES] = [
    0xff, 0x7b, 0xe4, 0xe4, 0xe4, 0xe4, 0xe4, 0xe4, 0xe4, 0xe4, 0xe4, 0xe4, 0xe4, 0xe4, 0xe4, 0xe4,
    0xe4, 0xe4,
];
/// `dequantize_row_q2_0` bits for [`BLOCK_E`].
const BITS_E: [u32; QK2_0] = [
    0xc77fe000, 0x00000000, 0x477fe000, 0x47ffe000, 0xc77fe000, 0x00000000, 0x477fe000, 0x47ffe000,
    0xc77fe000, 0x00000000, 0x477fe000, 0x47ffe000, 0xc77fe000, 0x00000000, 0x477fe000, 0x47ffe000,
    0xc77fe000, 0x00000000, 0x477fe000, 0x47ffe000, 0xc77fe000, 0x00000000, 0x477fe000, 0x47ffe000,
    0xc77fe000, 0x00000000, 0x477fe000, 0x47ffe000, 0xc77fe000, 0x00000000, 0x477fe000, 0x47ffe000,
    0xc77fe000, 0x00000000, 0x477fe000, 0x47ffe000, 0xc77fe000, 0x00000000, 0x477fe000, 0x47ffe000,
    0xc77fe000, 0x00000000, 0x477fe000, 0x47ffe000, 0xc77fe000, 0x00000000, 0x477fe000, 0x47ffe000,
    0xc77fe000, 0x00000000, 0x477fe000, 0x47ffe000, 0xc77fe000, 0x00000000, 0x477fe000, 0x47ffe000,
    0xc77fe000, 0x00000000, 0x477fe000, 0x47ffe000, 0xc77fe000, 0x00000000, 0x477fe000, 0x47ffe000,
];

/// block F (d = +0.0, codes 3, 2, 1, 0): `d` = f16 `0x0000`, 64 columns, 18 bytes as printed
/// by the harness from `sizeof(block_q2_0)`.
const BLOCK_F: [u8; Q2_0_BLOCK_BYTES] = [
    0x00, 0x00, 0x1b, 0x1b, 0x1b, 0x1b, 0x1b, 0x1b, 0x1b, 0x1b, 0x1b, 0x1b, 0x1b, 0x1b, 0x1b, 0x1b,
    0x1b, 0x1b,
];
/// `dequantize_row_q2_0` bits for [`BLOCK_F`].
const BITS_F: [u32; QK2_0] = [
    0x00000000, 0x00000000, 0x00000000, 0x80000000, 0x00000000, 0x00000000, 0x00000000, 0x80000000,
    0x00000000, 0x00000000, 0x00000000, 0x80000000, 0x00000000, 0x00000000, 0x00000000, 0x80000000,
    0x00000000, 0x00000000, 0x00000000, 0x80000000, 0x00000000, 0x00000000, 0x00000000, 0x80000000,
    0x00000000, 0x00000000, 0x00000000, 0x80000000, 0x00000000, 0x00000000, 0x00000000, 0x80000000,
    0x00000000, 0x00000000, 0x00000000, 0x80000000, 0x00000000, 0x00000000, 0x00000000, 0x80000000,
    0x00000000, 0x00000000, 0x00000000, 0x80000000, 0x00000000, 0x00000000, 0x00000000, 0x80000000,
    0x00000000, 0x00000000, 0x00000000, 0x80000000, 0x00000000, 0x00000000, 0x00000000, 0x80000000,
    0x00000000, 0x00000000, 0x00000000, 0x80000000, 0x00000000, 0x00000000, 0x00000000, 0x80000000,
];

/// `dequantize_row_q2_0(row, 128)` for [`BLOCK_B`] then [`BLOCK_E`]: the two-block
/// row the GGUF reader test reads back.
const BITS_B_THEN_E: [u32; 2 * QK2_0] = [
    0x3ab0a000, 0x3ab0a000, 0x3ab0a000, 0xbab0a000, 0x3ab0a000, 0xbb30a000, 0x3ab0a000, 0xbab0a000,
    0x80000000, 0x80000000, 0x3ab0a000, 0xbab0a000, 0x3ab0a000, 0xbb30a000, 0xbb30a000, 0xbb30a000,
    0x3ab0a000, 0x80000000, 0xbb30a000, 0x3ab0a000, 0x3ab0a000, 0x80000000, 0x3ab0a000, 0x3ab0a000,
    0xbb30a000, 0x80000000, 0x3ab0a000, 0xbb30a000, 0x3ab0a000, 0x3ab0a000, 0xbab0a000, 0x80000000,
    0xbab0a000, 0xbab0a000, 0x3ab0a000, 0xbb30a000, 0x80000000, 0x3ab0a000, 0x3ab0a000, 0xbab0a000,
    0x3ab0a000, 0xbab0a000, 0xbb30a000, 0xbb30a000, 0x80000000, 0x3ab0a000, 0xbb30a000, 0xbb30a000,
    0x80000000, 0x3ab0a000, 0x3ab0a000, 0x3ab0a000, 0xbab0a000, 0x3ab0a000, 0x3ab0a000, 0x80000000,
    0xbab0a000, 0x3ab0a000, 0x3ab0a000, 0xbab0a000, 0xbab0a000, 0xbab0a000, 0xbb30a000, 0x3ab0a000,
    0xc77fe000, 0x00000000, 0x477fe000, 0x47ffe000, 0xc77fe000, 0x00000000, 0x477fe000, 0x47ffe000,
    0xc77fe000, 0x00000000, 0x477fe000, 0x47ffe000, 0xc77fe000, 0x00000000, 0x477fe000, 0x47ffe000,
    0xc77fe000, 0x00000000, 0x477fe000, 0x47ffe000, 0xc77fe000, 0x00000000, 0x477fe000, 0x47ffe000,
    0xc77fe000, 0x00000000, 0x477fe000, 0x47ffe000, 0xc77fe000, 0x00000000, 0x477fe000, 0x47ffe000,
    0xc77fe000, 0x00000000, 0x477fe000, 0x47ffe000, 0xc77fe000, 0x00000000, 0x477fe000, 0x47ffe000,
    0xc77fe000, 0x00000000, 0x477fe000, 0x47ffe000, 0xc77fe000, 0x00000000, 0x477fe000, 0x47ffe000,
    0xc77fe000, 0x00000000, 0x477fe000, 0x47ffe000, 0xc77fe000, 0x00000000, 0x477fe000, 0x47ffe000,
    0xc77fe000, 0x00000000, 0x477fe000, 0x47ffe000, 0xc77fe000, 0x00000000, 0x477fe000, 0x47ffe000,
];

fn bits(values: &[f32]) -> Vec<u32> {
    values.iter().map(|value| value.to_bits()).collect()
}

fn decode(block: &[u8; Q2_0_BLOCK_BYTES]) -> Vec<f32> {
    decode_q2_0(block).expect("Q2_0 block must decode")
}

/// The reference blocks in harness order, so one loop can check all six.
fn reference_blocks() -> [([u8; Q2_0_BLOCK_BYTES], [u32; QK2_0]); 6] {
    [
        (BLOCK_A, BITS_A),
        (BLOCK_B, BITS_B),
        (BLOCK_C, BITS_C),
        (BLOCK_D, BITS_D),
        (BLOCK_E, BITS_E),
        (BLOCK_F, BITS_F),
    ]
}

#[test]
fn block_geometry_matches_the_pinned_layout() {
    // ggml-common.h: `ggml_half d; uint8_t qs[QK2_0 / 4];` with QK2_0 64.
    assert_eq!(Q2_0_BLOCK_BYTES, 18);
    assert_eq!(QK2_0, 64);
    // 2 bytes of scale plus 16 code bytes: the static_assert on the struct.
    assert_eq!(Q2_0_BLOCK_BYTES, 2 + 16);
    // 18 bytes over 64 columns is 2.25 bits per weight, exactly.
    assert_eq!(Q2_0_BLOCK_BYTES * 8 * 4, QK2_0 * 9);
    // The scale prologue is the first two bytes: block A carries f16 0x3c00.
    assert_eq!(BLOCK_A[..2], 0x3c00u16.to_le_bytes());
    // The last code byte owns columns 60..63, not a 19th byte.
    let last = *BLOCK_A.last().expect("block has a tail");
    assert_eq!(last, 0x4a);
    let decoded = decode(&BLOCK_A);
    for (offset, code) in (0..4).map(|j| (last >> (2 * j)) & 0x03).enumerate() {
        assert_eq!(decoded[60 + offset], f32::from(code) - 1.0);
    }
}

/// The code map is `q - 1`, not `q`: `00, 01, 10, 11` mean -1, 0, +1, +2.
/// With `d = 1.0` and every byte `0xE4` the block is exactly that, repeated.
#[test]
fn the_four_codes_map_onto_minus_one_through_two() {
    let mut raw = [0u8; Q2_0_BLOCK_BYTES];
    raw[..2].copy_from_slice(&0x3c00u16.to_le_bytes()); // 1.0
    raw[2..].fill(0xe4);
    let decoded = decode(&raw);
    let expected: Vec<f32> = [-1.0, 0.0, 1.0, 2.0].repeat(16);
    assert_eq!(decoded, expected);
    // A `q` that skipped the -1 would put 3.0 in the last slot of each group.
    assert!(decoded.iter().all(|value| *value <= 2.0));
}

/// Column `j` is the two bits at `2 * (j % 4)` of `qs[j / 4]`, low bits first.
/// Lighting one column at a time pins both the byte index and the shift.
#[test]
fn two_bits_per_column_walk_low_to_high_inside_each_byte() {
    let mut raw = [0u8; Q2_0_BLOCK_BYTES];
    raw[..2].copy_from_slice(&0x3c00u16.to_le_bytes()); // 1.0
    for column in 0..QK2_0 {
        raw[2..].fill(0x55); // every code 01 => 0.0
        let byte = 2 + column / 4;
        raw[byte] |= 0x03 << (2 * (column % 4)); // code 11 => +2.0
        let decoded = decode(&raw);
        for (index, value) in decoded.iter().enumerate() {
            let expected = if index == column { 2.0 } else { 0.0 };
            assert_eq!(
                *value, expected,
                "column {column} set, value {index} decoded as {value}"
            );
        }
    }
}

#[test]
fn decode_reproduces_the_reference_bits_exactly() {
    for (index, (block, expected)) in reference_blocks().into_iter().enumerate() {
        let decoded = decode(&block);
        assert_eq!(decoded.len(), QK2_0);
        assert_eq!(
            bits(&decoded),
            expected,
            "reference block {index} must decode bit for bit"
        );
    }
}

/// Block C has `d = -2.0` and only codes 0 and 1, so half its values are the
/// reference's `-0.0`: `0 * -2.0` keeps the sign in the reference and here.
#[test]
fn a_negative_block_scale_keeps_the_reference_signed_zero() {
    let decoded = decode(&BLOCK_C);
    assert_eq!(bits(&decoded), BITS_C);
    let negative_zeros = decoded
        .iter()
        .filter(|v| v.to_bits() == 0x8000_0000)
        .count();
    assert_eq!(negative_zeros, 32);
    assert_eq!(decoded[0], 2.0);
    assert_eq!(decoded[1].to_bits(), 0x8000_0000);
    assert!(!decoded.iter().any(|value| *value == -2.0));
}

/// Block F has `d = +0.0` and codes 3, 2, 1, 0 in each byte, so the only
/// nonzero-bit pattern is the signed zero of the code 0 column.
#[test]
fn a_zero_block_scale_keeps_the_reference_signed_zeros() {
    let decoded = decode(&BLOCK_F);
    assert_eq!(bits(&decoded), BITS_F);
    assert_eq!(decoded[3].to_bits(), 0x8000_0000);
    assert_eq!(decoded[0].to_bits(), 0x0000_0000);
    let negative_zeros = decoded
        .iter()
        .filter(|v| v.to_bits() == 0x8000_0000)
        .count();
    assert_eq!(negative_zeros, 16);
}

/// Block D's scale is the smallest binary16 subnormal, `2^-24`, and every code
/// is 3, so every value is `2 * 2^-24 = 2^-23` exactly.
#[test]
fn the_smallest_subnormal_scale_decodes_exactly() {
    let decoded = decode(&BLOCK_D);
    assert_eq!(bits(&decoded), BITS_D);
    assert!(decoded.iter().all(|value| value.to_bits() == 0x3400_0000));
    assert_eq!(decoded[0], 2.0f32.powi(-23));
}

/// Block E's scale is the largest finite binary16, 65504, so the code map
/// reaches 131008 without saturating or widening through a different path.
#[test]
fn the_largest_finite_scale_decodes_exactly() {
    let decoded = decode(&BLOCK_E);
    assert_eq!(bits(&decoded), BITS_E);
    assert!(decoded.iter().all(|value| value.is_finite()));
    assert_eq!(
        decoded[..4],
        [-65504.0, 0.0, 65504.0, 131008.0],
        "codes 0..3 under the largest finite scale"
    );
}

/// Rows are block-ordered: value `64 * b + j` comes from block `b`.
#[test]
fn a_row_decodes_block_by_block() {
    let mut row = Vec::with_capacity(2 * Q2_0_BLOCK_BYTES);
    row.extend_from_slice(&BLOCK_B);
    row.extend_from_slice(&BLOCK_E);
    let decoded = decode_q2_0_row(&row).expect("a two-block row must decode");
    assert_eq!(decoded.len(), 2 * QK2_0);
    assert_eq!(bits(&decoded), BITS_B_THEN_E);
    // And the same row one block at a time.
    let mut joined = decode(&BLOCK_B);
    joined.extend(decode(&BLOCK_E));
    assert_eq!(decoded, joined);
}

#[test]
fn row_length_is_enforced() {
    for length in [0, 1, 17, 19, 35, 37] {
        let row = vec![0u8; length];
        assert!(
            decode_q2_0_row(&row).is_err(),
            "a {length}-byte row is not a whole number of 18-byte blocks"
        );
    }
    assert!(decode_q2_0_row(&[0u8; Q2_0_BLOCK_BYTES]).is_ok());
    assert!(decode_q2_0_row(&[0u8; 2 * Q2_0_BLOCK_BYTES]).is_ok());
}

#[test]
fn block_length_is_enforced() {
    for length in [0, 1, 17, 19, 50] {
        let raw = vec![0u8; length];
        assert!(
            decode_q2_0(&raw).is_err(),
            "a {length}-byte block must be refused"
        );
    }
}

#[test]
fn packed_bytes_are_not_mutated_and_decoding_is_repeatable() {
    for (block, _) in reference_blocks() {
        let original = block;
        let first = decode(&block);
        let second = decode(&block);
        assert_eq!(block, original, "decoding must not write to the input");
        assert_eq!(bits(&first), bits(&second));
    }
}

#[cfg(feature = "gguf")]
mod reader {
    use super::{BLOCK_A, BLOCK_E, bits};
    use rustilio_engine::gguf::{Index, Kind};
    use std::io::Cursor;

    fn s(dst: &mut Vec<u8>, text: &str) {
        dst.extend_from_slice(&(text.len() as u64).to_le_bytes());
        dst.extend_from_slice(text.as_bytes());
    }

    /// A one-tensor GGUF v3 header with 16-byte alignment, as the index expects.
    fn header(shape: &[u64], tag: u32) -> Vec<u8> {
        let mut result = b"GGUF\x03\0\0\0".to_vec();
        result.extend_from_slice(&1u64.to_le_bytes());
        result.extend_from_slice(&1u64.to_le_bytes());
        s(&mut result, "general.alignment");
        result.extend_from_slice(&4u32.to_le_bytes());
        result.extend_from_slice(&16u32.to_le_bytes());
        s(&mut result, "w");
        result.extend_from_slice(&(shape.len() as u32).to_le_bytes());
        for dim in shape {
            result.extend_from_slice(&dim.to_le_bytes());
        }
        result.extend_from_slice(&tag.to_le_bytes());
        result.extend_from_slice(&0u64.to_le_bytes());
        result.resize(result.len().div_ceil(16) * 16, 0);
        result
    }

    fn file(shape: &[u64], tag: u32, data: &[&[u8]]) -> Vec<u8> {
        let mut bytes = header(shape, tag);
        for block in data {
            bytes.extend_from_slice(block);
        }
        bytes
    }

    #[test]
    fn the_index_accepts_tag_42_with_the_18_byte_geometry() {
        let bytes = file(&[64, 2], 42, &[&BLOCK_A, &BLOCK_E]);
        let index = Index::parse_prefix(&bytes, bytes.len() as u64).expect("tag 42 is accepted");
        let span = &index.tensors["w"];
        assert_eq!(span.kind(), Kind::Q2_0);
        assert_eq!(span.nbytes(), 36, "2 rows x 1 block x 18 bytes");
        assert_eq!(span.rows(), 2);
        assert_eq!(index.data_offset + 36, bytes.len() as u64);
    }

    #[test]
    fn the_reader_decodes_the_packed_row_against_the_reference() {
        let bytes = file(&[64, 2], 42, &[&BLOCK_A, &BLOCK_E]);
        let index = Index::parse_prefix(&bytes, bytes.len() as u64).expect("index parses");
        let span = &index.tensors["w"];
        let mut source = Cursor::new(bytes.as_slice());
        let rows = span.read_rows(&mut source, 0, 2).expect("both rows read");
        let expected: Vec<u32> = super::BITS_A
            .iter()
            .chain(super::BITS_E.iter())
            .copied()
            .collect();
        assert_eq!(bits(rows.weights()), expected);
        // Row 1 alone is block E: the reader does not re-block across rows.
        let second = span.read_rows(&mut source, 1, 1).expect("row 1 reads");
        assert_eq!(bits(second.weights()), super::BITS_E);
    }

    #[test]
    fn the_geometry_gate_still_rejects_partial_q2_0_rows() {
        // 65 columns is not a whole number of 64-column blocks.
        let bytes = header(&[65, 1], 42);
        let error = Index::parse_prefix(&bytes, bytes.len() as u64).expect_err("65 is partial");
        assert!(
            error.to_string().contains("whole number of blocks"),
            "{error}"
        );
        // The tag before and after 42 stay rejected at index time.
        for tag in [41u32, 43] {
            let bytes = header(&[64, 1], tag);
            let error = Index::parse_prefix(&bytes, bytes.len() as u64)
                .expect_err("unenabled tags stay rejected");
            assert!(
                error.to_string().contains("unsupported tensor type"),
                "{error}"
            );
        }
    }

    #[test]
    fn a_short_file_is_refused_at_index_time_and_row_bounds_are_checked() {
        // The declared extent is two rows of 18 bytes; a file that carries only
        // the first block never reaches the row reader.
        let short = file(&[64, 2], 42, &[&BLOCK_A]);
        let error = Index::parse_prefix(&short, short.len() as u64)
            .expect_err("a 36-byte tensor needs 36 bytes of data");
        assert!(error.to_string().contains("extends beyond"), "{error}");

        // With the full file, the requested row range is still checked first.
        let bytes = file(&[64, 2], 42, &[&BLOCK_A, &BLOCK_E]);
        let index = Index::parse_prefix(&bytes, bytes.len() as u64).expect("index parses");
        let span = &index.tensors["w"];
        assert!(
            span.read_rows(&mut Cursor::new(bytes.as_slice()), 0, 3)
                .is_err()
        );
        assert!(
            span.read_rows(&mut Cursor::new(bytes.as_slice()), 2, 1)
                .is_err()
        );
    }
}
