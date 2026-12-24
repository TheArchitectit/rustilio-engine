// spec: drv-lane-01, drv-lane-02
//! Policy gate for `.github/workflows/cuda-nvdriver.yml`.
//!
//! `tests/nvdriver_lane_preflight.rs` proves the preflight *script* fails
//! closed. This file proves the workflow cannot quietly stop calling it, cannot
//! become advisory, and cannot grow a timer. Those are properties of a YAML
//! file, so they are read as text: the repository has no YAML crate in
//! `[dev-dependencies]`, and adding one to police a single file would be a
//! dependency for a lint. `scripts/lint-workflows.py` remains the parser-level
//! lint (lane labels, action pins, trigger allowlist); this is the local,
//! dependency-free half that a `cargo test` run enforces.
//!
//! The reader below is deliberately narrow: it understands the block form
//! `on:` + two-space keys that every workflow in this repository uses, and it
//! fails closed (an empty key list) on anything else, including the inline
//! `on: [push]` form. `the_trigger_reader_detects_a_timer` proves the reader is
//! not vacuous, so a green result here means the file was read.

use std::fs;
use std::path::Path;

fn workflow() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(".github/workflows/cuda-nvdriver.yml");
    fs::read_to_string(&path).unwrap_or_else(|err| panic!("{} is missing: {err}", path.display()))
}

/// Full-line comments dropped. The workflow's header legitimately says "do not
/// add a timer", and a policy test that could not tell prose from a trigger
/// would be checking the caption, not the document.
fn code_lines(text: &str) -> Vec<&str> {
    text.lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect()
}

/// The keys of the `on:` block, in file order. Empty when the file does not use
/// the block form, which makes every caller fail closed.
fn trigger_keys(text: &str) -> Vec<String> {
    let mut keys = Vec::new();
    let mut inside = false;
    for line in code_lines(text) {
        let trimmed = line.trim_end();
        if !inside {
            if trimmed == "on:" {
                inside = true;
            }
            continue;
        }
        let body = trimmed.trim_start();
        if body.is_empty() {
            continue;
        }
        let indent = trimmed.len() - body.len();
        if indent == 0 {
            break;
        }
        if indent == 2 {
            let key = body.split(':').next().unwrap_or("").trim();
            if !key.is_empty() {
                keys.push(key.to_string());
            }
        }
    }
    keys
}

/// One `- name:` step, from its list item to the line before the next one.
fn step_block(text: &str, needle: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let starts: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, line)| line.trim_start().starts_with("- "))
        .map(|(index, _)| index)
        .collect();
    for (position, start) in starts.iter().enumerate() {
        let end = starts.get(position + 1).copied().unwrap_or(lines.len());
        let block = lines[*start..end].join("\n");
        if block.contains(needle) {
            return block;
        }
    }
    panic!("no step mentions {needle:?}; the workflow shape changed");
}

#[test]
fn the_trigger_reader_detects_a_timer() {
    // Non-vacuity: the reader must see a timer when one is present, and must see
    // exactly one trigger in a manual-only file.
    assert_eq!(
        trigger_keys("on:\n  workflow_dispatch: {}\n\npermissions:\n  contents: read\n"),
        vec!["workflow_dispatch".to_string()]
    );
    assert_eq!(
        trigger_keys(
            "on:\n  workflow_dispatch: {}\n  schedule:\n    - cron: '0 3 * * *'\n\njobs:\n"
        ),
        vec!["workflow_dispatch".to_string(), "schedule".to_string()]
    );
    assert_eq!(
        trigger_keys("on:\n  pull_request:\n    branches: [main]\n"),
        vec!["pull_request".to_string()]
    );
    // The inline form is not read, so callers fail closed on it.
    assert!(trigger_keys("on: [push]\n").is_empty());
}

#[test]
fn the_lane_is_manual_dispatch_only() {
    let text = workflow();
    let keys = trigger_keys(&text);
    assert_eq!(
        keys.len(),
        1,
        "the device lane must carry exactly one trigger, found {keys:?}"
    );
    assert_eq!(
        keys[0], "workflow_dispatch",
        "the device lane is manual-only; {:?} is refused",
        keys[0]
    );

    for line in code_lines(&text) {
        let body = line.trim();
        for forbidden in [
            "schedule:",
            "cron:",
            "pull_request:",
            "pull_request_target:",
            "push:",
        ] {
            assert!(
                !body.starts_with(forbidden),
                "the device lane must not grow a {forbidden} trigger: {body}"
            );
        }
    }
}

#[test]
fn the_lane_calls_the_read_only_preflight_and_does_not_duplicate_it() {
    let text = workflow();
    let block = step_block(&text, "preflight.sh");
    assert!(
        block.contains("ops/ci/nvdriver-lane/preflight.sh"),
        "the lane must call the repository preflight script:\n{block}"
    );
    assert!(
        block.contains("--expect-pin"),
        "the preflight must be given the pinned driver version:\n{block}"
    );
    assert!(
        block.contains("set -euo pipefail"),
        "the preflight step must fail on error:\n{block}"
    );

    // The fixture relaxations are test-only. A lane that passes them would read
    // a prepared tree instead of the host, which is the failure this exists for.
    for flag in ["--root", "--node-mode", "--dmesg-file"] {
        assert!(
            !text.contains(flag),
            "the device lane must not pass the fixture flag {flag}"
        );
    }

    // Single source of truth: the checks live in the script now.
    for duplicate in ["lsmod", "initstate", "/proc/driver/nvidia/version"] {
        assert!(
            !text.contains(duplicate),
            "the lane keeps a second copy of a preflight check: {duplicate}"
        );
    }
}

#[test]
fn the_lane_asserts_it_cannot_change_the_driver() {
    let text = workflow();
    let block = step_block(&text, "Assert the lane cannot change the driver");
    for assertion in ["id -u", "/lib/modules", "command -v dkms"] {
        assert!(
            block.contains(assertion),
            "the no-driver-change step lost its {assertion} assertion:\n{block}"
        );
    }
    assert!(
        block.contains("::error::"),
        "the no-driver-change step must report a refused host:\n{block}"
    );
}

#[test]
fn no_step_is_advisory() {
    let text = workflow();
    assert!(
        !text.contains("continue-on-error"),
        "a device-lane step must never be advisory; promotion is an owner decision"
    );
    // The parity gate keeps its "no retry" shape: it captures the pipeline
    // status and tests it, rather than letting a failure scroll past.
    let gate = step_block(&text, "CUDA parity (the gate; no retry)");
    assert!(
        gate.contains("PIPESTATUS") && gate.contains("test \"$rc\" -eq 0"),
        "the parity gate must test the exit status itself:\n{gate}"
    );
}

#[test]
fn the_preflight_runs_before_any_device_step() {
    let text = workflow();
    let preflight = text
        .find("ops/ci/nvdriver-lane/preflight.sh")
        .expect("the preflight script is not called");
    for later in ["nvidia-smi -L", "compile-ptx", "check-cuda"] {
        let position = text
            .find(later)
            .unwrap_or_else(|| panic!("the lane never runs {later}"));
        assert!(
            preflight < position,
            "{later} appears before the host preflight; the lane must assert the host first"
        );
    }
}

#[test]
fn the_device_ordinal_input_is_validated() {
    let text = workflow();
    assert!(
        text.contains("device:"),
        "the lane takes the device ordinal as a dispatch input"
    );
    assert!(
        text.contains("*[!0-9]*"),
        "the ordinal input must be validated as an integer before it reaches a command"
    );
    assert!(
        text.contains("check-cuda \"${{ inputs.device }}\""),
        "the parity gate must test the requested ordinal, not a hardcoded one"
    );
}
