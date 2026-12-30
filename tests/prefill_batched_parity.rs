// spec: product-accelerator-18
//! Batched-prefill parity against the token-at-a-time reference.
//!
//! Gated on `RUSTILIO_Q35_MODEL` naming the pinned Qwen3.8 2B Q6_K artifact.
//! Without it the test fails and says why, so a machine that holds no artifact
//! never reports a pass. The batched path and the reference run the same pinned
//! prompt; their logits are compared under the tolerance declared here before
//! any run, then both decode greedily and must produce the same token stream,
//! stop and EOS. The declared tolerance is ATOL = 1e-5 and RTOL = 1e-5: the
//! batched path computes the same per-position dot products in the same order,
//! so a larger disagreement is a defect, not rounding. A second case cycles the
//! pinned prompt past PREFILL_CHUNK (512) so the batched path evaluates more
//! than one chunk, exercising the chunk boundary the short case never reaches.

#![cfg(all(unix, feature = "gguf", feature = "qwen-tokenizer"))]

use std::cell::RefCell;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use rustilio_engine::{
    Cpu, KvType, ModelSession, PreparedModel, check_parity, gguf::Index, greedy_id,
    packed_decoder::QWEN35_VOCAB, packed_generate::FileBackedQwen35, residency::RangeCache,
};

const PROMPT: [u32; 28] = [
    248045, 8678, 198, 248046, 198, 248045, 846, 198, 657, 279, 6511, 314, 9338, 13, 21134, 440,
    799, 3299, 13, 248046, 198, 248045, 74455, 198, 248068, 271, 248069, 271,
];
const ATOL: f32 = 1e-5;
const RTOL: f32 = 1e-5;
const DECODE_STEPS: usize = 16;

fn model_path() -> PathBuf {
    match std::env::var_os("RUSTILIO_Q35_MODEL") {
        Some(path) => PathBuf::from(path),
        None => {
            eprintln!("NOT RUN: RUSTILIO_Q35_MODEL is not set, so no artifact is named");
            panic!("RUSTILIO_Q35_MODEL is not set");
        }
    }
}

/// The oracle tests compare raw reads; a zero budget keeps the cache inert.
fn quiet_cache() -> Rc<RefCell<RangeCache>> {
    Rc::new(RefCell::new(RangeCache::new(0, 1)))
}

#[test]
fn cpu_reference_supports_packed_calls_without_claiming_residency() {
    use rustilio_engine::Backend;
    assert!(Cpu.supports_q6k_q8k());
    assert!(!Cpu.prepares_packed_q6k());
}

#[test]
#[ignore = "live-lane LQ-011: requires RUSTILIO_Q35_MODEL to name the pinned Q6_K artifact"]
fn batched_prefill_matches_the_token_at_a_time_reference() {
    let model = model_path();
    let index = Index::inspect(Path::new(&model)).unwrap();
    let open = || File::open(&model).map_err(|e| rustilio_engine::Error::Backend(e.to_string()));
    let cpu = Cpu;
    let prepared =
        FileBackedQwen35::prepare(&index, &open, &cpu, 1024, KvType::Q4_0, quiet_cache()).unwrap();
    let eos = prepared.spec().eos;

    let mut reference = prepared.start_session().unwrap();
    let mut batched = prepared.start_session().unwrap();
    let reference_logits = reference.prefill_reference(&PROMPT).unwrap();
    let batched_logits = batched.prefill_batched(&PROMPT).unwrap();

    assert_eq!(
        reference.positions(),
        batched.positions(),
        "layer position counts differ after prefill"
    );
    assert_eq!(batched_logits.len(), QWEN35_VOCAB as usize);
    assert!(batched_logits.iter().all(|x| x.is_finite()));
    let max_delta = check_parity(&reference_logits, &batched_logits, ATOL, RTOL)
        .unwrap_or_else(|e| panic!("prefill logits exceed the declared tolerance: {e}"));

    let mut reference_next = reference_logits;
    let mut batched_next = batched_logits;
    let mut produced = 0usize;
    let mut reference_stop = "TokenLimit";
    let mut batched_stop = "TokenLimit";
    for _ in 0..DECODE_STEPS {
        let a = greedy_id(&reference_next, QWEN35_VOCAB).unwrap();
        let b = greedy_id(&batched_next, QWEN35_VOCAB).unwrap();
        assert_eq!(a, b, "greedy tokens diverge at step {produced}");
        if a == eos {
            reference_stop = "Eos";
            batched_stop = "Eos";
            break;
        }
        produced += 1;
        reference_next = reference.decode(a).unwrap();
        batched_next = batched.decode(b).unwrap();
        assert_eq!(
            reference.positions(),
            batched.positions(),
            "layer position counts diverge at step {produced}"
        );
    }
    assert_eq!(reference_stop, batched_stop, "stop reasons differ");
    eprintln!(
        "PREFILL_PARITY outcome=pass prompt_tokens={} greedy_tokens={produced} max_abs={max_delta:.3e} atol={ATOL:.1e} rtol={RTOL:.1e} stop={reference_stop}",
        PROMPT.len()
    );
}

/// A prompt longer than PREFILL_CHUNK (512) so the batched path evaluates at
/// least two chunks; the pinned prompt is cycled to stay in vocabulary.
const LONG_PROMPT_LEN: usize = 700;

fn long_prompt() -> Vec<u32> {
    (0..LONG_PROMPT_LEN)
        .map(|i| PROMPT[i % PROMPT.len()])
        .collect()
}

#[test]
#[ignore = "live-lane LQ-013: requires RUSTILIO_Q35_MODEL to name the pinned Q6_K artifact"]
fn batched_prefill_crosses_the_chunk_boundary() {
    let model = model_path();
    let index = Index::inspect(Path::new(&model)).unwrap();
    let open = || File::open(&model).map_err(|e| rustilio_engine::Error::Backend(e.to_string()));
    let cpu = Cpu;
    let prepared =
        FileBackedQwen35::prepare(&index, &open, &cpu, 1024, KvType::Q4_0, quiet_cache()).unwrap();
    let eos = prepared.spec().eos;
    let prompt = long_prompt();

    let mut reference = prepared.start_session().unwrap();
    let mut batched = prepared.start_session().unwrap();
    let reference_logits = reference.prefill_reference(&prompt).unwrap();
    let batched_logits = batched.prefill_batched(&prompt).unwrap();

    assert_eq!(
        reference.positions(),
        batched.positions(),
        "layer position counts differ after a prefill that crosses the chunk boundary"
    );
    assert_eq!(batched_logits.len(), QWEN35_VOCAB as usize);
    assert!(batched_logits.iter().all(|x| x.is_finite()));
    let max_delta =
        check_parity(&reference_logits, &batched_logits, ATOL, RTOL).unwrap_or_else(|e| {
            panic!("chunk-crossing prefill logits exceed the declared tolerance: {e}")
        });

    let mut reference_next = reference_logits;
    let mut batched_next = batched_logits;
    let mut produced = 0usize;
    for _ in 0..DECODE_STEPS {
        let a = greedy_id(&reference_next, QWEN35_VOCAB).unwrap();
        let b = greedy_id(&batched_next, QWEN35_VOCAB).unwrap();
        assert_eq!(
            a, b,
            "greedy tokens diverge at step {produced} after the chunk boundary"
        );
        if a == eos {
            break;
        }
        produced += 1;
        reference_next = reference.decode(a).unwrap();
        batched_next = batched.decode(b).unwrap();
    }
    eprintln!(
        "PREFILL_PARITY_CROSS_CHUNK outcome=pass prompt_tokens={} greedy_tokens={produced} max_abs={max_delta:.3e}",
        prompt.len()
    );
}

#[test]
#[ignore = "live-lane LQ-014: requires RUSTILIO_Q35_MODEL to name the pinned Q6_K artifact"]
fn batched_prefill_refuses_the_same_guards_as_the_reference() {
    let model = model_path();
    let index = Index::inspect(Path::new(&model)).unwrap();
    let open = || File::open(&model).map_err(|e| rustilio_engine::Error::Backend(e.to_string()));
    let cpu = Cpu;
    let prepared =
        FileBackedQwen35::prepare(&index, &open, &cpu, 16, KvType::Q4_0, quiet_cache()).unwrap();

    for (label, prompt) in [
        ("empty", Vec::new()),
        ("over_context", vec![PROMPT[0]; 17]),
        ("out_of_vocab", vec![PROMPT[0], QWEN35_VOCAB]),
    ] {
        let mut reference = prepared.start_session().unwrap();
        let mut batched = prepared.start_session().unwrap();
        let reference_result = reference.prefill_reference(&prompt);
        let batched_result = batched.prefill_batched(&prompt);
        assert!(
            reference_result.is_err(),
            "{label}: the reference accepted the prompt"
        );
        assert!(
            batched_result.is_err(),
            "{label}: the batched path accepted the prompt"
        );
        assert_eq!(
            reference_result.unwrap_err().to_string(),
            batched_result.unwrap_err().to_string(),
            "{label}: the guard refusal differs"
        );
    }
    eprintln!("PREFILL_GUARDS outcome=pass cases=3");
}

#[cfg(feature = "cuda")]
#[test]
#[ignore = "live-lane LQ-016: requires RUSTILIO_Q35_MODEL and a CUDA device; repeatability control"]
fn device_prefill_is_repeatable_within_each_path() {
    use rustilio_engine::cuda::Cuda;

    let model = model_path();
    let index = Index::inspect(Path::new(&model)).unwrap();
    let open = || File::open(&model).map_err(|e| rustilio_engine::Error::Backend(e.to_string()));
    let gpu = Cuda::new(0).unwrap();
    let prepared =
        FileBackedQwen35::prepare(&index, &open, &gpu, 1024, KvType::Q4_0, quiet_cache()).unwrap();
    let limit = std::env::var("RUSTILIO_PARITY_PROMPT_LEN")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(PROMPT.len())
        .min(PROMPT.len());
    let prompt = &PROMPT[..limit];

    let mut first = prepared.start_session().unwrap();
    let mut second = prepared.start_session().unwrap();
    let a = first.prefill_reference(prompt).unwrap();
    let b = second.prefill_reference(prompt).unwrap();
    check_parity(&a, &b, 0.0, 0.0)
        .unwrap_or_else(|e| panic!("reference path is not repeatable: {e}"));

    let mut third = prepared.start_session().unwrap();
    let mut fourth = prepared.start_session().unwrap();
    let c = third.prefill_batched(prompt).unwrap();
    let d = fourth.prefill_batched(prompt).unwrap();
    check_parity(&c, &d, 0.0, 0.0)
        .unwrap_or_else(|e| panic!("batched path is not repeatable: {e}"));
}

/// TK-0126 first control: fresh and reused sessions on the same path in both
/// orders. Two independent preparations of the artifact each run both paths
/// first in one order and then the other, with four sessions sharing each
/// prepared handle; every run of one path must be bitwise equal to every
/// other run of that path, so a later cross-path difference is attributable
/// to the paths and not to preparation order, session creation order or
/// page-cache warmth. The residency cache is deliberately inert here.
#[test]
#[ignore = "live-lane LQ-015: requires RUSTILIO_Q35_MODEL to name the pinned Q6_K artifact"]
fn session_reuse_and_order_leave_each_path_unchanged() {
    let model = model_path();
    let index = Index::inspect(Path::new(&model)).unwrap();
    let open = || File::open(&model).map_err(|e| rustilio_engine::Error::Backend(e.to_string()));
    let cpu = Cpu;
    let mut reference_runs: Vec<Vec<f32>> = Vec::new();
    let mut batched_runs: Vec<Vec<f32>> = Vec::new();
    for _handle in 0..2 {
        // The first handle is prepared cold; the second is the reused handle,
        // prepared again over the same already-read artifact.
        let prepared =
            FileBackedQwen35::prepare(&index, &open, &cpu, 1024, KvType::Q4_0, quiet_cache())
                .unwrap();
        for order in ["reference-first", "batched-first"] {
            let mut first = prepared.start_session().unwrap();
            let mut second = prepared.start_session().unwrap();
            if order == "reference-first" {
                reference_runs.push(first.prefill_reference(&PROMPT).unwrap());
                batched_runs.push(second.prefill_batched(&PROMPT).unwrap());
            } else {
                batched_runs.push(first.prefill_batched(&PROMPT).unwrap());
                reference_runs.push(second.prefill_reference(&PROMPT).unwrap());
            }
        }
    }
    for (label, runs) in [("reference", &reference_runs), ("batched", &batched_runs)] {
        for (n, run) in runs.iter().enumerate().skip(1) {
            assert_eq!(
                run, &runs[0],
                "{label} run {n} differs bitwise from run 0: reuse or order changed the path"
            );
        }
    }
    eprintln!(
        "PREFILL_REUSE outcome=pass runs_per_path={}",
        reference_runs.len()
    );
}

/// TK-0126 tile and tail coverage under the same declared gate as the pinned
/// case: one prompt token (no prefix batch executes), the 8-wide batch tile
/// and its 9/10 tails, and the PREFILL_CHUNK boundary at 512/513/514 where
/// the last prompt token is scored separately through the head once.
/// `RUSTILIO_Q35_BACKEND=cuda` selects the device backend when the `cuda`
/// feature is built; the default is the CPU test oracle.
#[test]
#[ignore = "live-lane LQ-012: requires RUSTILIO_Q35_MODEL to name the pinned Q6_K artifact"]
fn batched_prefill_matches_at_tiles_and_tails() {
    let model = model_path();
    let index = Index::inspect(Path::new(&model)).unwrap();
    match std::env::var("RUSTILIO_Q35_BACKEND").as_deref() {
        Ok("cpu") | Err(std::env::VarError::NotPresent) => {
            tiles_and_tails(&Cpu, &index, &model, "cpu");
        }
        #[cfg(feature = "cuda")]
        Ok("cuda") => {
            use rustilio_engine::cuda::Cuda;
            let gpu = Cuda::new(0).unwrap();
            tiles_and_tails(&gpu, &index, &model, "cuda");
        }
        #[cfg(not(feature = "cuda"))]
        Ok("cuda") => panic!("explicit CUDA request requires the cuda feature"),
        _ => panic!("RUSTILIO_Q35_BACKEND must be cpu or cuda"),
    }
}

fn tiles_and_tails(
    backend: &dyn rustilio_engine::Backend,
    index: &Index,
    model: &Path,
    name: &str,
) {
    let open = || File::open(model).map_err(|e| rustilio_engine::Error::Backend(e.to_string()));
    let mut inexact: Vec<usize> = Vec::new();
    for len in [1usize, 8, 9, 10, 512, 513, 514] {
        let prompt: Vec<u32> = (0..len).map(|i| PROMPT[i % PROMPT.len()]).collect();
        let prepared =
            FileBackedQwen35::prepare(index, &open, backend, 1024, KvType::Q4_0, quiet_cache())
                .unwrap();
        let eos = prepared.spec().eos;
        let mut reference = prepared.start_session().unwrap();
        let mut batched = prepared.start_session().unwrap();
        let reference_logits = reference.prefill_reference(&prompt).unwrap();
        let batched_logits = batched.prefill_batched(&prompt).unwrap();
        assert_eq!(
            reference.positions(),
            batched.positions(),
            "backend={name} len={len}: layer position counts differ after prefill"
        );
        assert_eq!(batched_logits.len(), QWEN35_VOCAB as usize);
        assert!(batched_logits.iter().all(|x| x.is_finite()));
        let max_delta = check_parity(&reference_logits, &batched_logits, ATOL, RTOL)
            .unwrap_or_else(|e| {
                panic!("backend={name} len={len}: logits exceed the declared tolerance: {e}")
            });
        // Exactness probe (review 2026-12-30): the printed max_abs is rounded
        // to three decimals, so cross-path equality is also checked at zero
        // tolerance and reported separately from the declared gate.
        if check_parity(&reference_logits, &batched_logits, 0.0, 0.0).is_err() {
            inexact.push(len);
        }

        let mut reference_next = reference_logits;
        let mut batched_next = batched_logits;
        let mut produced = 0usize;
        let mut reference_stop = "TokenLimit";
        let mut batched_stop = "TokenLimit";
        for _ in 0..DECODE_STEPS {
            let a = greedy_id(&reference_next, QWEN35_VOCAB).unwrap();
            let b = greedy_id(&batched_next, QWEN35_VOCAB).unwrap();
            assert_eq!(
                a, b,
                "backend={name} len={len}: greedy tokens diverge at step {produced}"
            );
            if a == eos {
                reference_stop = "Eos";
                batched_stop = "Eos";
                break;
            }
            produced += 1;
            reference_next = reference.decode(a).unwrap();
            batched_next = batched.decode(b).unwrap();
        }
        assert_eq!(
            reference_stop, batched_stop,
            "backend={name} len={len}: stop reasons differ"
        );
        eprintln!(
            "PREFILL_PARITY_TILE backend={name} prompt_tokens={len} greedy_tokens={produced} max_abs={max_delta:.3e} atol={ATOL:.1e} rtol={RTOL:.1e} stop={reference_stop}"
        );
    }
    eprintln!("PREFILL_PARITY_EXACT backend={name} inexact_lengths={inexact:?}");
    assert!(
        inexact.is_empty(),
        "backend={name}: cross-path logits differ at zero tolerance at lengths {inexact:?}"
    );
}
