// completion audit wiring (2027-01-01): requirements this file proves.
// spec: inkling2-text-output-dialect-01, inkling2-text-output-dialect-02
//   inkling2-text-output-dialect-01 - token-aware text and reasoning match the independent per-token view
//   inkling2-text-output-dialect-02 - stop and failure boundaries keep the safety invariants

#![cfg(all(feature = "gguf", feature = "inkling2-tokenizer"))]

use rustilio_engine::{
    Token,
    inkling2_text_output::{TextDelta, TextLane, TextOutput},
    inkling2_tokenizer::{Inkling2Tokenizer, VOCAB_SIZE},
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, path::PathBuf};

const ORACLE_SHA: &str = "6527146f71705dca338c6059443186220ed56acc1e88f73321dee1249d25293e";
const PREFIX_SHA: &str = "4aa211d1af0c29821511836e8216a6a73389276971bb4ce9dde361d11c856bad";

#[derive(Deserialize)]
struct Fixture {
    prefix: String,
    strata: String,
    controls: Vec<Token>,
    cases: Vec<Case>,
    invariants: Invariants,
}

#[derive(Deserialize)]
struct Case {
    name: String,
    ids: Vec<Token>,
    steps: Vec<Step>,
    stopped: Option<Token>,
    finish: Vec<(String, String)>,
}

#[derive(Deserialize)]
struct Step {
    chunks: Vec<(String, String)>,
    reasoning: bool,
}

#[derive(Deserialize)]
struct Invariants {
    ordinary_ascii: Vec<Token>,
    prefix_byte: Token,
    continuation_bytes: Vec<Token>,
    ordinary_ws: Vec<Token>,
    surrogate_prefix: Vec<Token>,
    marker_ids: BTreeMap<String, Token>,
}

fn expected(chunks: Vec<(String, String)>) -> Vec<TextDelta> {
    chunks
        .into_iter()
        .map(|(lane, text)| TextDelta {
            lane: match lane.as_str() {
                "content" => TextLane::Content,
                "reasoning" => TextLane::Reasoning,
                _ => panic!("unexpected oracle lane {lane}"),
            },
            text,
        })
        .collect()
}

fn artifacts() -> (Inkling2Tokenizer, Fixture) {
    let tokenizer = PathBuf::from(
        std::env::var_os("RUSTILIO_INK2_TEXT_OUTPUT_TOKENIZER").expect("tokenizer artifact path"),
    );
    let oracle = PathBuf::from(
        std::env::var_os("RUSTILIO_INK2_TEXT_OUTPUT_ORACLE").expect("text-output oracle path"),
    );
    let bytes = fs::read(&oracle).unwrap();
    assert_eq!(format!("{:x}", Sha256::digest(&bytes)), ORACLE_SHA);
    let fixture: Fixture = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(fixture.prefix, PREFIX_SHA);
    assert_eq!(fixture.strata, "91eb3c22e7e3986030e2304a5d6c77d7672c3494");
    assert_eq!(
        fixture.controls,
        [
            199_999, 200_001, 200_004, 200_006, 200_008, 200_010, 200_022, 200_024, 200_049,
            200_057
        ]
    );
    assert_eq!(fixture.cases.len(), 277);
    assert_eq!(
        fixture.cases.iter().map(|c| c.ids.len()).sum::<usize>(),
        11_850
    );
    (Inkling2Tokenizer::load(&tokenizer).unwrap(), fixture)
}

#[test]
#[ignore = "requires the exact packed tokenizer and independent Strata output fixture"]
fn actual_ids_match_independent_per_token_reasoning_content_and_stops() {
    let (tokenizer, fixture) = artifacts();
    for Case {
        name,
        ids,
        steps,
        stopped,
        finish,
    } in fixture.cases
    {
        assert_eq!(ids.len(), steps.len(), "{name}");
        let mut stream = TextOutput::new(&tokenizer);
        for (position, (id, step)) in ids.into_iter().zip(steps).enumerate() {
            assert_eq!(
                stream.push(id).unwrap(),
                expected(step.chunks),
                "{name} at {position}, id {id}"
            );
            assert_eq!(
                stream.reasoning_now(),
                step.reasoning,
                "{name} reasoning boundary at {position}"
            );
        }
        assert_eq!(stream.stop_id(), stopped, "{name}");
        assert_eq!(stream.is_closed(), stopped.is_some(), "{name}");
        assert_eq!(stream.finish(), expected(finish), "{name} finish events");
        assert!(stream.is_closed() && !stream.reasoning_now());
        assert!(stream.finish().is_empty());
    }
}

#[test]
#[ignore = "requires the exact pinned IDs; these are RUSTILIO-only invariants"]
fn exact_ids_keep_boundary_safety_invariants_separate_from_parity() {
    let (tokenizer, fixture) = artifacts();
    let i = fixture.invariants;
    let controls = i.marker_ids;
    let think = controls["CONTENT_THINK"];
    let content = controls["CONTENT_TEXT"];
    let end = controls["END_MSG"];
    let assert_delta = |lane, text: &str| {
        vec![TextDelta {
            lane,
            text: text.to_owned(),
        }]
    };

    let mut stream = TextOutput::new(&tokenizer);
    assert!(stream.push(think).unwrap().is_empty());
    assert!(stream.push(i.prefix_byte).unwrap().is_empty());
    assert!(stream.push(VOCAB_SIZE).is_err());
    assert!(stream.push(u32::MAX).is_err());
    assert!(stream.reasoning_now() && !stream.is_closed());
    assert!(stream.push(i.continuation_bytes[0]).unwrap().is_empty());
    assert_eq!(
        stream.push(i.continuation_bytes[1]).unwrap(),
        assert_delta(TextLane::Reasoning, "€")
    );
    assert!(stream.push(i.prefix_byte).unwrap().is_empty());
    assert_eq!(
        stream.push(content).unwrap(),
        assert_delta(TextLane::Reasoning, "\u{fffd}")
    );
    assert!(!stream.reasoning_now());
    let ds: Vec<_> = i
        .ordinary_ascii
        .iter()
        .flat_map(|&id| stream.push(id).unwrap())
        .collect();
    assert!(ds.iter().all(|d| d.lane == TextLane::Content));
    assert_eq!(
        ds.iter().map(|d| d.text.as_str()).collect::<String>(),
        "answer"
    );
    assert!(stream.finish().is_empty());
    assert!(stream.push(i.ordinary_ascii[0]).is_err());

    let model = controls["MSG_MODEL"];
    let mut stream = TextOutput::new(&tokenizer);
    assert!(stream.push(i.prefix_byte).unwrap().is_empty());
    assert_eq!(
        stream.push(think).unwrap(),
        assert_delta(TextLane::Content, "\u{fffd}")
    );
    assert!(stream.reasoning_now());
    assert!(stream.push(end).unwrap().is_empty());
    assert!(stream.push(i.prefix_byte).unwrap().is_empty());
    assert_eq!(
        stream.push(model).unwrap(),
        assert_delta(TextLane::Reasoning, "<|end_message|>\u{fffd}")
    );
    assert!(!stream.reasoning_now());
    assert!(stream.push(i.ordinary_ascii[0]).unwrap().is_empty());
    assert!(stream.push(i.prefix_byte).unwrap().is_empty());
    assert_eq!(
        stream.push(content).unwrap(),
        assert_delta(TextLane::Content, "\u{fffd}")
    );
    assert_eq!(
        stream.push(i.ordinary_ascii[0]).unwrap(),
        assert_delta(TextLane::Content, "answer")
    );

    let mut stream = TextOutput::new(&tokenizer);
    assert!(stream.push(think).unwrap().is_empty());
    for id in i.surrogate_prefix {
        assert!(stream.push(id).unwrap().is_empty());
    }
    assert_eq!(
        stream.push(content).unwrap(),
        assert_delta(TextLane::Reasoning, "\u{fffd}\u{fffd}")
    );
    assert!(!stream.reasoning_now());
    assert_eq!(
        stream.push(i.ordinary_ascii[0]).unwrap(),
        assert_delta(TextLane::Content, "answer")
    );

    for label in ["CONTENT_XML", "CONTENT_TOOL_JSON", "CONTENT_TOOL_TEXT"] {
        for starting in [controls["MSG_MODEL"], think, content] {
            let mut stream = TextOutput::new(&tokenizer);
            stream.push(starting).unwrap();
            assert!(
                stream
                    .push(controls[label])
                    .unwrap_err()
                    .to_string()
                    .contains("tool invocation")
            );
            assert!(stream.is_closed() && !stream.reasoning_now());
            assert!(stream.stop_id().is_none());
            assert!(stream.finish().is_empty());
            assert!(stream.push(i.ordinary_ascii[0]).is_err());
        }
    }

    let mut stream = TextOutput::new(&tokenizer);
    stream.push(think).unwrap();
    stream.push(end).unwrap();
    for _ in 0..256 {
        for &id in &i.ordinary_ws {
            assert!(stream.push(id).unwrap().is_empty());
        }
    }
    assert!(
        stream
            .push(i.ordinary_ws[0])
            .unwrap_err()
            .to_string()
            .contains("lookahead")
    );
    assert!(stream.is_closed() && !stream.reasoning_now());
    assert!(stream.finish().is_empty() && stream.stop_id().is_none());
}
