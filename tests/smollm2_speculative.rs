// completion audit wiring (2027-01-01): requirements this file proves.
// spec: recover-cpu-verification-01, recover-cpu-verification-02, recover-cpu-verification-03
//   recover-cpu-verification-01 - Verifier-confirmed greedy emission
//   recover-cpu-verification-02 - Transactional and per-request-isolated state
//   recover-cpu-verification-03 - Independent exactness gates

#![cfg(feature = "smollm2")]

use rustilio_engine::smollm2::{DraftSource, PromptLookup, SmolLm2};
use rustilio_engine::{Error, Generation, Runtime, Token};
use serde::Deserialize;
use std::{fs, path::Path};

#[derive(Deserialize)]
struct Oracle {
    prompt: String,
    ids: Vec<u32>,
    new: Vec<u32>,
    text: String,
    stop: String,
    limit: usize,
}

/// Propose the next tokens from a fixed plan. Used to drive the verifier with
/// continuations that greedy decoding does confirm, so the full-acceptance path
/// and the absence of rollbacks are both observable.
struct Plan {
    plan: Vec<Token>,
    prompt_len: usize,
}

impl DraftSource for Plan {
    fn propose(&mut self, context: &[Token], limit: usize) -> Vec<Token> {
        let cursor = (context.len() - self.prompt_len).min(self.plan.len());
        self.plan[cursor..].iter().copied().take(limit).collect()
    }
}

/// Propose deliberately wrong or out-of-vocabulary tokens to force a rejection.
struct Fixed(Vec<Token>);

impl DraftSource for Fixed {
    fn propose(&mut self, _: &[Token], limit: usize) -> Vec<Token> {
        self.0.iter().copied().take(limit).collect()
    }
}

fn stop_name(generation: &Generation) -> String {
    format!("{:?}", generation.stop)
}

#[test]
#[ignore = "requires the pinned external checkpoint and locally generated independent oracle"]
fn speculative_decoding_is_output_equivalent_to_greedy_and_the_oracle() {
    let dir = std::env::var_os("RUSTILIO_SMOLLM2_DIR").expect("model directory required");
    let oracle = std::env::var_os("RUSTILIO_SMOLLM2_ORACLE").expect("oracle path required");
    let model = SmolLm2::load(Path::new(&dir)).unwrap();
    let specs: Vec<Oracle> = serde_json::from_slice(&fs::read(oracle).unwrap()).unwrap();
    assert_eq!(specs.len(), 2);

    for spec in &specs {
        let baseline = Runtime::generate_prepared(&model, &spec.ids, spec.limit).unwrap();
        assert_eq!(baseline.tokens, spec.new, "baseline ids");
        assert_eq!(stop_name(&baseline), spec.stop, "baseline stop");
        assert_eq!(model.decode(&baseline.tokens).unwrap(), spec.text);

        let mut lookup = PromptLookup::default();
        let (speculative, stats) = model
            .generate_speculative(&spec.ids, spec.limit, &mut lookup)
            .unwrap();
        eprintln!(
            "speculative oracle prompt {:?}: rounds={} drafted={} accepted={} rejected={} rollbacks={}",
            spec.prompt,
            stats.rounds,
            stats.drafted,
            stats.accepted,
            stats.rejected_rounds,
            stats.rollbacks
        );
        assert_eq!(
            speculative, baseline,
            "speculative output must equal greedy"
        );
        assert_eq!(model.decode(&speculative.tokens).unwrap(), spec.text);
    }

    let prompt = &specs[0];
    let baseline = Runtime::generate_prepared(&model, &prompt.ids, prompt.limit).unwrap();

    // A plan built from the baseline output must survive verification untouched.
    let mut plan = Plan {
        plan: baseline.tokens.clone(),
        prompt_len: prompt.ids.len(),
    };
    let (planned, stats) = model
        .generate_speculative(&prompt.ids, prompt.limit, &mut plan)
        .unwrap();
    eprintln!(
        "speculative confirmed plan: drafted={} accepted={} rejected={} rollbacks={}",
        stats.drafted, stats.accepted, stats.rejected_rounds, stats.rollbacks
    );
    assert_eq!(planned, baseline);
    assert!(stats.accepted > 0, "the confirmed plan must be drafted");
    assert_eq!(
        stats.accepted, stats.drafted,
        "every planned token is confirmed"
    );
    assert_eq!(stats.rejected_rounds, 0);
    assert_eq!(stats.rollbacks, 0);

    // Wrong drafts must be rejected, rolled back, and replaced by the target token.
    let mut wrong = Fixed(vec![0, 0, 0, 0]);
    let (rejected, stats) = model
        .generate_speculative(&prompt.ids, prompt.limit, &mut wrong)
        .unwrap();
    eprintln!(
        "speculative wrong drafts: drafted={} accepted={} rejected={} rollbacks={}",
        stats.drafted, stats.accepted, stats.rejected_rounds, stats.rollbacks
    );
    assert_eq!(rejected, baseline);
    assert!(stats.rejected_rounds > 0);
    assert!(stats.rollbacks > 0);
    assert_eq!(stats.accepted, 0);

    // A draft outside the vocabulary fails closed instead of reaching the model.
    let mut out_of_vocabulary = Fixed(vec![49_152; 4]);
    assert!(matches!(
        model.generate_speculative(&prompt.ids, prompt.limit, &mut out_of_vocabulary),
        Err(Error::Request(_))
    ));

    // Natural prompt lookup on a repeated prompt must propose and keep something.
    let text = "one two three four five one two three four five one two";
    let ids = model.encode(text).unwrap();
    let baseline = Runtime::generate_prepared(&model, &ids, 8).unwrap();
    let mut lookup = PromptLookup::default();
    let (looked_up, stats) = model.generate_speculative(&ids, 8, &mut lookup).unwrap();
    eprintln!(
        "speculative prompt lookup {:?}: drafted={} accepted={} rejected={} rollbacks={}",
        text, stats.drafted, stats.accepted, stats.rejected_rounds, stats.rollbacks
    );
    assert_eq!(looked_up, baseline);
    assert!(
        stats.drafted > 0,
        "prompt lookup must find the repeated phrase"
    );
    assert!(
        stats.accepted > 0,
        "the repeated continuation must be confirmed"
    );
}
