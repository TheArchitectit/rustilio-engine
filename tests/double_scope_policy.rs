// spec: td-02, td-03
//! Policy tests for the test-double scope (D-REV-2).
//!
//! These assert over the tree, in the style of `tests/driver_lane_policy.rs`:
//! a double must sit behind a seam the production type already exposes, and a
//! double TYPE must live under `tests/`, never in `src/`.
//!
//! Limitation: the test-only modules `src/cuda_soname_tests.rs` and
//! `src/nvrtc_compat/pin_policy_tests.rs` carry fake loader/compile FUNCTIONS
//! under `src/`. They are compiled only under `cfg(test)` and are not double
//! TYPES, so they are outside these assertions; moving them under `tests/` is
//! the open part of td-03.

use std::fs;
use std::path::{Path, PathBuf};

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn collect_rs(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if path.is_dir() {
            if matches!(
                name.as_ref(),
                "target" | ".git" | ".devgate" | "node_modules"
            ) {
                continue;
            }
            collect_rs(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

fn tree_files() -> Vec<PathBuf> {
    let mut files = Vec::new();
    collect_rs(root(), &mut files);
    files
}

fn rel(path: &Path) -> String {
    path.strip_prefix(root())
        .unwrap_or(path)
        .to_string_lossy()
        .into_owned()
}

/// A double TYPE: a struct/enum named `Fake*`, `Mock*`, `Stub*` or `Dummy*`.
fn double_types() -> Vec<(String, String)> {
    let mut found = Vec::new();
    for file in tree_files() {
        let text = fs::read_to_string(&file).unwrap_or_default();
        for line in text.lines() {
            let line = line.trim_start();
            for keyword in ["struct ", "enum "] {
                let Some(rest) = line.strip_prefix(keyword) else {
                    continue;
                };
                let name: String = rest
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .collect();
                if ["Fake", "Mock", "Stub", "Dummy"]
                    .iter()
                    .any(|prefix| name.starts_with(prefix))
                {
                    found.push((rel(&file), name));
                }
            }
        }
    }
    found
}

// spec: td-03
#[test]
fn every_double_type_is_defined_under_tests() {
    let doubles = double_types();
    assert!(
        !doubles.is_empty(),
        "the scan found no double type at all; the check would be vacuous"
    );
    for (path, name) in &doubles {
        assert!(
            path.starts_with("tests/"),
            "double type {name} is defined outside tests/: {path}"
        );
    }
    // No shipped source file declares a double type or defaults one in.
    let mut src = Vec::new();
    collect_rs(&root().join("src"), &mut src);
    for file in src {
        let text = fs::read_to_string(&file).unwrap_or_default();
        for needle in ["Fake", "Mock", "Stub", "Dummy"] {
            assert!(
                !text.contains(needle),
                "{} mentions the double marker {needle:?}",
                rel(&file)
            );
        }
    }
    // Fault fixtures live under tests/ too.
    assert!(
        root().join("tests/fixtures").is_dir(),
        "tests/fixtures must hold the fault fixtures"
    );
}

// spec: td-02
#[test]
fn doubles_implement_a_seam_the_production_type_exposes() {
    let probe = fs::read_to_string(root().join("src/driver/probe.rs")).expect("probe.rs");
    let preflight =
        fs::read_to_string(root().join("src/driver/preflight.rs")).expect("preflight.rs");
    // The seams exist in src/ and production implements them for the real
    // sources, so a test double passes through the same type production uses.
    assert!(
        probe.contains("pub trait ProbeSources"),
        "ProbeSources seam"
    );
    assert!(
        probe.contains("impl ProbeSources for SystemSources"),
        "production ProbeSources impl"
    );
    assert!(
        preflight.contains("pub trait NvrtcSources"),
        "NvrtcSources seam"
    );
    assert!(
        preflight.contains("impl NvrtcSources for SystemNvrtcSources"),
        "production NvrtcSources impl"
    );

    let driver_double = fs::read_to_string(root().join("tests/driver.rs")).expect("driver.rs");
    assert!(
        driver_double.contains("impl ProbeSources for Fake"),
        "the probe double must implement the production seam, not a parallel interface"
    );
    let nvrtc_double = fs::read_to_string(root().join("tests/preflight.rs")).expect("preflight.rs");
    for name in ["FakeNvrtc", "ShapeNvrtc", "DriverNvrtc"] {
        assert!(
            nvrtc_double.contains(&format!("impl NvrtcSources for {name}")),
            "{name} must implement NvrtcSources"
        );
    }
}

// spec: td-02
#[test]
fn production_cannot_select_a_double() {
    // No production file names a double marker at all, so no environment
    // variable, feature flag, registry or runtime switch in `src/` can load
    // one: the marker would have to appear in the production source.
    let mut src = Vec::new();
    collect_rs(&root().join("src"), &mut src);
    assert!(src.len() >= 20, "expected to scan the src tree");
    for file in src {
        let rel = rel(&file);
        let text = fs::read_to_string(&file).unwrap_or_default();
        for needle in [
            "impl ProbeSources for Fake",
            "impl NvrtcSources for Fake",
            "include_str!(\"../tests/",
            "include!(\"../tests/",
        ] {
            assert!(
                !text.contains(needle),
                "{rel} can reach a test double: {needle}"
            );
        }
    }
}
