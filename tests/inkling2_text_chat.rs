// completion audit wiring (2027-01-01): requirements this file proves.
// spec: inkling2-text-chat-prompt-01, inkling2-text-chat-prompt-02, inkling2-text-chat-prompt-03
//   inkling2-text-chat-prompt-01 - named effort and text history render to the pinned bytes and ids
//   inkling2-text-chat-prompt-02 - the named effort and generation boundary render exactly
//   inkling2-text-chat-prompt-03 - literal segments stay separate from structural controls

#![cfg(all(feature = "gguf", feature = "inkling2-tokenizer"))]

use rustilio_engine::{
    Token,
    inkling2_text_chat::{NamedEffort, TextMessage, TextRole, encode_text_chat, render_text_chat},
    inkling2_tokenizer::Inkling2Tokenizer,
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{fs, path::PathBuf};

const ORACLE_SHA: &str = "dd938e1822a1dbf13e2df79f17f1efd92662454fadae56386b344d29fcb0a6ed";
const TEMPLATE_SHA: &str = "53a9035f3255945704b5857657cfb00c1165090c0641c4f782a0cbf268cc16dc";
const PREFIX_SHA: &str = "4aa211d1af0c29821511836e8216a6a73389276971bb4ce9dde361d11c856bad";
const FIRST_CONTROL: Token = 199_998;

#[derive(Deserialize)]
struct Fixture {
    template: String,
    prefix: String,
    strata: String,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    messages: Vec<Message>,
    effort: Option<String>,
    rendered: String,
    ids: Vec<Token>,
    literal: bool,
    strata_rendered_after_marker_removal: Option<String>,
}

#[derive(Deserialize)]
struct Message {
    role: String,
    content: String,
}

#[test]
#[ignore = "requires the exact packed prefix and independently rendered text-chat evidence"]
fn actual_text_chat_matches_independent_bytes_and_ids_and_protects_literal_segments() {
    let tokenizer_path = PathBuf::from(
        std::env::var_os("RUSTILIO_INK2_TEXT_CHAT_TOKENIZER").expect("tokenizer artifact path"),
    );
    let oracle_path = PathBuf::from(
        std::env::var_os("RUSTILIO_INK2_TEXT_CHAT_ORACLE").expect("text-chat oracle path"),
    );
    let tokenizer = Inkling2Tokenizer::load(&tokenizer_path).unwrap();
    let bytes = fs::read(&oracle_path).unwrap();
    assert_eq!(format!("{:x}", Sha256::digest(&bytes)), ORACLE_SHA);
    let fixture: Fixture = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(fixture.template, TEMPLATE_SHA);
    assert_eq!(fixture.prefix, PREFIX_SHA);
    assert_eq!(fixture.strata, "91eb3c22e7e3986030e2304a5d6c77d7672c3494");
    assert_eq!(fixture.cases.len(), 159);
    assert_eq!(fixture.cases.iter().filter(|c| c.literal).count(), 61);
    assert_eq!(
        fixture.cases.iter().map(|c| c.ids.len()).sum::<usize>(),
        23_766
    );
    assert_eq!(
        fixture
            .cases
            .iter()
            .filter(|c| c.strata_rendered_after_marker_removal.is_some())
            .count(),
        2,
    );
    for (i, case) in fixture.cases.into_iter().enumerate() {
        let role = |name| match name {
            "system" => TextRole::System,
            "user" => TextRole::User,
            "assistant" => TextRole::Assistant,
            _ => panic!("unsupported oracle input role"),
        };
        let messages: Vec<_> = case
            .messages
            .iter()
            .map(|m| TextMessage {
                role: role(m.role.as_str()),
                content: &m.content,
            })
            .collect();
        let effort = match case.effort.as_deref() {
            None => NamedEffort::default(),
            Some("none") => NamedEffort::None,
            Some("minimal") => NamedEffort::Minimal,
            Some("low") => NamedEffort::Low,
            Some("medium") => NamedEffort::Medium,
            Some("high") => NamedEffort::High,
            Some("xhigh") => NamedEffort::XHigh,
            Some("max") => NamedEffort::Max,
            other => panic!("unexpected oracle effort {other:?}"),
        };
        let output = encode_text_chat(&tokenizer, &messages, effort).unwrap();
        assert_eq!(output.rendered, case.rendered, "rendered bytes, case {i}");
        assert_eq!(
            render_text_chat(&messages, effort),
            output.rendered,
            "text-only surface, case {i}"
        );
        assert_eq!(output.ids, case.ids, "prompt IDs, case {i}");
        assert_eq!(
            tokenizer.decode_bytes(&output.ids).unwrap(),
            case.rendered.as_bytes(),
            "ID bytes, case {i}"
        );
        let framed_ids = tokenizer.encode_controls(&output.rendered).unwrap();
        if case.literal {
            // The ordinary compilation path kept the body's marker spellings as text.
            assert_ne!(framed_ids, output.ids, "literal case {i}");
            let controls = |ids: &[Token]| ids.iter().filter(|&&x| x >= FIRST_CONTROL).count();
            assert!(
                controls(&framed_ids) > controls(&output.ids),
                "literal controls, case {i}"
            );
        } else {
            assert_eq!(framed_ids, output.ids, "usual framed IDs, case {i}");
            if let Some(stripped) = case.strata_rendered_after_marker_removal {
                // This is a RUSTILIO preservation invariant, not a parity case:
                // the marker bytes are kept as ordinary IDs, without adding frames.
                assert_ne!(output.rendered, stripped, "private marker bytes, case {i}");
                let strata_ids = tokenizer.encode_controls(&stripped).unwrap();
                let frames = |ids: &[Token]| {
                    ids.iter()
                        .copied()
                        .filter(|&x| x >= FIRST_CONTROL)
                        .collect::<Vec<_>>()
                };
                assert_ne!(output.ids, strata_ids, "ordinary marker IDs, case {i}");
                assert_eq!(
                    frames(&output.ids),
                    frames(&strata_ids),
                    "private marker framing, case {i}"
                );
            }
        }
    }
}
