// completion audit wiring (2027-01-01): requirements this file proves.
// spec: recover-packed-dense-04, recover-packed-dense-05
//   recover-packed-dense-04 - A replay row must match the declared tensor length
//   recover-packed-dense-05 - IQ and K-quant replay preserves tables and scales

//! Queue item 33a — IQ2_XS scalar decoder against independent GGML values.
//!
//! The three blocks below and every expected `f32` bit pattern were produced by
//! calling `dequantize_row_iq2_xs` from the pinned GGML source (`llama.cpp`
//! `b10488-11-g1deefcca3`: `ggml/src/ggml-quants.c:2516`) in a throwaway C
//! harness, not by this crate. The two tables the decoder reads are pinned the
//! same way: their 4096 and 128 bytes are hashed (FNV-1a 64) by the C harness from
//! the `ggml-common.h` data it compiled, and the in-tree copies must hash the
//! same.
//!
//! No model file, no device, no weight download, no `.devgate/` scanner.

use rustilio_engine::quant_codecs::{
    IQ2_XS_BLOCK_BYTES, IQ2XS_GRID, KMASK_IQ2XS, KSIGNS_IQ2XS, QK_K, decode_iq2_xs,
};

/// FNV-1a 64 of the `iq2xs_grid` bytes as the reference reads them: 512 rows of
/// eight bytes, each row the little-endian word order.
const IQ2XS_GRID_FNV1A64: u64 = 0xc9b1ee61e79909bd;

/// FNV-1a 64 of the 128 `ksigns_iq2xs` bytes.
const KSIGNS_IQ2XS_FNV1A64: u64 = 0xf19ba8f8c3292ba5;

/// FNV-1a 64 of the eight `kmask_iq2xs` bytes.
const KMASK_IQ2XS_FNV1A64: u64 = 0x0af7003a53c25e16;

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn block(hex: &str) -> [u8; IQ2_XS_BLOCK_BYTES] {
    assert_eq!(hex.len(), 2 * IQ2_XS_BLOCK_BYTES, "packed block hex length");
    let mut raw = [0u8; IQ2_XS_BLOCK_BYTES];
    for (slot, pair) in raw.iter_mut().zip(hex.as_bytes().chunks(2)) {
        *slot =
            u8::from_str_radix(std::str::from_utf8(pair).expect("ascii"), 16).expect("hex byte");
    }
    raw
}

fn bits(values: &[f32]) -> Vec<u32> {
    values.iter().map(|value| value.to_bits()).collect()
}

/// structured block: d = 1.0, every scales byte 0x31, and four repeating codes
const BLOCK_A_HEX: &str = concat!(
    "003c000000fe01000154000000fe01000154000000fe01000154000000fe0100",
    "0154000000fe01000154000000fe01000154000000fe01000154000000fe0100",
    "01543131313131313131",
);

/// Reference output of `dequantize_row_iq2_xs` for `BLOCK_A_HEX`.
const GOLDEN_A: [u32; QK_K] = [
    0x40400000, 0x40400000, 0x40400000, 0x40400000, 0x40400000, 0x40400000, 0x40400000, 0x40400000,
    0xc0400000, 0xc0400000, 0xc0400000, 0xc0400000, 0xc0400000, 0xc0400000, 0xc0400000, 0xc0400000,
    0x42168000, 0x40e00000, 0x40e00000, 0x40e00000, 0x40e00000, 0x40e00000, 0x40e00000, 0x40e00000,
    0x42168000, 0xc0e00000, 0x40e00000, 0xc0e00000, 0x40e00000, 0xc0e00000, 0x40e00000, 0xc0e00000,
    0x40400000, 0x40400000, 0x40400000, 0x40400000, 0x40400000, 0x40400000, 0x40400000, 0x40400000,
    0xc0400000, 0xc0400000, 0xc0400000, 0xc0400000, 0xc0400000, 0xc0400000, 0xc0400000, 0xc0400000,
    0x42168000, 0x40e00000, 0x40e00000, 0x40e00000, 0x40e00000, 0x40e00000, 0x40e00000, 0x40e00000,
    0x42168000, 0xc0e00000, 0x40e00000, 0xc0e00000, 0x40e00000, 0xc0e00000, 0x40e00000, 0xc0e00000,
    0x40400000, 0x40400000, 0x40400000, 0x40400000, 0x40400000, 0x40400000, 0x40400000, 0x40400000,
    0xc0400000, 0xc0400000, 0xc0400000, 0xc0400000, 0xc0400000, 0xc0400000, 0xc0400000, 0xc0400000,
    0x42168000, 0x40e00000, 0x40e00000, 0x40e00000, 0x40e00000, 0x40e00000, 0x40e00000, 0x40e00000,
    0x42168000, 0xc0e00000, 0x40e00000, 0xc0e00000, 0x40e00000, 0xc0e00000, 0x40e00000, 0xc0e00000,
    0x40400000, 0x40400000, 0x40400000, 0x40400000, 0x40400000, 0x40400000, 0x40400000, 0x40400000,
    0xc0400000, 0xc0400000, 0xc0400000, 0xc0400000, 0xc0400000, 0xc0400000, 0xc0400000, 0xc0400000,
    0x42168000, 0x40e00000, 0x40e00000, 0x40e00000, 0x40e00000, 0x40e00000, 0x40e00000, 0x40e00000,
    0x42168000, 0xc0e00000, 0x40e00000, 0xc0e00000, 0x40e00000, 0xc0e00000, 0x40e00000, 0xc0e00000,
    0x40400000, 0x40400000, 0x40400000, 0x40400000, 0x40400000, 0x40400000, 0x40400000, 0x40400000,
    0xc0400000, 0xc0400000, 0xc0400000, 0xc0400000, 0xc0400000, 0xc0400000, 0xc0400000, 0xc0400000,
    0x42168000, 0x40e00000, 0x40e00000, 0x40e00000, 0x40e00000, 0x40e00000, 0x40e00000, 0x40e00000,
    0x42168000, 0xc0e00000, 0x40e00000, 0xc0e00000, 0x40e00000, 0xc0e00000, 0x40e00000, 0xc0e00000,
    0x40400000, 0x40400000, 0x40400000, 0x40400000, 0x40400000, 0x40400000, 0x40400000, 0x40400000,
    0xc0400000, 0xc0400000, 0xc0400000, 0xc0400000, 0xc0400000, 0xc0400000, 0xc0400000, 0xc0400000,
    0x42168000, 0x40e00000, 0x40e00000, 0x40e00000, 0x40e00000, 0x40e00000, 0x40e00000, 0x40e00000,
    0x42168000, 0xc0e00000, 0x40e00000, 0xc0e00000, 0x40e00000, 0xc0e00000, 0x40e00000, 0xc0e00000,
    0x40400000, 0x40400000, 0x40400000, 0x40400000, 0x40400000, 0x40400000, 0x40400000, 0x40400000,
    0xc0400000, 0xc0400000, 0xc0400000, 0xc0400000, 0xc0400000, 0xc0400000, 0xc0400000, 0xc0400000,
    0x42168000, 0x40e00000, 0x40e00000, 0x40e00000, 0x40e00000, 0x40e00000, 0x40e00000, 0x40e00000,
    0x42168000, 0xc0e00000, 0x40e00000, 0xc0e00000, 0x40e00000, 0xc0e00000, 0x40e00000, 0xc0e00000,
    0x40400000, 0x40400000, 0x40400000, 0x40400000, 0x40400000, 0x40400000, 0x40400000, 0x40400000,
    0xc0400000, 0xc0400000, 0xc0400000, 0xc0400000, 0xc0400000, 0xc0400000, 0xc0400000, 0xc0400000,
    0x42168000, 0x40e00000, 0x40e00000, 0x40e00000, 0x40e00000, 0x40e00000, 0x40e00000, 0x40e00000,
    0x42168000, 0xc0e00000, 0x40e00000, 0xc0e00000, 0x40e00000, 0xc0e00000, 0x40e00000, 0xc0e00000,
];

/// full-range block: pseudo-random d, scales and 16-bit codes
const BLOCK_B_HEX: &str = concat!(
    "01289559555e0394cc977b227d11dd61482e09b20d4cdf76accc3f0b040f09d3",
    "f7731c2c64595a772b22a2152c2cd46447d9d0c55c8776994b97a63ef36a4016",
    "365e5858953452103808",
);

/// Reference output of `dequantize_row_iq2_xs` for `BLOCK_B_HEX`.
const GOLDEN_B: [u32; QK_K] = [
    0x3f082200, 0x3fd4b520, 0xbfd4b520, 0xbf082200, 0x3f082200, 0xbf082200, 0x3f082200, 0xc036edb0,
    0xbf082200, 0xbfd4b520, 0xbf082200, 0xc036edb0, 0x3f082200, 0xbfd4b520, 0x3f082200, 0xbf082200,
    0x3eb02c00, 0xbfecbb20, 0x3eb02c00, 0xbeb02c00, 0x3eb02c00, 0x3eb02c00, 0xbeb02c00, 0xbeb02c00,
    0xbeb02c00, 0xbeb02c00, 0x3eb02c00, 0xbeb02c00, 0x3f89a260, 0x3eb02c00, 0xbf89a260, 0x3fecbb20,
    0xbf082200, 0x3fd4b520, 0x3f082200, 0x3f082200, 0xbfd4b520, 0x4036edb0, 0x3f082200, 0x3f082200,
    0x4036edb0, 0x3f082200, 0x4036edb0, 0xbfd4b520, 0x3f082200, 0x3f082200, 0x4036edb0, 0xbfd4b520,
    0x3f89a260, 0x3f89a260, 0x3f89a260, 0x3eb02c00, 0xbfecbb20, 0xbfecbb20, 0x3f89a260, 0x3fecbb20,
    0xbf89a260, 0xbf89a260, 0xbf89a260, 0x3eb02c00, 0xbeb02c00, 0x3f89a260, 0x3eb02c00, 0x3eb02c00,
    0xbeb02c00, 0x3eb02c00, 0x3fecbb20, 0xbeb02c00, 0xbeb02c00, 0x3eb02c00, 0xbeb02c00, 0x3eb02c00,
    0x3f89a260, 0xbeb02c00, 0xbeb02c00, 0x3f89a260, 0x3eb02c00, 0xbeb02c00, 0x3eb02c00, 0xbeb02c00,
    0xbfedbb60, 0xbfedbb60, 0x404c7310, 0xbfedbb60, 0xbfedbb60, 0xbf182600, 0x404c7310, 0xbf182600,
    0x3f182600, 0xbf182600, 0xc04c7310, 0x3fedbb60, 0x404c7310, 0xbf182600, 0xbfedbb60, 0x3f182600,
    0xbe902400, 0x3f613840, 0xbe902400, 0x3e902400, 0x3e902400, 0x3fc1b060, 0x3e902400, 0x3f613840,
    0xbf613840, 0xbf613840, 0xbf613840, 0x3e902400, 0x3e902400, 0x3e902400, 0x3e902400, 0xbf613840,
    0xbf96a5a0, 0x3e603800, 0x3e603800, 0xbf2f2bc0, 0x3e603800, 0xbe603800, 0xbe603800, 0x3f2f2bc0,
    0xbe603800, 0x3e603800, 0x3f96a5a0, 0xbf96a5a0, 0xbe603800, 0xbf96a5a0, 0x3f96a5a0, 0x3f96a5a0,
    0x3e202800, 0xbefa3e80, 0xbefa3e80, 0x3f5735c0, 0xbe202800, 0x3e202800, 0x3e202800, 0xbe202800,
    0x3e202800, 0x3e202800, 0xbe202800, 0xbefa3e80, 0x3e202800, 0xbefa3e80, 0x3efa3e80, 0xbefa3e80,
    0xbf89a260, 0xbf89a260, 0x3f89a260, 0xbeb02c00, 0xbf89a260, 0xbeb02c00, 0x3f89a260, 0xbf89a260,
    0xbfecbb20, 0x3eb02c00, 0x3eb02c00, 0x3f89a260, 0xbf89a260, 0x3eb02c00, 0x3eb02c00, 0x3eb02c00,
    0x3d002000, 0xbd002000, 0x3dc83200, 0xbd002000, 0x3dc83200, 0x3d002000, 0x3d002000, 0x3e2c2b00,
    0x3dc83200, 0xbdc83200, 0xbd002000, 0x3dc83200, 0xbdc83200, 0x3d002000, 0x3d002000, 0xbd002000,
    0x3dc03000, 0xbdc03000, 0x3f012040, 0x3dc03000, 0xbdc03000, 0xbdc03000, 0x3f012040, 0xbdc03000,
    0x3dc03000, 0x3e962580, 0xbdc03000, 0xbe962580, 0x3e962580, 0xbf012040, 0xbdc03000, 0x3e962580,
    0x3fd4b520, 0xc036edb0, 0x3f082200, 0x4036edb0, 0x4036edb0, 0xbf082200, 0xbfd4b520, 0xc036edb0,
    0xc036edb0, 0xbf082200, 0x3f082200, 0x3fd4b520, 0x3fd4b520, 0x3f082200, 0xbfd4b520, 0xbfd4b520,
    0x3f96a5a0, 0x3e603800, 0xbe603800, 0xbf2f2bc0, 0x3f2f2bc0, 0x3f96a5a0, 0xbf2f2bc0, 0xbf2f2bc0,
    0xbe603800, 0xbe603800, 0x3e603800, 0xbe603800, 0x3e603800, 0x3e603800, 0xbf2f2bc0, 0x3f2f2bc0,
    0xc036edb0, 0xbfd4b520, 0xbfd4b520, 0xc036edb0, 0xbfd4b520, 0x3f082200, 0x3fd4b520, 0xbf082200,
    0xbf082200, 0x3f082200, 0xc036edb0, 0x3f082200, 0xbf082200, 0xc036edb0, 0x4036edb0, 0x3f082200,
    0xbd002000, 0xbd002000, 0x3d002000, 0xbe2c2b00, 0x3e2c2b00, 0x3d002000, 0x3d002000, 0xbd002000,
    0xbe2c2b00, 0xbd002000, 0xbd002000, 0xbd002000, 0x3e2c2b00, 0xbd002000, 0x3d002000, 0xbd002000,
];

/// zero-scale block: d = 0 with non-zero scales and codes
const BLOCK_C_HEX: &str = concat!(
    "00000b30557a9fc4e90e33587da2c7ec11365b80a5caef14395e83a8cdf2173c",
    "6186abd0f51a3f6489aed3f81d42678cb1d6fb20456a8fb4d9fe23486d92b7dc",
    "01261023456789abcdef",
);

/// Reference output of `dequantize_row_iq2_xs` for `BLOCK_C_HEX`.
const GOLDEN_C: [u32; QK_K] = [
    0x00000000, 0x00000000, 0x00000000, 0x80000000, 0x80000000, 0x00000000, 0x00000000, 0x00000000,
    0x80000000, 0x00000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x00000000, 0x80000000,
    0x00000000, 0x80000000, 0x00000000, 0x00000000, 0x00000000, 0x80000000, 0x80000000, 0x80000000,
    0x80000000, 0x80000000, 0x80000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x80000000,
    0x00000000, 0x00000000, 0x80000000, 0x80000000, 0x00000000, 0x80000000, 0x00000000, 0x80000000,
    0x80000000, 0x00000000, 0x00000000, 0x00000000, 0x80000000, 0x00000000, 0x80000000, 0x80000000,
    0x00000000, 0x80000000, 0x80000000, 0x00000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000,
    0x80000000, 0x80000000, 0x00000000, 0x80000000, 0x80000000, 0x00000000, 0x00000000, 0x00000000,
    0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x80000000, 0x80000000,
    0x80000000, 0x00000000, 0x80000000, 0x00000000, 0x00000000, 0x80000000, 0x80000000, 0x00000000,
    0x00000000, 0x80000000, 0x00000000, 0x80000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000,
    0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x00000000, 0x80000000, 0x00000000, 0x80000000,
    0x00000000, 0x00000000, 0x80000000, 0x00000000, 0x80000000, 0x00000000, 0x80000000, 0x80000000,
    0x80000000, 0x00000000, 0x00000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000,
    0x00000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x00000000, 0x00000000, 0x00000000,
    0x80000000, 0x80000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x80000000, 0x80000000,
    0x00000000, 0x00000000, 0x00000000, 0x80000000, 0x00000000, 0x80000000, 0x80000000, 0x80000000,
    0x80000000, 0x00000000, 0x80000000, 0x80000000, 0x00000000, 0x00000000, 0x00000000, 0x80000000,
    0x00000000, 0x80000000, 0x00000000, 0x00000000, 0x80000000, 0x80000000, 0x00000000, 0x80000000,
    0x80000000, 0x80000000, 0x80000000, 0x00000000, 0x80000000, 0x00000000, 0x80000000, 0x80000000,
    0x00000000, 0x00000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000,
    0x80000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x80000000, 0x00000000, 0x00000000,
    0x00000000, 0x80000000, 0x80000000, 0x00000000, 0x00000000, 0x00000000, 0x80000000, 0x80000000,
    0x80000000, 0x80000000, 0x00000000, 0x80000000, 0x00000000, 0x80000000, 0x80000000, 0x80000000,
    0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x80000000, 0x00000000, 0x00000000, 0x80000000,
    0x80000000, 0x00000000, 0x80000000, 0x00000000, 0x80000000, 0x80000000, 0x00000000, 0x00000000,
    0x00000000, 0x80000000, 0x00000000, 0x80000000, 0x80000000, 0x00000000, 0x80000000, 0x00000000,
    0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000, 0x80000000,
    0x00000000, 0x00000000, 0x80000000, 0x00000000, 0x00000000, 0x80000000, 0x00000000, 0x00000000,
    0x80000000, 0x00000000, 0x00000000, 0x80000000, 0x00000000, 0x00000000, 0x80000000, 0x80000000,
    0x00000000, 0x80000000, 0x80000000, 0x80000000, 0x00000000, 0x80000000, 0x80000000, 0x80000000,
    0x80000000, 0x80000000, 0x00000000, 0x00000000, 0x80000000, 0x00000000, 0x00000000, 0x80000000,
];

fn block_a() -> [u8; IQ2_XS_BLOCK_BYTES] {
    block(BLOCK_A_HEX)
}

fn block_b() -> [u8; IQ2_XS_BLOCK_BYTES] {
    block(BLOCK_B_HEX)
}

fn block_c() -> [u8; IQ2_XS_BLOCK_BYTES] {
    block(BLOCK_C_HEX)
}

fn hex(raw: &[u8]) -> String {
    raw.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The 4 KiB grid is the bulk of this codec, and a single mistyped row would only
/// show up on a block that happens to select it. Hashing the whole table against
/// the bytes the C reference was compiled with covers all 512 rows at once.
#[test]
fn grid_table_bytes_match_the_pinned_reference() {
    let mut bytes = Vec::with_capacity(512 * 8);
    for word in IQ2XS_GRID {
        bytes.extend_from_slice(&word.to_le_bytes());
    }
    assert_eq!(bytes.len(), 512 * 8, "512 rows of eight bytes");
    assert_eq!(
        fnv1a64(&bytes),
        IQ2XS_GRID_FNV1A64,
        "iq2xs_grid must hash to the reference bytes"
    );
    // Every row is one of the grid's own magnitudes, so no row can be zero-filled
    // or shifted by a byte and still match. The first row is the reference's
    // `0x0808080808080808`.
    assert_eq!(IQ2XS_GRID[0], 0x0808_0808_0808_0808);
    assert_eq!(IQ2XS_GRID[511], 0x2b2b_2b2b_2b2b_2b2b);
}

#[test]
fn sign_and_mask_tables_match_the_pinned_reference() {
    assert_eq!(fnv1a64(&KSIGNS_IQ2XS), KSIGNS_IQ2XS_FNV1A64, "ksigns_iq2xs");
    assert_eq!(fnv1a64(&KMASK_IQ2XS), KMASK_IQ2XS_FNV1A64, "kmask_iq2xs");
    // The mask is the eight single bits; sign code 0 negates nothing and code 127
    // negates every element.
    assert_eq!(KMASK_IQ2XS, [1, 2, 4, 8, 16, 32, 64, 128]);
    assert_eq!(KSIGNS_IQ2XS[0], 0);
    assert_eq!(KSIGNS_IQ2XS[127], 255);
    // Code 42 is the one block A uses.
    assert_eq!(KSIGNS_IQ2XS[42], 0b1010_1010);
}

/// Block A is hand-derivable, which gives a second path through the same
/// arithmetic: `d = 1.0` and `scales[..] = 0x31`, so the low nibble gives
/// `db = 1.0 * (0.5 + 1) * 0.25 = 0.375` and the high nibble `0.875`. Grid row 0
/// is `0x0808080808080808` (eight 8s); grid row 1 is `0x080808080808082b`, whose
/// little-endian bytes put `0x2b` (43) first and seven 8s behind it.
///
/// Each 32-value sub-block therefore repeats four groups: `[3.0; 8]` ,
/// `[-3.0; 8]`, `[37.625, 7.0 x 7]`, and `[37.625, -7.0, 7.0, -7.0, 7.0, -7.0,
/// 7.0, -7.0]` from sign code 42. The 3.0 and 7.0 split is the low/high nibble
/// selection; 37.625 against 7.0 is the row-1 byte order.
#[test]
fn structured_block_follows_the_reference_arithmetic() {
    let decoded = decode_iq2_xs(&block_a()).expect("IQ2_XS block must decode");
    assert_eq!(decoded.len(), QK_K, "value count");
    for sub in 0..8 {
        let group = &decoded[32 * sub..32 * (sub + 1)];
        assert_eq!(&group[..8], &[3.0; 8], "sub-block {sub}: grid 0, sign 0");
        assert_eq!(
            &group[8..16],
            &[-3.0; 8],
            "sub-block {sub}: grid 0, sign 127"
        );
        assert_eq!(group[16], 37.625, "sub-block {sub}: 0.875 * 43");
        assert_eq!(&group[17..24], &[7.0; 7], "sub-block {sub}: 0.875 * 8");
        assert_eq!(
            &group[24..32],
            &[37.625, -7.0, 7.0, -7.0, 7.0, -7.0, 7.0, -7.0],
            "sub-block {sub}: sign code 42 alternates"
        );
    }
}

#[test]
fn decode_reproduces_the_reference_bits_exactly() {
    for (name, raw, golden) in [
        ("A structured", block_a(), GOLDEN_A),
        ("B full range", block_b(), GOLDEN_B),
        ("C zero scale", block_c(), GOLDEN_C),
    ] {
        let decoded = decode_iq2_xs(&raw).expect("IQ2_XS block must decode");
        assert_eq!(decoded.len(), QK_K, "{name}: value count");
        assert_eq!(bits(&decoded), golden.to_vec(), "{name}: decoded bits");
    }
}

/// With `d = 0` every magnitude is zero, and the reference's
/// `db * grid * -1.0f` yields `-0.0` for the negative half. Block C pins both
/// signed zeros, so a decoder that folds the sign into an absolute value fails
/// here.
#[test]
fn zero_block_scale_keeps_the_reference_signed_zeros() {
    let decoded = decode_iq2_xs(&block_c()).expect("IQ2_XS block must decode");
    let bits = bits(&decoded);
    assert!(
        bits.iter().all(|&b| b == 0x0000_0000 || b == 0x8000_0000),
        "only signed zeros"
    );
    assert!(bits.contains(&0x0000_0000), "+0.0 present");
    assert!(bits.contains(&0x8000_0000), "-0.0 present");
}

/// Only bits 0..9 of a code select the grid row and only bits 9..16 the sign
/// code, so rewriting the high half may change signs but never magnitudes, and
/// sign code 127 must negate exactly the magnitudes sign code 0 produced.
#[test]
fn the_code_high_bits_cannot_move_the_grid_row() {
    let original = block_b();
    let mut masked = original;
    for index in 0..32 {
        let at = 2 + 2 * index;
        let code = u16::from_le_bytes([masked[at], masked[at + 1]]);
        masked[at..at + 2].copy_from_slice(&(code & 511).to_le_bytes());
    }
    let positive = decode_iq2_xs(&masked).expect("sign-code-0 block");
    let signed = decode_iq2_xs(&original).expect("original block");
    assert_eq!(masked.len(), original.len());
    for (index, (&p, &s)) in positive.iter().zip(signed.iter()).enumerate() {
        assert_eq!(
            p.abs().to_bits(),
            s.abs().to_bits(),
            "element {index}: magnitude"
        );
        assert!(p >= 0.0, "element {index}: sign code 0 is positive");
    }

    let mut flipped = masked;
    for index in 0..32 {
        let at = 2 + 2 * index;
        let code = u16::from_le_bytes([flipped[at], flipped[at + 1]]);
        flipped[at..at + 2].copy_from_slice(&(code | (127 << 9)).to_le_bytes());
    }
    let negative = decode_iq2_xs(&flipped).expect("sign-code-127 block");
    let expected: Vec<u32> = bits(&positive).iter().map(|&b| b ^ 0x8000_0000).collect();
    assert_eq!(
        bits(&negative),
        expected,
        "sign code 127 negates every element"
    );
    assert_ne!(hex(&masked), hex(&flipped), "the codes really differ");
}

/// The decoder takes `&[u8]`: the packed block is neither consumed nor widened,
/// and repeated decodes agree with the reference bits.
#[test]
fn packed_bytes_are_not_mutated_and_decoding_is_repeatable() {
    let raw = block_b();
    let before = raw;
    let first = decode_iq2_xs(&raw).expect("IQ2_XS block must decode");
    let second = decode_iq2_xs(&raw).expect("IQ2_XS block must decode again");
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
    let mut row = Vec::with_capacity(2 * IQ2_XS_BLOCK_BYTES);
    row.extend_from_slice(&a);
    row.extend_from_slice(&b);
    let mut decoded = Vec::new();
    for packed in row.as_chunks::<IQ2_XS_BLOCK_BYTES>().0 {
        decoded.extend(decode_iq2_xs(packed).expect("row block"));
    }
    assert_eq!(decoded.len(), 2 * QK_K);
    assert_eq!(bits(&decoded[..QK_K]), GOLDEN_A.to_vec(), "first 256");
    assert_eq!(bits(&decoded[QK_K..]), GOLDEN_B.to_vec(), "second 256");
}

/// A short or long block is refused rather than decoded as if it were an IQ2_XS
/// super-block.
#[test]
fn block_length_is_enforced() {
    let raw = block_a();
    assert!(
        decode_iq2_xs(&raw[..IQ2_XS_BLOCK_BYTES - 1]).is_err(),
        "short block"
    );
    let mut long = raw.to_vec();
    long.push(0);
    assert!(decode_iq2_xs(&long).is_err(), "long block");
}
