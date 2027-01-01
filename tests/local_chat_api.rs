// completion audit wiring (2027-01-01): requirements this file proves.
// spec: qwen36-local-chat-api-01, qwen36-local-chat-api-02, qwen36-local-chat-stream-01, qwen36-anthropic-local-messages-01, qwen36-local-chat-api-05
//   qwen36-local-chat-api-01 - the typed envelope carries structured stops, usage and error classes
//   qwen36-local-chat-api-02 - a body and token budget over the served context is rejected, not truncated
//   qwen36-local-chat-stream-01 - text frames arrive live and finish with exact usage
//   qwen36-anthropic-local-messages-01 - plain-text Anthropic messages, count and refusal envelopes
//   qwen36-local-chat-api-05 - the context-bounded body and token budget reject rather than truncate

#![cfg(feature = "local-chat-api")]
#[path = "support/loopback.rs"]
mod wire;
use rustilio_engine::{
    Cpu, ModelSession, ModelSpec, PreparedModel, Runtime, Stop, Token,
    chat_template::ChatMessage,
    fixtures::{Fixture as ToyModel, PreparedFixture},
    local_chat_api::{Answer, ChatBackend, Failure, LoopbackChat, MODEL_ID},
};
use serde_json::{Value, json};
use std::cell::Cell;
const PATH: &str = "/v1/chat/completions";

/// The answers come from the real deterministic library models; only the
/// assistant text that names the generated token is a presentation fixture.
/// Non-success inputs inject the refusal or failure they name.
struct Fixture {
    calls: Cell<usize>,
}

impl ChatBackend for Fixture {
    fn complete(&self, messages: &[ChatMessage<'_>], max_new: usize) -> Result<Answer, Failure> {
        self.calls.set(self.calls.get() + 1);
        if let [ChatMessage::Tools(_), ChatMessage::User("call")] = messages {
            return Ok(Answer {
                text: "<tool_call>\n<function=get_weather>\n<parameter=city>\nMonterey\n</parameter>\n</function>\n</tool_call>"
                    .to_string(),
                prompt_tokens: 2,
                completion_tokens: 8,
                stop: Stop::Eos,
                            facts: Default::default(),
            });
        }
        let model = match messages {
            [ChatMessage::Tools(_), ChatMessage::User("ok")] => ToyModel::Contextual,
            [ChatMessage::User("ok")] => ToyModel::Contextual,
            [ChatMessage::User("tiny")] => ToyModel::Tiny,
            [ChatMessage::User("too long")] => return Err(Failure::Context),
            [ChatMessage::User("backend fault")] => return Err(Failure::Backend),
            [ChatMessage::User("bad protocol output")] => return Err(Failure::UnsupportedOutput),
            _ => return Err(Failure::Invalid("Unsupported fixture input.")),
        };
        static CPU: Cpu = Cpu;
        let prepared = model.prepare(&CPU).map_err(|_| Failure::Backend)?;
        let result = Runtime::generate_prepared_with_stops(&prepared, &[0, 0], max_new, &[2])
            .map_err(|_| Failure::Backend)?;
        if result.tokens != [1] {
            return Err(Failure::Backend);
        }
        Ok(Answer {
            text: "Hello".to_string(),
            prompt_tokens: 2,
            completion_tokens: result.tokens.len(),
            stop: result.stop,
            facts: Default::default(),
        })
    }
}
fn body(text: &str, n: usize) -> Value {
    json!({"model":MODEL_ID,"messages":[{"role":"user","content":text}],"max_completion_tokens":n,"stream":false})
}

// spec: chat-api-02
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
    // One budget or two equal budgets are accepted (spec acceptance scenario).
    let mut tokens_only = body("ok", 1);
    tokens_only
        .as_object_mut()
        .unwrap()
        .remove("max_completion_tokens");
    tokens_only["max_tokens"] = json!(1);
    let mut equal_pair = body("ok", 1);
    equal_pair["max_tokens"] = json!(1);
    for accepted in [tokens_only, equal_pair] {
        let (status, _, got) = send("POST", PATH, &accepted.to_string(), "");
        assert_eq!(status, 200, "{got}");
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
    let mut both = body("ok", 1);
    both["max_tokens"] = json!(99);
    for (method, path, req, extra, status, code) in [
        ("GET", PATH, String::new(), "", 405, "method_not_allowed"),
        ("POST", "/v1/responses", String::new(), "", 404, "not_found"),
        ("POST", PATH, "{".into(), "", 400, "invalid_chat_request"),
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
            "x".repeat(262_145),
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
    // Declared standard extras are accepted and ignored: tools, sampling and
    // message-level fields, and array content parts.
    let mut extras = body("ok", 1);
    extras["tools"] =
        json!([{"type":"function","function":{"name":"f","parameters":{"type":"object"}}}]);
    extras["tool_choice"] = json!("auto");
    extras["parallel_tool_calls"] = json!(true);
    extras["temperature"] = json!(0.7);
    extras["top_p"] = json!(0.9);
    extras["seed"] = json!(7);
    extras["stop"] = json!(["END"]);
    extras["user"] = json!("bench");
    extras["response_format"] = json!({"type":"text"});
    extras["messages"] =
        json!([{"role":"user","name":"bench","content":[{"type":"text","text":"ok"}]}]);
    let (status, _, got) = send("POST", PATH, &extras.to_string(), "");
    assert_eq!(status, 200, "{got}");
    assert_eq!(got["choices"][0]["message"]["content"], "Hello");
    extras["messages"] = json!([{"role":"user","content":"ok"}]);
    extras["unexpected_field"] = json!(true);
    let (status, _, got) = send("POST", PATH, &extras.to_string(), "");
    assert_eq!(status, 400, "{got}");
    assert_eq!(got["error"]["code"], "invalid_chat_request");
    extras["unexpected_field"] = Value::Null;
    extras.as_object_mut().unwrap().remove("unexpected_field");
    extras["messages"] = json!([{"role":"user","content":"call"}]);
    let (status, _, got) = send("POST", PATH, &extras.to_string(), "");
    assert_eq!(status, 200, "{got}");
    assert_eq!(got["choices"][0]["finish_reason"], "tool_calls");
    assert_eq!(got["choices"][0]["message"]["content"], Value::Null);
    assert_eq!(
        got["choices"][0]["message"]["tool_calls"][0]["function"],
        json!({"name":"get_weather","arguments":"{\"city\":\"Monterey\"}"})
    );
    // Three accepted completions, two acceptance-scenario budgets, one
    // declared-extra completion and the one declared-tool completion.
    assert_eq!(fixture.calls.get(), 7);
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
    assert_eq!(fixture.calls.get(), 10);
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
/// Name the generated token as assistant text. This is a presentation input
/// fixture; the token, stop and counts are produced by the real toy model.
fn text(mode: Mode, token: Token) -> &'static str {
    match (mode, token) {
        (Mode::Short, 1) => "Hello",
        (_, 2) => "Hello",
        (_, 1) => "!",
        _ => unreachable!("fixture model produced an unplanned token"),
    }
}

/// A transparent session over the real toy model. `decoded` counts decode
/// calls so the reset test can prove no later decode follows a broken stream;
/// this wrapper injects faults, never scores.
struct Traced<'a> {
    prepared: &'a PreparedFixture<'static>,
    live: &'a Live,
}
struct TracedSession<'a> {
    live: &'a Live,
    inner: Box<dyn ModelSession + 'a>,
}
impl PreparedModel for Traced<'_> {
    fn spec(&self) -> ModelSpec {
        self.prepared.spec()
    }
    fn start(&self) -> rustilio_engine::Result<Box<dyn ModelSession + '_>> {
        Ok(Box::new(TracedSession {
            live: self.live,
            inner: self.prepared.start()?,
        }))
    }
}
impl ModelSession for TracedSession<'_> {
    fn prefill(&mut self, prompt: &[Token]) -> rustilio_engine::Result<Vec<f32>> {
        if matches!(self.live.mode, Mode::PrefillFault) {
            return Err(rustilio_engine::Error::InvalidLogits);
        }
        self.inner.prefill(prompt)
    }
    fn decode(&mut self, token: Token) -> rustilio_engine::Result<Vec<f32>> {
        let pos = self.live.decoded.get();
        self.live.decoded.set(pos + 1);
        if pos == 0 {
            if let Some(gate) = &self.live.gate {
                gate.recv_timeout(std::time::Duration::from_secs(12))
                    .expect("client first-content gate");
            }
            if matches!(self.live.mode, Mode::DecodeFault) {
                return Err(rustilio_engine::Error::InvalidLogits);
            }
        }
        self.inner.decode(token)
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
        static CPU: Cpu = Cpu;
        let (fixture, prompt): (ToyModel, &[Token]) = match self.mode {
            Mode::Short => (ToyModel::Tiny, &[0, 0]),
            Mode::ImmediateEos => (ToyModel::Residual, &[2, 3]),
            _ => (ToyModel::Residual, &[0, 0]),
        };
        let prepared = fixture.prepare(&CPU).map_err(StreamFailure::from)?;
        let traced = Traced {
            prepared: &prepared,
            live: self,
        };
        let generation =
            Runtime::generate_prepared_observed(&traced, prompt, max_new, &[], |token| {
                emit(text(self.mode, token)).map_err(StreamFailure::Write)?;
                self.emitted.set(self.emitted.get() + 1);
                Ok::<_, StreamFailure>(())
            })?;
        Ok(StreamAnswer {
            prompt_tokens: prompt.len(),
            completion_tokens: generation.tokens.len(),
            stop: generation.stop,
            facts: Default::default(),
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

const MESSAGES_PATH: &str = "/v1/messages";
const COUNT_PATH: &str = "/v1/messages/count_tokens";
const VERSION: &str = "anthropic-version: 2023-06-01\r\n";

struct AnthropicFixture {
    live: Live,
    completions: Cell<usize>,
    counts: Cell<usize>,
}
impl AnthropicFixture {
    fn new(mode: Mode, gate: Option<std::sync::mpsc::Receiver<()>>) -> Self {
        Self {
            live: Live {
                mode,
                gate,
                decoded: Cell::new(0),
                emitted: Cell::new(0),
            },
            completions: Cell::new(0),
            counts: Cell::new(0),
        }
    }
    fn accepts(messages: &[ChatMessage<'_>]) {
        assert!(matches!(
            messages,
            [ChatMessage::User("ok" | "late fault" | "early fault")]
                | [
                    ChatMessage::System("leading text"),
                    ChatMessage::User("old"),
                    ChatMessage::Assistant {
                        content: "past",
                        reasoning: None
                    },
                    ChatMessage::User("ok")
                ]
        ));
    }
}
const PROMPT: &[Token] = &[0, 0];
const EOS_PROMPT: &[Token] = &[2, 3];

impl ChatBackend for AnthropicFixture {
    fn count_prompt(&self, messages: &[ChatMessage<'_>]) -> Result<usize, Failure> {
        Self::accepts(messages);
        self.counts.set(self.counts.get() + 1);
        // The rendered fixture prompt is two tokens; the value is the fixture's
        // own length, not a fabricated model result.
        Ok(PROMPT.len())
    }
    fn complete(&self, messages: &[ChatMessage<'_>], _: usize) -> Result<Answer, Failure> {
        Self::accepts(messages);
        self.completions.set(self.completions.get() + 1);
        let (model, prompt, max_new) = match self.live.mode {
            Mode::PrefillFault | Mode::DecodeFault => return Err(Failure::Backend),
            Mode::ImmediateEos => (ToyModel::Residual, EOS_PROMPT, 1),
            Mode::Short => (ToyModel::Tiny, PROMPT, 9),
            _ => (ToyModel::Residual, PROMPT, 1),
        };
        static CPU: Cpu = Cpu;
        let prepared = model.prepare(&CPU).map_err(|_| Failure::Backend)?;
        let generation =
            Runtime::generate_prepared(&prepared, prompt, max_new).map_err(|_| Failure::Backend)?;
        let text = generation
            .tokens
            .first()
            .map(|&token| text(self.live.mode, token))
            .unwrap_or("");
        Ok(Answer {
            text: text.into(),
            prompt_tokens: prompt.len(),
            completion_tokens: generation.tokens.len(),
            stop: generation.stop,
            facts: Default::default(),
        })
    }
    fn stream(
        &self,
        messages: &[ChatMessage<'_>],
        n: usize,
        emit: &mut dyn FnMut(&str) -> std::io::Result<()>,
    ) -> Result<
        rustilio_engine::local_chat_api::StreamAnswer,
        rustilio_engine::local_chat_api::StreamFailure,
    > {
        Self::accepts(messages);
        match messages {
            [ChatMessage::User("late fault")] => Live {
                mode: Mode::DecodeFault,
                gate: None,
                decoded: Cell::new(0),
                emitted: Cell::new(0),
            }
            .stream(&[ChatMessage::User("ok")], n, emit),
            [ChatMessage::User("early fault")] => Live {
                mode: Mode::PrefillFault,
                gate: None,
                decoded: Cell::new(0),
                emitted: Cell::new(0),
            }
            .stream(&[ChatMessage::User("ok")], n, emit),
            _ => self.live.stream(&[ChatMessage::User("ok")], n, emit),
        }
    }
}

fn anthropic_input(stream: bool, n: usize) -> Value {
    json!({"model":MODEL_ID,"messages":[{"role":"user","content":[{"type":"text","text":"o"},{"type":"text","text":"k"}]}],"max_tokens":n,"thinking":{"type":"disabled"},"stream":stream})
}

#[test]
fn anthropic_text_json_and_pure_count_use_the_same_typed_input() {
    let server = LoopbackChat::bind(0).unwrap();
    let backend = AnthropicFixture::new(Mode::Normal, None);
    let port = server.port();
    let mut input = anthropic_input(false, 1);
    input["system"] = json!([{"type":"text","text":"leading "},{"type":"text","text":"text"}]);
    input["messages"].as_array_mut().unwrap().splice(
        0..0,
        [
            json!({"role":"user","content":"old"}),
            json!({"role":"assistant","content":[{"type":"text","text":"past"}]}),
        ],
    );
    let send = |path: &str, input: &Value, backend: &AnthropicFixture| {
        wire::roundtrip(
            &server,
            backend,
            wire::request("POST", path, port, &input.to_string(), VERSION),
        )
    };
    let (status, headers, body) = send("/v1/v1/messages/?beta=true", &input, &backend);
    assert_eq!(status, 200);
    assert!(headers.contains("X-Rustilio-Stop-Reason: token_limit"));
    assert_eq!(body["type"], "message");
    assert_eq!(body["role"], "assistant");
    assert_eq!(body["model"], MODEL_ID);
    assert!(body["id"].as_str().unwrap().starts_with("msg_"));
    assert_eq!(body["content"], json!([{"type":"text","text":"Hello"}]));
    assert_eq!(body["stop_reason"], "max_tokens");
    assert_eq!(body["stop_sequence"], Value::Null);
    assert_eq!(
        body["usage"],
        json!({"input_tokens":2,"output_tokens":1,"cache_creation_input_tokens":0,"cache_read_input_tokens":0})
    );
    input.as_object_mut().unwrap().remove("stream");
    input.as_object_mut().unwrap().remove("max_tokens");
    let (status, _, body) = send(COUNT_PATH, &input, &backend);
    assert_eq!(status, 200);
    assert_eq!(body, json!({"input_tokens":2}));
    assert_eq!(backend.completions.get(), 1);
    // The messages route counts the prompt once to close its context budget;
    // the pure count route counts it again.
    assert_eq!(backend.counts.get(), 2);
    let blank = AnthropicFixture::new(Mode::ImmediateEos, None);
    let (_, _, end) = send(MESSAGES_PATH, &anthropic_input(false, 1), &blank);
    assert_eq!(end["stop_reason"], "end_turn");
    assert_eq!(end["content"], json!([]));
    assert_eq!(end["usage"]["output_tokens"], 0);
    let short = AnthropicFixture::new(Mode::Short, None);
    let (_, h, end) = send(MESSAGES_PATH, &anthropic_input(false, 9), &short);
    assert_eq!(end["stop_reason"], "max_tokens");
    assert!(h.contains("X-Rustilio-Stop-Reason: context_limit"));
}

#[test]
fn anthropic_rejects_unsupported_input_with_its_error_envelope() {
    let server = LoopbackChat::bind(0).unwrap();
    let port = server.port();
    let backend = AnthropicFixture::new(Mode::Normal, None);
    let mut cases = Vec::new();
    for (field, value, code) in [
        ("model", json!("other"), "model_not_found"),
        ("max_tokens", json!(0), "invalid_token_budget"),
        (
            "thinking",
            json!({"type":"enabled","budget_tokens":1024}),
            "invalid_messages_request",
        ),
        (
            "thinking",
            json!({"type":"disabled","budget_tokens":1024}),
            "invalid_messages_request",
        ),
        ("tools", json!([]), "invalid_messages_request"),
        ("stop_sequences", json!(["."]), "invalid_messages_request"),
        ("temperature", json!(0.5), "unsupported_sampling"),
        (
            "messages",
            json!([{"role":"assistant","content":"wrong"}]),
            "invalid_messages",
        ),
        (
            "messages",
            json!([{"role":"user","content":[{"type":"image","source":{}}]}]),
            "invalid_messages_request",
        ),
        (
            "messages",
            json!([{"role":"user","content":[{"type":"text","text":"ok","cache_control":{"type":"ephemeral"}}]}]),
            "invalid_messages_request",
        ),
        (
            "messages",
            json!([{"role":"user","content":[]}]),
            "invalid_messages",
        ),
    ] {
        let mut input = anthropic_input(false, 1);
        input[field] = value;
        cases.push((
            "POST",
            MESSAGES_PATH,
            input.to_string(),
            VERSION,
            if field == "model" { 404 } else { 400 },
            code,
        ));
    }
    cases.extend([
        (
            "POST",
            MESSAGES_PATH,
            "{}".into(),
            "anthropic-version: 2026-01-01\r\n",
            400,
            "unsupported_anthropic_version",
        ),
        (
            "POST",
            MESSAGES_PATH,
            "{}".into(),
            "anthropic-beta: tools\r\n",
            400,
            "unsupported_beta",
        ),
        (
            "POST",
            MESSAGES_PATH,
            "{}".into(),
            "anthropic-version: 2023-06-01\r\nanthropic-version: 2026-10-21\r\n",
            400,
            "unsupported_anthropic_version",
        ),
        (
            "GET",
            MESSAGES_PATH,
            "{}".into(),
            VERSION,
            405,
            "method_not_allowed",
        ),
        (
            "POST",
            COUNT_PATH,
            anthropic_input(false, 1).to_string(),
            VERSION,
            400,
            "unsupported_count_option",
        ),
        (
            "POST",
            MESSAGES_PATH,
            "{}".into(),
            "Origin: https://example.invalid\r\n",
            403,
            "local_only",
        ),
        (
            "POST",
            MESSAGES_PATH,
            "z".repeat(262_145),
            VERSION,
            413,
            "request_too_large",
        ),
    ]);
    for (method, path, body, header, status, code) in cases {
        let (actual, headers, err) = wire::roundtrip(
            &server,
            &backend,
            wire::request(method, path, port, &body, header),
        );
        assert_eq!(actual, status, "{err}");
        assert_eq!(err["type"], "error");
        assert_eq!(
            err["error"]["type"],
            match status {
                403 => "permission_error",
                404 => "not_found_error",
                413 => "request_too_large",
                _ => "invalid_request_error",
            }
        );
        assert_eq!(err["error"]["code"], code);
        let id = err["request_id"].as_str().unwrap();
        assert!(id.starts_with("req_") && headers.contains(&format!("request-id: {id}")));
        assert!(err.get("content").is_none());
    }
    assert_eq!(backend.counts.get(), 0);
    assert_eq!(backend.completions.get(), 0);
}

#[test]
fn anthropic_named_sse_is_live_and_never_finishes_after_an_error() {
    use rustilio_engine::{Stop, local_chat_api::ServeOutcome};
    for (mode, expected) in [
        (Mode::Normal, ServeOutcome::StreamComplete(Stop::TokenLimit)),
        (Mode::ImmediateEos, ServeOutcome::StreamComplete(Stop::Eos)),
        (Mode::DecodeFault, ServeOutcome::StreamFailed),
    ] {
        let server = LoopbackChat::bind(0).unwrap();
        let port = server.port();
        let (go, gate) = std::sync::mpsc::channel();
        let backend = AnthropicFixture::new(mode, Some(gate));
        let client = std::thread::spawn(move || {
            let mut client = wire::SseClient::open(
                port,
                wire::request(
                    "POST",
                    MESSAGES_PATH,
                    port,
                    &anthropic_input(true, 2).to_string(),
                    VERSION,
                ),
            );
            let start = client.named("message_start");
            assert_eq!(start["message"]["model"], MODEL_ID);
            assert_eq!(start["message"]["content"], json!([]));
            assert_eq!(start["message"]["stop_reason"], Value::Null);
            assert_eq!(start["message"]["usage"]["input_tokens"], 2);
            assert_eq!(start["message"]["usage"]["output_tokens"], 0);
            if !matches!(mode, Mode::ImmediateEos) {
                assert_eq!(
                    client.named("content_block_start")["content_block"],
                    json!({"type":"text","text":""})
                );
                assert_eq!(
                    client.named("content_block_delta")["delta"],
                    json!({"type":"text_delta","text":"Hello"})
                );
                go.send(()).unwrap();
            }
            match mode {
                Mode::DecodeFault => {
                    let fault = client.named("error");
                    assert_eq!(fault["error"]["type"], "api_error");
                    assert_eq!(fault["error"]["code"], "inference_failed");
                    assert!(fault.get("usage").is_none());
                }
                _ => {
                    let eos = matches!(mode, Mode::ImmediateEos);
                    if !eos {
                        assert_eq!(client.named("content_block_delta")["delta"]["text"], "!");
                        assert_eq!(client.named("content_block_stop")["index"], 0);
                    }
                    let end = client.named("message_delta");
                    assert_eq!(
                        end["delta"],
                        json!({"stop_reason":if eos {"end_turn"} else {"max_tokens"},"stop_sequence":null})
                    );
                    assert_eq!(end["usage"]["output_tokens"], if eos { 0 } else { 2 });
                    client.named("message_stop");
                }
            }
            client.http_end();
        });
        assert_eq!(server.serve_one(&backend).unwrap(), expected);
        client.join().unwrap();
    }
}

#[cfg(target_os = "linux")]
#[test]
fn anthropic_detected_tcp_reset_cannot_complete() {
    use rustilio_engine::local_chat_api::ServeOutcome;
    let server = LoopbackChat::bind(0).unwrap();
    let port = server.port();
    let (go, gate) = std::sync::mpsc::channel();
    let backend = AnthropicFixture::new(Mode::Reset, Some(gate));
    let client = std::thread::spawn(move || {
        let mut client = wire::SseClient::open(
            port,
            wire::request(
                "POST",
                MESSAGES_PATH,
                port,
                &anthropic_input(true, 9).to_string(),
                VERSION,
            ),
        );
        client.named("message_start");
        client.named("content_block_start");
        assert_eq!(
            client.named("content_block_delta")["delta"]["text"],
            "Hello"
        );
        client.reset();
        go.send(()).unwrap();
    });
    assert_eq!(
        server.serve_one(&backend).unwrap(),
        ServeOutcome::StreamDisconnected
    );
    client.join().unwrap();
    assert_eq!(backend.live.decoded.get(), 1);
    assert_eq!(backend.live.emitted.get(), 1);
    let (s, _, b) = wire::roundtrip(
        &server,
        &backend,
        wire::request(
            "POST",
            MESSAGES_PATH,
            port,
            &anthropic_input(false, 1).to_string(),
            VERSION,
        ),
    );
    assert_eq!(s, 200);
    assert_eq!(b["content"][0]["text"], "Hello");
}

#[test]
#[ignore = "requires the released Anthropic Python SDK"]
fn official_anthropic_sdk_reads_messages_count_and_failures() {
    use rustilio_engine::{Stop, local_chat_api::ServeOutcome};
    let server = LoopbackChat::bind(0).unwrap();
    let backend = AnthropicFixture::new(Mode::Normal, None);
    let child = wire::sdk_client(wire::Sdk::AnthropicPython, server.port(), "fixture", 7);
    let outcomes = (0..7)
        .map(|_| server.serve_one(&backend).unwrap())
        .collect::<Vec<_>>();
    wire::sdk_output(child);
    assert_eq!(
        outcomes,
        [
            ServeOutcome::Json(200),
            ServeOutcome::Json(200),
            ServeOutcome::StreamComplete(Stop::TokenLimit),
            ServeOutcome::Json(404),
            ServeOutcome::Json(503),
            ServeOutcome::StreamFailed,
            ServeOutcome::Json(200)
        ]
    );
    assert_eq!(backend.completions.get(), 2);
    // Each Messages route may count the prompt once to close its context budget,
    // in addition to the count route: a lower bound, not an exact figure.
    assert!(backend.counts.get() >= 4);
}

/// A backend that reports a fixed prompt length and records the budget it is
/// given, so the context-bounded body and token budget can be tested without a
/// real model.
struct Sized {
    prompt: usize,
    seen: Cell<usize>,
}
impl ChatBackend for Sized {
    fn count_prompt(&self, _: &[ChatMessage<'_>]) -> Result<usize, Failure> {
        Ok(self.prompt)
    }
    fn complete(&self, _: &[ChatMessage<'_>], max_new: usize) -> Result<Answer, Failure> {
        self.seen.set(max_new);
        Ok(Answer {
            text: "Hello".to_string(),
            prompt_tokens: self.prompt,
            completion_tokens: 1,
            stop: Stop::Eos,
            facts: Default::default(),
        })
    }
}

#[test]
fn a_body_above_the_old_cap_within_the_context_is_accepted() {
    // The default listener declares 1024 positions, so its body bound is
    // 1024 * 256 = 262144 bytes; a body above the old 64 KiB cap fits.
    let server = LoopbackChat::bind(0).unwrap();
    let backend = Sized {
        prompt: 2,
        seen: Cell::new(0),
    };
    let payload = json!({
        "model": MODEL_ID,
        "messages": [{"role": "user", "content": "a".repeat(70 * 1024)}],
        "max_completion_tokens": 4,
    })
    .to_string();
    assert!(payload.len() > 64 * 1024);
    let port = server.port();
    let (status, _, got) = wire::roundtrip(
        &server,
        &backend,
        wire::request("POST", PATH, port, &payload, ""),
    );
    assert_eq!(status, 200, "{got}");
    assert_eq!(got["choices"][0]["message"]["content"], "Hello");
    assert_eq!(backend.seen.get(), 4);
}

#[test]
fn the_token_budget_closes_against_the_served_context() {
    let server = LoopbackChat::bind(0).unwrap();
    let port = server.port();
    // No explicit budget: the whole remaining context (1024 - 2 = 1022) runs.
    let default = Sized {
        prompt: 2,
        seen: Cell::new(0),
    };
    let budget_free =
        json!({"model":MODEL_ID,"messages":[{"role":"user","content":"ok"}],"stream":false})
            .to_string();
    let (status, _, got) = wire::roundtrip(
        &server,
        &default,
        wire::request("POST", PATH, port, &budget_free, ""),
    );
    assert_eq!(status, 200, "{got}");
    assert_eq!(default.seen.get(), 1022);
    // A budget beyond the remaining context is refused, naming the context.
    let beyond = Sized {
        prompt: 1020,
        seen: Cell::new(0),
    };
    let (status, _, got) = wire::roundtrip(
        &server,
        &beyond,
        wire::request("POST", PATH, port, &body("ok", 10).to_string(), ""),
    );
    assert_eq!(status, 400, "{got}");
    assert_eq!(got["error"]["code"], "context_length_exceeded");
    assert!(
        got["error"]["message"]
            .as_str()
            .unwrap_or("")
            .contains("1024"),
        "the refusal names the served context: {got}"
    );
    assert_eq!(beyond.seen.get(), 0);
}

#[cfg(feature = "cuda")]
#[path = "support/qwen35_chat_budget.rs"]
mod qwen35_chat_budget;
