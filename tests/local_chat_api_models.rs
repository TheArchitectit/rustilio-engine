// completion audit wiring (2027-01-01): requirements this file proves.
// spec: qwen36-local-chat-api-04
//   qwen36-local-chat-api-04 - the models route lists the running model without a backend

#![cfg(feature = "local-chat-api")]
#[path = "support/loopback.rs"]
mod wire;
use rustilio_engine::{
    chat_template::ChatMessage,
    local_chat_api::{Answer, ChatBackend, Failure, LoopbackChat, StreamAnswer, StreamFailure},
};
use std::cell::Cell;

/// Any call into the backend is a failure of the listing contract, so every
/// entry point counts and refuses instead of generating.
struct Unopened {
    calls: Cell<usize>,
}

impl Unopened {
    fn touched(&self) -> Failure {
        self.calls.set(self.calls.get() + 1);
        Failure::Backend
    }
}

impl ChatBackend for Unopened {
    fn complete(&self, _messages: &[ChatMessage<'_>], _max_new: usize) -> Result<Answer, Failure> {
        Err(self.touched())
    }
    fn count_prompt(&self, _messages: &[ChatMessage<'_>]) -> Result<usize, Failure> {
        Err(self.touched())
    }
    fn stream(
        &self,
        _messages: &[ChatMessage<'_>],
        _max_new: usize,
        _emit: &mut dyn FnMut(&str) -> std::io::Result<()>,
    ) -> Result<StreamAnswer, StreamFailure> {
        Err(self.touched().into())
    }
}

// spec: qwen36-local-chat-api-04
#[test]
fn models_route_lists_the_running_model_without_a_backend() {
    // A non-default id proves the listing reads the bind name, not MODEL_ID.
    const BOUND: &str = "qwen3.6-35b-listed";
    let server = LoopbackChat::bind_named(0, BOUND).unwrap();
    let backend = Unopened {
        calls: Cell::new(0),
    };
    let send = |method: &str, path: &str, extra: &str| {
        wire::roundtrip(
            &server,
            &backend,
            wire::request(method, path, server.port(), "", extra),
        )
    };

    let (status, _, listed) = send("GET", "/v1/models", "");
    assert_eq!(status, 200);
    assert_eq!(listed["object"], "list");
    let data = listed["data"].as_array().unwrap();
    assert_eq!(data.len(), 1);
    assert_eq!(data[0]["id"], BOUND);
    assert_eq!(data[0]["object"], "model");
    // The listing advertises the served context the budgets close against.
    assert_eq!(data[0]["context_window"], 1024);
    let created = data[0]["created"].as_u64().unwrap();
    assert!(created > 0);

    let (status, _, one) = send("GET", &format!("/v1/models/{BOUND}"), "");
    assert_eq!(status, 200);
    assert_eq!(one["id"], BOUND);
    assert_eq!(one["object"], "model");
    assert_eq!(one["context_window"], 1024);
    assert_eq!(one["created"], created);

    let (status, _, missing) = send("GET", "/v1/models/not-loaded", "");
    assert_eq!(status, 404);
    assert_eq!(missing["error"]["code"], "model_not_found");

    let (status, headers, wrong_method) = send("POST", "/v1/models", "");
    assert_eq!(status, 405);
    assert_eq!(wrong_method["error"]["code"], "method_not_allowed");
    assert!(headers.to_ascii_lowercase().contains("allow: get"));

    let (status, _, browser) = send("GET", "/v1/models", "Origin: https://example.invalid\r\n");
    assert_eq!(status, 403);
    assert_eq!(browser["error"]["code"], "local_only");

    let foreign_host = wire::request("GET", "/v1/models", server.port(), "", "").replace(
        &format!("Host: 127.0.0.1:{}", server.port()),
        "Host: example.invalid",
    );
    let (status, _, remote) = wire::roundtrip(&server, &backend, foreign_host);
    assert_eq!(status, 403);
    assert_eq!(remote["error"]["code"], "local_only");

    assert_eq!(backend.calls.get(), 0);

    // Control: a chat request does reach the backend, so the zero above is a
    // real observation and not a counter that can never move.
    let body = format!(
        "{{\"model\":\"{BOUND}\",\"messages\":[{{\"role\":\"user\",\"content\":\"x\"}}],\"max_tokens\":1}}"
    );
    let _ = wire::roundtrip(
        &server,
        &backend,
        wire::request("POST", "/v1/chat/completions", server.port(), &body, ""),
    );
    assert!(backend.calls.get() >= 1);
}
