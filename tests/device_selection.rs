// spec: product-accelerator-06, minicpm5-packed-moe-03, product-efficiency-16
//! The device index of the two reference-served models, at the CLI.
//!
//! These are selection checks, not device rows: no artifact of either model is
//! held by the CPU gate, so every request below stops at a named refusal. What
//! they pin is the contract a device row rests on — the index is accepted and
//! parsed, a refused selection is named rather than served from the host, and a
//! run with no index keeps the reference listener reachable.
//!
//! The listeners live behind `local-chat-api`; a default build answers every
//! serve command with the feature refusal instead, which is a different test.
#![cfg(feature = "local-chat-api")]
use std::path::Path;
use std::process::{Command, Output};

fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rustilio-engine"))
        .args(args)
        .output()
        .expect("the engine binary runs")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// Both served commands advertise the ordinal they now accept.
#[test]
fn the_usage_names_the_device_index_of_both_reference_models() {
    // `--help` is the documented way to print the usage block; it exits zero and
    // writes to stdout, so the text is read from there.
    let out = cli(&["--help"]);
    assert!(out.status.success());
    let usage = text(&out.stdout);
    for line in [
        "serve-qwen36 <complete-gguf> <tokenizer.json> [port] [context] [device-index]",
        "serve-minicpm5 <publisher-gguf> <tokenizer.json> [port] [context] [max-new] [device-index]",
    ] {
        assert!(usage.contains(line), "{line} missing from {usage}");
    }
}

/// A device index that is not an ordinal is refused by name, before any
/// listener binds — for each model's own command.
#[test]
fn a_malformed_device_index_is_refused_by_name() {
    let dir = tempfile::tempdir().expect("scratch");
    let pack = dir.path().join("absent.gguf");
    let tokenizer = dir.path().join("absent.tokenizer.json");
    for (command, args) in [
        (
            "serve-qwen36",
            vec!["serve-qwen36", path(&pack), path(&tokenizer), "0", "16"],
        ),
        (
            "serve-minicpm5",
            vec![
                "serve-minicpm5",
                path(&pack),
                path(&tokenizer),
                "0",
                "16",
                "8",
            ],
        ),
    ] {
        let mut argv = args;
        argv.push("zero");
        let out = cli(&argv);
        assert!(!out.status.success(), "{command} accepted a bad index");
        let stderr = text(&out.stderr);
        assert!(
            stderr.contains("device must be a non-negative integer"),
            "{command}: {stderr}"
        );
        assert!(
            !text(&out.stdout).contains("ready"),
            "{command} bound anyway"
        );
    }
}

/// A device index never produces a ready reference listener: the run either
/// names the arm it could not reach or stops at the artifact gate, and on no
/// path does it announce readiness from the host.
#[test]
fn a_requested_device_never_becomes_a_ready_reference_listener() {
    let dir = tempfile::tempdir().expect("scratch");
    let pack = dir.path().join("absent.gguf");
    let tokenizer = dir.path().join("absent.tokenizer.json");
    for (command, args) in [
        (
            "serve-qwen36",
            vec![
                "serve-qwen36",
                path(&pack),
                path(&tokenizer),
                "0",
                "16",
                "0",
            ],
        ),
        (
            "serve-minicpm5",
            vec![
                "serve-minicpm5",
                path(&pack),
                path(&tokenizer),
                "0",
                "16",
                "8",
                "0",
            ],
        ),
    ] {
        let out = cli(&args);
        assert!(!out.status.success(), "{command} served a device request");
        assert!(
            !text(&out.stdout).contains("ready"),
            "{command} announced readiness for a refused device run"
        );
        let stderr = text(&out.stderr);
        if command == "serve-minicpm5" && cfg!(feature = "cuda") {
            // This build carries a real MiniCPM5 device arm: the index selects
            // it and the run stops at the identity gate, which is the arm
            // working rather than a refusal.
            assert!(stderr.contains("MiniCPM5 graph"), "{command}: {stderr}");
        } else {
            assert!(stderr.contains("device 0 refused"), "{command}: {stderr}");
        }
    }
}

/// The reference listener stays selectable: no index means no device refusal,
/// so the command reaches its artifact gate and says why it stopped there.
#[test]
fn a_run_without_a_device_index_reaches_the_artifact_gate() {
    let dir = tempfile::tempdir().expect("scratch");
    let out = cli(&[
        "serve-minicpm5",
        path(&dir.path().join("absent.gguf")),
        path(&dir.path().join("absent.tokenizer.json")),
        "0",
        "16",
        "8",
    ]);
    assert!(!out.status.success());
    let stderr = text(&out.stderr);
    assert!(!stderr.contains("device"), "{stderr}");
    assert!(!text(&out.stdout).contains("ready"));
}

fn path(value: &Path) -> &str {
    value.to_str().expect("a scratch path is utf-8")
}
