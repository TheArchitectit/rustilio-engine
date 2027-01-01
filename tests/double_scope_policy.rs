// completion audit wiring (2027-01-01): requirements this file proves.
// spec: td-01, td-02, td-03, product-evidence-14
//   td-01 - doubles inject failures only
//   td-02 - doubles implement a seam the production type exposes
//   td-03 - every double type is defined under tests
//   product-evidence-14 - legacy suites route success through real models

// spec: td-01, td-02, td-03
//! Policy tests for the test-double scope (D-REV-2).
//!
//! These assert over the tree, in the style of `tests/driver_lane_policy.rs`:
//! a double must sit behind a seam the production type already exposes, and a
//! double TYPE must live under `tests/`, never in `src/`.
//!
//! `doubles_inject_failures_only` covers the td-01 usage rule with a static
//! scan: a seam whose success value is a bare `Ok(())` must not receive one
//! from a double, and a test may not unwrap a successful `preflight`/
//! `resolve_from` through a non-real source. The scan cannot see a success
//! expressed indirectly (an injected value instead of a `Result`), so it is an
//! anti-pattern check, not a semantic proof.
//!
//! Limitation: the test-only modules `src/cuda_soname_tests.rs` and
//! `src/nvrtc_compat/pin_policy_tests.rs` carry fake loader/compile FUNCTIONS
//! under `src/`. They are compiled only under `cfg(test)` and are not double
//! TYPES, so they are outside the td-02/td-03 assertions; moving them under
//! `tests/` is the open part of td-03. `cuda_soname_tests.rs` also keeps an
//! accepting loader to prove successful aliasing, which is a success double
//! named in the td-03 caveat; it cannot move to a real library offline.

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

/// The body of every line-starting `impl <seam> for ... { ... }` block.
///
/// Line-starting so a quoted `"impl NvrtcSources for Fake"` inside an
/// assertion is not mistaken for an impl.
fn impl_blocks(text: &str, seam: &str) -> Vec<String> {
    let needle = format!("impl {seam} for ");
    let mut bodies = Vec::new();
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        if line.trim_start().starts_with(&needle) {
            let block = &text[offset..];
            if let Some(open) = block.find('{') {
                let mut depth = 0usize;
                let mut end = None;
                for (index, ch) in block[open..].char_indices() {
                    match ch {
                        '{' => depth += 1,
                        '}' => {
                            depth -= 1;
                            if depth == 0 {
                                end = Some(open + index);
                                break;
                            }
                        }
                        _ => {}
                    }
                }
                if let Some(end) = end {
                    bodies.push(block[..=end].to_string());
                }
            }
        }
        offset += line.len();
    }
    bodies
}

// spec: td-01
#[test]
fn doubles_inject_failures_only() {
    // 1. `NvrtcSources::compile` returns `Result<()>`: `Ok(())` is a compiled
    //    candidate, a success a double may not supply. No impl in the tree
    //    (production or double) carries that literal.
    let mut impls = 0;
    for file in tree_files() {
        let text = fs::read_to_string(&file).unwrap_or_default();
        for body in impl_blocks(&text, "NvrtcSources") {
            impls += 1;
            assert!(
                !body.contains("Ok(())"),
                "{}: an NvrtcSources impl returns a compiled Ok(())",
                rel(&file)
            );
        }
    }
    assert!(
        impls >= 4,
        "expected SystemNvrtcSources plus the preflight doubles, found {impls} impl(s)"
    );

    // 2. A test may not unwrap/expect a successful preflight or resolve through
    //    a non-real source. `SystemSources`/`SystemNvrtcSources` are the only
    //    allowed success seams; the previous line is read with the current one
    //    so a wrapped `.expect(` is still attributed to its call.
    let mut real_successes = 0;
    for file in tree_files() {
        let rel = rel(&file);
        if !rel.starts_with("tests/") || !rel.ends_with(".rs") {
            continue;
        }
        let text = fs::read_to_string(&file).unwrap_or_default();
        let lines: Vec<&str> = text.lines().collect();
        for (index, line) in lines.iter().enumerate() {
            let asserts_success = line.contains(".unwrap()")
                || line.contains(".expect(")
                || line.contains(".is_ok()");
            if !asserts_success {
                continue;
            }
            let previous = if index > 0 { lines[index - 1] } else { "" };
            let context = format!("{previous} {line}");
            if !(context.contains("preflight(") || context.contains("resolve_from(")) {
                continue;
            }
            real_successes += 1;
            assert!(
                context.contains("SystemSources") || context.contains("SystemNvrtcSources"),
                "{rel}:{} asserts a seam success through a non-real source: {line}",
                index + 1
            );
        }
    }
    assert!(
        real_successes > 0,
        "the real-source success scan found no case; it would be vacuous"
    );

    // 3. The NVRTC ordering tests inject failures only: no compiled PTX and no
    //    accepting device closure (td-01, nvrtc-sel-01).
    let pin = fs::read_to_string(root().join("src/nvrtc_compat/pin_policy_tests.rs"))
        .expect("pin_policy_tests.rs");
    assert!(
        !pin.contains("fake_compiled"),
        "a fake compiled-PTX helper returned"
    );
    assert!(
        !pin.contains("Ok("),
        "a success-yielding double returned in pin_policy_tests"
    );
}

// spec: td-01, td-05
#[test]
fn legacy_suites_route_success_through_real_models() {
    // The legacy inkling2/qwen36 suites used fabricated collaborators to
    // assert success. Their passing paths now come from the shipped
    // deterministic models and pure seams; only refusal/error fixtures remain.
    let runtime = fs::read_to_string(root().join("tests/runtime.rs")).expect("runtime.rs");
    assert!(
        runtime.contains("greedy_id(&[-0.0, 0.0, -0.0], 3)"),
        "the tie rule must be proven on the real greedy seam"
    );
    assert!(
        !runtime.contains("logits: vec![-0.0, 0.0, -0.0]"),
        "a model must not fabricate a passing tie"
    );
    assert!(
        !runtime.contains("struct Fixed"),
        "the fabricated fixed-logit model returned"
    );

    let sessions = fs::read_to_string(root().join("tests/sessions.rs")).expect("sessions.rs");
    assert!(
        sessions.contains("self.inner.prefill(prompt)")
            && sessions.contains("self.inner.decode(token)"),
        "the session recorder must delegate its scores to a real model"
    );
    assert!(
        !sessions.contains("Ok(vec![0., 1., 0., 0.])"),
        "a session double returned fabricated logits"
    );

    let chat =
        fs::read_to_string(root().join("tests/local_chat_api.rs")).expect("local_chat_api.rs");
    for real in [
        "ToyModel::Contextual",
        "ToyModel::Tiny",
        "ToyModel::Residual",
    ] {
        assert!(
            chat.contains(real),
            "chat success must come from the library model {real}"
        );
    }
    for gone in [
        "impl PreparedModel for Model",
        "impl ModelSession for Session",
        "impl ModelSession for LiveSession",
    ] {
        assert!(
            !chat.contains(gone),
            "a fabricated model/session double returned: {gone}"
        );
    }

    let head =
        fs::read_to_string(root().join("src/inkling2/output_head.rs")).expect("output_head.rs");
    assert!(
        head.contains("let mut fixture = vec![0.0_f32; 200_058]"),
        "the tile coverage must read an input fixture, not build a passing result"
    );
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
    for (path, name) in [
        ("tests/support/preflight_doubles.rs", "FakeNvrtc"),
        ("tests/preflight_error_boundary.rs", "ShapeNvrtc"),
        ("tests/preflight_error_boundary.rs", "DriverNvrtc"),
    ] {
        let text = fs::read_to_string(root().join(path)).expect(path);
        assert!(
            text.contains(&format!("impl NvrtcSources for {name}")),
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
