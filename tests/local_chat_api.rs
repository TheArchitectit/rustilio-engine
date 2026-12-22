#![cfg(feature = "local-chat-api")]
#[path = "support/loopback.rs"]
mod wire;
use rustilio_engine::{
    ModelSession, ModelSpec, PreparedModel, Runtime, Token,
    local_chat_api::{Answer, ChatBackend, Failure, LoopbackChat, MODEL_ID},
    qwen36_chat::ChatMessage,
};
use serde_json::{Value, json};
use std::cell::Cell;
const PATH: &str = "/v1/chat/completions";

struct Fixture {
    calls: Cell<usize>,
}
struct Model {
    context: usize,
}
struct Session;
impl PreparedModel for Model {
    fn spec(&self) -> ModelSpec {
        ModelSpec {
            vocab: 4,
            eos: 3,
            max_context: self.context,
        }
    }
    fn start(&self) -> rustilio_engine::Result<Box<dyn ModelSession + '_>> {
        Ok(Box::new(Session))
    }
}
impl ModelSession for Session {
    fn prefill(&mut self, j: &[Token]) -> rustilio_engine::Result<Vec<f32>> {
        assert_eq!(j, [0, 0]);
        Ok(vec![0., 1., 0., 0.])
    }
    fn decode(&mut self, t: Token) -> rustilio_engine::Result<Vec<f32>> {
        assert_eq!(t, 1);
        Ok(vec![0., 0., 1., 0.])
    }
}
impl ChatBackend for Fixture {
    fn complete(&self, messages: &[ChatMessage<'_>], max_new: usize) -> Result<Answer, Failure> {
        self.calls.set(self.calls.get() + 1);
        let context = match messages {
            [ChatMessage::User("tiny")] => 3,
            [ChatMessage::User("ok")] => 6,
            [ChatMessage::User("too long")] => return Err(Failure::Context),
            [ChatMessage::User("backend fault")] => return Err(Failure::Backend),
            [ChatMessage::User("bad protocol output")] => return Err(Failure::UnsupportedOutput),
            _ => return Err(Failure::Invalid("Unsupported fixture input.")),
        };
        let result =
            Runtime::generate_prepared_with_stops(&Model { context }, &[0, 0], max_new, &[2])
                .unwrap();
        Ok(Answer {
            text: if result.tokens == [1] {
                "Hello".to_string()
            } else {
                panic!("unexpected fixture tokens")
            },
            prompt_tokens: 2,
            completion_tokens: result.tokens.len(),
            stop: result.stop,
        })
    }
}
fn body(text: &str, n: usize) -> Value {
    json!({"model":MODEL_ID,"messages":[{"role":"user","content":text}],"max_completion_tokens":n,"stream":false})
}

#[test]
fn loopback_chat_has_structured_stops_usage_and_errors() {
    let server = LoopbackChat::bind(0).unwrap();
    let fixture = Fixture {
        calls: Cell::new(0),
    };
    let send = |method, path, body: &str, extra| {
        wire::roundtrip(
            &server,
            &fixture,
            wire::request(method, path, server.port(), body, extra),
        )
    };
    let mut ids = Vec::new();
    for (txt, n, finish, header) in [
        ("ok", 1, "length", "token_limit"),
        ("tiny", 8, "length", "context_limit"),
        ("ok", 8, "stop", "eos"),
    ] {
        let (status, headers, got) = send("POST", PATH, &body(txt, n).to_string(), "");
        assert_eq!(status, 200);
        assert!(
            headers
                .to_ascii_lowercase()
                .contains(&format!("x-rustilio-stop-reason: {header}"))
        );
        assert_eq!(got["model"], MODEL_ID);
        assert_eq!(got["object"], "chat.completion");
        let id = got["id"].as_str().unwrap();
        assert!(id.starts_with("chatcmpl-"));
        assert!(!ids.contains(&id.to_string()));
        ids.push(id.to_string());
        assert!(got["created"].as_u64().unwrap() > 0);
        assert_eq!(
            got["choices"],
            json!([{"index":0,"message":{"role":"assistant","content":"Hello"},"finish_reason":finish}])
        );
        assert_eq!(
            got["usage"],
            json!({"prompt_tokens":2,"completion_tokens":1,"total_tokens":3})
        );
    }
    let mut bad = body("ok", 1);
    bad["stream"] = json!(true);
    let mut unknown = body("ok", 1);
    unknown["model"] = json!("other");
    let mut reasoning = body("ok", 1);
    reasoning["chat_template_kwargs"] = json!({"enable_thinking":true});
    let mut tools = body("ok", 1);
    tools["tools"] = json!([]);
    let mut both = body("ok", 1);
    both["max_tokens"] = json!(99);
    for (method, path, req, extra, status, code) in [
        ("GET", PATH, String::new(), "", 405, "method_not_allowed"),
        ("POST", "/v1/responses", String::new(), "", 404, "not_found"),
        ("POST", PATH, "{".into(), "", 400, "invalid_chat_request"),
        (
            "POST",
            PATH,
            tools.to_string(),
            "",
            400,
            "invalid_chat_request",
        ),
        (
            "POST",
            PATH,
            bad.to_string(),
            "",
            400,
            "unsupported_chat_option",
        ),
        (
            "POST",
            PATH,
            reasoning.to_string(),
            "",
            400,
            "unsupported_chat_option",
        ),
        (
            "POST",
            PATH,
            unknown.to_string(),
            "",
            404,
            "model_not_found",
        ),
        (
            "POST",
            PATH,
            both.to_string(),
            "",
            400,
            "invalid_token_budget",
        ),
        (
            "POST",
            PATH,
            body("ok", 1).to_string(),
            "Origin: https://example.invalid\r\n",
            403,
            "local_only",
        ),
        (
            "POST",
            PATH,
            "x".repeat(65537),
            "",
            413,
            "request_too_large",
        ),
    ] {
        let (actual, headers, got) = send(method, path, &req, extra);
        assert_eq!(actual, status, "{got}");
        assert_eq!(got["error"]["code"], code);
        assert!(got.get("choices").is_none());
        assert!(
            !headers
                .to_ascii_lowercase()
                .contains("x-rustilio-stop-reason")
        );
    }
    assert_eq!(fixture.calls.get(), 3);
    for (msg, status, code) in [
        ("too long", 400, "context_length_exceeded"),
        ("backend fault", 503, "inference_failed"),
        ("bad protocol output", 502, "unsupported_model_output"),
    ] {
        let (actual, _, got) = send("POST", PATH, &body(msg, 1).to_string(), "");
        assert_eq!(actual, status);
        assert_eq!(got["error"]["code"], code);
        assert!(got.get("choices").is_none());
    }
    assert_eq!(fixture.calls.get(), 6);
}

#[test]
fn cli_refuses_a_short_packed_file_before_readiness() {
    let dir = tempfile::tempdir().unwrap();
    let bad = dir.path().join("short.gguf");
    std::fs::write(&bad, b"GGUF").unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_rustilio-engine"))
        .arg("serve-qwen36")
        .arg(&bad)
        .arg(dir.path().join("not-read-tokenizer.json"))
        .args(["0", "16"])
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(!String::from_utf8_lossy(&out.stdout).contains("ready"));
    assert!(String::from_utf8_lossy(&out.stderr).contains("exact complete Qwen3.6 GGUF"));
}
