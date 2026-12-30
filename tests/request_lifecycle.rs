// spec: product-loopback-01
//! One request, one state path, one terminal outcome.
//!
//! Every case here drives the real loopback server with the real wire. The
//! backend faults are injected at the backend seam; the status, stop and
//! terminal outcome are the server's own. A request refused before admission
//! records a rejection; an admitted request records exactly one stopped,
//! failed or disconnected outcome and the next request is unaffected.

#![cfg(feature = "local-chat-api")]

#[path = "support/loopback.rs"]
#[allow(dead_code)]
mod wire;

use rustilio_engine::Stop;
use rustilio_engine::chat_template::ChatMessage;
use rustilio_engine::local_chat_api::{
    Answer, ChatBackend, Failure, LoopbackChat, MODEL_ID, StreamAnswer, StreamFailure, Terminal,
};
use serde_json::json;
use std::cell::{Cell, RefCell};

const PATH: &str = "/v1/chat/completions";

struct Backend {
    /// Holds the stream after its first frame so the client can cancel at a
    /// decode boundary. The receiver is only ever touched by the server
    /// thread that calls the backend.
    gate: RefCell<Option<std::sync::mpsc::Receiver<()>>>,
    emitted: Cell<usize>,
}

impl Backend {
    fn new() -> Self {
        Self {
            gate: RefCell::new(None),
            emitted: Cell::new(0),
        }
    }
    fn gated(gate: std::sync::mpsc::Receiver<()>) -> Self {
        Self {
            gate: RefCell::new(Some(gate)),
            emitted: Cell::new(0),
        }
    }
}

impl ChatBackend for Backend {
    fn complete(&self, messages: &[ChatMessage<'_>], _: usize) -> Result<Answer, Failure> {
        match messages {
            [ChatMessage::User("eos")] => Ok(Answer {
                text: "ok".to_owned(),
                prompt_tokens: 1,
                completion_tokens: 1,
                stop: Stop::Eos,
                facts: Default::default(),
            }),
            [ChatMessage::User("fault")] => Err(Failure::Backend),
            _ => Ok(Answer {
                text: "ok".to_owned(),
                prompt_tokens: 1,
                completion_tokens: 1,
                stop: Stop::TokenLimit,
                facts: Default::default(),
            }),
        }
    }

    fn stream(
        &self,
        messages: &[ChatMessage<'_>],
        _: usize,
        emit: &mut dyn FnMut(&str) -> std::io::Result<()>,
    ) -> Result<StreamAnswer, StreamFailure> {
        assert!(matches!(messages, [ChatMessage::User("ok" | "fault")]));
        if matches!(messages, [ChatMessage::User("fault")]) {
            return Err(Failure::Backend.into());
        }
        emit("a").map_err(StreamFailure::Write)?;
        self.emitted.set(self.emitted.get() + 1);
        if let Some(gate) = self.gate.borrow_mut().take() {
            gate.recv_timeout(std::time::Duration::from_secs(12))
                .expect("client cancel gate");
        }
        emit("b").map_err(StreamFailure::Write)?;
        self.emitted.set(self.emitted.get() + 1);
        Ok(StreamAnswer {
            prompt_tokens: 1,
            completion_tokens: 2,
            stop: Stop::Eos,
            facts: Default::default(),
        })
    }
}

fn body(text: &str, stream: bool) -> String {
    json!({
        "model":MODEL_ID,
        "messages":[{"role":"user","content":text}],
        "max_completion_tokens":8,
        "stream":stream,
    })
    .to_string()
}

/// Serve one request while a wire client sends it and reads the whole answer.
fn served(server: &LoopbackChat, backend: &Backend, request_wire: String) -> Terminal {
    let port = server.port();
    let caller = std::thread::spawn(move || wire::client(port, request_wire));
    let (outcome, terminal) = server.serve_recorded(backend).unwrap();
    caller.join().unwrap();
    let expected_status = match outcome {
        rustilio_engine::local_chat_api::ServeOutcome::Json(status) => status,
        _ => 200,
    };
    assert_eq!(terminal.status(), expected_status);
    terminal
}

fn request(method: &str, path: &str, port: u16, body: String, extra: &str) -> String {
    wire::request(method, path, port, &body, extra)
}

/// Serve one stream request while an SSE client reads every frame to the end.
fn served_stream(server: &LoopbackChat, backend: &Backend, request_wire: String) -> Terminal {
    let port = server.port();
    let client = std::thread::spawn(move || {
        let mut client = wire::SseClient::open(port, request_wire);
        while let Some(event) = client.event() {
            if event == "[DONE]" {
                break;
            }
        }
        client.http_end();
    });
    let (_, terminal) = server.serve_recorded(backend).unwrap();
    client.join().unwrap();
    terminal
}

#[test]
fn every_path_records_exactly_one_terminal_outcome() {
    let server = LoopbackChat::bind(0).unwrap();
    let port = server.port();
    let backend = Backend::new();
    let cases = [("eos", Stop::Eos), ("limit", Stop::TokenLimit)];
    for (text, stop) in cases {
        let terminal = served(
            &server,
            &backend,
            request("POST", PATH, port, body(text, false), ""),
        );
        assert_eq!(terminal, Terminal::Stopped(Some(stop)));
        assert!(terminal.is_success());
    }
    assert_eq!(
        served(
            &server,
            &backend,
            request("POST", PATH, port, body("fault", false), "")
        ),
        Terminal::Failed(503)
    );
    assert_eq!(
        served(
            &server,
            &backend,
            request("POST", PATH, port, "{".to_owned(), "")
        ),
        Terminal::Rejected(400)
    );
    assert_eq!(
        served(
            &server,
            &backend,
            request(
                "POST",
                PATH,
                port,
                body("ok", false).replace(MODEL_ID, "other"),
                ""
            )
        ),
        Terminal::Rejected(404)
    );
    assert_eq!(
        served(
            &server,
            &backend,
            request("GET", PATH, port, String::new(), "")
        ),
        Terminal::Rejected(405)
    );
}

#[test]
fn a_stream_records_its_stop_once_and_a_failure_once() {
    let server = LoopbackChat::bind(0).unwrap();
    let port = server.port();
    let backend = Backend::new();
    assert_eq!(
        served_stream(
            &server,
            &backend,
            request("POST", PATH, port, body("ok", true), "")
        ),
        Terminal::Stopped(Some(Stop::Eos))
    );
    assert_eq!(
        served(
            &server,
            &backend,
            request("POST", PATH, port, body("fault", true), "")
        ),
        Terminal::Failed(503)
    );
}

#[cfg(target_os = "linux")]
#[test]
// Cancellation is exercised at the admission boundary and after the first
// decode frame. Mid-prefill cancellation is not observable through the
// wire: the session API takes the whole prompt in one uninterruptible call.
fn a_cancelled_stream_stops_decode_and_leaves_the_server_reusable() {
    let server = LoopbackChat::bind(0).unwrap();
    let port = server.port();
    let (go, gate) = std::sync::mpsc::channel();
    let backend = Backend::gated(gate);
    let client = std::thread::spawn(move || {
        let mut client =
            wire::SseClient::open(port, request("POST", PATH, port, body("ok", true), ""));
        assert_eq!(client.json()["choices"][0]["delta"]["role"], "assistant");
        assert_eq!(client.json()["choices"][0]["delta"]["content"], "a");
        client.reset();
        go.send(()).unwrap();
    });
    let (outcome, terminal) = server.serve_recorded(&backend).unwrap();
    client.join().unwrap();
    assert_eq!(
        outcome,
        rustilio_engine::local_chat_api::ServeOutcome::StreamDisconnected
    );
    assert_eq!(terminal, Terminal::Disconnected);
    // No frame after the cancel was accepted.
    assert_eq!(backend.emitted.get(), 1);

    let next = Backend::new();
    assert_eq!(
        served(
            &server,
            &next,
            request("POST", PATH, port, body("eos", false), "")
        ),
        Terminal::Stopped(Some(Stop::Eos))
    );
}

#[cfg(target_os = "linux")]
#[test]
fn a_stalled_reader_cannot_grow_the_stream_past_the_cancel() {
    let server = LoopbackChat::bind(0).unwrap();
    let port = server.port();
    let (go, gate) = std::sync::mpsc::channel();
    let backend = Backend::gated(gate);
    let client = std::thread::spawn(move || {
        let mut client =
            wire::SseClient::open(port, request("POST", PATH, port, body("ok", true), ""));
        // Read the role frame, then stall without reading another byte.
        client.json();
        std::thread::sleep(std::time::Duration::from_millis(50));
        client.reset();
        go.send(()).unwrap();
    });
    let (_, terminal) = server.serve_recorded(&backend).unwrap();
    client.join().unwrap();
    assert_eq!(terminal, Terminal::Disconnected);
    // The writer stopped at the first unread frame: the backend produced the
    // one accepted frame and never reached its second. The bound exercised here
    // is the socket plus the per-frame write; the server streams frame-by-frame
    // and keeps no application buffer to grow.
    assert_eq!(backend.emitted.get(), 1);
}
