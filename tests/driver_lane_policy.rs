// spec: drv-lane-02, drv-lane-04, drv-lane-06
//! Policy tests for the alternate-driver lane.
//!
//! These are the enforcement the pattern scanner cannot provide: the scanner
//! walks only source extensions, so it never reads `.sh` or `.yml`. See
//! `docs/research/alternate-driver-support/05-spec-guardrails-aiggp.md` Sec.5.3.

use std::fs;
use std::path::{Path, PathBuf};

/// Driver install/load steps that must never appear in this repository's CI
/// scripts or workflows. A lane runs only on a pre-provisioned host.
const PROHIBITED: &[&str] = &[
    "nvidia-installer",
    "modprobe nvidia",
    "modprobe nvdriver",
    "rmmod nvidia",
    "insmod",
    "validate_all.sh",
    "dkms install",
    "dkms add",
    "apt install nvidia",
    "apt-get install nvidia",
    "pacman -s nvidia",
];

/// Case-insensitive substring check; returns the matched needle. Space/tab
/// runs are collapsed first so `"modprobe  nvidia"` cannot evade the needle.
fn violation(text: &str) -> Option<&'static str> {
    let lower = text.to_ascii_lowercase();
    let normalized = lower
        .split(|c: char| c == ' ' || c == '\t')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    PROHIBITED
        .iter()
        .copied()
        .find(|needle| normalized.contains(needle))
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, out);
        } else {
            out.push(path);
        }
    }
}

#[test]
fn detector_catches_a_synthetic_violation() {
    assert_eq!(violation("sudo modprobe nvidia"), Some("modprobe nvidia"));
    assert_eq!(violation("rmmod nvidia"), Some("rmmod nvidia"));
    assert_eq!(violation("nvidia-smi"), None);
    assert_eq!(violation("echo driver"), None);
}

#[test]
fn workflows_and_scripts_never_install_or_load_a_driver() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    collect(&root.join(".github/workflows"), &mut files);
    collect(&root.join("scripts"), &mut files);

    assert!(
        files.len() >= 20,
        "expected to scan the workflow and script tree, found {} file(s)",
        files.len()
    );
    for file in &files {
        let text = fs::read_to_string(file).unwrap_or_default();
        if let Some(needle) = violation(&text) {
            panic!(
                "{} contains a prohibited driver step: {needle:?}",
                file.display()
            );
        }
    }
}

#[test]
fn the_driver_install_prevention_rule_is_present() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(".guardrails/prevention-rules/pattern-rules.json");
    let text = fs::read_to_string(&path).expect("guardrails overlay rules file is missing");
    for id in [
        "PREVENT-DRV-001",
        "PREVENT-DRV-002",
        "PREVENT-DRV-003",
        "PREVENT-DRV-004",
    ] {
        assert!(text.contains(id), "overlay rule {id} is missing");
    }
}

// The research series quotes unsupported claims as examples ("hardware-verified // guardrails-allow PREVENT-DRV-002: fixture list of phrases the check rejects, not a claim
// on V100" is a sample of what not to write), so this check deliberately reads
// only the top-level documents a reader treats as present-tense claims. On a
// main-based tree `docs/ci.md` is absent and is skipped.
#[test]
fn top_level_docs_do_not_claim_unverified_driver_support() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let files = ["README.md", "docs/architecture.md", "docs/ci.md"];
    let mut scanned = 0;
    for rel in files {
        // docs/ci.md lives on the CI wiring branch, not on a main-based tree.
        let Ok(text) = fs::read_to_string(root.join(rel)) else {
            continue;
        };
        scanned += 1;
        for (line_no, line) in text.lines().enumerate() {
            let lower = line.to_ascii_lowercase();
            for phrase in [
                "fully supported", // guardrails-allow PREVENT-DRV-002: fixture list of phrases the check rejects, not a claim
                "hardware-verified", // guardrails-allow PREVENT-DRV-002: fixture list of phrases the check rejects, not a claim
                "driver-verified", // guardrails-allow PREVENT-DRV-002: fixture list of phrases the check rejects, not a claim
                "verified support", // guardrails-allow PREVENT-DRV-002: fixture list of phrases the check rejects, not a claim
                "production-ready on", // guardrails-allow PREVENT-DRV-002: fixture list of phrases the check rejects, not a claim
            ] {
                let qualified = lower.contains("not_run")
                    || lower.contains("pending")
                    || lower.contains("unverified")
                    || lower.contains("not yet");
                if lower.contains(phrase) && !qualified {
                    panic!("{rel}:{} has an unqualified claim: {phrase:?}", line_no + 1);
                }
            }
        }
    }
    assert!(scanned > 0, "the docs claim check evaluated no files");
}
