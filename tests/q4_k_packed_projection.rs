//! The Q4_K x Q8_K projection, checked on the check path against the codec's own
//! decoder.
//!
//! The operator reduces the stored 144-byte super-blocks against a Q8_K
//! activation without dequantizing them. The proof that it reads the layout the
//! right way is the codec decoder beside it: `quant_codecs::decode_q4_k` turns
//! the same bytes into 256 F32 values by its own loop, and a dot product against
//! those values is the number the projection must reproduce up to the
//! quantization of the activation. The bound is the declared engine-parity class,
//! the class every quantizing path of this engine is judged under.
#![cfg(feature = "gguf")]
use rustilio_engine::{
    gguf::{matvec_q4k_q8k, packed_q4k_blocks},
    oracle::ENGINE_PARITY_PEAK_FRACTION,
    quant_codecs::{Q4_K_BLOCK_BYTES, decode_q4_k},
};

/// One Q4_K super-block from explicit parts, in the stored layout: `d`, `dmin`,
/// twelve packed scale/min bytes, then 128 quant bytes.
fn block(d: f32, dmin: f32, scales: &[(u8, u8); 8], quants: &[u8; 128]) -> Vec<u8> {
    let mut out = vec![0u8; Q4_K_BLOCK_BYTES];
    out[0..2].copy_from_slice(&f16(d).to_le_bytes());
    out[2..4].copy_from_slice(&f16(dmin).to_le_bytes());
    // The inverse of `get_scale_min_k4`: the low six bits of the first four
    // scales and mins live in `scales[0..4]` and `scales[4..8]`; each of the last
    // four keeps its low four bits in the nibble pair at `scales[8 + k]` and its
    // top two bits beside scale/min `k`.
    let mut packed = [0u8; 12];
    for k in 0..4 {
        packed[k] |= scales[k].0 & 0x3f;
        packed[4 + k] |= scales[k].1 & 0x3f;
    }
    for k in 0..4 {
        let (sc, m) = scales[4 + k];
        packed[8 + k] = (sc & 0x0f) | ((m & 0x0f) << 4);
        packed[k] |= (sc >> 4) << 6;
        packed[4 + k] |= (m >> 4) << 6;
    }
    out[4..16].copy_from_slice(&packed);
    out[16..144].copy_from_slice(quants);
    out
}

/// IEEE binary16, nearest even, for the magnitudes this test stores.
fn f16(value: f32) -> u16 {
    let bits = value.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exponent = ((bits >> 23) & 0xff) as i32 - 127 + 15;
    let mantissa = bits & 0x7f_ffff;
    if exponent <= 0 {
        return sign;
    }
    if exponent >= 0x1f {
        return sign | 0x7c00;
    }
    let mut half = sign | ((exponent as u16) << 10) | ((mantissa >> 13) as u16);
    if half & 0x3ff == 0 && mantissa & 0x1fff == 0 {
        return half;
    }
    half = half.wrapping_add(((mantissa >> 12) & 1) as u16);
    half
}

/// A deterministic byte stream, so the block and the activation are not hand
/// written and two runs are the same run.
fn stream(seed: u64) -> impl FnMut() -> u8 {
    let mut state = seed | 1;
    move || {
        state ^= state >> 12;
        state ^= state << 25;
        state ^= state >> 27;
        (state.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 56) as u8
    }
}

/// The activation, in the range a hidden state occupies.
fn activation(cols: usize, seed: u64) -> Vec<f32> {
    let mut next = stream(seed);
    (0..cols)
        .map(|_| (f32::from(next()) / 255.0 - 0.5) * 4.0)
        .collect()
}

/// The reference the projection must reproduce: the codec's own decode, dotted
/// with the same activation in F32.
fn decoded_dot(weights: &[u8], input: &[f32]) -> Vec<f32> {
    let per_row = input.len() / 256;
    weights
        .as_chunks::<Q4_K_BLOCK_BYTES>()
        .0
        .chunks_exact(per_row)
        .map(|row| {
            let mut total = 0.0f64;
            for (block, values) in row.iter().zip(input.as_chunks::<256>().0) {
                let decoded = decode_q4_k(block).expect("the stored block decodes");
                for (weight, value) in decoded.iter().zip(values) {
                    total += f64::from(*weight) * f64::from(*value);
                }
            }
            total as f32
        })
        .collect()
}

/// Two blocks wide, four rows, every scale/min arm exercised: the first four
/// sub-blocks take the low-six-bit arm and the last four the split nibble arm.
fn weight_rows(seed: u64) -> Vec<u8> {
    let mut next = stream(seed);
    let mut out = Vec::new();
    for _ in 0..4 {
        for _ in 0..2 {
            let scales: [(u8, u8); 8] = std::array::from_fn(|_| (1 + next() % 63, next() % 32));
            let quants: [u8; 128] = std::array::from_fn(|_| next());
            out.extend(block(0.0625, 0.03125, &scales, &quants));
        }
    }
    out
}

#[test]
fn the_packed_projection_reproduces_the_codecs_own_decode() {
    let input = activation(512, 0x1234_5678);
    let weights = weight_rows(0x9e37_79b9);
    assert_eq!(packed_q4k_blocks(4, 512, weights.len()).unwrap(), 2);
    let packed = matvec_q4k_q8k(4, 512, &weights, &input).unwrap();
    let reference = decoded_dot(&weights, &input);
    assert_eq!(packed.len(), reference.len());
    let peak = reference.iter().map(|v| v.abs()).fold(0.0f32, f32::max) as f64;
    assert!(peak > 1.0, "the fixture has no signal: {peak:e}");
    let worst = packed
        .iter()
        .zip(&reference)
        .map(|(a, b)| f64::from((a - b).abs()))
        .fold(0.0f64, f64::max);
    let fraction = worst / peak;
    println!(
        "q4_k packed-vs-decoded worst_abs={worst:e} peak={peak:e} peak_fraction={fraction:e} class={ENGINE_PARITY_PEAK_FRACTION:e}"
    );
    // The activation is quantized to Q8_K, so the difference is the activation
    // quant and nothing else: it belongs in the declared class, and the class is
    // never widened here.
    assert!(
        fraction <= ENGINE_PARITY_PEAK_FRACTION,
        "peak fraction {fraction:e} outside the declared class {ENGINE_PARITY_PEAK_FRACTION:e}"
    );
}

/// The selection is read off the same weights, so a different block or row
/// count changes the number and the projection is not returning a constant.
#[test]
fn the_packed_projection_is_a_function_of_the_row_it_reads() {
    let input = activation(512, 0x7f4a_7c15);
    let weights = weight_rows(0x1111_1111);
    let packed = matvec_q4k_q8k(4, 512, &weights, &input).unwrap();
    let mut distinct = std::collections::BTreeSet::new();
    for value in &packed {
        distinct.insert(value.to_bits());
    }
    assert!(
        distinct.len() > 1,
        "four rows produced one value: {packed:?}"
    );
}

/// A shape or length the kernel cannot take is refused by name, never rounded
/// down to a smaller projection.
#[test]
fn a_shape_outside_the_packed_layout_is_refused() {
    let input = activation(512, 1);
    // Complete blocks only: 384 columns is not a whole number of super-blocks.
    let error = packed_q4k_blocks(1, 384, Q4_K_BLOCK_BYTES).unwrap_err();
    assert!(
        error.to_string().contains("Q4_K projection requires whole"),
        "{error}"
    );
    // A packed length that disagrees with the declared shape.
    let weights = weight_rows(2);
    let error = packed_q4k_blocks(4, 512, weights.len() - 1).unwrap_err();
    assert!(
        error.to_string().contains("Q4_K projection requires whole"),
        "{error}"
    );
    // The projection refuses the same length rather than reading past it.
    assert!(matvec_q4k_q8k(4, 512, &weights[..weights.len() - 1], &input).is_err());
    // An input that is not one value per column.
    assert!(matvec_q4k_q8k(4, 512, &weights, &input[..511]).is_err());
}

/// The stored type is one type only: the packed reader refuses a span of
/// another kind instead of interpreting its bytes as Q4_K.
#[test]
fn the_packed_reader_refuses_another_stored_type() {
    use rustilio_engine::gguf::{Index, Kind};

    let mut b = b"GGUF\x03\0\0\0".to_vec();
    let mut metadata: Vec<u8> = Vec::new();
    let key = "general.architecture";
    metadata.extend_from_slice(&(key.len() as u64).to_le_bytes());
    metadata.extend_from_slice(key.as_bytes());
    metadata.extend_from_slice(&8u32.to_le_bytes());
    metadata.extend_from_slice(&10u64.to_le_bytes());
    metadata.extend_from_slice(b"qwen3.8-2b");
    let name = "blk.0.q6k.weight";
    b.extend_from_slice(&1u64.to_le_bytes());
    b.extend_from_slice(&1u64.to_le_bytes());
    b.extend_from_slice(&metadata);
    b.extend_from_slice(&(name.len() as u64).to_le_bytes());
    b.extend_from_slice(name.as_bytes());
    b.extend_from_slice(&1u32.to_le_bytes());
    // A whole super-block of columns at the Q6_K tag.
    b.extend_from_slice(&256u64.to_le_bytes());
    b.extend_from_slice(&(Kind::Q6K as u32).to_le_bytes());
    b.extend_from_slice(&0u64.to_le_bytes());
    let pad = b.len().div_ceil(32) * 32 - b.len();
    b.extend(std::iter::repeat_n(0, pad));
    let index = Index::parse_prefix(&b, b.len() as u64 + 210).expect("the header parses");
    let span = &index.tensors[name];
    assert_eq!(span.kind(), Kind::Q6K);
    // Q6_K bytes are not Q4_K bytes.
    let error = span
        .read_packed_q4k_rows(&mut std::io::Cursor::new(vec![0u8; 210]), 0, 1)
        .unwrap_err();
    assert!(
        error.to_string().contains("packed Q4_K projection"),
        "{error}"
    );
}

// The second anchor, kept from the PT-0022 arithmetic-class slice beside the
// decode proof above: the three blocks `tests/q4_k_row_proof.rs` pins
// bit-for-bit to `dequantize_row_q4_K` from GGML, reduced against their own Q8_K
// activations. Where the class bound above is the declared engine-parity class,
// this leg is the tight one, so a block decode, scale or min term that moved
// would fail here even inside the class.
use rustilio_engine::{
    Backend, Cpu,
    gguf::quantize_q8k,
    quant_codecs::{Q4_K_BLOCK_BYTES as PINNED_BLOCK_BYTES, QK_K, decode_q4_k as decode_pinned},
};

/// The projection reduces integer codes in a different lane order than the F32
/// dot, so the two agree to FP32 rounding, not bit-for-bit. 1e-6 relative was
/// declared before the first run and is not widened.
const RELATIVE: f32 = 1e-6;

fn hex(text: &str) -> Vec<u8> {
    assert_eq!(text.len(), 2 * PINNED_BLOCK_BYTES);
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
fn pinned_stream(seed: u32, len: usize, scale: f32) -> Vec<f32> {
    let mut state = seed;
    (0..len)
        .map(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            ((state >> 8) as f32 / (1 << 24) as f32 - 0.5) * scale
        })
        .collect()
}

/// Every pinned block decodes the same way the pinned decoder does, so a packed
/// row is the F32 reduction of the decoded blocks against the quantized
/// activations.
fn assert_packed_matches_decode(block: &[u8], seed: u32) {
    let input = pinned_stream(seed, QK_K, 4.0);
    let packed = matvec_q4k_q8k(1, QK_K as u32, block, &input).unwrap();
    let decoded = decode_pinned(block).unwrap();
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
    assert_eq!(packed_q4k_blocks(1, cols, packed.len()).unwrap(), 3);
    let input = pinned_stream(99, cols as usize, 3.0);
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
            decode_pinned(block)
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
    let packed = vec![0u8; PINNED_BLOCK_BYTES];
    assert!(matvec_q4k_q8k(1, 128, &packed, &[1.0; 128]).is_err());
    assert!(matvec_q4k_q8k(1, QK_K as u32, &packed[..100], &[1.0; QK_K]).is_err());
    assert!(matvec_q4k_q8k(0, QK_K as u32, &packed, &[]).is_err());
    assert!(matvec_q4k_q8k(1, QK_K as u32, &packed, &[f32::NAN; QK_K]).is_err());
    assert!(matvec_q4k_q8k(2, QK_K as u32, &packed, &[1.0; QK_K]).is_err());
}

#[test]
fn the_reference_backend_reduces_a_packed_row_with_its_own_kernel() {
    let block = pinned_blocks()[1].clone();
    let input = pinned_stream(7, QK_K, 2.0);
    assert!(Cpu.supports_q4k_q8k());
    let via_backend = Cpu.matvec_q4k_q8k(1, QK_K as u32, &block, &input).unwrap();
    let direct = matvec_q4k_q8k(1, QK_K as u32, &block, &input).unwrap();
    assert_eq!(via_backend, direct);
}
