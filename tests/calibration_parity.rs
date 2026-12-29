#![cfg(all(unix, feature = "gguf", feature = "qwen36-tokenizer"))]
// spec: product-accelerator-10, product-accelerator-02
//! PT-0015 calibration parity: the packed calibration path against the P1.2
//! CPU reference, on the pinned Qwen3.8 2B Q6_K artifact.
//!
//! Evidence: `openspec/changes/product-accelerator/evidence/pt0015-calibration-parity.md`.
//! The tolerance compared under, the pinned case and the artifact identity are
//! declared in that note before any run; nothing here chooses a number of its
//! own.
//!
//! Both paths open the same held file: the CPU oracle (`src/oracle`) and the
//! packed path (`src/packed_generate::FileBackedQwen35` over the P4.1 operators
//! in `src/packed_decoder.rs` and the residency tier in `src/residency`). The
//! oracle's whole-file identity is checked against the pin before any tensor
//! byte; the packed path parses the same header, so the two are one artifact.
//!
//! Two tests, both gated on `RUSTILIO_CALIBRATION_MODEL`, which names the
//! artifact directory (or the file). Without it a test fails and says why, so a
//! host holding no artifact never reports a pass:
//!
//! - `the_pinned_reference_reproduces_from_the_artifact` (task 2.4): runs the
//!   CPU reference alone on the pinned input and prints the stream, stops and a
//!   per-position logit digest block in the format
//!   `scripts/gen-graph-oracle-pins.py` reads. CPU only; no device needed.
//! - `the_device_reproduces_the_reference_within_the_declared_tolerance`
//!   (task 2.5, `cuda` feature): reproduces the calibration model on the stock
//!   device and requires exact deterministic same-artifact token streams, stops,
//!   EOS and teacher-forced logits within the predeclared tolerance. Any
//!   mismatch is a test failure (a FAIL row), never a soft report.

use std::path::{Path, PathBuf};

use rustilio_engine::artifact::HeldArtifact;
use rustilio_engine::oracle::{Identity, Oracle, Pins, Stop, WC03_TOLERANCE};

/// The pinned calibration input: corpus case S-1 (28 prompt ids, expected
/// `[57590]`, stop `248046`). Pinned in the shared pin file; not re-derived
/// here.
const CALIBRATION_CASE: &str = "S-1";

/// The calibration artifact identity, declared in the parity note and shared
/// with the first-model serving path (`src/local_chat_api/qwen35.rs`). Used
/// only to name what the run is pinned to; the pin file carries the same pair
/// and both are checked.
const PACK_SIZE: u64 = 1_606_323_584;
const PACK_SHA: &str = "0c9fc69b74d8be52ee28c388518f31787b65be35d3db882a66a0d548eba8d4df";

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn pin_file() -> Vec<u8> {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/graph_oracle/q35_pins.bin");
    std::fs::read(&path).unwrap_or_else(|failure| panic!("read the pin file: {failure}"))
}

/// The artifact the run names. The env var may name the file or the directory
/// that holds the one `.gguf`; the run refuses anything else, so no two files
/// can be silently tried.
fn artifact_path() -> PathBuf {
    let named = std::env::var_os("RUSTILIO_CALIBRATION_MODEL").unwrap_or_else(|| {
        eprintln!("NOT RUN: RUSTILIO_CALIBRATION_MODEL is not set, so no artifact is named");
        panic!("RUSTILIO_CALIBRATION_MODEL is not set")
    });
    let mut path = PathBuf::from(named);
    if path.is_dir() {
        let mut found = Vec::new();
        for entry in std::fs::read_dir(&path).unwrap_or_else(|failure| {
            panic!("read the artifact directory {}: {failure}", path.display())
        }) {
            let entry = entry.expect("a directory entry");
            let candidate = entry.path();
            if candidate.extension().and_then(|e| e.to_str()) == Some("gguf") {
                found.push(candidate);
            }
        }
        assert_eq!(
            found.len(),
            1,
            "the artifact directory {} holds {} .gguf files, expected one",
            path.display(),
            found.len()
        );
        path = found.pop().expect("one artifact path");
    }
    assert!(
        path.is_file(),
        "the named artifact {} is not a file",
        path.display()
    );
    path
}

/// The pin file's tolerance is the declared WC-03 pair; a pin that drifted from
/// the declaration is refused before any run.
fn declared_tolerance(pins: &Pins) {
    assert_eq!(
        pins.tolerance, WC03_TOLERANCE,
        "the pin file's tolerance is not the declared WC-03 pair"
    );
    assert_eq!(
        pins.artifact_sha256,
        hex_to_sha(PACK_SHA),
        "the pin file is not pinned to the declared calibration artifact"
    );
    assert_eq!(
        pins.artifact_len, PACK_SIZE,
        "the pin file's artifact length is not the declared one"
    );
}

fn hex_to_sha(text: &str) -> [u8; 32] {
    let mut out = [0_u8; 32];
    for (index, slot) in out.iter_mut().enumerate() {
        *slot = u8::from_str_radix(&text[index * 2..index * 2 + 2], 16).expect("hex digest");
    }
    out
}

fn the_case<'a>(pins: &'a Pins) -> &'a rustilio_engine::oracle::PinnedCase {
    pins.cases
        .iter()
        .find(|case| case.id == CALIBRATION_CASE)
        .unwrap_or_else(|| panic!("the pin file holds no case {CALIBRATION_CASE}"))
}

/// A stop as a comparable word. The oracle names the limit `Maximum`, the
/// runtime `TokenLimit`; the two are the same outcome.
fn stream_stop(stop: Stop) -> &'static str {
    match stop {
        Stop::Eos => "eos",
        Stop::Maximum => "maximum",
    }
}

#[cfg(feature = "cuda")]
fn runtime_stop(stop: rustilio_engine::Stop) -> &'static str {
    match stop {
        rustilio_engine::Stop::Eos => "eos",
        rustilio_engine::Stop::TokenLimit => "maximum",
        rustilio_engine::Stop::ContextLimit => "context_limit",
    }
}

/// Task 2.4: the P1.2 CPU reference alone on the pinned input.
#[test]
#[ignore = "requires RUSTILIO_CALIBRATION_MODEL to name the pinned Q6_K artifact"]
fn the_pinned_reference_reproduces_from_the_artifact() {
    let path = artifact_path();
    let pins = Pins::load(&pin_file()).expect("the pin file loads");
    declared_tolerance(&pins);
    let case = the_case(&pins);

    let held = HeldArtifact::open(&path).expect("the artifact is held");
    // The length first, then the whole-file digest, before any tensor byte.
    let found = Oracle::identify(&held).expect("the artifact is read");
    assert_eq!(
        found.len, pins.artifact_len,
        "the artifact length is not pinned"
    );
    assert_eq!(
        found.sha256, pins.artifact_sha256,
        "the artifact digest is not pinned"
    );
    let mut oracle = Oracle::open(
        &held,
        &Identity {
            len: pins.artifact_len,
            sha256: pins.artifact_sha256,
        },
    )
    .expect("the oracle opens the artifact");

    // The stream: greedy to the stop token, the token left out of the stream.
    let max_new = case.expected.len() + 1;
    let stream = oracle
        .generate(&case.prompt, pins.eos, max_new)
        .expect("the reference generates");
    assert_eq!(
        stream.tokens, case.expected,
        "the reference stream differs from the pinned expected ids"
    );
    assert_eq!(
        stream_stop(stream.stop),
        case.stop_reason.as_str(),
        "the reference stop differs from the pin"
    );
    println!(
        "REFERENCE case={} prompt={} tokens={:?} stop={} eos={}",
        case.id,
        case.prompt.len(),
        stream.tokens,
        stream_stop(stream.stop),
        pins.eos
    );

    // The teacher-forced logit digests the pin records, one per compared
    // position, in the format the pin generator reads back.
    oracle.reset();
    let mut logits = oracle.evaluate(&case.prompt).expect("the prompt is scored");
    println!("ORACLE_DIGEST_BEGIN");
    for position in 0..case.compared_positions() {
        let digest = Oracle::digest(&logits);
        let argmax = Oracle::largest(&logits).expect("the logits are finite");
        let pin = match case.logit_digest(position) {
            Some(pinned) if pinned == digest => "match",
            Some(_) => "DIFFERS",
            None => "empty",
        };
        println!(
            "case={} position={} sha256={} argmax={} pin={pin}",
            case.id,
            position,
            hex(&digest),
            argmax
        );
        if let Some(&token) = case.expected.get(position) {
            logits = oracle.step(token).expect("the token is scored");
        }
    }
    println!("ORACLE_DIGEST_END");
}

/// Task 2.5: the packed path on the stock device against the same reference.
#[cfg(feature = "cuda")]
#[test]
#[ignore = "requires RUSTILIO_CALIBRATION_MODEL and a qualified stock-device cell; not a bare host"]
fn the_device_reproduces_the_reference_within_the_declared_tolerance() {
    use std::cell::RefCell;
    use std::io::Read;
    use std::rc::Rc;

    use rustilio_engine::cuda::Cuda;
    use rustilio_engine::gguf::{Index, MAX_HEADER_BYTES};
    use rustilio_engine::oracle::compare_logits;
    use rustilio_engine::packed_generate::FileBackedQwen35;
    use rustilio_engine::residency::RangeCache;
    use rustilio_engine::{KvType, ModelSession, PreparedModel};

    let path = artifact_path();
    let pins = Pins::load(&pin_file()).expect("the pin file loads");
    declared_tolerance(&pins);
    let case = the_case(&pins);

    // One held file, opened once for the reference and once for the packed
    // path, so the run is the same artifact on both sides.
    let held = HeldArtifact::open(&path).expect("the artifact is held");
    let found = Oracle::identify(&held).expect("the artifact is read");
    assert_eq!(
        found.sha256, pins.artifact_sha256,
        "the artifact digest is not pinned"
    );
    let mut oracle = Oracle::open(
        &held,
        &Identity {
            len: pins.artifact_len,
            sha256: pins.artifact_sha256,
        },
    )
    .expect("the oracle opens the artifact");

    // The packed path: the header index the serving path builds, a resident
    // cache, and the explicit CUDA backend. There is no CPU product fallback;
    // a device that does not open fails the test.
    let mut source = std::fs::File::open(&path).expect("the artifact opens");
    let mut prefix = Vec::new();
    (&mut source)
        .take(MAX_HEADER_BYTES as u64)
        .read_to_end(&mut prefix)
        .expect("the header prefix is read");
    let index = Index::parse_prefix(&prefix, PACK_SIZE).expect("the header index parses");
    let gpu = Cuda::new(0).expect("the stock device opens; no CPU fallback");
    let cache = Rc::new(RefCell::new(RangeCache::from_env()));
    let open = || {
        std::fs::File::open(&path)
            .map_err(|e| rustilio_engine::Error::Backend(format!("open: {e}")))
    };
    // One position of headroom past the expected stream so the runtime's
    // context guard does not fire before generation can decode the EOS.
    let max_context = case.prompt.len() + case.expected.len() + 1;
    let model = FileBackedQwen35::prepare(&index, open, &gpu, max_context, KvType::Q4_0, cache)
        .expect("the packed calibration path prepares");
    assert_eq!(
        model.spec().eos,
        pins.eos,
        "the packed path's EOS is not the pin's"
    );

    // The stream: greedy over the same prompt, the same stop token.
    let max_new = case.expected.len() + 1;
    let generation = rustilio_engine::Runtime::generate_prepared(&model, &case.prompt, max_new)
        .expect("the device generates");
    assert_eq!(
        generation.tokens, case.expected,
        "the device token stream differs from the reference"
    );
    assert_eq!(
        runtime_stop(generation.stop),
        case.stop_reason.as_str(),
        "the device stop differs from the reference"
    );
    println!(
        "DEVICE case={} tokens={:?} stop={} eos={}",
        case.id,
        generation.tokens,
        runtime_stop(generation.stop),
        pins.eos
    );

    // The teacher-forced logits: the same prompt and expected ids into both
    // paths, compared under the predeclared tolerance after the reference is
    // anchored to the pin at each position so a moved oracle fails loudly.
    oracle.reset();
    let mut session = model.start().expect("the packed session starts");
    let mut reference = oracle.evaluate(&case.prompt).expect("the prompt is scored");
    let mut actual = session
        .prefill(&case.prompt)
        .expect("the device scores the prompt");
    let mut failures = Vec::new();
    for position in 0..case.compared_positions() {
        let digest = Oracle::digest(&reference);
        match case.logit_digest(position) {
            Some(pinned) if pinned == digest => {}
            Some(pinned) => failures.push(format!(
                "position {position}: the oracle digest {} is not the pinned {}",
                hex(&digest),
                hex(&pinned)
            )),
            None => failures.push(format!(
                "position {position}: the pin holds no digest, so the position was not compared"
            )),
        }
        let report = compare_logits(&reference, &actual, pins.tolerance)
            .expect("the comparison is well formed")
            .at_position(position);
        println!(
            "POSITION position={} passes={} max_abs_diff={:.6e} at={} ref_argmax={} actual_argmax={} not_finite={}",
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
                "position {position}: the device differs from the reference: max_abs_diff {:.6e} at {} \
                 (device argmax {}, reference argmax {}, not finite {}), tolerance atol {} rtol {}",
                report.max_abs_diff,
                report.max_abs_diff_at,
                report.actual_argmax,
                report.reference_argmax,
                report.not_finite,
                pins.tolerance.atol,
                pins.tolerance.rtol
            ));
        }
        if let Some(&token) = case.expected.get(position) {
            reference = oracle.step(token).expect("the reference steps the token");
            actual = session.decode(token).expect("the device steps the token");
        }
    }
    assert!(
        failures.is_empty(),
        "the device does not reproduce the calibration reference:\n{}",
        failures.join("\n")
    );
}
