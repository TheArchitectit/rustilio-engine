use std::process::{Command, Output};

fn invoke(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rustilio-engine"))
        .args(args)
        .output()
        .unwrap()
}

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
// spec: drv-sel-03
fn cuda_is_explicitly_unavailable_in_cpu_only_build() {
    let out = invoke(&["check-cuda"]);
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("built without CUDA"));
}

#[cfg(not(all(feature = "strata-native-index", feature = "inkling2-tokenizer")))]
#[test]
fn native_text_requires_both_features() {
    for command in ["native-text", "native-text-stream"] {
        let out = invoke(&[
            command,
            "unused.strata",
            "unused.json",
            "!",
            "2",
            "3",
            "12582912",
        ]);
        assert!(!out.status.success());
        assert!(out.stdout.is_empty());
        assert!(
            String::from_utf8_lossy(&out.stderr)
                .contains("--features strata-native-index,inkling2-tokenizer")
        );
    }
}

#[cfg(all(feature = "strata-native-index", feature = "inkling2-tokenizer"))]
#[test]
fn native_text_rejects_bounds_before_touching_inputs() {
    for (prompt, new, context, cap, message) in [
        ("!", "-1", "3", "12582912", "max-new must be"),
        ("!", "2", "0", "12582912", "context must be"),
        ("!", "2", "4294967296", "12582912", "context must be"),
        ("!", "2", "3", "-1", "kv-payload-bytes must be"),
        (
            "",
            "2",
            "3",
            "12582912",
            "native text prompt must be nonempty",
        ),
    ] {
        for command in ["native-text", "native-text-stream"] {
            let out = invoke(&[
                command,
                "unused.strata",
                "unused.json",
                prompt,
                new,
                context,
                cap,
            ]);
            assert!(!out.status.success());
            assert!(out.stdout.is_empty());
            assert!(String::from_utf8_lossy(&out.stderr).contains(message));
        }
    }
}

#[cfg(all(feature = "strata-native-index", feature = "inkling2-tokenizer"))]
#[test]
#[ignore = "requires the pinned SQ10 file carrier and pinned raw tokenizer"]
fn native_text_file_cli_matches_pinned_raw_prompt() {
    let pack = std::env::var("INKLING_NATIVE_CLI_PACK").unwrap();
    let tokenizer = std::env::var("INKLING_NATIVE_RAW_TOKENIZER").unwrap();
    let out = invoke(&["native-text", &pack, &tokenizer, "!", "2", "3", "12582912"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(out.stdout, b"pip install\n");
    assert_eq!(out.stderr, b"backend=cpu tokens=2 stop=TokenLimit\n");
}

#[cfg(all(feature = "strata-native-index", feature = "inkling2-tokenizer"))]
#[test]
#[ignore = "requires the pinned SQ10 file carrier and pinned raw tokenizer"]
fn native_text_stream_file_cli_matches_pinned_raw_prompt() {
    let pack = std::env::var("INKLING_NATIVE_CLI_PACK").unwrap();
    let tokenizer = std::env::var("INKLING_NATIVE_RAW_TOKENIZER").unwrap();
    let out = invoke(&[
        "native-text-stream",
        &pack,
        &tokenizer,
        "!",
        "2",
        "3",
        "12582912",
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(out.stdout, b"pip install\n");
    assert_eq!(out.stderr, b"backend=cpu tokens=2 stop=TokenLimit\n");
}
