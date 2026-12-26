//! Injected doubles for the G0 preflight integration tests: a map-backed
//! `ProbeSources` and a canned-failure-only `NvrtcSources`.
//!
//! Both doubles answer only from what the test configured: the probe double
//! returns the test's canned lines and nothing live, and the compile double
//! NEVER returns `Ok` — every compile call is an injected failure or a
//! no-canned-entry error (D-REV-2). Kept in a shared module so
//! `tests/preflight.rs` stays inside the size gate after rustfmt's
//! call-wrapping.

// spec: drv-pf-02, drv-pf-03, drv-pf-04, drv-pf-05, drv-pf-06, drv-pf-08, drv-pf-09, drv-pf-10, drv-pf-11, drv-pf-12

use rustilio_engine::Error;
use rustilio_engine::Result;
use rustilio_engine::driver::ProbeSources;
use rustilio_engine::driver::preflight::NvrtcSources;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};

pub const PROC_VERSION: &str = "/proc/driver/nvidia/version";

// ---- ProbeSources double: map-backed, answers only from the test's fixture ----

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
