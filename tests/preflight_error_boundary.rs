//! Error-boundary doubles for the G0 preflight seam (drv-pf-06).
//!
//! `NvrtcSources` is a public seam, so a double may return any `Error` variant.
//! These two tests pin that a foreign variant is still forced to a
//! stage-prefixed `Error::Backend` refusal at both NVRTC stages. The shared
//! doubles and helpers live in `tests/support/preflight_doubles.rs`; the
//! fail-closed driver-identity, generation and pin scenarios stay in
//! `tests/preflight.rs`.

#![cfg(feature = "cuda")]

#[path = "support/preflight_doubles.rs"]
mod doubles;

use doubles::{Fake, PROPRIETARY_BANNER, auto, refusal};
use rustilio_engine::driver::preflight::{
    NvrtcSources, STAGE_NVRTC_GENERATION, STAGE_NVRTC_PIN, preflight,
};
use rustilio_engine::{Error, Result};
use std::path::{Path, PathBuf};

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
