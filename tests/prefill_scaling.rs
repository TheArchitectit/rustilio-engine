// completion audit wiring (2027-01-01): requirements this file proves.
// spec: product-accelerator-20
//   product-accelerator-20 - Served prefill is measurable with counters and a reference arm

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
//!
//! With the `cuda-counters` feature compiled in and `RUSTILIO_PROFILE=1` set, the
//! harness also prints one `PROFILE` row per (path, length, cache state) and one
//! `PROFILE_OP` row per operator, per the design
//! (`perf-plan/0001-profiling-baseline-design.md` Sec. 4):
//!
//! ```text
//! PROFILE backend=cpu path=batched prompt_tokens=2048 cache=fresh launches=0 …
//! PROFILE_OP … op=blk.0.ffn_gate.weight kind=Q6K shape=128x2048 calls=48 …
//! ```
//!
//! The pre-existing `PREFILL` row keeps its exact shape and stays the timing
//! line. With `counter_build=off` no `PROFILE` row is printed at all: a zeroed
//! row would be a claim the build cannot support.

#![cfg(all(unix, feature = "gguf", feature = "qwen-tokenizer"))]

use std::cell::RefCell;
use std::fs::File;
use std::path::Path;
use std::rc::Rc;
use std::time::Instant;

use rustilio_engine::{
    Backend, Cpu, KvType, gguf::Index, metrics, packed_decoder::QWEN35_VOCAB,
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

/// One request's counters: the backend delta across the prefill, the RAM-tier
/// delta across the same call, and the operator rows the sites recorded.
struct Interval {
    counters: rustilio_engine::Counters,
    cache: rustilio_engine::residency::CacheStats,
    ops: Vec<metrics::OpRecord>,
}

fn profile_row(
    name: &str,
    path: &str,
    len: usize,
    cache_state: &str,
    seconds: f64,
    interval: &Interval,
) -> String {
    format!(
        "PROFILE backend={name} path={path} prompt_tokens={len} cache={cache_state} {} packed_bytes={} file_bytes={} cache_hits={} cache_misses={} first_token_seconds={seconds:.6} counter_build={} n=1",
        interval.counters.line(),
        metrics::packed_bytes(&interval.ops),
        interval.cache.bytes_read,
        interval.cache.hits,
        interval.cache.misses,
        metrics::counter_build()
    )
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
            let stats_before = prepared.residency_stats();
            let counters_before = backend.counters();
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
            if !metrics::recording() {
                continue;
            }
            // The fresh row is the interval just measured; the warm row repeats
            // the same path on the cache the fresh pass filled, which isolates
            // the RAM tier from the file.
            let fresh = Interval {
                counters: backend.counters().since(&counters_before),
                cache: prepared.residency_stats().since(&stats_before),
                ops: metrics::take_ops(),
            };
            println!("{}", profile_row(name, path, len, "fresh", seconds, &fresh));
            for op in &fresh.ops {
                println!(
                    "PROFILE_OP backend={name} path={path} prompt_tokens={len} cache=fresh {}",
                    op.body()
                );
            }
            let stats_before = prepared.residency_stats();
            let counters_before = backend.counters();
            let mut session = prepared.start_session().unwrap();
            let started = Instant::now();
            if path == "batched" {
                session.prefill_batched(&prompt)
            } else {
                session.prefill_reference(&prompt)
            }
            .unwrap();
            let warm = Interval {
                counters: backend.counters().since(&counters_before),
                cache: prepared.residency_stats().since(&stats_before),
                ops: metrics::take_ops(),
            };
            println!(
                "{}",
                profile_row(
                    name,
                    path,
                    len,
                    "warm",
                    started.elapsed().as_secs_f64(),
                    &warm
                )
            );
            for op in &warm.ops {
                println!(
                    "PROFILE_OP backend={name} path={path} prompt_tokens={len} cache=warm {}",
                    op.body()
                );
            }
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

/// The row contract, provable without an artifact or a device: fixed key order,
/// every required key present, and no `PROFILE` row when the counters are not
/// compiled in. A counter_build=off row would read all zeros, so the harness
/// prints none — this asserts the decision the harness makes, not the numbers.
/// It names no requirement: it verifies the row contract, not the batched path.
#[test]
fn the_profile_row_keeps_its_keys_and_is_absent_when_counters_are_off() {
    let interval = Interval {
        counters: rustilio_engine::Counters {
            launches: 7,
            syncs: 3,
            h2d_bytes: 16_384,
            dtoh_bytes: 8_192,
            scratch_bytes: 4_096,
            ..rustilio_engine::Counters::default()
        },
        cache: rustilio_engine::residency::CacheStats {
            bytes_read: 1 << 20,
            ..rustilio_engine::residency::CacheStats::default()
        },
        ops: Vec::new(),
    };
    let row = profile_row("cuda", "batched", 2048, "fresh", 0.5, &interval);
    assert!(row.starts_with(
        "PROFILE backend=cuda path=batched prompt_tokens=2048 cache=fresh launches=7 "
    ));
    for key in [
        "launches=",
        "syncs=",
        "h2d_bytes=",
        "dtoh_bytes=",
        "scratch_bytes=",
        "file_bytes=",
        "packed_bytes=",
        "counter_build=",
    ] {
        assert!(row.contains(key), "row is missing {key}: {row}");
    }
    assert!(row.contains(&format!("counter_build={}", metrics::counter_build())));
    assert!(row.ends_with("n=1"));
    if !metrics::compiled() {
        assert!(
            !metrics::recording(),
            "without compiled counters the harness must print no PROFILE row"
        );
    }
}
