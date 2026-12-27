//! Forced-negative integration tests for the G0 dispatch-free preflight.
//!
//! Every always-run test here proves a fail-closed refusal through an injected
//! seam. The doubles (`Fake` for `ProbeSources`; `FakeNvrtc`, and the
//! error-boundary `ShapeNvrtc`/`DriverNvrtc` for `NvrtcSources`) inject failures
//! and refusals ONLY: no always-run test asserts a successful `Preflight`, and
//! no double returns a canned `Ok` (D-REV-2). The compile-success scenarios and
//! the one process-boundary observation live in `tests/preflight_bin_test.rs`;
//! the success cases are `#[ignore]`d, take the real toolkit from
//! `RUSTILIO_NVRTC_FIXTURE` and go through the real `SystemNvrtcSources`.
//!
//! Coverage map: one row per drv-pf-01..12 scenario (24 rows).
//! - drv-pf-01s1 `tests/preflight_ordering.rs` records the `Cuda::new` seam
//!   (`new_with_trace`): the preflight is announced before the first context
//!   open; the explicit `compile-ptx` path (`compile_ada_ptx`) remains review.
//! - drv-pf-01s2 the same ordering test asserts no context open follows a
//!   preflight refusal; the API half is `refusals_are_errors_never_a_substitute`.
//! - drv-pf-02s1 `known_kind_mismatch_refuses_at_driver_identity`.
//! - drv-pf-02s2 `both_parts_banner_marker_wins_at_driver_identity` and `marker_win_passes_identity_and_names_the_next_stage`.
//! - drv-pf-03s1 `empty_candidate_set_refuses_at_generation` and `all_candidates_fail_names_every_path_and_blocker` (the double's failure text carries no path, so the named paths come from `resolve_nvrtc`).
//! - drv-pf-03s2 `real_discovery_compiles_to_discovered_selection` (#[ignore], `tests/preflight_bin_test.rs`); the selected path must canonicalize to the fixture key, so another installed toolkit cannot satisfy it.
//! - drv-pf-04s1 `failing_pin_refuses_at_pin_without_advancing` and `pin_path_in_refusal_is_named_from_the_seam`.
//! - drv-pf-04s2 "no pin and no generation" is `empty_candidate_set_refuses_at_generation`; pin-compiles is `real_pin_compiles_to_pinned_selection` (#[ignore]).
//! - drv-pf-05s1 `unreadable_identity_refuses_at_identity`.
//! - drv-pf-05s2 structural: `Require(Unknown)` rejected at `enforce()` in `tests/driver.rs`; `parse_policy` can never construct it.
//! - drv-pf-06s1 stage names asserted across every refusal test above; `driver_variant_from_the_seam_is_forced_to_backend_at_both_nvrtc_stages` pins the variant invariant.
//! - drv-pf-06s2 `failing_pin_refuses_at_pin_without_advancing` asserts the exact `preflight/nvrtc-pin: ` prefix and the pin path; `real_pin_compiles_to_pinned_selection` is the #[ignore]d compile-success path and produces no refusal.
//! - drv-pf-07s1/s2 `parity_line_absent_from_stdout_on_refusal` (`tests/preflight_bin_test.rs`) runs the built binary: a bogus `RUSTILIO_CUDA_DRIVER` exits nonzero with no `CUDA parity PASS` on stdout or stderr, and the explicit compile-ptx request names `preflight/driver-identity`; `refusals_carry_no_parity_line` is the API half (a refusal text never embeds the line).
//! - drv-pf-08s1 `failing_doubles_refuse_without_dispatch` (no library, no device).
//! - drv-pf-08s2 structural: the call site runs after the library-presence gate (`src/cuda.rs:87`) and no context is created on refusal (review).
//! - drv-pf-09s1 `stale_pin_refuses_at_pin`.
//! - drv-pf-09s2 `failing_pin_refuses_at_pin_without_advancing` asserts the attempt log is exactly `[pin]`.
//! - drv-pf-10s1 every forced-negative above is injected through `ProbeSources` or `NvrtcSources`.
//! - drv-pf-10s2 structural: `FakeNvrtc` returns an error when no failure is canned, so no double yields a canned `Ok`.
//! - drv-pf-11s1 `refusals_are_errors_never_a_substitute` (API half).
//! - drv-pf-11s2 structural: `refusals_are_errors_never_a_substitute` plus `src/main.rs` `Err -> ExitCode::FAILURE`, so no CPU substitute runs (review).
//! - drv-pf-12s1 structural: static inventory in `tasks.md` (drv-pf-12 row); the module also carries the `drv-pf-12` source marker.
//! - drv-pf-12s2 structural: any inventory finding is removed or replaced before G0 can PASS (`tasks.md`).
//!
//! These in-process tests run with no CUDA library, no context and no device:
//! the injected doubles are the only seam. Ordered candidate discovery still
//! canonicalizes paths on the host filesystem outside the seam (audit
//! residual), so every refusal below is produced without a dispatch (drv-pf-08).
//! The process-boundary test that spawns the built binary is in
//! `tests/preflight_bin_test.rs`; the static half -- preflight.rs imports no
//! `cudarc::driver`, `CudaContext` or `load_module` -- is verified by review.

#![cfg(feature = "cuda")]

use rustilio_engine::driver::ProbeSources;
use rustilio_engine::driver::preflight::{
    NvrtcSources, STAGE_DRIVER_IDENTITY, STAGE_IDENTITY, STAGE_NVRTC_GENERATION, STAGE_NVRTC_PIN,
    preflight,
};
use rustilio_engine::{Error, Result};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

const PROC_VERSION: &str = "/proc/driver/nvidia/version";
const MODULE_NVDRIVER: &str = "/sys/module/nvidia_rs";

const NVDRIVER_BANNER: &str = "NVRM version: NVIDIA UNIX Open Kernel Module for x86_64  580.178.04  Release Build  (nvdriver clean-room Rust)";
const PROPRIETARY_BANNER: &str =
    "NVRM version: NVIDIA UNIX x86_64 Kernel Module  580.196.11  Sat Nov 14 01:55:18 UTC 2026";
// Carries BOTH the shared prefix and the nvdriver marker; the marker must win.
const BOTH_BANNER: &str =
    "NVRM version: NVIDIA UNIX Open Kernel Module  580.178.04 (nvdriver clean-room Rust)";

// ---- ProbeSources double: map-backed, injects failures only --------------------

#[derive(Default)]
struct Fake {
    files: BTreeMap<&'static str, &'static str>,
    present: BTreeSet<&'static str>,
}

impl Fake {
    fn with_version(mut self, line: &'static str) -> Self {
        self.files.insert(PROC_VERSION, line);
        self
    }

    fn with_module(mut self, path: &'static str) -> Self {
        self.present.insert(path);
        self
    }
}

impl ProbeSources for Fake {
    fn read_first_line(&self, path: &str) -> io::Result<String> {
        self.files
            .get(path)
            .map(|text| {
                text.lines()
                    .next()
                    .unwrap_or_default()
                    .trim_end()
                    .to_string()
            })
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "missing"))
    }

    fn exists(&self, path: &str) -> bool {
        self.present.contains(path)
    }
}

// ---- NvrtcSources double: canned failures only, records every attempt ----------
//
// The failure text deliberately carries no candidate path: a refusal that names
// a path can only have got it from `resolve_nvrtc`, which is exactly the
// drv-pf-03/drv-pf-04 clause under test.

#[derive(Default)]
struct FakeNvrtc {
    discovered: Vec<PathBuf>,
    failures: BTreeMap<PathBuf, String>,
    default_failure: Option<String>,
    attempts: RefCell<Vec<PathBuf>>,
}

impl FakeNvrtc {
    fn with_discovered(mut self, paths: Vec<PathBuf>) -> Self {
        self.discovered = paths;
        self
    }

    fn with_failure(mut self, path: PathBuf, text: &str) -> Self {
        self.failures.insert(path, text.to_string());
        self
    }

    fn attempts(&self) -> Vec<PathBuf> {
        self.attempts.borrow().clone()
    }
}

impl NvrtcSources for FakeNvrtc {
    fn discovered(&self) -> Vec<PathBuf> {
        self.discovered.clone()
    }

    fn compile(&self, path: &Path, _source: &str, _arch: &str) -> Result<()> {
        self.attempts.borrow_mut().push(path.to_path_buf());
        // Never a canned Ok: a missing entry is a clearly-labelled error, and the
        // assertions for "must not be called" candidates are on `attempts`.
        if let Some(text) = self.failures.get(path) {
            return Err(Error::Backend(text.clone()));
        }
        if let Some(text) = &self.default_failure {
            return Err(Error::Backend(text.clone()));
        }
        Err(Error::Backend("fake-nvrtc: no canned entry".into()))
    }
}

// ---- helpers -------------------------------------------------------------------

/// Run the preflight and require a refusal, returning its display text.
fn refusal_text(
    sources: &Fake,
    nvrtc: &impl NvrtcSources,
    raw: std::result::Result<String, std::env::VarError>,
    pin: Option<PathBuf>,
) -> String {
    match preflight(sources, nvrtc, raw, pin) {
        Ok(pf) => panic!(
            "preflight returned a success ({pf:?}); a forced-negative must refuse (drv-pf-11)"
        ),
        Err(err) => err.to_string(),
    }
}

fn auto() -> std::result::Result<String, std::env::VarError> {
    Err(std::env::VarError::NotPresent)
}

// ---- drv-pf-02 s1: required kind is not present --------------------------------

#[test] // spec: drv-pf-02, drv-pf-06, drv-pf-10
fn known_kind_mismatch_refuses_at_driver_identity() {
    // drv-pf-02 s1: Wrong banner for the asserted kind, both directions.
    let proprietary = Fake::default().with_version(PROPRIETARY_BANNER);
    let text = refusal_text(
        &proprietary,
        &FakeNvrtc::default(),
        Ok("nvdriver".into()),
        None,
    );
    assert!(text.contains(STAGE_DRIVER_IDENTITY), "{text}");

    let nvdriver = Fake::default()
        .with_version(NVDRIVER_BANNER)
        .with_module(MODULE_NVDRIVER);
    let text = refusal_text(
        &nvdriver,
        &FakeNvrtc::default(),
        Ok("proprietary".into()),
        None,
    );
    assert!(text.contains(STAGE_DRIVER_IDENTITY), "{text}");
}

// ---- drv-pf-02 s2: marker wins over the shared prefix --------------------------

#[test] // spec: drv-pf-02, drv-pf-06, drv-pf-10
fn both_parts_banner_marker_wins_at_driver_identity() {
    // drv-pf-02 s2: the marker classifies nvdriver, so requiring proprietary
    // mismatches at the driver-identity stage -- the host is not trusted as
    // proprietary.
    let fake = Fake::default().with_version(BOTH_BANNER);
    let text = refusal_text(&fake, &FakeNvrtc::default(), Ok("proprietary".into()), None);
    assert!(text.contains(STAGE_DRIVER_IDENTITY), "{text}");
}

#[test] // spec: drv-pf-02, drv-pf-03, drv-pf-10
fn marker_win_passes_identity_and_names_the_next_stage() {
    // drv-pf-02 s2 + drv-pf-03 s1: the same both-parts banner with a matching
    // assertion moves the refusal to the NEXT stage, which shows the identity
    // stage did not refuse. The pass itself is an inference from a refusal and
    // is not claimed as success evidence from a double (D-REV-2).
    let fake = Fake::default().with_version(BOTH_BANNER);
    let text = refusal_text(&fake, &FakeNvrtc::default(), Ok("nvdriver".into()), None);
    assert!(text.contains(STAGE_NVRTC_GENERATION), "{text}");
    assert!(!text.contains(STAGE_DRIVER_IDENTITY), "{text}");
}

// ---- drv-pf-05 s1: unreadable identity -----------------------------------------

#[test] // spec: drv-pf-05, drv-pf-06, drv-pf-10
fn unreadable_identity_refuses_at_identity() {
    // drv-pf-05 s1: no banner and no modules; a kind is required.
    let fake = Fake::default();
    let text = refusal_text(&fake, &FakeNvrtc::default(), Ok("nvdriver".into()), None);
    assert!(text.contains(STAGE_IDENTITY), "{text}");
}

// ---- non-UTF-8 raw driver value ------------------------------------------------

#[test] // spec: drv-pf-06
fn non_utf8_driver_value_refuses_at_driver_identity() {
    // A non-UTF-8 RUSTILIO_CUDA_DRIVER is a hard error, never a silent Auto.
    let fake = Fake::default().with_version(PROPRIETARY_BANNER);
    let raw = Err(std::env::VarError::NotUnicode(OsString::from("bad")));
    let text = refusal_text(&fake, &FakeNvrtc::default(), raw, None);
    assert!(text.contains(STAGE_DRIVER_IDENTITY), "{text}");
}

// ---- unparseable driver value: the parse-error arm -----------------------------

#[test] // spec: drv-pf-06
fn parse_error_refuses_at_driver_identity() {
    // An unrecognised RUSTILIO_CUDA_DRIVER refuses at the driver-identity stage
    // before the probe or any NVRTC work runs.
    let fake = Fake::default().with_version(PROPRIETARY_BANNER);
    let err = refusal(&fake, &FakeNvrtc::default(), Ok("cuda".into()), None);
    assert!(matches!(&err, Error::Driver(_)), "{err:?}");
    let text = err.to_string();
    assert!(
        text.starts_with(&format!("{STAGE_DRIVER_IDENTITY}: ")),
        "{text}"
    );
}

// ---- drv-pf-03 s1: empty candidate set -----------------------------------------

#[test] // spec: drv-pf-03, drv-pf-04, drv-pf-06, drv-pf-10
fn empty_candidate_set_refuses_at_generation() {
    // drv-pf-03 s1 / drv-pf-04: no pin and no resolvable generation.
    let fake = Fake::default().with_version(PROPRIETARY_BANNER);
    let text = refusal_text(&fake, &FakeNvrtc::default(), auto(), None);
    assert!(text.contains(STAGE_NVRTC_GENERATION), "{text}");
}

// ---- drv-pf-03 s1: every candidate fails ---------------------------------------

#[test] // spec: drv-pf-03, drv-pf-06, drv-pf-10
fn all_candidates_fail_names_every_path_and_blocker() {
    // drv-pf-03 s1: the refusal must name each candidate and its blocker. The
    // double's failure text has no path, so every path below is formatted by
    // `resolve_nvrtc` and this test fails if that formatting is reverted.
    let a = PathBuf::from("/fake/rt/libnvrtc.so.11");
    let b = PathBuf::from("/fake/rt/libnvrtc.so.12");
    let c = PathBuf::from("/fake/rt/libnvrtc.so.13");
    let nvrtc = FakeNvrtc::default()
        .with_discovered(vec![a.clone(), b.clone(), c.clone()])
        .with_failure(a.clone(), "nvrtcCreateProgram symbol missing")
        .with_failure(b.clone(), "unsupported compute_89")
        .with_failure(c.clone(), "nvrtcCompileProgram failed: source error");

    let fake = Fake::default().with_version(PROPRIETARY_BANNER);
    let text = refusal_text(&fake, &nvrtc, auto(), None);
    assert!(text.contains(STAGE_NVRTC_GENERATION), "{text}");
    for path in [&a, &b, &c] {
        let shown = path.to_str().expect("ascii test path");
        assert!(text.contains(shown), "missing {shown} in {text}");
    }
    for blocker in [
        "nvrtcCreateProgram symbol missing",
        "unsupported compute_89",
        "nvrtcCompileProgram failed: source error",
    ] {
        assert!(text.contains(blocker), "missing {blocker} in {text}");
    }
}

// ---- drv-pf-04 s1 + drv-pf-09 s2: failing pin is first-only --------------------

#[test] // spec: drv-pf-04, drv-pf-06, drv-pf-09, drv-pf-10
fn failing_pin_refuses_at_pin_without_advancing() {
    // drv-pf-04 s1 / drv-pf-09 s2: a failing pin never advances to a discovered
    // candidate, even when one is present. The attempt log proves it. The
    // double's text carries no path, so the pin path comes from `resolve_nvrtc`.
    let pin = PathBuf::from("/fake/pin/libnvrtc.so");
    let other = PathBuf::from("/fake/rt/libnvrtc.so.12");
    let nvrtc = FakeNvrtc::default()
        .with_discovered(vec![other.clone()])
        .with_failure(pin.clone(), "pin compile rejected")
        .with_failure(other.clone(), "would compile if advanced");

    let fake = Fake::default().with_version(PROPRIETARY_BANNER);
    let err = refusal(&fake, &nvrtc, auto(), Some(pin.clone()));
    let text = err.to_string();
    assert!(text.starts_with(&format!("{STAGE_NVRTC_PIN}: ")), "{text}");
    let shown = pin.to_str().unwrap();
    assert!(text.contains(shown), "{text}");
    assert_eq!(nvrtc.attempts(), vec![pin], "the pin is first-only");
}

// ---- drv-pf-04: the pin refusal names the pin from the seam --------------------

#[test] // spec: drv-pf-04, drv-pf-06, drv-pf-10
fn pin_path_in_refusal_is_named_from_the_seam() {
    // drv-pf-04: the refusal names the pin path even when the seam error
    // carries no path of its own, and stays a Backend refusal for a foreign
    // variant (ShapeNvrtc).
    let pin = PathBuf::from("/fake/pin/libnvrtc.so");
    let fake = Fake::default().with_version(PROPRIETARY_BANNER);
    let err = refusal(&fake, &ShapeNvrtc, auto(), Some(pin.clone()));
    assert!(matches!(&err, Error::Backend(_)), "{err:?}");
    let text = err.to_string();
    assert!(text.starts_with(&format!("{STAGE_NVRTC_PIN}: ")), "{text}");
    assert!(text.contains(pin.to_str().unwrap()), "{text}");
}

// ---- drv-pf-09 s1: stale pin ---------------------------------------------------

#[test] // spec: drv-pf-04, drv-pf-06, drv-pf-09, drv-pf-10
fn stale_pin_refuses_at_pin() {
    // drv-pf-09 s1: the pinned path no longer names a loadable component.
    let pin = PathBuf::from("/fake/stale/libnvrtc.so");
    let nvrtc = FakeNvrtc::default().with_failure(
        pin.clone(),
        "dlopen: cannot open shared object file: no longer loadable",
    );
    let fake = Fake::default().with_version(PROPRIETARY_BANNER);
    let text = refusal_text(&fake, &nvrtc, auto(), Some(pin));
    assert!(text.contains(STAGE_NVRTC_PIN), "{text}");
    assert!(text.contains("dlopen"), "{text}");
}

// ---- drv-pf-07: refusals carry no parity line ----------------------------------

#[test] // spec: drv-pf-07
fn refusals_carry_no_parity_line() {
    // drv-pf-07 (API half): a refusal's Display never embeds the stdout parity
    // line. The process half (tests/preflight_bin_test.rs) observes the
    // stdout/stderr of the built binary, which is the only place it can appear.
    let nvrtc_empty = FakeNvrtc::default();
    let all_fail =
        FakeNvrtc::default().with_discovered(vec![PathBuf::from("/fake/rt/libnvrtc.so.12")]);
    let pin = PathBuf::from("/fake/pin/libnvrtc.so");
    let pin_fail = FakeNvrtc::default().with_failure(pin.clone(), "pin rejected");

    let proprietary = Fake::default().with_version(PROPRIETARY_BANNER);
    let unreadable = Fake::default();

    let texts = [
        refusal_text(&proprietary, &nvrtc_empty, Ok("nvdriver".into()), None),
        refusal_text(&unreadable, &nvrtc_empty, Ok("nvdriver".into()), None),
        refusal_text(&proprietary, &nvrtc_empty, auto(), None),
        refusal_text(&proprietary, &all_fail, auto(), None),
        refusal_text(&proprietary, &pin_fail, auto(), Some(pin)),
    ];
    for text in texts {
        assert!(
            !text.contains("CUDA parity PASS"),
            "parity line leaked: {text}"
        );
        assert!(text.contains("preflight/"), "{text}");
    }
}

// ---- drv-pf-11: a refusal is an error, never a substitute ----------------------

#[test] // spec: drv-pf-11
fn refusals_are_errors_never_a_substitute() {
    // drv-pf-11 (API half): every refusal is `Err`, never `Ok` and never any CPU
    // substitute value. The process half is main.rs's existing `Err -> ExitCode::
    // FAILURE` (src/main.rs:437-440); no CPU backend is selected for a CUDA
    // request that refused.
    let proprietary = Fake::default().with_version(PROPRIETARY_BANNER);
    let identity = refusal(
        &proprietary,
        &FakeNvrtc::default(),
        Ok("nvdriver".into()),
        None,
    );
    assert!(matches!(&identity, Error::Driver(_)), "{identity:?}");

    let generation = refusal(&proprietary, &FakeNvrtc::default(), auto(), None);
    assert!(matches!(&generation, Error::Backend(_)), "{generation:?}");

    let pin = PathBuf::from("/fake/pin/libnvrtc.so");
    let pin_nvrtc = FakeNvrtc::default().with_failure(pin.clone(), "pin rejected");
    let pin_err = refusal(&proprietary, &pin_nvrtc, auto(), Some(pin));
    assert!(matches!(&pin_err, Error::Backend(_)), "{pin_err:?}");
}

fn refusal(
    sources: &Fake,
    nvrtc: &impl NvrtcSources,
    raw: std::result::Result<String, std::env::VarError>,
    pin: Option<PathBuf>,
) -> Error {
    match preflight(sources, nvrtc, raw, pin) {
        Ok(pf) => panic!("a refusal path returned Ok ({pf:?}) (drv-pf-11)"),
        Err(err) => err,
    }
}

// ---- drv-pf-08: forced refusal without dispatch --------------------------------

#[test] // spec: drv-pf-06, drv-pf-08, drv-pf-10
fn failing_doubles_refuse_without_dispatch() {
    // drv-pf-08: use the failing doubles and assert the stage-named refusal. This
    // suite runs with no CUDA library and no device -- the doubles are the only
    // I/O seam, so no context, stream, module load, launch or transfer can occur.
    // The static half (preflight.rs imports no cudarc::driver / CudaContext /
    // load_module) is verified by review.
    let fake = Fake::default().with_version(PROPRIETARY_BANNER);
    let text = refusal_text(&fake, &FakeNvrtc::default(), Ok("nvdriver".into()), None);
    assert!(text.contains(STAGE_DRIVER_IDENTITY), "{text}");
}

// ---- error-boundary doubles: the seam may return any Error variant -------------

struct ShapeNvrtc;

impl NvrtcSources for ShapeNvrtc {
    fn discovered(&self) -> Vec<PathBuf> {
        Vec::new()
    }

    fn compile(&self, _path: &Path, _source: &str, _arch: &str) -> Result<()> {
        // An error-boundary double: a variant the production impl never returns.
        Err(Error::Shape("forced error-boundary shape"))
    }
}

/// Returns `Error::Driver`, the variant the old `staged()` preserved at NVRTC
/// stages. Both NVRTC stages must still yield a stage-prefixed `Error::Backend`.
struct DriverNvrtc;

impl NvrtcSources for DriverNvrtc {
    fn discovered(&self) -> Vec<PathBuf> {
        // Non-empty so the generation stage reaches `compile()`.
        vec![PathBuf::from("/fake/rt/libnvrtc.so.12")]
    }

    fn compile(&self, _path: &Path, _source: &str, _arch: &str) -> Result<()> {
        Err(Error::Driver("forced driver-variant boundary".into()))
    }
}

#[test] // spec: drv-pf-06, drv-pf-10
fn seam_error_outside_driver_backend_is_still_stage_prefixed() {
    // drv-pf-06: `NvrtcSources` is a public seam, so a `Shape` from `compile()`
    // must still carry the pin stage and be a refusal, never leak verbatim.
    let fake = Fake::default().with_version(PROPRIETARY_BANNER);
    let pin = PathBuf::from("/fake/pin/libnvrtc.so");
    match preflight(&fake, &ShapeNvrtc, auto(), Some(pin)) {
        Ok(pf) => panic!("a Shape boundary must refuse ({pf:?})"),
        Err(err) => {
            assert!(matches!(err, Error::Backend(_)), "{err:?}");
            assert!(err.to_string().starts_with(STAGE_NVRTC_PIN), "{err}");
        }
    }
}

#[test] // spec: drv-pf-06, drv-pf-10
fn driver_variant_from_the_seam_is_forced_to_backend_at_both_nvrtc_stages() {
    // drv-pf-06: a seam returning `Error::Driver` must not preserve the Driver
    // family at an NVRTC stage. This pins the `staged_backend` force at both
    // stages, which the old `staged()` composition would fail for Driver.
    let fake = Fake::default().with_version(PROPRIETARY_BANNER);
    let pin = PathBuf::from("/fake/pin/libnvrtc.so");
    let pin_err = refusal(&fake, &DriverNvrtc, auto(), Some(pin.clone()));
    // `Backend` is asserted by variant, so the seam's `Driver` did not survive.
    assert!(matches!(&pin_err, Error::Backend(_)), "{pin_err:?}");
    let pin_text = pin_err.to_string();
    assert!(
        pin_text.starts_with(&format!("{STAGE_NVRTC_PIN}: ")),
        "{pin_text}"
    );
    assert!(pin_text.contains(pin.to_str().unwrap()), "{pin_text}");

    let generation = refusal(&fake, &DriverNvrtc, auto(), None);
    assert!(matches!(&generation, Error::Backend(_)), "{generation:?}");
    let generation_text = generation.to_string();
    assert!(
        generation_text.starts_with(&format!("{STAGE_NVRTC_GENERATION}: ")),
        "{generation_text}"
    );
}
