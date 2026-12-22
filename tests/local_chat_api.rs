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
fn unsupported_stream_options_and_http_version_are_rejected_before_inference() {
    let server = LoopbackChat::bind(0).unwrap();
    let fixture = Fixture {
        calls: Cell::new(0),
    };
    let port = server.port();
    let mut input = body("ok", 1);
    input["stream_options"] = json!({"include_usage":true});
    let (status, _, data) = wire::roundtrip(
        &server,
        &fixture,
        wire::request("POST", PATH, port, &input.to_string(), ""),
    );
    assert_eq!(status, 400);
    assert_eq!(data["error"]["code"], "unsupported_chat_option");
    input["stream"] = json!(true);
    let old = wire::request("POST", PATH, port, &input.to_string(), "")
        .replacen("HTTP/1.1", "HTTP/1.0", 1);
    let (status, _, data) = wire::roundtrip(&server, &fixture, old);
    assert_eq!(status, 400);
    assert_eq!(data["error"]["code"], "unsupported_stream_http_version");
    input["stream_options"]["unsupported"] = json!(true);
    let (status, _, data) = wire::roundtrip(
        &server,
        &fixture,
        wire::request("POST", PATH, port, &input.to_string(), ""),
    );
    assert_eq!(status, 400);
    assert_eq!(data["error"]["code"], "invalid_chat_request");
    assert_eq!(fixture.calls.get(), 0);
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

#[derive(Clone, Copy)]
enum Mode {
    Normal,
    ImmediateEos,
    Short,
    PrefillFault,
    DecodeFault,
    Reset,
}
struct Live {
    mode: Mode,
    gate: Option<std::sync::mpsc::Receiver<()>>,
    decoded: Cell<usize>,
    emitted: Cell<usize>,
}
struct LiveSession<'a>(&'a Live);
impl PreparedModel for Live {
    fn spec(&self) -> ModelSpec {
        ModelSpec {
            vocab: 4,
            eos: 3,
            max_context: if matches!(self.mode, Mode::Short) {
                3
            } else {
                7
            },
        }
    }
    fn start(&self) -> rustilio_engine::Result<Box<dyn ModelSession + '_>> {
        Ok(Box::new(LiveSession(self)))
    }
}
impl ModelSession for LiveSession<'_> {
    fn prefill(&mut self, prompt: &[Token]) -> rustilio_engine::Result<Vec<f32>> {
        assert_eq!(prompt, [0, 0]);
        if matches!(self.0.mode, Mode::PrefillFault) {
            return Err(rustilio_engine::Error::InvalidLogits);
        }
        if matches!(self.0.mode, Mode::ImmediateEos) {
            return Ok(vec![0., 0., 0., 1.]);
        }
        Ok(vec![0., 1., 0., 0.])
    }
    fn decode(&mut self, token: Token) -> rustilio_engine::Result<Vec<f32>> {
        let pos = self.0.decoded.get();
        self.0.decoded.set(pos + 1);
        if pos == 0 {
            assert_eq!(token, 1);
            if let Some(gate) = &self.0.gate {
                gate.recv_timeout(std::time::Duration::from_secs(12))
                    .expect("client first-content gate");
            }
            if matches!(self.0.mode, Mode::DecodeFault) {
                return Err(rustilio_engine::Error::InvalidLogits);
            }
            return Ok(vec![0., 0., 1., 0.]);
        }
        assert_eq!(token, 2);
        assert!(
            !matches!(self.0.mode, Mode::Reset),
            "no further decode after observed reset"
        );
        Ok(vec![0., 0., 0., 1.])
    }
}
impl ChatBackend for Live {
    fn complete(&self, _: &[ChatMessage<'_>], _: usize) -> Result<Answer, Failure> {
        Err(Failure::Backend)
    }
    fn stream(
        &self,
        messages: &[ChatMessage<'_>],
        max_new: usize,
        emit: &mut dyn FnMut(&str) -> std::io::Result<()>,
    ) -> Result<
        rustilio_engine::local_chat_api::StreamAnswer,
        rustilio_engine::local_chat_api::StreamFailure,
    > {
        use rustilio_engine::local_chat_api::{StreamAnswer, StreamFailure};
        assert!(matches!(messages, [ChatMessage::User("ok")]));
        let generation =
            Runtime::generate_prepared_observed(self, &[0, 0], max_new, &[], |token| {
                emit(match token {
                    1 => "Hello",
                    2 => "!",
                    _ => unreachable!(),
                })
                .map_err(StreamFailure::Write)?;
                self.emitted.set(self.emitted.get() + 1);
                Ok::<_, StreamFailure>(())
            })?;
        Ok(StreamAnswer {
            prompt_tokens: 2,
            completion_tokens: generation.tokens.len(),
            stop: generation.stop,
        })
    }
}

fn stream_request(port: u16, n: usize, split: bool) -> String {
    let mut input = body("ok", n);
    input["stream"] = json!(true);
    if split {
        input["stream_options"] = json!({"include_usage":true});
    }
    wire::request("POST", PATH, port, &input.to_string(), "")
}

#[test]
fn text_frames_arrive_live_and_finish_with_exact_usage() {
    use rustilio_engine::{Stop, local_chat_api::ServeOutcome};
    for (mode, n, split, stop, finish, count) in [
        (Mode::Normal, 9, true, Stop::Eos, "stop", 2),
        (Mode::Normal, 2, false, Stop::TokenLimit, "length", 2),
        (Mode::Short, 9, false, Stop::ContextLimit, "length", 1),
        (Mode::ImmediateEos, 9, false, Stop::Eos, "stop", 0),
    ] {
        let server = LoopbackChat::bind(0).unwrap();
        let (advance, gate) = std::sync::mpsc::channel();
        let backend = Live {
            mode,
            gate: Some(gate),
            decoded: Cell::new(0),
            emitted: Cell::new(0),
        };
        let port = server.port();
        let client = std::thread::spawn(move || {
            let mut client = wire::SseClient::open(port, stream_request(port, n, split));
            assert!(client.headers.contains("Cache-Control: no-store"));
            let role = client.json();
            let check = |frame: &Value| {
                for k in ["id", "model", "created", "object"] {
                    assert_eq!(frame[k], role[k], "{k}");
                }
            };
            assert_eq!(role["model"], MODEL_ID);
            assert_eq!(role["object"], "chat.completion.chunk");
            assert_eq!(
                role["choices"],
                json!([{"index":0,"delta":{"role":"assistant","content":""},"finish_reason":null}])
            );
            for i in 0..count {
                let frame = client.json();
                check(&frame);
                assert_eq!(
                    frame["choices"],
                    json!([{"index":0,"delta":{"content":if i==0 {"Hello"} else {"!"}},"finish_reason":null}])
                );
                if i == 0 {
                    advance.send(()).unwrap();
                }
            }
            let finish_frame = client.json();
            check(&finish_frame);
            assert_eq!(
                finish_frame["choices"],
                json!([{"index":0,"delta":{},"finish_reason":finish}])
            );
            let usage_frame = if split {
                assert!(finish_frame.get("usage").is_none());
                let usage = client.json();
                check(&usage);
                assert_eq!(usage["choices"], json!([]));
                usage
            } else {
                finish_frame
            };
            assert_eq!(
                usage_frame["usage"],
                json!({"prompt_tokens":2,"completion_tokens":count,"total_tokens":2+count})
            );
            client.done();
        });
        assert_eq!(
            server.serve_one(&backend).unwrap(),
            ServeOutcome::StreamComplete(stop)
        );
        client.join().unwrap();
        assert_eq!(backend.emitted.get(), count);
    }
}

#[test]
fn inference_errors_do_not_finish_successfully() {
    use rustilio_engine::local_chat_api::ServeOutcome;
    let server = LoopbackChat::bind(0).unwrap();
    let (advance, gate) = std::sync::mpsc::channel();
    let backend = Live {
        mode: Mode::DecodeFault,
        gate: Some(gate),
        decoded: Cell::new(0),
        emitted: Cell::new(0),
    };
    let port = server.port();
    let client = std::thread::spawn(move || {
        let mut client = wire::SseClient::open(port, stream_request(port, 9, true));
        assert_eq!(client.json()["choices"][0]["delta"]["role"], "assistant");
        assert_eq!(client.json()["choices"][0]["delta"]["content"], "Hello");
        advance.send(()).unwrap();
        let error = client.json();
        assert_eq!(error["error"]["code"], "inference_failed");
        assert!(error.get("choices").is_none() && error.get("usage").is_none());
        client.done();
    });
    assert_eq!(
        server.serve_one(&backend).unwrap(),
        ServeOutcome::StreamFailed
    );
    client.join().unwrap();
    let backend = Live {
        mode: Mode::PrefillFault,
        gate: None,
        decoded: Cell::new(0),
        emitted: Cell::new(0),
    };
    let (status, _, error) = wire::roundtrip(&server, &backend, stream_request(port, 9, false));
    assert_eq!(status, 503);
    assert_eq!(error["error"]["code"], "inference_failed");
}

#[cfg(target_os = "linux")]
#[test]
fn tcp_reset_stops_future_decode_and_does_not_end_server() {
    use rustilio_engine::local_chat_api::ServeOutcome;
    let server = LoopbackChat::bind(0).unwrap();
    let (advance, gate) = std::sync::mpsc::channel();
    let backend = Live {
        mode: Mode::Reset,
        gate: Some(gate),
        decoded: Cell::new(0),
        emitted: Cell::new(0),
    };
    let port = server.port();
    let client = std::thread::spawn(move || {
        let mut client = wire::SseClient::open(port, stream_request(port, 9, false));
        assert_eq!(client.json()["choices"][0]["delta"]["role"], "assistant");
        assert_eq!(client.json()["choices"][0]["delta"]["content"], "Hello");
        client.reset();
        advance.send(()).unwrap();
    });
    assert_eq!(
        server.serve_one(&backend).unwrap(),
        ServeOutcome::StreamDisconnected
    );
    client.join().unwrap();
    assert_eq!(backend.decoded.get(), 1);
    assert_eq!(backend.emitted.get(), 1);
    let next = Fixture {
        calls: Cell::new(0),
    };
    let (status, _, answer) = wire::roundtrip(
        &server,
        &next,
        wire::request("POST", PATH, port, &body("ok", 1).to_string(), ""),
    );
    assert_eq!(status, 200);
    assert_eq!(answer["choices"][0]["message"]["content"], "Hello");
}

#[test]
#[ignore = "requires the released OpenAI Python and JavaScript SDKs"]
fn official_sdks_read_the_suite_and_raise_on_failures() {
    use rustilio_engine::{Stop, local_chat_api::ServeOutcome};
    for sdk in [wire::Sdk::Python, wire::Sdk::JavaScript] {
        let server = LoopbackChat::bind(0).unwrap();
        let child = wire::sdk_client(sdk, server.port(), "fixture", 7);
        let json = Fixture {
            calls: Cell::new(0),
        };
        struct SdkBackend<'a>(&'a Fixture);
        impl ChatBackend for SdkBackend<'_> {
            fn complete(
                &self,
                messages: &[ChatMessage<'_>],
                max_new: usize,
            ) -> Result<Answer, Failure> {
                self.0.complete(messages, max_new)
            }
            fn stream(
                &self,
                messages: &[ChatMessage<'_>],
                max_new: usize,
                emit: &mut dyn FnMut(&str) -> std::io::Result<()>,
            ) -> Result<
                rustilio_engine::local_chat_api::StreamAnswer,
                rustilio_engine::local_chat_api::StreamFailure,
            > {
                let mode = match messages {
                    [ChatMessage::User("ok")] => Mode::Normal,
                    [ChatMessage::User("late fault")] => Mode::DecodeFault,
                    [ChatMessage::User("early fault")] => Mode::PrefillFault,
                    _ => return Err(Failure::Invalid("Unexpected SDK fixture input.").into()),
                };
                Live {
                    mode,
                    gate: None,
                    decoded: Cell::new(0),
                    emitted: Cell::new(0),
                }
                .stream(&[ChatMessage::User("ok")], max_new, emit)
            }
        }
        let mut outcomes = Vec::new();
        for _ in 0..7 {
            outcomes.push(server.serve_one(&SdkBackend(&json)).unwrap());
        }
        wire::sdk_output(child);
        assert_eq!(
            outcomes,
            [
                ServeOutcome::Json(200),
                ServeOutcome::StreamComplete(Stop::TokenLimit),
                ServeOutcome::StreamComplete(Stop::TokenLimit),
                ServeOutcome::Json(404),
                ServeOutcome::StreamFailed,
                ServeOutcome::Json(503),
                ServeOutcome::Json(200)
            ]
        );
        assert_eq!(json.calls.get(), 2);
    }
}
