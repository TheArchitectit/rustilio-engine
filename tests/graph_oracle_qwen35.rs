// spec: product-core-01
//! The graph-state runtime against the CPU oracle on the pinned cases.
//!
//! Gated on `RUSTILIO_Q35_MODEL`, which names the pinned artifact. Without it
//! the test fails and says why, so a machine that holds no artifact never
//! reports a pass.
//!
//! For each pinned case the test opens the held file once for the oracle and
//! once through the runtime's plan and a session, starts both from the same
//! token ids, runs the prompt through both, then teacher-forces each expected
//! token into both. After every compared position the runtime's logits are
//! compared with the oracle's under the declared WC-03 tolerance, and the
//! oracle's logits are checked against the digest the pin file holds for that
//! position before any comparison is made. A position the pin file holds no
//! digest for is not compared.
//!
//! A case whose slots are all empty in the pin file is not compared at all and
//! is reported with its reason; the test neither passes nor fails on it. The
//! test fails when any pinned case fails.

#![cfg(all(unix, feature = "gguf"))]

use std::time::Instant;

use rustilio_engine::ModelSpec;
use rustilio_engine::artifact::{ArtifactAdapter, HeldArtifact, gguf::GgufAdapter};
use rustilio_engine::graph_state::executors::qwen35;
use rustilio_engine::graph_state::{Budget, Session, Term, Tier, prepare};
use rustilio_engine::oracle::{Identity, Oracle, PinnedCase, Pins, WC03_TOLERANCE, compare_logits};

const EMBEDDING: &str = "token_embd.weight";

fn pin_file() -> Vec<u8> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/graph_oracle/q35_pins.bin");
    std::fs::read(&path).unwrap_or_else(|failure| panic!("read the pin file: {failure}"))
}

/// Whether the pin file holds no logit digest for the case, so it is held out
/// of the comparison by the lead's dated decision.
fn unpinned(case: &PinnedCase) -> bool {
    (0..case.compared_positions()).all(|position| case.logit_digest(position).is_none())
}

/// The vocabulary of the artifact, read from the embedding's row count.
fn vocabulary(view: &rustilio_engine::artifact::ArtifactView) -> u32 {
    u32::try_from(
        view.tensor(EMBEDDING)
            .expect("the artifact holds the embedding")
            .shape[1],
    )
    .expect("the vocabulary of a Q6_K model fits a u32")
}

/// Compare one pinned case. Returns the ways the case failed, and the number
/// of seconds both paths took.
fn compare_case(case: &PinnedCase, pins: &Pins, held: &HeldArtifact) -> (Vec<String>, f64) {
    let started = Instant::now();
    let expected_identity = Identity {
        len: pins.artifact_len,
        sha256: pins.artifact_sha256,
    };

    // The oracle opens the same file after the length and the whole-file
    // digest are checked, before any tensor byte is read.
    let mut oracle = Oracle::open(held, &expected_identity)
        .unwrap_or_else(|failure| panic!("{}: the oracle does not open: {failure}", case.id));

    // The runtime path: the container view, the family plan and a session.
    let view = ArtifactAdapter::read(&GgufAdapter, held)
        .unwrap_or_else(|failure| panic!("{}: the view is not read: {failure}", case.id));
    let vocab = vocabulary(&view);
    assert_eq!(
        vocab as usize,
        oracle.vocabulary(),
        "{}: the two paths disagree on the vocabulary",
        case.id
    );
    let held_tokens = case.prompt.len() + case.expected.len();
    let capacity = held_tokens as u64;
    let plan = qwen35::plan(
        &view,
        ModelSpec {
            vocab,
            eos: pins.eos,
            max_context: held_tokens,
        },
        EMBEDDING,
        capacity,
        Term::known(0),
        Term::known(0),
    )
    .unwrap_or_else(|failure| panic!("{}: the family does not plan: {failure}", case.id));
    let budget = Budget {
        tier: Tier::Ram,
        usable_bytes: 8_u64 << 30,
        step_tokens: held_tokens as u32,
    };
    let graph = prepare(&rustilio_engine::Cpu, held, &view, &plan, &budget)
        .unwrap_or_else(|failure| panic!("{}: the graph does not prepare: {failure}", case.id));
    let mut session = Session::new(&graph);

    let mut failures = Vec::new();
    // The prompt through both paths: the logits that follow its last token.
    let mut runtime = session
        .prefill(&case.prompt)
        .unwrap_or_else(|failure| panic!("{}: the prompt is not scored: {failure}", case.id));
    let mut oracle_logits = oracle
        .evaluate(&case.prompt)
        .unwrap_or_else(|failure| panic!("{}: the oracle does not evaluate: {failure}", case.id));

    for position in 0..case.compared_positions() {
        let Some(pinned) = case.logit_digest(position) else {
            println!(
                "NOT_COMPARED case={} position={position} reason=the pin file holds no logit digest for this position",
                case.id
            );
            failures.push(format!(
                "{}: position {position}: the pin file holds no digest, so the position was not compared",
                case.id
            ));
            break;
        };
        // The oracle is anchored to the pin before the runtime is compared with
        // it: a digest that is not the pinned one means the oracle moved.
        let digest = Oracle::digest(&oracle_logits);
        if digest != pinned {
            failures.push(format!(
                "{}: position {position}: the oracle's logit digest {} is not the pinned {}",
                case.id,
                hex(&digest),
                hex(&pinned)
            ));
            continue;
        }
        let report =
            compare_logits(&oracle_logits, &runtime, WC03_TOLERANCE).unwrap_or_else(|refusal| {
                panic!(
                    "{}: position {position}: the comparison is refused: {refusal}",
                    case.id
                )
            });
        let report = report.at_position(position);
        println!(
            "POSITION case={} position={} passes={} max_abs_diff={:.6e} \
             max_abs_diff_at={} reference_argmax={} actual_argmax={} not_finite={}",
            case.id,
            report.position,
            report.passes,
            report.max_abs_diff,
            report.max_abs_diff_at,
            report.reference_argmax,
            report.actual_argmax,
            report.not_finite
        );
        if !report.passes {
            failures.push(format!(
                "{}: position {position}: the runtime differs from the oracle: max_abs_diff {:.6e} at {} \
                 (runtime argmax {}, oracle argmax {}, not finite {})",
                case.id,
                report.max_abs_diff,
                report.max_abs_diff_at,
                report.actual_argmax,
                report.reference_argmax,
                report.not_finite
            ));
        }
        // The next position: the expected token teacher-forced into both.
        if let Some(&token) = case.expected.get(position) {
            runtime = session.step(token).unwrap_or_else(|failure| {
                panic!("{}: the token is not scored: {failure}", case.id)
            });
            oracle_logits = oracle.step(token).unwrap_or_else(|failure| {
                panic!("{}: the oracle does not step: {failure}", case.id)
            });
        }
    }

    (failures, started.elapsed().as_secs_f64())
}

#[test]
#[ignore = "live-lane LQ-001: requires RUSTILIO_Q35_MODEL to name the pinned Q6_K artifact"]
fn the_runtime_matches_the_oracle_on_the_pinned_cases() {
    let model = std::env::var_os("RUSTILIO_Q35_MODEL").unwrap_or_else(|| {
        eprintln!("NOT RUN: RUSTILIO_Q35_MODEL is not set, so no artifact is named");
        panic!("RUSTILIO_Q35_MODEL is not set")
    });
    let pins = Pins::load(&pin_file()).expect("the pin file loads");
    assert_eq!(
        pins.tolerance, WC03_TOLERANCE,
        "the pin file's tolerance is not the declared WC-03 pair"
    );

    let path = std::path::Path::new(&model);
    let held = HeldArtifact::open(path).expect("the artifact is held");

    // The pin file's identity of the artifact is checked before any tensor
    // byte: the length, then the whole-file digest.
    let found = Oracle::identify(&held).expect("the artifact is read");
    assert_eq!(
        found.len, pins.artifact_len,
        "the artifact is not the pinned one: {} bytes against {}",
        found.len, pins.artifact_len
    );
    assert_eq!(
        found.sha256,
        pins.artifact_sha256,
        "the artifact is not the pinned one: its SHA-256 is {}",
        hex(&found.sha256)
    );

    let mut failures = Vec::new();
    let mut compared = 0_usize;
    for case in &pins.cases {
        if unpinned(case) {
            println!(
                "CASE id={} outcome=not_compared positions={} reason=the pin file holds no logit digest for any position",
                case.id,
                case.compared_positions()
            );
            continue;
        }
        compared += 1;
        let (case_failures, seconds) = compare_case(case, &pins, &held);
        println!(
            "CASE id={} outcome={} positions={} seconds={seconds:.3}",
            case.id,
            if case_failures.is_empty() {
                "pass"
            } else {
                "fail"
            },
            case.compared_positions()
        );
        failures.extend(case_failures);
    }

    assert!(compared > 0, "no pinned case was compared");
    assert!(
        failures.is_empty(),
        "the runtime differs from the oracle:\n{}",
        failures.join("\n")
    );
}

/// A digest as lowercase hex.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
