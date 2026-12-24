use std::process::{Command, Output};

fn invoke(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rustilio-engine"))
        .args(args)
        .output()
        .unwrap()
}

// spec: session-resident-activations-03
#[test]
fn cpu_cli_runs_all_models() {
    for (fixture, expected) in [
        ("bigram", "[1, 2]"),
        ("residual", "[2, 1]"),
        ("contextual", "[1]"),
    ] {
        let out = invoke(&["run", "cpu", fixture]);
        assert!(out.status.success());
        assert_eq!(
            String::from_utf8_lossy(&out.stdout).trim_end(),
            format!("backend=cpu model={fixture} tokens={expected} stop=Eos")
        );
    }
}

#[test]
fn malformed_cli_request_fails_without_running_inference() {
    let out = invoke(&["run", "cpu", "bigram", "0"]);
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("device index applies only to CUDA"));
}

#[cfg(not(feature = "cuda"))]
#[test]
fn cuda_is_explicitly_unavailable_in_cpu_only_build() {
    let out = invoke(&["check-cuda"]);
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("built without CUDA"));
}
