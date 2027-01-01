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
    weights
        .chunks_exact(Q4_K_BLOCK_BYTES * (input.len() / 256))
        .map(|row| {
            let mut total = 0.0f64;
            for (block, values) in row
                .chunks_exact(Q4_K_BLOCK_BYTES)
                .zip(input.chunks_exact(256))
            {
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
