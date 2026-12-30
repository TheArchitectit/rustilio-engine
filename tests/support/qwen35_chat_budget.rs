// spec: product-loopback-01, product-loopback-02
use super::wire;

use rustilio_engine::{
    Stop,
    chat_template::ChatMessage,
    local_chat_api::{
        Answer, ChatBackend, Failure, LoopbackChat, MODEL_ID, QWEN35_MODEL_ID, Settings,
    },
};
use serde_json::{Value, json};
use std::cell::Cell;

#[derive(Default)]
struct Capture(Cell<Option<usize>>);
impl ChatBackend for Capture {
    fn complete(&self, _: &[ChatMessage<'_>], max_new: usize) -> Result<Answer, Failure> {
        assert!(self.0.replace(Some(max_new)).is_none());
        Ok(Answer {
            text: "done".into(),
            prompt_tokens: 2,
            completion_tokens: 1,
            stop: Stop::ContextLimit,
            facts: Default::default(),
        })
    }
}

fn exercise(
    server: &LoopbackChat,
    model: &str,
    extra: Value,
    messages: bool,
    expected: Option<usize>,
) {
    let mut input = json!({"model":model,"messages":[{"role":"user","content":"hi"}]});
    input
        .as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    let (path, headers) = if messages {
        ("/v1/messages", "anthropic-version: 2023-06-01\r\n")
    } else {
        ("/v1/chat/completions", "")
    };
    let backend = Capture::default();
    let req = wire::request("POST", path, server.port(), &input.to_string(), headers);
    let (status, headers, body) = wire::roundtrip(server, &backend, req);
    assert_eq!(status, if expected.is_some() { 200 } else { 400 }, "{body}");
    assert_eq!(backend.0.get(), expected);
    if expected.is_some() && !messages {
        assert!(
            headers
                .to_lowercase()
                .contains("x-rustilio-stop-reason: context_limit")
        );
    }
}

#[test]
fn listener_budgets_are_isolated_and_invalid_input_never_reaches_the_backend() {
    for (context, max) in [(0, None), (32769, None), (128, Some(0)), (128, Some(129))] {
        assert!(Settings::new(context, max, None).is_err());
    }
    let large = LoopbackChat::bind_qwen35(0, Settings::new(32768, None, None).unwrap()).unwrap();
    let small = LoopbackChat::bind_qwen35(0, Settings::new(128, Some(64), None).unwrap()).unwrap();
    let cpu = LoopbackChat::bind(0).unwrap();
    for messages in [false, true] {
        exercise(&large, QWEN35_MODEL_ID, json!({}), messages, Some(32768));
        exercise(&small, QWEN35_MODEL_ID, json!({}), messages, Some(64));
        // The CPU listener declares the 1024-token ceiling: with no explicit
        // budget it runs one whole context, and a positive explicit budget
        // below that ceiling is accepted (there is no fixed 96-token cap).
        exercise(&cpu, MODEL_ID, json!({}), messages, Some(1024));
        exercise(&cpu, MODEL_ID, json!({"max_tokens":97}), messages, Some(97));
        // The small listener still accepts a positive budget that fits its
        // 128-token context, below it (65) as well as its 64-token default.
        exercise(
            &small,
            QWEN35_MODEL_ID,
            json!({"max_tokens":65}),
            messages,
            Some(65),
        );
        for (n, want) in [
            (0, None),
            (97, Some(97)),
            (32768, Some(32768)),
            (32769, None),
        ] {
            exercise(
                &large,
                QWEN35_MODEL_ID,
                json!({"max_tokens":n}),
                messages,
                want,
            );
        }
        exercise(&large, QWEN35_MODEL_ID, json!({}), messages, Some(32768));
    }
    // Declared sampling fields are accepted and ignored.
    for ignored in [
        json!({"stop":"END"}),
        json!({"top_p":0.3}),
        json!({"seed":9}),
    ] {
        exercise(&large, QWEN35_MODEL_ID, ignored, false, Some(32768));
    }
    for bad in [
        json!({"max_completion_tokens":98,"max_tokens":97}),
        json!({"tools":"not-an-array"}),
        json!({"messages":[{"role":"user","content":[{"type":"image_url","image_url":{}}]}]}),
    ] {
        exercise(&large, QWEN35_MODEL_ID, bad, false, None);
    }
}
