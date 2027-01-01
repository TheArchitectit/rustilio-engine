// completion audit wiring (2027-01-01): requirements this file proves.
// spec: smollm2-cpu-01, smollm2-cpu-02
//   smollm2-cpu-01 - Verified CPU checkpoint
//   smollm2-cpu-02 - Isolated decode in the shared runtime

#![cfg(feature = "smollm2")]

use rustilio_engine::{Error, PreparedModel, Runtime, Stop, check_parity, smollm2::SmolLm2};
use serde::Deserialize;
use std::{fs, path::Path, process::Command};

#[test]
fn missing_checkpoint_fails_without_generation() {
    let args = [
        "text",
        "cpu",
        "does-not-exist-rustilio-smollm2",
        "Prompt",
        "1",
    ];
    let output = Command::new(env!("CARGO_BIN_EXE_rustilio-engine"))
        .args(args)
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("SmolLM2 config.json")
    );
}

#[derive(Deserialize)]
struct Oracle {
    prompt: String,
    ids: Vec<u32>,
    new: Vec<u32>,
    logits: Vec<Vec<f32>>,
    text: String,
    stop: String,
    limit: usize,
}

#[test]
#[ignore = "requires the pinned external checkpoint and locally generated independent oracle"]
fn true_checkpoint_same_runtime_full_vocab_and_isolation() {
    let dir = std::env::var_os("RUSTILIO_SMOLLM2_DIR").expect("model directory required");
    let oracle = std::env::var_os("RUSTILIO_SMOLLM2_ORACLE").expect("oracle path required");
    let model = SmolLm2::load(Path::new(&dir)).unwrap();
    let specs: Vec<Oracle> = serde_json::from_slice(&fs::read(oracle).unwrap()).unwrap();
    assert_eq!(specs.len(), 2);
    assert_eq!(model.spec().max_context, 1024);
    assert!(matches!(
        Runtime::generate_prepared(&model, &[], 1),
        Err(Error::Request(_))
    ));
    assert!(matches!(
        Runtime::generate_prepared(&model, &vec![42; 1025], 1),
        Err(Error::Request(_))
    ));
    assert!(matches!(
        Runtime::generate_prepared(&model, &[49152], 1),
        Err(Error::Request(_))
    ));
    assert_eq!(
        Runtime::generate_prepared(&model, &vec![42; 1024], 1)
            .unwrap()
            .stop,
        Stop::ContextLimit
    );
    let mut sessions: Vec<_> = specs.iter().map(|_| model.start().unwrap()).collect();
    assert!(matches!(sessions[0].decode(42), Err(Error::Request(_))));
    for step in 0..3 {
        for (i, (session, spec)) in sessions.iter_mut().zip(&specs).enumerate() {
            assert_eq!(spec.logits.len(), 3);
            let actual = if step == 0 {
                assert_eq!(model.encode(&spec.prompt).unwrap(), spec.ids);
                session.prefill(&spec.ids).unwrap()
            } else {
                session.decode(spec.new[step - 1]).unwrap()
            };
            assert_eq!(actual.len(), 49152);
            let delta = check_parity(&spec.logits[step], &actual, 1e-3, 1e-4).unwrap();
            eprintln!("CPU full vocabulary: prompt {i}, step {step}, max_abs_delta={delta:.8e}");
        }
    }
    assert!(matches!(
        sessions[0].prefill(&specs[0].ids),
        Err(Error::Request(_))
    ));
    for spec in &specs {
        let (text, generated) = model.complete(&spec.prompt, spec.limit).unwrap();
        assert_eq!(generated.tokens, spec.new);
        assert_eq!(format!("{:?}", generated.stop), spec.stop);
        assert_eq!(text, spec.text);
    }
}
