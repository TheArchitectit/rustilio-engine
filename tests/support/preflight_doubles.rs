//! Shared doubles and helpers for the in-process G0 preflight tests.
//!
//! One double set is compiled into more than one test binary
//! (`tests/preflight.rs`, `tests/preflight_error_boundary.rs`); each target
//! uses a subset, so unused items here are expected rather than debt.
#![allow(dead_code)]

use rustilio_engine::driver::ProbeSources;
use rustilio_engine::driver::preflight::{NvrtcSources, preflight};
use rustilio_engine::{Error, Result};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};

pub const PROC_VERSION: &str = "/proc/driver/nvidia/version";
pub const MODULE_NVDRIVER: &str = "/sys/module/nvidia_rs";

pub const NVDRIVER_BANNER: &str = "NVRM version: NVIDIA UNIX Open Kernel Module for x86_64  580.178.04  Release Build  (nvdriver clean-room Rust)";
pub const PROPRIETARY_BANNER: &str =
    "NVRM version: NVIDIA UNIX x86_64 Kernel Module  580.196.11  Sat Nov 14 01:55:18 UTC 2026";
// Carries BOTH the shared prefix and the nvdriver marker; the marker must win.
pub const BOTH_BANNER: &str =
    "NVRM version: NVIDIA UNIX Open Kernel Module  580.178.04 (nvdriver clean-room Rust)";

// ---- ProbeSources double: map-backed, injects failures only --------------------

#[derive(Default)]
pub struct Fake {
    files: BTreeMap<&'static str, &'static str>,
    present: BTreeSet<&'static str>,
}

impl Fake {
    pub fn with_version(mut self, line: &'static str) -> Self {
        self.files.insert(PROC_VERSION, line);
        self
    }

    pub fn with_module(mut self, path: &'static str) -> Self {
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
pub struct FakeNvrtc {
    discovered: Vec<PathBuf>,
    failures: BTreeMap<PathBuf, String>,
    default_failure: Option<String>,
    attempts: RefCell<Vec<PathBuf>>,
}

impl FakeNvrtc {
    pub fn with_discovered(mut self, paths: Vec<PathBuf>) -> Self {
        self.discovered = paths;
        self
    }

    pub fn with_failure(mut self, path: PathBuf, text: &str) -> Self {
        self.failures.insert(path, text.to_string());
        self
    }

    pub fn attempts(&self) -> Vec<PathBuf> {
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
pub fn refusal_text(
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

pub fn auto() -> std::result::Result<String, std::env::VarError> {
    Err(std::env::VarError::NotPresent)
}

pub fn refusal(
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
