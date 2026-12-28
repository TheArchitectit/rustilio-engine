#![cfg(feature = "smollm2")]

//! Benchmark harness v2: raw per-run samples, process peak RSS, the batch
//! dimension and an explicit cache caveat.
//!
//! Three rules, in this order:
//!
//! 1. **Oracle IDs first.** Exact token IDs are checked against both the shared
//!    runtime and the independent FP32 Transformers oracle before any timing
//!    sample file is created. A mismatch panics here, so a red correctness gate
//!    can never be reported next to timings.
//! 2. **Timing is reported, never asserted.** Every repetition of every batch
//!    width appends one raw JSON line. The pass condition is ID equality; a
//!    duration never decides whether this test passes.
//! 3. **Memory is labelled by what it measures.** `VmHWM` is the whole-process
//!    peak RSS. `RssAnon`, `RssFile` and `RssShmem` are end-of-sample
//!    snapshots, not peaks. `kv_bytes` is the live batched KV cache reported by
//!    the engine, so the structural batch cost is exact even though the process
//!    peak is not separable by batch width inside one process. The checkpoint
//!    is memory-mapped as file-backed pages, so `RssFile` follows page-cache
//!    residency: a cold first load and a warm later load are not the same
//!    number. Run one batch width per process (`RUSTILIO_BENCH_BATCH`) for a
//!    peak that is not inherited from a wider earlier group.
//!
//! Linux only for the memory fields; elsewhere they are zero and `mem_ok` is
//! false. CPU only: no network, no device, no driver, no service, no weights.
use rustilio_engine::smollm2::{MAX_BATCH, SmolLm2};
use rustilio_engine::{Generation, Runtime, Stop, Token};
use serde::Deserialize;
use std::{
    fs::{self, File},
    io::{BufWriter, Write},
    path::{Path, PathBuf},
    time::Instant,
};

/// Mixed prompt lengths on purpose: rows are left-padded, so every group with
/// more than one row exercises padding. The first two prompts are the oracle
/// prompts, whose limit is [`STEPS`].
const PROMPTS: [&str; 5] = [
    "The capital of France is",
    "Counting in Spanish: uno, dos, tres,",
    "one two three",
    "Rust is a systems programming language focused on safety, speed, and concurrency:",
    "A B C",
];
/// Fixed so rows that use an oracle prompt stay tied to the oracle's own limit.
const STEPS: usize = 6;
const BATCHES: [usize; 5] = [1, 2, 4, 8, 16];

#[derive(Deserialize)]
struct Oracle {
    prompt: String,
    ids: Vec<u32>,
    new: Vec<u32>,
    text: String,
    stop: String,
    limit: usize,
}

/// One repetition of one batch width in one process. Emitted as a single JSON
/// line and never aggregated in place, so spread and outliers stay visible.
#[derive(serde::Serialize)]
struct Sample {
    batch: usize,
    rep: usize,
    threads: usize,
    ms_load: f64,
    rows: usize,
    columns: usize,
    steps: usize,
    padded: usize,
    kv_bytes: usize,
    ms_sequential: f64,
    ms_batched: f64,
    ratio: f64,
    vm_hwm_mib: u64,
    rss_anon_mib: u64,
    rss_file_mib: u64,
    rss_shmem_mib: u64,
    mem_ok: bool,
}

#[derive(Clone, Copy, Default)]
struct Mem {
    hwm_mib: u64,
    anon_mib: u64,
    file_mib: u64,
    shmem_mib: u64,
    ok: bool,
}

fn status_kib(status: &str, name: &str) -> u64 {
    status
        .lines()
        .find_map(|line| line.strip_prefix(name))
        .and_then(|value| value.split_whitespace().next()?.parse().ok())
        .unwrap_or(0)
}

fn mem() -> Mem {
    let status = fs::read_to_string("/proc/self/status").unwrap_or_default();
    Mem {
        hwm_mib: status_kib(&status, "VmHWM:") / 1024,
        anon_mib: status_kib(&status, "RssAnon:") / 1024,
        file_mib: status_kib(&status, "RssFile:") / 1024,
        shmem_mib: status_kib(&status, "RssShmem:") / 1024,
        ok: !status.is_empty(),
    }
}

fn env_usize(name: &str, default: usize) -> usize {
    std::env::var(name)
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(default)
}

fn elapsed_ms(started: Instant) -> f64 {
    started.elapsed().as_secs_f64() * 1e3
}

fn stop_name(generation: &Generation) -> String {
    format!("{:?}", generation.stop)
}

fn group(model: &SmolLm2, rows: usize) -> Vec<Vec<Token>> {
    (0..rows)
        .map(|row| model.encode(PROMPTS[row % PROMPTS.len()]).unwrap())
        .collect()
}

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    let mid = values.len() / 2;
    if values.len() % 2 == 1 {
        values[mid]
    } else {
        (values[mid - 1] + values[mid]) / 2.0
    }
}

/// Correctness gate. Runs before any timing sample is written and panics on the
/// first difference, so a red run reports no numbers at all.
fn verify(model: &SmolLm2, specs: &[Oracle], batch: usize) {
    let prompts = group(model, batch);
    let (batched, stats) = model.generate_batched(&prompts, STEPS).unwrap();
    assert_eq!(batched.len(), prompts.len());
    assert_eq!(stats.rows, prompts.len());
    let longest = batched.iter().map(|g| g.tokens.len()).max().unwrap();
    assert_eq!(stats.steps, longest.max(1), "one forward per decode step");
    if batch > 1 {
        assert_eq!(
            stats.columns,
            prompts.iter().map(Vec::len).max().unwrap(),
            "prefill width is the widest prompt"
        );
        assert!(stats.padded > 0, "the group must exercise padding");
    }
    assert!(stats.kv_bytes > 0);

    for (row, prompt) in prompts.iter().enumerate() {
        let want = Runtime::generate_prepared(model, prompt, STEPS).unwrap();
        assert_eq!(
            batched[row].tokens, want.tokens,
            "batch {batch} row {row} ids"
        );
        assert_eq!(
            stop_name(&batched[row]),
            stop_name(&want),
            "batch {batch} row {row} stop"
        );
        assert_eq!(
            model.decode(&batched[row].tokens).unwrap(),
            model.decode(&want.tokens).unwrap(),
            "batch {batch} row {row} text"
        );
    }

    let mut tied = 0;
    for spec in specs.iter().filter(|spec| spec.limit == STEPS) {
        for (row, prompt) in prompts.iter().enumerate() {
            if prompt != &spec.ids {
                continue;
            }
            let stop = if spec.stop == "Eos" {
                Stop::Eos
            } else {
                Stop::TokenLimit
            };
            assert_eq!(
                batched[row].tokens, spec.new,
                "oracle ids {:?}",
                spec.prompt
            );
            assert_eq!(batched[row].stop, stop, "oracle stop {:?}", spec.prompt);
            assert_eq!(
                model.decode(&batched[row].tokens).unwrap(),
                spec.text,
                "oracle text {:?}",
                spec.prompt
            );
            tied += 1;
        }
    }
    assert!(
        tied >= 2.min(batch),
        "batch {batch} must include an oracle row"
    );
}

#[test]
#[ignore = "requires the pinned external checkpoint and locally generated independent oracle"]
fn bench_raw_samples_with_peak_rss_and_batch_dimension() {
    let dir = std::env::var_os("RUSTILIO_SMOLLM2_DIR").expect("model directory required");
    let oracle_path = std::env::var_os("RUSTILIO_SMOLLM2_ORACLE").expect("oracle path required");
    let reps = env_usize("RUSTILIO_BENCH_REPS", 5);
    assert!(reps > 0, "at least one repetition");
    let batches: Vec<usize> = match std::env::var("RUSTILIO_BENCH_BATCH") {
        Ok(value) => vec![
            value
                .parse()
                .expect("RUSTILIO_BENCH_BATCH must be an integer"),
        ],
        Err(_) => BATCHES.to_vec(),
    };
    for batch in &batches {
        assert!((1..=MAX_BATCH).contains(batch), "batch width out of range");
    }
    let threads = std::env::var("RAYON_NUM_THREADS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);

    let before = mem();
    let started = Instant::now();
    let model = SmolLm2::load(Path::new(&dir)).expect("pinned checkpoint");
    let ms_load = elapsed_ms(started);
    let after = mem();
    eprintln!(
        "bench load ms={ms_load:.1} vm_hwm_mib={} rss_anon_mib={} rss_file_mib={} before_vm_hwm_mib={} before_rss_file_mib={} mem_ok={}",
        after.hwm_mib, after.anon_mib, after.file_mib, before.hwm_mib, before.file_mib, after.ok
    );

    let specs: Vec<Oracle> =
        serde_json::from_slice(&fs::read(&oracle_path).expect("oracle file required"))
            .expect("oracle json");
    assert!(
        !specs.is_empty(),
        "the oracle must carry at least one prompt"
    );

    // Phase 1 — oracle IDs first. No raw sample file exists until this passes.
    for &batch in &batches {
        verify(&model, &specs, batch);
        eprintln!("bench verified batch={batch} sequential_ids=exact oracle_ids=exact");
    }

    let raw_path = std::env::var_os("RUSTILIO_BENCH_RAW").map(PathBuf::from);
    let mut raw = raw_path
        .map(|path| BufWriter::new(File::create(&path).expect("raw sample file must be writable")));

    // Phase 2 — timing samples. IDs are re-checked per repetition, so a sample
    // produced by a group that differed from the baseline is rejected.
    let mut samples = Vec::new();
    for &batch in &batches {
        let prompts = group(&model, batch);
        for rep in 0..reps {
            let started = Instant::now();
            let baseline: Vec<Generation> = prompts
                .iter()
                .map(|prompt| Runtime::generate_prepared(&model, prompt, STEPS).unwrap())
                .collect();
            let ms_sequential = elapsed_ms(started);

            let started = Instant::now();
            let (batched, stats) = model.generate_batched(&prompts, STEPS).unwrap();
            let ms_batched = elapsed_ms(started);

            assert_eq!(batched.len(), prompts.len());
            for (row, want) in baseline.iter().enumerate() {
                assert_eq!(
                    batched[row].tokens, want.tokens,
                    "batch {batch} rep {rep} row {row} ids"
                );
            }

            let now = mem();
            let sample = Sample {
                batch,
                rep,
                threads,
                ms_load,
                rows: stats.rows,
                columns: stats.columns,
                steps: stats.steps,
                padded: stats.padded,
                kv_bytes: stats.kv_bytes,
                ms_sequential,
                ms_batched,
                ratio: ms_sequential / ms_batched,
                vm_hwm_mib: now.hwm_mib,
                rss_anon_mib: now.anon_mib,
                rss_file_mib: now.file_mib,
                rss_shmem_mib: now.shmem_mib,
                mem_ok: now.ok,
            };
            let line = serde_json::to_string(&sample).expect("sample json");
            if let Some(writer) = raw.as_mut() {
                writeln!(writer, "{line}").expect("write raw sample");
                writer.flush().expect("flush raw sample");
            }
            eprintln!("sample {line}");
            samples.push(sample);
        }
    }

    for &batch in &batches {
        let rows: Vec<&Sample> = samples.iter().filter(|s| s.batch == batch).collect();
        let first = rows[0];
        let times: Vec<f64> = rows.iter().map(|s| s.ms_batched).collect();
        let ratios: Vec<f64> = rows.iter().map(|s| s.ratio).collect();
        let fastest = times.iter().copied().fold(f64::INFINITY, f64::min);
        let slowest = times.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        eprintln!(
            "bench summary batch={batch} n={} rows={} columns={} steps={} padded={} kv_bytes={} ms_batched_min={:.1} ms_batched_median={:.1} ms_batched_max={:.1} ratio_median={:.2} vm_hwm_mib={} rss_anon_mib={} rss_file_mib={}",
            rows.len(),
            first.rows,
            first.columns,
            first.steps,
            first.padded,
            first.kv_bytes,
            fastest,
            median(times),
            slowest,
            median(ratios),
            rows.iter().map(|s| s.vm_hwm_mib).max().unwrap_or(0),
            rows.iter().map(|s| s.rss_anon_mib).max().unwrap_or(0),
            rows.iter().map(|s| s.rss_file_mib).max().unwrap_or(0)
        );
    }
}

/// The raw-sample reader is the contract for anything that consumes
/// `RUSTILIO_BENCH_RAW`: one JSON object per line, one line per repetition, and
/// no line that claims a value the process did not observe.
#[test]
fn sample_schema_is_one_json_object_per_line() {
    let sample = Sample {
        batch: 2,
        rep: 0,
        threads: 4,
        ms_load: 1.0,
        rows: 2,
        columns: 13,
        steps: 6,
        padded: 8,
        kv_bytes: 1_658_880,
        ms_sequential: 2.0,
        ms_batched: 1.0,
        ratio: 2.0,
        vm_hwm_mib: 0,
        rss_anon_mib: 0,
        rss_file_mib: 0,
        rss_shmem_mib: 0,
        mem_ok: false,
    };
    let line = serde_json::to_string(&sample).unwrap();
    assert!(!line.contains('\n'), "a sample is one line");
    let value: serde_json::Value = serde_json::from_str(&line).unwrap();
    for key in [
        "batch",
        "rep",
        "kv_bytes",
        "ms_batched",
        "ratio",
        "vm_hwm_mib",
        "mem_ok",
    ] {
        assert!(value.get(key).is_some(), "sample key {key}");
    }
    assert_eq!(value["batch"], 2);
    assert_eq!(value["kv_bytes"], 1_658_880);
}

/// Peak RSS is read-only process introspection. A non-Linux host reports zeros
/// with `mem_ok=false` instead of inventing a memory number.
#[test]
fn memory_snapshot_is_self_consistent() {
    let snapshot = mem();
    if snapshot.ok && snapshot.hwm_mib > 0 {
        assert!(
            snapshot.hwm_mib >= snapshot.anon_mib + snapshot.file_mib + snapshot.shmem_mib,
            "peak RSS cannot be below the current resident split"
        );
    } else {
        assert_eq!(snapshot.hwm_mib, 0);
        assert_eq!(snapshot.file_mib, 0);
    }
}
