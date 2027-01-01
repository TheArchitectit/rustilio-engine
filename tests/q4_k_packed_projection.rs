#![cfg(feature = "gguf")]

//! The packed Q4_K x Q8_K projection against the already-pinned Q4_K decoder.
//!
//! `tests/q4_k_row_proof.rs` pins `quant_codecs::decode_q4_k` bit-for-bit to
//! `dequantize_row_q4_K` from GGML. This test holds the projection to the same
//! anchor from the other side: for every block it requires the packed kernel to
//! reproduce the F32 reduction of that decoded block against the same Q8_K
//! activations, so the only difference the packing may introduce is the FP32
//! reduction order, never a different block decode, scale or min term.
//!
//! No model file, no device, no weight download.

use rustilio_engine::{
    Backend, Cpu,
    gguf::{matvec_q4k_q8k, packed_blocks_q4k, quantize_q8k},
    quant_codecs::{Q4_K_BLOCK_BYTES, QK_K, decode_q4_k},
};

/// The projection reduces integer codes in a different lane order than the F32
/// dot, so the two agree to FP32 rounding, not bit-for-bit. 1e-6 relative was
/// declared before the first run.
const RELATIVE: f32 = 1e-6;

fn hex(text: &str) -> Vec<u8> {
    assert_eq!(text.len(), 2 * Q4_K_BLOCK_BYTES);
    text.as_bytes()
        .chunks(2)
        .map(|p| u8::from_str_radix(std::str::from_utf8(p).unwrap(), 16).unwrap())
        .collect()
}

/// The three blocks `tests/q4_k_row_proof.rs` pins to the GGML reference:
/// a scaled block with the high scale bits exercised, a full-range block and a
/// block whose `d` is zero so only the min term survives.
fn pinned_blocks() -> Vec<Vec<u8>> {
    vec![
        hex(concat!(
            "003c0034c142830491a2530415263748abababababababababababababababab",
            "abababababababababababababababababababababababababababababababab",
            "abababababababababababababababababababababababababababababababab",
            "abababababababababababababababababababababababababababababababab",
            "abababababababababababababababab",
        )),
        hex(concat!(
            "00200019e85748ebd7fe4f76eefd7ee125cb34317dd9b033fc2e133c244cdfce",
            "73b192676bdfae898a54b1b252921d644117701dd9652c5f98facfa80058db7a",
            "8ffdce53c76b2ab526206d1e2e9e19105d63ac0935f1a88b34c68b14dc64d726",
            "ab490a3f23f7a6e1c2ec298a0aaa15bc79afe8f5917d24b7d0924780b870d3d2",
            "c795462b7f83220d5eb8e5f6e6b61168",
        )),
        hex(concat!(
            "00000040fda4edac7cb3f4ffe7defffefa84a162c2c20d14b14760cd49951c0f",
            "082abf587088cb2aff2dbe03379b1a6596505dce9ece09c0cd939cb9a521983b",
            "a4f67bc44c94c7d61b79faef93279691321c193a7ada056ce9dfd8a501ad1467",
            "6a8e2c5a3d1a7c8c1e5f7d0cb0e8ba305ef8ddb0f3b25dd9ba1a86f3ca7a11b0",
            "e0cd2b0cb1204d62b7a54cd09b70ad7c",
        )),
    ]
}

/// A deterministic stream, so a failure reproduces without a fixture file.
fn stream(seed: u32, len: usize, scale: f32) -> Vec<f32> {
    let mut state = seed;
    (0..len)
        .map(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            ((state >> 8) as f32 / (1 << 24) as f32 - 0.5) * scale
        })
        .collect()
}

/// Every block decodes the same way the pinned decoder does, so a packed row is
/// the F32 reduction of the decoded blocks against the quantized activations.
fn assert_packed_matches_decode(block: &[u8], seed: u32) {
    let input = stream(seed, QK_K, 4.0);
    let packed = matvec_q4k_q8k(1, QK_K as u32, block, &input).unwrap();
    let decoded = decode_q4_k(block).unwrap();
    let (scale, codes) = quantize_q8k(&input);
    let want: f32 = decoded
        .iter()
        .zip(codes)
        .map(|(weight, code)| weight * (scale * f32::from(code)))
        .sum();
    assert!(want.abs() > 1e-6, "the case must not be degenerate: {want}");
    let error = (packed[0] - want).abs() / want.abs().max(1e-6);
    assert!(
        error <= RELATIVE,
        "packed {} vs decoded {want} relative {error:e}",
        packed[0]
    );
}

#[test]
fn the_pinned_blocks_reduce_as_their_decoded_form() {
    for (seed, block) in pinned_blocks().iter().enumerate() {
        assert_packed_matches_decode(block, seed as u32 + 1);
    }
}

#[test]
fn a_whole_matrix_row_reduces_block_by_block() {
    // One row of three blocks: the projection must not carry a scale or a min
    // term across a block boundary.
    let blocks = pinned_blocks();
    let packed: Vec<u8> = blocks.iter().flatten().copied().collect();
    let cols = 3 * QK_K as u32;
    assert_eq!(packed_blocks_q4k(1, cols, packed.len()).unwrap(), 3);
    let input = stream(99, cols as usize, 3.0);
    let got = matvec_q4k_q8k(1, cols, &packed, &input).unwrap();
    let quantized: Vec<(f32, [i8; QK_K])> = input
        .as_chunks::<QK_K>()
        .0
        .iter()
        .map(|chunk| quantize_q8k(chunk))
        .collect();
    let want: f32 = blocks
        .iter()
        .zip(&quantized)
        .map(|(block, (scale, codes))| {
            decode_q4_k(block)
                .unwrap()
                .iter()
                .zip(codes)
                .map(|(weight, code)| weight * (scale * f32::from(*code)))
                .sum::<f32>()
        })
        .sum();
    assert!(want.abs() > 1e-6);
    assert!(
        (got[0] - want).abs() <= RELATIVE * want.abs(),
        "{got:?} vs {want}"
    );
}

#[test]
fn a_shape_that_is_not_whole_blocks_is_refused() {
    let packed = vec![0u8; Q4_K_BLOCK_BYTES];
    assert!(matvec_q4k_q8k(1, 128, &packed, &[1.0; 128]).is_err());
    assert!(matvec_q4k_q8k(1, QK_K as u32, &packed[..100], &[1.0; QK_K]).is_err());
    assert!(matvec_q4k_q8k(0, QK_K as u32, &packed, &[]).is_err());
    assert!(matvec_q4k_q8k(1, QK_K as u32, &packed, &[f32::NAN; QK_K]).is_err());
    assert!(matvec_q4k_q8k(2, QK_K as u32, &packed, &[1.0; QK_K]).is_err());
}

#[test]
fn the_reference_backend_reduces_a_packed_row_with_its_own_kernel() {
    let block = pinned_blocks()[1].clone();
    let input = stream(7, QK_K, 2.0);
    assert!(Cpu.supports_q4k_q8k());
    let via_backend = Cpu.matvec_q4k_q8k(1, QK_K as u32, &block, &input).unwrap();
    let direct = matvec_q4k_q8k(1, QK_K as u32, &block, &input).unwrap();
    assert_eq!(via_backend, direct);
}
