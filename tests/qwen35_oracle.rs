#![cfg(feature = "qwen-tokenizer")]

use rustilio_engine::{
    Backend, Cpu, KvType, Matrix, ModelSession, Result, check_parity,
    gguf::Index,
    greedy_id,
    packed_decoder::QWEN35_VOCAB,
    packed_generate::FileBackedQwen35,
    packed_operators::{PreparedAttention, PreparedGatedDelta},
    residency::RangeCache,
};
use std::{
    cell::RefCell,
    fs::File,
    io::Read,
    path::{Path, PathBuf},
    rc::Rc,
};

/// The oracle tests compare raw reads; a zero budget keeps the cache inert.
fn quiet_cache() -> Rc<RefCell<RangeCache>> {
    Rc::new(RefCell::new(RangeCache::new(0, 1)))
}

const PROMPT: [u32; 28] = [
    248045, 8678, 198, 248046, 198, 248045, 846, 198, 657, 279, 6511, 314, 9338, 13, 21134, 440,
    799, 3299, 13, 248046, 198, 248045, 74455, 198, 248068, 271, 248069, 271,
];
const ATOL: f32 = 5e-4;
const RTOL: f32 = 5e-5;

fn oracle() -> Vec<f32> {
    let path = PathBuf::from(
        std::env::var_os("RUSTILIO_Q35_ORACLE").expect("independent Qwen3.8 logits oracle"),
    );
    let mut bytes = Vec::new();
    File::open(path).unwrap().read_to_end(&mut bytes).unwrap();
    assert_eq!(&bytes[..8], b"Q35LOG1\0");
    assert_eq!(u64::from_le_bytes(bytes[8..16].try_into().unwrap()), 248320);
    assert_eq!(u64::from_le_bytes(bytes[16..24].try_into().unwrap()), 2);
    assert_eq!(bytes.len(), 24 + 2 * QWEN35_VOCAB as usize * 4);
    bytes[24..]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|x| f32::from_le_bytes(*x))
        .collect()
}

#[test]
#[ignore = "live-lane LQ-007: requires the exact pinned Qwen3.8 GGUF and independent two-position llama.cpp oracle"]
fn real_qwen35_logits_tokens_and_eos_match_independent_reference() {
    let model =
        PathBuf::from(std::env::var_os("RUSTILIO_Q35_MODEL").expect("exact pinned Qwen3.8 model"));
    let index = Index::inspect(Path::new(&model)).unwrap();
    assert!(
        PreparedGatedDelta::prepare(&index, 24, &mut File::open(&model).unwrap(), &Cpu).is_err()
    );
    assert!(
        PreparedAttention::prepare(&index, 24, &mut File::open(&model).unwrap(), &Cpu).is_err()
    );
    let open = || File::open(&model).map_err(|e| rustilio_engine::Error::Backend(e.to_string()));
    let prepared =
        FileBackedQwen35::prepare(&index, open, &Cpu, 128, KvType::Q4_0, quiet_cache()).unwrap();
    let mut session = prepared.start_session().unwrap();
    let expected = oracle();
    let initial = session.prefill(&PROMPT).unwrap();
    assert_eq!(session.positions().unwrap(), vec![28; 24]);
    let report = |name: &str, reference: &[f32], actual: &[f32]| {
        let max = reference
            .iter()
            .zip(actual)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f32, f32::max);
        let mean = reference
            .iter()
            .zip(actual)
            .map(|(a, b)| (a - b).abs())
            .sum::<f32>()
            / reference.len() as f32;
        let mut top: Vec<_> = (0..QWEN35_VOCAB).collect();
        top.sort_unstable_by(|&a, &b| {
            actual[b as usize]
                .partial_cmp(&actual[a as usize])
                .unwrap()
                .then(a.cmp(&b))
        });
        eprintln!(
            "{name}: reference[0]={} actual[0]={} max_abs={max:.8e} mean_abs={mean:.8e} top5={:?}",
            reference[0],
            actual[0],
            &top[..5]
        );
    };
    report("prompt", &expected[..QWEN35_VOCAB as usize], &initial);
    assert_eq!(greedy_id(&initial, QWEN35_VOCAB).unwrap(), 57590);
    let first = check_parity(&expected[..QWEN35_VOCAB as usize], &initial, ATOL, RTOL);
    let next = session.decode(57590).unwrap();
    assert_eq!(session.positions().unwrap(), vec![29; 24]);
    report("forced", &expected[QWEN35_VOCAB as usize..], &next);
    assert_eq!(greedy_id(&next, QWEN35_VOCAB).unwrap(), 248046);
    let second = check_parity(&expected[QWEN35_VOCAB as usize..], &next, ATOL, RTOL);
    eprintln!("Qwen3.8 real-model oracle: positions=2 vocab={QWEN35_VOCAB} greedy=[57590,248046]");
    first.unwrap();
    second.unwrap();
}

/// Diagnostic only: emulate GGML's Q8_K activation quantization, then use the
/// existing dequantized FP32 weight matvec. This does not replace the strict
/// FP32-path oracle or establish bit parity with GGML's integer dot kernel.
struct Q8ActivationCpu;
impl Backend for Q8ActivationCpu {
    fn matvec(&self, weights: Matrix<'_>, input: &[f32]) -> Result<Vec<f32>> {
        weights.check_input(input)?;
        // llama.cpp raises alpha/beta to F32 before their projections. All
        // other model projections, including the tied head, use Q8_K acts.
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

#[test]
#[ignore = "live-lane LQ-008: diagnostic requiring the pinned model and independent llama.cpp oracle"]
fn diagnose_q8_activation_projection_gap() {
    let model = PathBuf::from(std::env::var_os("RUSTILIO_Q35_MODEL").unwrap());
    let index = Index::inspect(Path::new(&model)).unwrap();
    let open = || File::open(&model).map_err(|e| rustilio_engine::Error::Backend(e.to_string()));
    let prepared = FileBackedQwen35::prepare(
        &index,
        open,
        &Q8ActivationCpu,
        128,
        KvType::Q4_0,
        quiet_cache(),
    )
    .unwrap();
    let mut session = prepared.start_session().unwrap();
    let expected = oracle();
    for (name, token, reference, actual) in [
        (
            "prompt",
            None,
            &expected[..QWEN35_VOCAB as usize],
            session.prefill(&PROMPT).unwrap(),
        ),
        (
            "forced",
            Some(57590),
            &expected[QWEN35_VOCAB as usize..],
            Vec::new(),
        ),
    ] {
        let actual = if token.is_some() {
            session.decode(57590).unwrap()
        } else {
            actual
        };
        let max = reference
            .iter()
            .zip(&actual)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f32, f32::max);
        let mean = reference
            .iter()
            .zip(&actual)
            .map(|(a, b)| (a - b).abs())
            .sum::<f32>()
            / reference.len() as f32;
        eprintln!(
            "Q8 activation diagnostic {name}: max_abs={max:.8e} mean_abs={mean:.8e} greedy={}",
            greedy_id(&actual, QWEN35_VOCAB).unwrap()
        );
        eprintln!(
            "strict parity remains: {:?}",
            check_parity(reference, &actual, ATOL, RTOL)
        );
    }
}
