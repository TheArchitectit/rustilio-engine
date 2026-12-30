// spec: product-core-08
//! The CPU oracle against the pinned cases, over the pinned artifact.
//!
//! Gated on `RUSTILIO_Q35_MODEL`, which names the pinned artifact. Without
//! it the test says why it did not run and fails, so a machine that holds no
//! artifact never reports a pass. `LC-4096` runs only when
//! `RUSTILIO_ORACLE_LONG` is set.
//!
//! In one run the test checks the identity of the artifact, prints its tensor
//! inventory, then for each pinned case feeds the prompt and the expected
//! tokens, checks that the largest logit names each expected token and the
//! stop token, and generates freely to compare the stream with the pinned
//! one. One line per compared position carries the SHA-256 of the logits,
//! between `ORACLE_DIGEST_BEGIN` and `ORACLE_DIGEST_END`; a line whose
//! position the pin file holds a digest for is compared with it.
//!
//! The test passes when every case the pin file holds digests for matches
//! the pin. A case the pin file holds no digest for is run and reported on
//! a `HELD` line, and its result does not decide the outcome.

#[path = "support/oracle_qwen35_report.rs"]
mod report;

use std::time::Instant;

use rustilio_engine::artifact::HeldArtifact;
use rustilio_engine::oracle::{Identity, Oracle, Pins};

fn pin_file() -> Vec<u8> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/graph_oracle/q35_pins.bin");
    std::fs::read(&path).unwrap_or_else(|failure| panic!("read the pin file: {failure}"))
}

#[test]
#[ignore = "live-lane LQ-002: requires RUSTILIO_Q35_MODEL to name the pinned Q6_K artifact"]
fn the_oracle_matches_the_pinned_cases() {
    let model = std::env::var_os("RUSTILIO_Q35_MODEL").unwrap_or_else(|| {
        eprintln!("NOT RUN: RUSTILIO_Q35_MODEL is not set, so no artifact is named");
        panic!("RUSTILIO_Q35_MODEL is not set")
    });
    let pins = Pins::load(&pin_file()).expect("the pin file loads");
    let started = Instant::now();
    let held = HeldArtifact::open(&model).expect("the artifact is held");
    let expected = Identity {
        len: pins.artifact_len,
        sha256: pins.artifact_sha256,
    };
    // The identity is checked first, then the header is printed, so that a
    // refusal of the weights still leaves a record of what the file holds.
    let found = Oracle::identify(&held).expect("the artifact is read");
    assert_eq!(
        found.len, expected.len,
        "the artifact is not the pinned one: {} bytes against {}",
        found.len, expected.len
    );
    assert_eq!(
        found.sha256,
        expected.sha256,
        "the artifact is not the pinned one: its SHA-256 is {}",
        hex(&found.sha256)
    );
    let header = Oracle::inspect(&held).expect("the container is read");
    report::print_metadata(&header.metadata);
    report::print_inventory(&header.inventory);
    let mut oracle = Oracle::open(&held, &expected).expect("the oracle opens the artifact");
    println!(
        "OPEN seconds={:.1} vocabulary={} threads={} layers={}",
        started.elapsed().as_secs_f64(),
        oracle.vocabulary(),
        std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1),
        oracle.config().trunk_layers()
    );

    // The sizes of the state in every layer, for the first token of the first
    // case and for the last token of its prompt. A token is evaluated once.
    if let Some((&first, rest)) = pins
        .cases
        .first()
        .and_then(|case| case.prompt.split_first())
    {
        oracle.reset();
        let (_, trace) = oracle
            .step_traced(first)
            .expect("the first token is evaluated");
        report::print_trace(&trace);
        let (last, before) = rest.split_last().expect("a prompt of two tokens");
        let _ = oracle.extend(before).expect("the prompt is evaluated");
        let (_, trace) = oracle
            .step_traced(*last)
            .expect("the last prompt token is evaluated");
        report::print_trace(&trace);
    }

    let long = std::env::var_os("RUSTILIO_ORACLE_LONG").is_some();
    let mut failures = Vec::new();
    let (mut seconds, mut tokens, mut skipped) = (0.0, 0, None);
    for case in &pins.cases {
        if case.id == "LC-4096" && !long {
            skipped = Some(case);
            continue;
        }
        let outcome = report::run_case(case, &mut oracle);
        report::print_case(case, &outcome);
        seconds += outcome.seconds;
        tokens += report::evaluated_tokens(case);
        if report::is_held(case) {
            report::print_held(case, &outcome);
        } else {
            failures.extend(report::failures_of(case, &outcome));
        }
    }

    // The cost of one evaluated token, and what the case not run would cost by
    // that measure. The second is an estimate from the other cases.
    let per_token = seconds / tokens as f64;
    println!("COST tokens={tokens} seconds={seconds:.3} per_token={per_token:.4}");
    if let Some(case) = skipped {
        let estimated = per_token * report::evaluated_tokens(case) as f64;
        println!(
            "HELD case={} pinned=empty outcome=not_run reason=RUSTILIO_ORACLE_LONG is not set \
             tokens={} estimated_seconds={estimated:.0} estimated_minutes={:.1} \
             the estimate is from the cost per token of the other cases, not a measurement",
            case.id,
            report::evaluated_tokens(case),
            estimated / 60.0
        );
    }

    assert!(
        failures.is_empty(),
        "the oracle differs from the pins:\n{}",
        failures.join("\n")
    );
}

/// A digest as lowercase hex.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
