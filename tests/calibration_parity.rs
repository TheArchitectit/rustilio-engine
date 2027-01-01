#![cfg(all(unix, feature = "gguf", feature = "qwen-tokenizer"))]
// spec: product-accelerator-10, product-accelerator-02, product-accelerator-23
//! Calibration parity: the packed calibration path against the P1.2 CPU
//! reference, on the pinned Qwen3.8 2B Q6_K artifact, in the two rows the
//! owner ruling on LQ-018 declares.
//!
//! Evidence: `openspec/changes/product-accelerator/evidence/pt0015-calibration-parity.md`
//! (the strict row and its predeclared pair) and
//! `openspec/changes/product-accelerator/evidence/pt0049-engine-parity-class.md`
//! (the engine-parity class, its measured bound and the anchor profile).
//!
//! The class and the strict pair are separate rows, and neither replaces the
//! other:
//!
//! - **strict row** (`the_exact_f32_path_reproduces_the_reference_within_the_strict_tolerance`):
//!   the engine's exact-F32 activations and F16 key/value cache against the
//!   reference under the predeclared WC-03 pair, `atol 1e-3`, `rtol 1e-3`. This
//!   is the row that was measured at 9.3e-4 and 1.3e-3 and it is neither
//!   widened nor moved.
//! - **engine-parity row** (`the_quantized_path_tracks_the_reference_within_the_engine_parity_class`):
//!   the same chain with Q8_K activations and the row's Q4_0 key/value cache,
//!   which is what the engine actually runs. It is judged the way every engine
//!   that quantizes activations and the cache is judged: the same greedy token
//!   stream, the same argmax at every compared position, and every value inside
//!   the measured class bound of the position's reference peak.
//!
//! Both rows compare against the same pinned reference and the same pinned
//! artifact. The digest anchor is judged through
//! `oracle::profile::judge_anchor`: a matching digest proves the anchor, a
//! differing digest on the same libm fingerprint is a regression, and a
//! differing fingerprint reports the anchor `foreign` — not run here — instead
//! of turning a portability difference into a model failure (F-PT-0016-02).
//!
//! Every test is gated on `RUSTILIO_CALIBRATION_MODEL`, which names the
//! artifact directory (or the file). Without it a test fails and says why, so a
//! host holding no artifact never reports a pass.

use std::path::{Path, PathBuf};

use rustilio_engine::artifact::HeldArtifact;
use rustilio_engine::oracle::profile::{AnchorVerdict, judge_anchor, libm_fingerprint};
use rustilio_engine::oracle::{
    AnchorProfile, Identity, LogitReport, Oracle, Pins, Stop, WC03_TOLERANCE, compare_logits,
    profile,
};
#[cfg(feature = "cuda")]
use rustilio_engine::oracle::{ENGINE_PARITY_PEAK_FRACTION, compare_logits_to_peak};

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

/// The pin file's tolerance is the declared WC-03 pair, its identity is the
/// declared artifact and its anchor names the toolchain and libm that produced
/// the digests. A pin that drifted from any of the three is refused before any
/// run.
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
    assert!(
        !pins.anchor.toolchain.trim().is_empty(),
        "the pin file records no toolchain beside its digests, so a run cannot tell a \
         regression from a host that did not produce them"
    );
}

fn hex_to_sha(text: &str) -> [u8; 32] {
    let mut out = [0_u8; 32];
    for (index, slot) in out.iter_mut().enumerate() {
        *slot = u8::from_str_radix(&text[index * 2..index * 2 + 2], 16).expect("hex digest");
    }
    out
}

fn the_case(pins: &Pins) -> &rustilio_engine::oracle::PinnedCase {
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

fn runtime_stop(stop: rustilio_engine::Stop) -> &'static str {
    match stop {
        rustilio_engine::Stop::Eos => "eos",
        rustilio_engine::Stop::TokenLimit => "maximum",
        rustilio_engine::Stop::ContextLimit => "context_limit",
    }
}

/// One anchor line per run, in the shape the pin generator reads back: the
/// libm fingerprint first and the toolchain text last, so the text may hold
/// spaces.
fn print_anchor(pins: &Pins) {
    println!(
        "ANCHOR libm={} toolchain={}",
        hex(&libm_fingerprint()),
        profile::running_toolchain()
    );
    println!(
        "ANCHOR pinned_libm={} pinned_toolchain={}",
        hex(&pins.anchor.libm),
        pins.anchor.toolchain
    );
}

/// The failure one anchor verdict raises at a compared position, if any.
///
/// A regression fails. So does an empty pin slot: both rows require the pin to
/// hold a digest at every compared position, so a slot that holds none is an
/// unchecked comparison and never a pass. A foreign host is reported and not
/// failed: the digests are not comparable there and the tolerance rows are what
/// the run can still judge.
fn anchor_failure(
    verdict: AnchorVerdict,
    position: usize,
    digest: &[u8; 32],
    pinned_libm: &[u8; 32],
) -> Option<String> {
    match verdict {
        AnchorVerdict::Regression => Some(format!(
            "position {position}: the oracle digest {} moved on the pinned libm fingerprint {}, \
             so the reference is not the pinned one",
            hex(digest),
            hex(pinned_libm)
        )),
        AnchorVerdict::Unpinned => Some(format!(
            "position {position}: the pin holds no digest, so the position was not compared"
        )),
        AnchorVerdict::Proven | AnchorVerdict::Foreign => None,
    }
}

/// The anchor verdict at one position, and the failure text it raises. A
/// foreign host is reported and not failed (see [`anchor_failure`]).
fn anchor_at(
    pins: &Pins,
    position: usize,
    digest: [u8; 32],
    failures: &mut Vec<String>,
) -> AnchorVerdict {
    let running: AnchorProfile = profile::running_profile();
    let verdict = judge_anchor(
        pins.cases.iter().find_map(|case| {
            (case.id == CALIBRATION_CASE)
                .then(|| case.logit_digest(position))
                .flatten()
        }),
        &pins.anchor,
        digest,
        &running,
    );
    println!(
        "ANCHOR position={position} verdict={} running_toolchain={}",
        verdict.as_str(),
        running.toolchain
    );
    if let Some(failure) = anchor_failure(verdict, position, &digest, &pins.anchor.libm) {
        failures.push(failure);
    }
    verdict
}

/// Print one compared position in the row's own shape.
fn report_row(row: &str, report: &LogitReport) {
    println!(
        "{row} position={} passes={} max_abs_diff={:.6e} peak={:.6e} fraction={:.6e} at={} \
         ref_argmax={} actual_argmax={} not_finite={}",
        report.position,
        report.passes,
        report.max_abs_diff,
        report.reference_peak,
        if report.reference_peak > 0.0 {
            report.max_abs_diff / report.reference_peak
        } else {
            f64::NAN
        },
        report.max_abs_diff_at,
        report.reference_argmax,
        report.actual_argmax,
        report.not_finite
    );
}

/// Task 2.4: the P1.2 CPU reference alone on the pinned input.
#[test]
#[ignore = "live-lane LQ-024: requires RUSTILIO_CALIBRATION_MODEL to name the pinned Q6_K artifact"]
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
    print_anchor(&pins);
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

/// The engine's block arithmetic with exact F32 activations: the declared Q6_K x
/// Q8_K kernel is declined by name, so every Q6_K projection takes the engine's
/// F32 decode arm instead of the quantized kernel.
struct ExactF32;

impl rustilio_engine::Backend for ExactF32 {
    fn matvec(
        &self,
        weights: rustilio_engine::Matrix<'_>,
        input: &[f32],
    ) -> rustilio_engine::Result<Vec<f32>> {
        rustilio_engine::Cpu.matvec(weights, input)
    }

    fn supports_f32_vector(&self) -> bool {
        true
    }

    fn scale_f32_vector(&self, vector: &[f32], input: &[f32]) -> rustilio_engine::Result<Vec<f32>> {
        rustilio_engine::Cpu.scale_f32_vector(vector, input)
    }
}

/// Task 17.1, the strict row: the engine's exact-F32 activations and F16
/// key/value cache against the reference under the predeclared pair.
///
/// The arm is the engine's own block arithmetic with the Q6_K x Q8_K kernel
/// declined by name, so every Q6_K projection takes the engine's F32 decode
/// arm. The reference keeps its key and value in F32, so F16 is the setting
/// that adds no quantization the reference does not have. Nothing here widens
/// or replaces the pair: it is the predeclared WC-03 tolerance.
#[test]
#[ignore = "live-lane LQ-023: requires RUSTILIO_CALIBRATION_MODEL to name the pinned Q6_K artifact"]
fn the_exact_f32_path_reproduces_the_reference_within_the_strict_tolerance() {
    use std::cell::RefCell;
    use std::io::Read;
    use std::rc::Rc;

    use rustilio_engine::gguf::{Index, MAX_HEADER_BYTES};
    use rustilio_engine::packed_generate::FileBackedQwen35;
    use rustilio_engine::residency::RangeCache;
    use rustilio_engine::{KvType, PreparedModel};

    let path = artifact_path();
    let pins = Pins::load(&pin_file()).expect("the pin file loads");
    declared_tolerance(&pins);
    let case = the_case(&pins);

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

    // The engine side: the serving path's own prepared model over the same
    // indexed file, the exact-F32 arm and a F16 cache.
    let mut source = std::fs::File::open(&path).expect("the artifact opens");
    let mut prefix = Vec::new();
    (&mut source)
        .take(MAX_HEADER_BYTES as u64)
        .read_to_end(&mut prefix)
        .expect("the header prefix is read");
    let index = Index::parse_prefix(&prefix, PACK_SIZE).expect("the header index parses");
    let backend = ExactF32;
    let cache = Rc::new(RefCell::new(RangeCache::from_env()));
    let open = || {
        std::fs::File::open(&path)
            .map_err(|e| rustilio_engine::Error::Backend(format!("open: {e}")))
    };
    let max_context = case.prompt.len() + case.expected.len() + 1;
    let model = FileBackedQwen35::prepare(&index, open, &backend, max_context, KvType::F16, cache)
        .expect("the exact-F32 calibration path prepares");
    assert_eq!(
        model.spec().eos,
        pins.eos,
        "the engine path's EOS is not the pin's"
    );

    let max_new = case.expected.len() + 1;
    let generation = rustilio_engine::Runtime::generate_prepared(&model, &case.prompt, max_new)
        .expect("the exact-F32 path generates");
    assert_eq!(
        generation.tokens, case.expected,
        "the exact-F32 token stream differs from the reference"
    );
    assert_eq!(
        runtime_stop(generation.stop),
        case.stop_reason.as_str(),
        "the exact-F32 stop differs from the reference"
    );
    println!(
        "STRICT case={} kv=F16 tokens={:?} stop={} eos={}",
        case.id,
        generation.tokens,
        runtime_stop(generation.stop),
        pins.eos
    );
    print_anchor(&pins);

    oracle.reset();
    let mut session = model.start().expect("the engine session starts");
    let mut reference = oracle.evaluate(&case.prompt).expect("the prompt is scored");
    let mut actual = session
        .prefill(&case.prompt)
        .expect("the engine scores the prompt");
    let mut failures = Vec::new();
    let mut foreign = 0_usize;
    for position in 0..case.compared_positions() {
        if anchor_at(&pins, position, Oracle::digest(&reference), &mut failures)
            == AnchorVerdict::Foreign
        {
            foreign += 1;
        }
        let report = compare_logits(&reference, &actual, pins.tolerance)
            .expect("the comparison is well formed")
            .at_position(position);
        report_row("STRICT", &report);
        if !report.passes {
            failures.push(format!(
                "position {position}: the exact-F32 path differs from the reference under the \
                 declared atol {} rtol {}: max_abs_diff {:.6e} at {} (engine argmax {}, \
                 reference argmax {}, not finite {})",
                pins.tolerance.atol,
                pins.tolerance.rtol,
                report.max_abs_diff,
                report.max_abs_diff_at,
                report.actual_argmax,
                report.reference_argmax,
                report.not_finite
            ));
        }
        if let Some(&token) = case.expected.get(position) {
            reference = oracle.step(token).expect("the reference steps the token");
            actual = session.decode(token).expect("the engine steps the token");
        }
    }
    println!(
        "STRICT_ANCHOR positions={} foreign={foreign}",
        case.compared_positions()
    );
    assert!(
        failures.is_empty(),
        "the exact-F32 path does not reproduce the calibration reference:\n{}",
        failures.join("\n")
    );
}

/// Task 17.1, the engine-parity row: the quantized path the engine runs,
/// judged under the class and against the same pinned reference.
#[cfg(feature = "cuda")]
#[test]
#[ignore = "live-lane LQ-018: requires RUSTILIO_CALIBRATION_MODEL and a qualified stock-device cell; not a bare host"]
fn the_quantized_path_tracks_the_reference_within_the_engine_parity_class() {
    use std::cell::RefCell;
    use std::io::Read;
    use std::rc::Rc;

    use rustilio_engine::cuda::Cuda;
    use rustilio_engine::gguf::{Index, MAX_HEADER_BYTES};
    use rustilio_engine::packed_generate::FileBackedQwen35;
    use rustilio_engine::residency::RangeCache;
    use rustilio_engine::{KvType, PreparedModel};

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
        "the quantized token stream differs from the reference"
    );
    assert_eq!(
        runtime_stop(generation.stop),
        case.stop_reason.as_str(),
        "the quantized stop differs from the reference"
    );
    println!(
        "CLASS case={} kv=Q4_0 tokens={:?} stop={} eos={} fraction={:.6e}",
        case.id,
        generation.tokens,
        runtime_stop(generation.stop),
        pins.eos,
        ENGINE_PARITY_PEAK_FRACTION
    );
    print_anchor(&pins);

    // The teacher-forced logits: the same prompt and expected ids into both
    // paths, compared under the class after the reference is anchored.
    oracle.reset();
    let mut session = model.start().expect("the packed session starts");
    let mut reference = oracle.evaluate(&case.prompt).expect("the prompt is scored");
    let mut actual = session
        .prefill(&case.prompt)
        .expect("the device scores the prompt");
    let mut failures = Vec::new();
    let mut foreign = 0_usize;
    for position in 0..case.compared_positions() {
        if anchor_at(&pins, position, Oracle::digest(&reference), &mut failures)
            == AnchorVerdict::Foreign
        {
            foreign += 1;
        }
        let report = compare_logits_to_peak(&reference, &actual, ENGINE_PARITY_PEAK_FRACTION)
            .expect("the comparison is well formed")
            .at_position(position);
        report_row("CLASS", &report);
        if !report.passes {
            failures.push(format!(
                "position {position}: the quantized path is outside the engine-parity class: \
                 max_abs_diff {:.6e} at {} is {:.6e} of the reference peak {:.6e}, bound {:.6e} \
                 (device argmax {}, reference argmax {}, not finite {})",
                report.max_abs_diff,
                report.max_abs_diff_at,
                report.max_abs_diff / report.reference_peak,
                report.reference_peak,
                ENGINE_PARITY_PEAK_FRACTION,
                report.actual_argmax,
                report.reference_argmax,
                report.not_finite
            ));
        }
        if let Some(&token) = case.expected.get(position) {
            reference = oracle.step(token).expect("the reference steps the token");
            actual = session.decode(token).expect("the device steps the token");
        }
    }
    println!(
        "CLASS_ANCHOR positions={} foreign={foreign}",
        case.compared_positions()
    );
    assert!(
        failures.is_empty(),
        "the quantized path does not track the calibration reference under the declared \
         engine-parity class:\n{}",
        failures.join("\n")
    );
}

#[cfg(test)]
mod tests {
    use rustilio_engine::oracle::profile::AnchorVerdict;
    use rustilio_engine::oracle::{
        EMPTY_DIGEST, PinnedCase, Pins, WC03_TOLERANCE, compare_logits, compare_logits_to_peak,
        profile,
    };

    use super::{CALIBRATION_CASE, anchor_at};

    /// An empty pin slot fails the row that reaches it, in both rows. Both rows
    /// call `anchor_at` and both require the pin to hold a digest at every
    /// compared position, so a slot holding none is an unchecked comparison and
    /// never a pass: no regression is needed for this to be a failure.
    #[test]
    fn an_empty_pin_slot_fails_the_anchor() {
        let pins = Pins {
            corpus_freeze: [0_u8; 32],
            artifact_len: 0,
            artifact_sha256: [0_u8; 32],
            eos: 4,
            tolerance: WC03_TOLERANCE,
            anchor: profile::running_profile(),
            cases: vec![PinnedCase {
                id: CALIBRATION_CASE.to_owned(),
                prompt: vec![1, 2],
                expected: vec![3],
                stop_token: 4,
                stop_reason: "eos".to_owned(),
                logit_digests: vec![EMPTY_DIGEST, EMPTY_DIGEST],
            }],
        };
        for position in 0..2 {
            let mut failures = Vec::new();
            let verdict = anchor_at(&pins, position, [0xab; 32], &mut failures);
            assert_eq!(verdict, AnchorVerdict::Unpinned);
            assert_eq!(
                failures.len(),
                1,
                "position {position}: an empty pin slot must fail, not pass"
            );
            assert!(
                failures[0].contains("the pin holds no digest, so the position was not compared"),
                "{}",
                failures[0]
            );
            assert!(
                failures[0].contains(&format!("position {position}")),
                "{}",
                failures[0]
            );
        }
    }

    /// The class arithmetic, at its own edge: the bound is a fraction of the
    /// reference peak and nothing else.
    #[test]
    fn the_class_bound_is_a_fraction_of_the_reference_peak() {
        let reference = [4.0_f32, -10.0, 0.5];
        // Peak 10, class 3.4e-2: the bound is 0.34. The values are decimal
        // literals of an F32, so the two are chosen a part in a hundred clear
        // of the bound rather than on it, which the arithmetic below would make
        // a coin toss.
        let inside = [4.3_f32, -10.0, 0.5];
        let outside = [4.35_f32, -10.0, 0.5];
        let pass = compare_logits_to_peak(&reference, &inside, 0.034).unwrap();
        assert!(pass.passes, "0.3 of a 10.0 peak must pass the class");
        assert_eq!(pass.reference_peak, 10.0);
        assert!((pass.max_abs_diff - 0.3).abs() < 1e-6);
        assert!(
            !compare_logits_to_peak(&reference, &outside, 0.034)
                .unwrap()
                .passes,
            "0.35 of a 10.0 peak is outside the class"
        );
    }

    /// A moved argmax fails the class however small the difference, which is
    /// the half of the condition a bound alone cannot carry.
    #[test]
    fn a_moved_argmax_fails_the_class() {
        let reference = [0.0_f32, 1.0, 0.0];
        let actual = [0.0_f32, 0.0, 1.0];
        let report = compare_logits_to_peak(&reference, &actual, 1.0).unwrap();
        assert_eq!(report.max_abs_diff, 1.0);
        assert!(!report.passes, "an equal-magnitude swap moves the argmax");
        assert_eq!(report.reference_argmax, 1);
        assert_eq!(report.actual_argmax, 2);
        // The same values under the strict pair also fail, and the strict pair
        // is not the class: a class pass never softens this one.
        assert!(
            !compare_logits(&reference, &actual, rustilio_engine::oracle::WC03_TOLERANCE)
                .unwrap()
                .passes
        );
    }

    /// A non-finite value and a degenerate bound are refused or failed, never
    /// passed.
    #[test]
    fn a_degenerate_class_never_passes() {
        let reference = [1.0_f32, 2.0];
        assert!(compare_logits_to_peak(&reference, &[1.0, 2.0], 0.0).is_err());
        assert!(compare_logits_to_peak(&reference, &[1.0, 2.0], f64::NAN).is_err());
        assert!(compare_logits_to_peak(&reference, &[1.0], 0.034).is_err());
        let not_finite = compare_logits_to_peak(&reference, &[1.0, f32::INFINITY], 1.0).unwrap();
        assert!(!not_finite.passes);
        assert!(not_finite.not_finite);
    }
}
