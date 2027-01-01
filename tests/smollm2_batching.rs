// completion audit wiring (2027-01-01): requirements this file proves.
// spec: recover-cpu-verification-02, smollm2-cpu-02
//   recover-cpu-verification-02 - Transactional and per-request-isolated state
//   smollm2-cpu-02 - Isolated decode in the shared runtime

#![cfg(feature = "smollm2")]

//! Opt-in gate for batched SmolLM2 decode.
//!
//! The gate is exact per-session token IDs: every row of a batched group must
//! match `Runtime::generate_prepared` on the same prompt, limit, IDs, stop
//! reason and text. Timing and memory are printed on separate lines and are
//! never part of the pass condition.
use rustilio_engine::smollm2::{BatchStats, MAX_BATCH, SmolLm2};
use rustilio_engine::{Error, Generation, PreparedModel, Runtime, Stop, Token};
use serde::Deserialize;
use std::{fs, path::Path, time::Instant};

#[derive(Deserialize)]
struct Oracle {
    prompt: String,
    ids: Vec<u32>,
    new: Vec<u32>,
    text: String,
    stop: String,
    limit: usize,
}

/// Different prompt lengths on purpose: rows are left-padded, so every group
/// worth reporting has at least one pad column.
const PROMPTS: [&str; 5] = [
    "The capital of France is",
    "Counting in Spanish: uno, dos, tres,",
    "one two three",
    "Rust is a systems programming language focused on safety, speed, and concurrency:",
    "A B C",
];

fn env(name: &str, default: usize) -> usize {
    std::env::var(name)
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(default)
}

/// Peak resident set size of this process, KiB. Linux only; informational.
fn peak_rss_kib() -> u64 {
    fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|status| {
            status
                .lines()
                .find_map(|line| line.strip_prefix("VmHWM:"))
                .and_then(|value| value.split_whitespace().next()?.parse().ok())
        })
        .unwrap_or(0)
}

fn stop_name(generation: &Generation) -> String {
    format!("{:?}", generation.stop)
}

fn group(model: &SmolLm2, rows: usize) -> Vec<Vec<Token>> {
    (0..rows)
        .map(|row| model.encode(PROMPTS[row % PROMPTS.len()]).unwrap())
        .collect()
}

fn oracle_rows<'a>(specs: &'a [Oracle], prompts: &'a [Vec<Token>]) -> Vec<&'a Oracle> {
    prompts
        .iter()
        .filter_map(|prompt| specs.iter().find(|spec| &spec.ids == prompt))
        .collect()
}

#[test]
#[ignore = "requires the pinned external checkpoint and locally generated independent oracle"]
fn batched_decode_matches_sequential_ids_on_the_pinned_checkpoint() {
    let dir = std::env::var_os("RUSTILIO_SMOLLM2_DIR").expect("model directory required");
    let oracle = std::env::var_os("RUSTILIO_SMOLLM2_ORACLE").expect("oracle path required");
    let rows = env("RUSTILIO_SMOLLM2_BATCH", 4);
    let steps = env("RUSTILIO_SMOLLM2_STEPS", 6);
    assert!((1..=MAX_BATCH).contains(&rows), "batch width out of range");
    let model = SmolLm2::load(Path::new(&dir)).unwrap();
    let specs: Vec<Oracle> = serde_json::from_slice(&fs::read(oracle).unwrap()).unwrap();
    let prompts = group(&model, rows);

    // Fail closed before any model work, with the same rules as one prompt.
    assert!(matches!(
        model.generate_batched(&[], steps),
        Err(Error::Request(_))
    ));
    assert!(matches!(
        model.generate_batched(&vec![prompts[0].clone(); MAX_BATCH + 1], steps),
        Err(Error::Request(_))
    ));
    assert!(matches!(
        model.generate_batched(&[vec![], vec![1]], steps),
        Err(Error::Request(_))
    ));
    let mut out_of_vocabulary = prompts.clone();
    out_of_vocabulary[rows - 1].push(49_152);
    assert!(matches!(
        model.generate_batched(&out_of_vocabulary, steps),
        Err(Error::Request(_))
    ));
    assert!(matches!(
        model.generate_batched(&[vec![42; 1025]], steps),
        Err(Error::Request(_))
    ));
    // Zero new tokens needs no forward pass but still reports every row.
    let (empty, stats) = model.generate_batched(&prompts, 0).unwrap();
    assert_eq!(empty.len(), rows);
    assert!(
        empty
            .iter()
            .all(|g| g.tokens.is_empty() && g.stop == Stop::TokenLimit)
    );
    assert_eq!(stats.steps, 0);

    let started = Instant::now();
    let baseline: Vec<Generation> = prompts
        .iter()
        .map(|prompt| Runtime::generate_prepared(&model, prompt, steps).unwrap())
        .collect();
    let sequential = started.elapsed();

    let started = Instant::now();
    let (batched, stats): (Vec<Generation>, BatchStats) =
        model.generate_batched(&prompts, steps).unwrap();
    let batched_time = started.elapsed();

    assert_eq!(batched.len(), rows);
    assert_eq!(stats.rows, rows);
    let longest = batched.iter().map(|g| g.tokens.len()).max().unwrap();
    assert_eq!(
        stats.steps,
        longest.max(1),
        "one prefill plus one forward per decode step"
    );
    if rows > 1 {
        assert_eq!(
            stats.columns,
            prompts.iter().map(Vec::len).max().unwrap(),
            "prefill width is the widest prompt"
        );
        assert!(stats.padded > 0, "the group must exercise padding");
        assert!(stats.kv_bytes > 0);
    }

    for (index, (got, want)) in batched.iter().zip(&baseline).enumerate() {
        assert_eq!(got.tokens, want.tokens, "row {index} ids");
        assert_eq!(stop_name(got), stop_name(want), "row {index} stop");
        assert_eq!(
            model.decode(&got.tokens).unwrap(),
            model.decode(&want.tokens).unwrap(),
            "row {index} text"
        );
    }

    // Rows that use an oracle prompt and the oracle's own limit are checked
    // against the independent FP32 reference as well, so the batch is tied to
    // something other than this crate's own greedy loop.
    let mut tied = 0;
    for prompt in &prompts {
        for spec in oracle_rows(&specs, std::slice::from_ref(prompt)) {
            if steps != spec.limit {
                continue;
            }
            let expected = Generation::plain(
                spec.new.clone(),
                if spec.stop == "Eos" {
                    Stop::Eos
                } else {
                    Stop::TokenLimit
                },
            );
            let index = prompts.iter().position(|p| p == prompt).unwrap();
            assert_eq!(
                batched[index].tokens, expected.tokens,
                "oracle ids for {:?}",
                spec.prompt
            );
            assert_eq!(
                batched[index].stop, expected.stop,
                "oracle stop for {:?}",
                spec.prompt
            );
            assert_eq!(
                model.decode(&batched[index].tokens).unwrap(),
                spec.text,
                "oracle text"
            );
            tied += 1;
        }
    }
    if steps == specs[0].limit {
        assert!(tied >= 2.min(rows), "an oracle prompt must be in the group");
    }

    eprintln!(
        "batching rows={rows} columns={} steps={} padded={} kv_bytes={} ms_sequential={:.1} ms_batched={:.1} peak_rss_mib={}",
        stats.columns,
        stats.steps,
        stats.padded,
        stats.kv_bytes,
        sequential.as_secs_f64() * 1e3,
        batched_time.as_secs_f64() * 1e3,
        peak_rss_kib() / 1024
    );
}

/// A row that runs out of context stops with `ContextLimit` while the rest of
/// the group still reaches `TokenLimit`, and both keep the shared runtime's
/// precedence. The long row makes the prefill wide, so this is one deliberate,
/// expensive check rather than part of every batch size.
#[test]
#[ignore = "requires the pinned external checkpoint and locally generated independent oracle"]
fn batched_stop_priority_matches_the_shared_runtime() {
    let dir = std::env::var_os("RUSTILIO_SMOLLM2_DIR").expect("model directory required");
    let model = SmolLm2::load(Path::new(&dir)).unwrap();
    let limit = model.spec().max_context;
    let long = vec![42; limit - 2];
    let short = model.encode("one two three").unwrap();
    let prompts = [long, short.clone(), vec![42; limit]];

    let (batched, stats) = model.generate_batched(&prompts, 6).unwrap();
    assert_eq!(batched[0].tokens.len(), 2, "only the room left in context");
    assert_eq!(batched[0].stop, Stop::ContextLimit);
    assert_eq!(batched[1].tokens.len(), 6);
    assert_eq!(batched[1].stop, Stop::TokenLimit);
    // A prompt that already fills the context does no model work at all.
    assert!(batched[2].tokens.is_empty());
    assert_eq!(batched[2].stop, Stop::ContextLimit);
    for (index, prompt) in prompts.iter().enumerate().take(2) {
        let baseline = Runtime::generate_prepared(&model, prompt, 6).unwrap();
        assert_eq!(batched[index].tokens, baseline.tokens, "row {index} ids");
        assert_eq!(
            stop_name(&batched[index]),
            stop_name(&baseline),
            "row {index} stop"
        );
    }
    eprintln!(
        "batching stop priority rows={} columns={} steps={} kv_bytes={}",
        stats.rows, stats.columns, stats.steps, stats.kv_bytes
    );
}
