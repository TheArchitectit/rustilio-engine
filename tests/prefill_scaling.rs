// spec: product-accelerator-18
//! First-token latency scaling for the packed Qwen3.8 2B served graph.
//!
//! Gated on `RUSTILIO_Q35_MODEL` naming the pinned Q6_K artifact and on
//! `RUSTILIO_PREFILL_SCALING=1` to opt in; the `ignore` attribute also holds it
//! out of the default suite. For each prompt length the harness opens a fresh
//! session, runs one prefill through the token-at-a-time reference and through
//! the batched path, and prints one machine-readable row per (path, length).
//! This harness measures; it makes no throughput or quality claim.
//!
//! `RUSTILIO_Q35_BACKEND=cuda` selects the device backend when the `cuda`
//! feature is built; the default is the CPU test oracle. The residency cache is
//! `RangeCache::from_env()`, the same sizing the served path uses.

#![cfg(all(unix, feature = "gguf", feature = "qwen-tokenizer"))]

use std::cell::RefCell;
use std::fs::File;
use std::path::Path;
use std::rc::Rc;
use std::time::Instant;

use rustilio_engine::{
    Backend, Cpu, KvType, gguf::Index, packed_decoder::QWEN35_VOCAB,
    packed_generate::FileBackedQwen35, residency::RangeCache,
};

const PROMPT: [u32; 28] = [
    248045, 8678, 198, 248046, 198, 248045, 846, 198, 657, 279, 6511, 314, 9338, 13, 21134, 440,
    799, 3299, 13, 248046, 198, 248045, 74455, 198, 248068, 271, 248069, 271,
];
const DEFAULT_LENGTHS: [usize; 3] = [512, 1024, 2048];
const CONTEXT: usize = 4096;

fn lengths() -> Vec<usize> {
    match std::env::var("RUSTILIO_PREFILL_LENGTHS") {
        Ok(value) => {
            let parsed: Vec<usize> = value
                .split(',')
                .filter_map(|s| s.trim().parse().ok())
                .collect();
            assert!(!parsed.is_empty(), "RUSTILIO_PREFILL_LENGTHS is empty");
            parsed
        }
        Err(_) => DEFAULT_LENGTHS.to_vec(),
    }
}

fn prompt_of(len: usize) -> Vec<u32> {
    (0..len).map(|i| PROMPT[i % PROMPT.len()]).collect()
}

fn run_all<B: Backend>(backend: &B, index: &Index, model: &Path, name: &str) {
    let open = || File::open(model).map_err(|e| rustilio_engine::Error::Backend(e.to_string()));
    let lengths = lengths();
    for &len in &lengths {
        let prompt = prompt_of(len);
        for path in ["reference", "batched"] {
            let cache = Rc::new(RefCell::new(RangeCache::from_env()));
            let prepared =
                FileBackedQwen35::prepare(index, &open, backend, CONTEXT, KvType::Q4_0, cache)
                    .unwrap();
            let mut session = prepared.start_session().unwrap();
            let started = Instant::now();
            let logits = if path == "batched" {
                session.prefill_batched(&prompt)
            } else {
                session.prefill_reference(&prompt)
            }
            .unwrap();
            let seconds = started.elapsed().as_secs_f64();
            let greedy = rustilio_engine::greedy_id(&logits, QWEN35_VOCAB).unwrap();
            println!(
                "PREFILL path={path} backend={name} prompt_tokens={len} first_token_seconds={seconds:.6} greedy={greedy}"
            );
        }
    }
}

#[test]
#[ignore = "live-lane LQ-017: requires RUSTILIO_Q35_MODEL and RUSTILIO_PREFILL_SCALING=1; the lead runs measured timing"]
fn prefill_first_token_scaling() {
    let model = match std::env::var_os("RUSTILIO_Q35_MODEL") {
        Some(path) => std::path::PathBuf::from(path),
        None => {
            eprintln!("NOT RUN: RUSTILIO_Q35_MODEL is not set, so no artifact is named");
            panic!("RUSTILIO_Q35_MODEL is not set");
        }
    };
    assert_eq!(
        std::env::var("RUSTILIO_PREFILL_SCALING").as_deref(),
        Ok("1"),
        "set RUSTILIO_PREFILL_SCALING=1 to opt in"
    );
    let index = Index::inspect(Path::new(&model)).unwrap();
    match std::env::var("RUSTILIO_Q35_BACKEND").as_deref() {
        Ok("cpu") | Err(std::env::VarError::NotPresent) => run_all(&Cpu, &index, &model, "cpu"),
        #[cfg(feature = "cuda")]
        Ok("cuda") => {
            let gpu = rustilio_engine::cuda::Cuda::new(0).unwrap();
            run_all(&gpu, &index, &model, "cuda");
        }
        #[cfg(not(feature = "cuda"))]
        Ok("cuda") => panic!("explicit CUDA request requires the cuda feature"),
        _ => panic!("RUSTILIO_Q35_BACKEND must be cpu or cuda"),
    }
}
