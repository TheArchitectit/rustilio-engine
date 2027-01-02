#![cfg(all(unix, feature = "gguf", feature = "cuda"))]
// spec: product-accelerator-10, product-accelerator-02
//! LQ-018 diagnosis: which step of the calibration chain produces the
//! device-to-oracle difference.
//!
//! This is a diagnostic, not a product row. It runs the same pinned prompt and
//! the same two compared positions of case S-1 through four paths that share
//! the model code and differ only in one declared arithmetic choice, so the
//! difference can be attributed instead of guessed:
//!
//! | path | activations at a Q6_K projection | reduction |
//! | --- | --- | --- |
//! | oracle (`src/oracle`) | exact F32 | scalar F32 |
//! | `ExactF32Cpu` | exact F32 (the engine's F32 decode arm) | scalar F32 |
//! | `Cpu` | Q8_K | generic scalar lanes |
//! | `Cuda` | Q8_K | device kernel |
//!
//! The oracle carries its own Q6_K decoder and shares no code with the engine;
//! `ExactF32Cpu` runs the engine's own block code, so a difference there would
//! be a defect in the chain rather than a precision choice. `Cpu` and `Cuda`
//! are the same operator declaration on two backends, so a difference there is
//! the device kernel. Every comparison prints one line; a run is its own
//! record and no number here is a pass condition.
//!
//! Gated on `RUSTILIO_CALIBRATION_MODEL`. Nothing downloads and nothing is
//! chosen: a host without the pinned artifact runs nothing.

use std::cell::RefCell;
use std::io::Read;
use std::path::PathBuf;
use std::rc::Rc;

use rustilio_engine::artifact::HeldArtifact;
use rustilio_engine::cuda::Cuda;
use rustilio_engine::gguf::{Index, MAX_HEADER_BYTES};
use rustilio_engine::oracle::{Oracle, Pins};
use rustilio_engine::packed_generate::FileBackedQwen35;
use rustilio_engine::residency::RangeCache;
use rustilio_engine::{Backend, Cpu, KvType, Matrix, PreparedModel, Result};

const CASE: &str = "S-1";

/// The engine's own block arithmetic with exact F32 activations: the declared
/// kernel is declined by name, so every Q6_K projection takes the engine's F32
/// decode arm instead of the Q8_K kernel.
struct ExactF32Cpu;

impl Backend for ExactF32Cpu {
    fn matvec(&self, weights: Matrix<'_>, input: &[f32]) -> Result<Vec<f32>> {
        Cpu.matvec(weights, input)
    }
    fn supports_f32_vector(&self) -> bool {
        true
    }
    fn scale_f32_vector(&self, vector: &[f32], input: &[f32]) -> Result<Vec<f32>> {
        Cpu.scale_f32_vector(vector, input)
    }
}

fn artifact() -> PathBuf {
    PathBuf::from(
        std::env::var_os("RUSTILIO_CALIBRATION_MODEL")
            .unwrap_or_else(|| panic!("RUSTILIO_CALIBRATION_MODEL is not set")),
    )
}

/// The four paths' logits at the compared positions, in the order the oracle
/// scores them: the last prompt position, then the logits after the expected
/// token.
fn run(
    backend: &dyn Backend,
    kv: KvType,
    path: &PathBuf,
    prompt: &[u32],
    expected: &[u32],
) -> Vec<Vec<f32>> {
    use std::fs::File;

    let mut source = File::open(path).unwrap();
    let mut prefix = Vec::new();
    (&mut source)
        .take(MAX_HEADER_BYTES as u64)
        .read_to_end(&mut prefix)
        .unwrap();
    let len = std::fs::metadata(path).unwrap().len();
    let index = Index::parse_prefix(&prefix, len).unwrap();
    let cache = Rc::new(RefCell::new(RangeCache::from_env()));
    let open = || File::open(path).map_err(|e| rustilio_engine::Error::Backend(format!("{e}")));
    let model = FileBackedQwen35::prepare(
        &index,
        open,
        backend,
        prompt.len() + expected.len() + 1,
        kv,
        cache,
    )
    .unwrap();
    let mut session = model.start().unwrap();
    let mut logits = vec![session.prefill(prompt).unwrap()];
    for &token in expected {
        logits.push(session.decode(token).unwrap());
    }
    logits
}

fn scale(logits: &[f32]) -> (f32, f32) {
    let max = logits.iter().fold(f32::MIN, |a, &b| a.max(b));
    let mut top = [f32::MIN; 2];
    for &x in logits {
        if x > top[0] {
            top = [x, top[0]];
        } else if x > top[1] {
            top[1] = x;
        }
    }
    (max, top[0] - top[1])
}

fn report(kv: &str, label: &str, position: usize, reference: &[f32], actual: &[f32]) {
    let max_abs = reference
        .iter()
        .zip(actual)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0_f32, f32::max);
    let rms = (reference.iter().map(|x| x * x).sum::<f32>() / reference.len() as f32).sqrt();
    let (peak, margin) = scale(reference);
    eprintln!(
        "PAIR position={position} {kv} {label:>22} max_abs={max_abs:.6e} reference_peak={peak:.6e} \
         top2_margin={margin:.6e} reference_rms={rms:.6e} max_abs_over_peak={:.6e}",
        f64::from(max_abs) / f64::from(peak.abs()),
    );
}

fn one_ulp_of_activation_moves_a_q8k_projection_by_a_step() {
    use rustilio_engine::gguf::{Index, TensorSpan, quantize_q8k};
    use std::fs::File;

    let path = artifact();
    let mut prefix = Vec::new();
    let mut source = File::open(&path).unwrap();
    (&mut source)
        .take(MAX_HEADER_BYTES as u64)
        .read_to_end(&mut prefix)
        .unwrap();
    let len = std::fs::metadata(&path).unwrap().len();
    let index = Index::parse_prefix(&prefix, len).unwrap();
    let span: &TensorSpan = &index.tensors["blk.0.attn_qkv.weight"];
    let cols = span.shape()[0] as u32;
    let rows = 64_u32;
    let packed = span.read_packed_q6k_rows(&mut source, 0, rows).unwrap();
    let embedding = &index.tensors["token_embd.weight"];
    let base = embedding
        .read_rows(&mut source, 248045, 1)
        .unwrap()
        .weights()
        .to_vec();

    // The smallest changes a different reduction order can make: every value
    // one representable F32 up, and then the whole vector by one part in 10^6.
    let exact = span.read_rows(&mut source, 0, rows).unwrap();
    let q8 = |x: &[f32]| Cpu.matvec_q6k_q8k(rows, cols, &packed, x).unwrap();
    let base_q8 = q8(&base);
    let base_exact = exact.matvec(&Cpu, &base).unwrap();
    let peak = base.iter().fold(0.0_f32, |a, b| a.max(b.abs()));
    // A perturbation that keeps each element's position inside its quantizing
    // block, unlike a uniform scale: the sign alternates, so requantization
    // cannot cancel it.
    let jitter = |relative: f32| -> Vec<f32> {
        base.iter()
            .enumerate()
            .map(|(i, x)| x + peak * relative * if i.is_multiple_of(2) { 1.0 } else { -1.0 })
            .collect()
    };
    for (label, nudged) in [
        ("peak x 1e-7", jitter(1e-7)),
        ("peak x 1e-6", jitter(1e-6)),
        ("peak x 1e-5", jitter(1e-5)),
        ("peak x 1e-4", jitter(1e-4)),
    ] {
        let moved = base
            .iter()
            .zip(&nudged)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f32::max);
        let flipped: usize = base
            .as_chunks::<256>()
            .0
            .iter()
            .zip(nudged.as_chunks::<256>().0)
            .map(|(a, b)| {
                let (_, left) = quantize_q8k(a);
                let (_, right) = quantize_q8k(b);
                left.iter().zip(&right).filter(|(x, y)| x != y).count()
            })
            .sum();
        let f32_move = exact
            .matvec(&Cpu, &nudged)
            .unwrap()
            .iter()
            .zip(&base_exact)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0_f32, f32::max);
        let q8_move = q8(&nudged)
            .iter()
            .zip(&base_q8)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0_f32, f32::max);
        eprintln!(
            "ULP activation_move={moved:.6e} q8_codes_flipped={flipped} \
             projection_move_exact_f32={f32_move:.6e} projection_move_q6k_q8k={q8_move:.6e} ({label})"
        );
    }
}

fn the_first_layer_two_backends_diverge() {
    use rustilio_engine::gguf::Index;
    use rustilio_engine::packed_decoder::{BlockOutput, PreparedBaseDecoder};
    use rustilio_engine::qwen35_head::PreparedLmHead;
    use std::fs::File;

    let path = artifact();
    let pin_file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/graph_oracle/q35_pins.bin");
    let pins = Pins::load(&std::fs::read(&pin_file).unwrap()).unwrap();
    let case = pins.cases.iter().find(|case| case.id == CASE).unwrap();

    let layers = |backend: &dyn Backend| -> Vec<BlockOutput> {
        let index = Index::inspect(&path).unwrap();
        let mut file = File::open(&path).unwrap();
        let decoder =
            PreparedBaseDecoder::prepare_file_backed(&index, &mut file, backend, KvType::F16)
                .unwrap();
        let head = PreparedLmHead::bind(&index, backend).unwrap();
        let mut session = decoder.start(128).unwrap();
        for &token in &case.prompt[..case.prompt.len() - 1] {
            session.step_token(&mut file, token).unwrap();
        }
        head.step(&mut session, &mut file, case.prompt[case.prompt.len() - 1])
            .unwrap()
            .base
            .layers
    };

    let cpu = layers(&Cpu);
    let device = Cuda::new(0).expect("the stock device opens");
    let gpu = layers(&device);
    assert_eq!(cpu.len(), gpu.len());
    for (layer, (a, b)) in cpu.iter().zip(&gpu).enumerate() {
        for (name, expected, actual) in [
            ("normalized_input", &a.normalized_input, &b.normalized_input),
            ("mixer_residual", &a.mixer_residual, &b.mixer_residual),
            ("values", &a.values, &b.values),
        ] {
            let worst = expected
                .iter()
                .zip(actual)
                .map(|(x, y)| (x - y).abs())
                .fold(0.0_f32, f32::max);
            eprintln!("LAYER layer={layer} {name:>18} max_abs={worst:.6e}");
        }
    }
}

fn one_real_q6k_projection_on_the_device_is_the_cpu_operator() {
    use rustilio_engine::gguf::{Index, TensorSpan};
    use std::fs::File;

    let path = artifact();
    let mut prefix = Vec::new();
    let mut source = File::open(&path).unwrap();
    (&mut source)
        .take(MAX_HEADER_BYTES as u64)
        .read_to_end(&mut prefix)
        .unwrap();
    let len = std::fs::metadata(&path).unwrap().len();
    let index = Index::parse_prefix(&prefix, len).unwrap();
    let span: &TensorSpan = &index.tensors["blk.0.attn_qkv.weight"];
    assert_eq!(span.kind(), rustilio_engine::gguf::Kind::Q6K);
    let cols = span.shape()[0] as u32;
    let rows = 128_u32;
    let packed = span.read_packed_q6k_rows(&mut source, 0, rows).unwrap();
    // A real activation: the embedding row of the first prompt token, decoded
    // the same way the block chain reads it.
    let embedding = &index.tensors["token_embd.weight"];
    let x = embedding
        .read_rows(&mut source, 248045, 1)
        .unwrap()
        .weights()
        .to_vec();
    assert_eq!(x.len(), cols as usize);

    let exact = span
        .read_rows(&mut source, 0, rows)
        .unwrap()
        .matvec(&Cpu, &x)
        .unwrap();
    let cpu = Cpu.matvec_q6k_q8k(rows, cols, &packed, &x).unwrap();
    let device = Cuda::new(0).expect("the stock device opens");
    let cuda = device.matvec_q6k_q8k(rows, cols, &packed, &x).unwrap();
    let split = device
        .matvec_q6k_q8k_batch(rows, cols, &packed, &[&x])
        .unwrap()
        .pop()
        .unwrap();

    for (label, actual) in [
        ("Cpu Q8_K vs exact", &cpu),
        ("Cuda Q8_K vs exact", &cuda),
        ("Cuda split vs exact", &split),
        ("Cuda vs Cpu Q8_K", &cpu),
    ] {
        let reference = match label {
            "Cuda vs Cpu Q8_K" => &cpu,
            _ => &exact,
        };
        let worst = reference
            .iter()
            .zip(actual)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0_f32, f32::max);
        let relative = reference
            .iter()
            .zip(actual)
            .map(|(a, b)| (a - b).abs() / a.abs().max(1e-6))
            .fold(0.0_f32, f32::max);
        eprintln!("PROJECTION {label:>22} max_abs={worst:.6e} max_relative={relative:.6e}");
    }

    // Every tile of the tensor, both backends: the shape the engine actually
    // reads in, over a whole real weight matrix rather than its first rows.
    let total = span.rows() as u32;
    let step = (rustilio_engine::gguf::MAX_ROW_ELEMENTS / cols as usize).max(1) as u32;
    let mut on_gpu = Vec::new();
    let mut on_cpu = Vec::new();
    let mut start = 0_u32;
    while start < total {
        let count = step.min(total - start);
        let tile = span
            .read_packed_q6k_rows(&mut source, u64::from(start), count)
            .unwrap();
        on_gpu.extend(device.matvec_q6k_q8k(count, cols, &tile, &x).unwrap());
        on_cpu.extend(Cpu.matvec_q6k_q8k(count, cols, &tile, &x).unwrap());
        start += count;
    }
    let worst = on_gpu
        .iter()
        .zip(&on_cpu)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0_f32, f32::max);
    eprintln!(
        "PROJECTION rows={total} cols={cols} tiles_of={step} whole tensor device-vs-cpu max_abs={worst:.6e}"
    );
}

#[test]
#[ignore = "live-lane LQ-018d: requires RUSTILIO_CALIBRATION_MODEL and a stock-device cell"]
fn the_lq018_divergence_is_quantization_of_activations_and_keys() {
    one_ulp_of_activation_moves_a_q8k_projection_by_a_step();
    one_real_q6k_projection_on_the_device_is_the_cpu_operator();
    the_first_layer_two_backends_diverge();
    the_divergence_is_attributed_to_one_declared_arithmetic_choice();
}

fn the_divergence_is_attributed_to_one_declared_arithmetic_choice() {
    let path = artifact();
    let pin_file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/graph_oracle/q35_pins.bin");
    let pins = Pins::load(&std::fs::read(&pin_file).unwrap()).unwrap();
    let case = pins.cases.iter().find(|case| case.id == CASE).unwrap();

    let held = HeldArtifact::open(&path).unwrap();
    let identity = Oracle::identify(&held).unwrap();
    assert_eq!(
        identity.sha256, pins.artifact_sha256,
        "the artifact is the pin's"
    );
    let mut oracle = Oracle::open(
        &held,
        &rustilio_engine::oracle::Identity {
            len: pins.artifact_len,
            sha256: pins.artifact_sha256,
        },
    )
    .unwrap();

    let device = Cuda::new(0).expect("the stock device opens");

    oracle.reset();
    let mut reference = vec![oracle.evaluate(&case.prompt).unwrap()];
    for &token in &case.expected {
        reference.push(oracle.step(token).unwrap());
    }

    // The oracle keeps its key and value in F32 at every position. The engine
    // path quantizes them, so both settings are run: a setting's distance from
    // the oracle is what that cache costs, and the two engine backends'
    // distance from each other is what the device kernel costs.
    for (index, (kv, name)) in [(KvType::F16, "kv=F16"), (KvType::Q4_0, "kv=Q4_0")]
        .into_iter()
        .enumerate()
    {
        let exact = run(&ExactF32Cpu, kv, &path, &case.prompt, &case.expected);
        let quantized = run(&Cpu, kv, &path, &case.prompt, &case.expected);
        let again = run(&Cpu, kv, &path, &case.prompt, &case.expected);
        let exact_again = run(&ExactF32Cpu, kv, &path, &case.prompt, &case.expected);
        let on_device = run(&device, kv, &path, &case.prompt, &case.expected);
        let device_again = run(&device, kv, &path, &case.prompt, &case.expected);

        for (position, reference) in reference.iter().enumerate() {
            let digest = Oracle::digest(reference);
            if index == 0 {
                eprintln!(
                    "ORACLE position={position} sha256={} argmax={} pin={}",
                    digest
                        .iter()
                        .map(|b| format!("{b:02x}"))
                        .collect::<String>(),
                    Oracle::largest(reference).unwrap(),
                    match case.logit_digest(position) {
                        Some(pinned) if pinned == digest => "match".to_string(),
                        Some(pinned) => format!(
                            "DIFFERS from {}",
                            pinned
                                .iter()
                                .map(|b| format!("{b:02x}"))
                                .collect::<String>()
                        ),
                        None => "empty".to_string(),
                    }
                );
            }
            report(
                name,
                "engine exact-F32",
                position,
                reference,
                &exact[position],
            );
            report(
                name,
                "engine Q8_K Cpu",
                position,
                reference,
                &quantized[position],
            );
            report(
                name,
                "engine Q8_K Cuda",
                position,
                reference,
                &on_device[position],
            );
            report(
                name,
                "Cuda vs Cpu Q8_K",
                position,
                &quantized[position],
                &on_device[position],
            );
            report(
                name,
                "Cuda vs exact-F32",
                position,
                &exact[position],
                &on_device[position],
            );
            report(
                name,
                "Cpu run vs Cpu run",
                position,
                &quantized[position],
                &again[position],
            );
            report(
                name,
                "Cuda run vs Cuda run",
                position,
                &on_device[position],
                &device_again[position],
            );
            report(
                name,
                "exact run vs exact run",
                position,
                &exact[position],
                &exact_again[position],
            );
        }
    }
}
