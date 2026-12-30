#![cfg(feature = "qwen-tokenizer")]

use rustilio_engine::{
    Backend, Cpu, KvType, Matrix,
    gguf::{Index, TensorSpan},
    packed_decoder::{BlockOutput, PreparedBaseDecoder},
    qwen35_head::PreparedLmHead,
};
use std::{
    collections::BTreeMap,
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};

const PROMPT: [u32; 28] = [
    248045, 8678, 198, 248046, 198, 248045, 846, 198, 657, 279, 6511, 314, 9338, 13, 21134, 440,
    799, 3299, 13, 248046, 198, 248045, 74455, 198, 248068, 271, 248069, 271,
];

struct Tensor {
    shape: [u64; 4],
    values: Vec<f32>,
}

fn tensors() -> BTreeMap<String, Tensor> {
    let path = PathBuf::from(std::env::var_os("RUSTILIO_Q35_INTERMEDIATES").unwrap());
    let mut bytes = Vec::new();
    File::open(path).unwrap().read_to_end(&mut bytes).unwrap();
    assert_eq!(&bytes[..8], b"Q35TEN1\0");
    let mut at = 8;
    let take = |at: &mut usize, n: usize| {
        let result = &bytes[*at..*at + n];
        *at += n;
        result
    };
    let mut result = BTreeMap::new();
    while at < bytes.len() {
        let name_len = u32::from_le_bytes(take(&mut at, 4).try_into().unwrap()) as usize;
        let name = String::from_utf8(take(&mut at, name_len).to_vec()).unwrap();
        let n_dims = u32::from_le_bytes(take(&mut at, 4).try_into().unwrap());
        assert!((1..=4).contains(&n_dims));
        let mut shape = [1; 4];
        for dim in &mut shape {
            *dim = u64::from_le_bytes(take(&mut at, 8).try_into().unwrap());
        }
        let n_bytes = u64::from_le_bytes(take(&mut at, 8).try_into().unwrap()) as usize;
        let values = take(&mut at, n_bytes)
            .as_chunks::<4>()
            .0
            .iter()
            .map(|x| f32::from_le_bytes(*x))
            .collect();
        // The first occurrence is the 28-token prompt; the second is forced decode.
        result.entry(name).or_insert(Tensor { shape, values });
    }
    result
}

fn last_row(tensor: &Tensor) -> &[f32] {
    let width = tensor.shape[0] as usize;
    let rows = tensor.values.len() / width;
    &tensor.values[(rows - 1) * width..]
}

fn compare_values(name: &str, expected: &[f32], actual: &[f32]) {
    assert_eq!(expected.len(), actual.len(), "{name}");
    let max = expected
        .iter()
        .zip(actual)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0f32, f32::max);
    let mean = expected
        .iter()
        .zip(actual)
        .map(|(a, b)| (a - b).abs())
        .sum::<f32>()
        / actual.len() as f32;
    let rms = (expected.iter().map(|x| x * x).sum::<f32>() / expected.len() as f32).sqrt();
    eprintln!("{name:32} max_abs={max:.8e} mean_abs={mean:.8e} reference_rms={rms:.8e}");
}

fn compare(reference: &BTreeMap<String, Tensor>, name: &str, actual: &[f32]) {
    compare_values(name, last_row(&reference[name]), actual);
}

struct Q8ActivationCpu;
impl Backend for Q8ActivationCpu {
    fn matvec(&self, weights: Matrix<'_>, input: &[f32]) -> rustilio_engine::Result<Vec<f32>> {
        weights.check_input(input)?;
        if weights.rows() == 16 {
            return Cpu.matvec(weights, input);
        }
        let mut quantized = Vec::with_capacity(input.len());
        for block in input.as_chunks::<256>().0 {
            let mut signed_max = 0.0f32;
            let mut abs_max = 0.0f32;
            for &x in block {
                if x.abs() > abs_max {
                    abs_max = x.abs();
                    signed_max = x;
                }
            }
            if abs_max == 0.0 {
                quantized.extend(std::iter::repeat_n(0.0, 256));
                continue;
            }
            let inverse_scale = -127.0 / signed_max;
            let scale = 1.0 / inverse_scale;
            quantized.extend(
                block
                    .iter()
                    .map(|&x| (inverse_scale * x).round().min(127.0) * scale),
            );
        }
        Cpu.matvec(weights, &quantized)
    }
}

fn project(file: &mut File, span: &TensorSpan, input: &[f32], backend: &dyn Backend) -> Vec<f32> {
    let mut output = Vec::with_capacity(span.rows() as usize);
    for start in (0..span.rows()).step_by(128) {
        let count = 128.min(span.rows() - start);
        let tile = span.read_rows(file, start, count as u32).unwrap();
        let matrix = Matrix::new(count as u32, span.shape()[0] as u32, tile.weights()).unwrap();
        output.extend(backend.matvec(matrix, input).unwrap());
    }
    output
}

fn q8_blocks(input: &[f32]) -> Vec<(f32, [i8; 256])> {
    input
        .as_chunks::<256>()
        .0
        .iter()
        .map(|block| {
            let mut signed_max = 0.0f32;
            let mut abs_max = 0.0f32;
            for &x in block {
                if x.abs() > abs_max {
                    abs_max = x.abs();
                    signed_max = x;
                }
            }
            let mut qs = [0i8; 256];
            if abs_max == 0.0 {
                return (0.0, qs);
            }
            let inverse_scale = -127.0 / signed_max;
            let scale = 1.0 / inverse_scale;
            for (q, &x) in qs.iter_mut().zip(block) {
                *q = (inverse_scale * x).round().min(127.0) as i8;
            }
            (scale, qs)
        })
        .collect()
}

fn q6k_q8k_accumulate(block: &[u8], activation: &(f32, [i8; 256]), sums: &mut [f32; 8]) {
    let mut a = [0i8; 256];
    for half in 0..2 {
        let ql = half * 64;
        let qh = 128 + half * 32;
        let y = half * 128;
        for l in 0..32 {
            let low = block[ql + l];
            let high = block[ql + l + 32];
            let high_bits = block[qh + l];
            a[y + l] = ((low & 0x0f) | ((high_bits & 3) << 4)) as i8 - 32;
            a[y + l + 32] = ((high & 0x0f) | (((high_bits >> 2) & 3) << 4)) as i8 - 32;
            a[y + l + 64] = ((low >> 4) | (((high_bits >> 4) & 3) << 4)) as i8 - 32;
            a[y + l + 96] = ((high >> 4) | (((high_bits >> 6) & 3) << 4)) as i8 - 32;
        }
    }
    let mut accum = [0i32; 8];
    for group in 0..16 {
        let scale = i32::from(block[192 + group] as i8);
        for (lane, slot) in accum.iter_mut().enumerate() {
            let index = group * 16 + lane;
            let pair = i32::from(activation.1[index]) * i32::from(a[index])
                + i32::from(activation.1[index + 8]) * i32::from(a[index + 8]);
            *slot += scale * pair;
        }
    }
    let d = half::f16::from_le_bytes([block[208], block[209]]).to_f32() * activation.0;
    for l in 0..8 {
        sums[l] += d * accum[l] as f32;
    }
}

fn packed_project(file: &mut File, span: &TensorSpan, input: &[f32]) -> Vec<f32> {
    assert_eq!(span.kind(), rustilio_engine::gguf::Kind::Q6K);
    assert_eq!(span.shape()[0] % 256, 0);
    let activations = q8_blocks(input);
    let row_bytes = activations.len() * 210;
    let mut raw = vec![0u8; row_bytes];
    let mut output = Vec::with_capacity(span.rows() as usize);
    for row in 0..span.rows() {
        file.seek(SeekFrom::Start(span.offset() + row * row_bytes as u64))
            .unwrap();
        file.read_exact(&mut raw).unwrap();
        let mut sums = [0.0f32; 8];
        for (weights, activation) in raw.as_chunks::<210>().0.iter().zip(&activations) {
            q6k_q8k_accumulate(weights, activation, &mut sums);
        }
        output.push(sums.into_iter().fold(0.0, |sum, x| sum + x));
    }
    output
}

fn compare_layer(reference: &BTreeMap<String, Tensor>, layer: usize, output: &BlockOutput) {
    compare(
        reference,
        &format!("attn_norm-{layer}"),
        &output.normalized_input,
    );
    let mixer = if (layer + 1).is_multiple_of(4) {
        "attn_output"
    } else {
        "linear_attn_out"
    };
    if mixer == "linear_attn_out" {
        compare(
            reference,
            &format!("final_output-{layer}"),
            &output.pre_output,
        );
    }
    compare(reference, &format!("{mixer}-{layer}"), &output.mixer);
    compare(
        reference,
        &format!("attn_residual-{layer}"),
        &output.mixer_residual,
    );
    compare(
        reference,
        &format!("attn_post_norm-{layer}"),
        &output.normalized_pre_ffn,
    );
    compare(reference, &format!("ffn_out-{layer}"), &output.ffn);
    compare(reference, &format!("l_out-{layer}"), &output.values);
}

fn first_projection_arithmetic() {
    let model = PathBuf::from(std::env::var_os("RUSTILIO_Q35_MODEL").unwrap());
    let index = Index::inspect(Path::new(&model)).unwrap();
    let mut file = File::open(&model).unwrap();
    let reference = tensors();
    let normalized = last_row(&reference["attn_norm-0"]);
    for (suffix, captured) in [
        ("attn_qkv.weight", "linear_attn_qkv_mixed-0"),
        ("attn_gate.weight", "z-0"),
    ] {
        let span = &index.tensors[&format!("blk.0.{suffix}")];
        let packed = packed_project(&mut file, span, normalized);
        compare_values(
            &format!("packed generic {captured}"),
            last_row(&reference[captured]),
            &packed,
        );
        for (label, backend) in [
            ("FP32", &Cpu as &dyn Backend),
            ("Q8 activation", &Q8ActivationCpu),
        ] {
            let actual = project(&mut file, span, normalized, backend);
            compare_values(
                &format!("{label} {captured}"),
                last_row(&reference[captured]),
                &actual,
            );
        }
    }
}

#[test]
#[ignore = "live-lane LQ-004: diagnostic requiring the pinned model and independent intermediate capture"]
fn compare_first_projection_arithmetic() {
    first_projection_arithmetic();
}

fn compare_intermediates(backend: &dyn Backend) {
    let model = PathBuf::from(std::env::var_os("RUSTILIO_Q35_MODEL").unwrap());
    let index = Index::inspect(Path::new(&model)).unwrap();
    let mut file = File::open(&model).unwrap();
    let reference = tensors();
    let decoder =
        PreparedBaseDecoder::prepare_file_backed(&index, &mut file, backend, KvType::Q4_0).unwrap();
    let head = PreparedLmHead::bind(&index, backend).unwrap();
    let mut session = decoder.start(128).unwrap();
    for &token in &PROMPT[..PROMPT.len() - 1] {
        session.step_token(&mut file, token).unwrap();
    }
    let result = head
        .step(&mut session, &mut file, PROMPT[PROMPT.len() - 1])
        .unwrap();
    for (layer, output) in result.base.layers.iter().enumerate() {
        compare_layer(&reference, layer, output);
    }
    compare(&reference, "result_norm", &result.base.hidden);
}

#[test]
#[ignore = "live-lane LQ-005: requires the pinned model and independent intermediate tensor capture"]
fn compare_real_qwen35_intermediates() {
    compare_intermediates(&Cpu);
}

#[test]
#[ignore = "live-lane LQ-006: diagnostic requiring the pinned model and independent intermediate capture"]
fn compare_q8_activation_intermediates() {
    compare_intermediates(&Q8ActivationCpu);
}
