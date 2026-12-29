// spec: qwen36-local-chat-api-01, qwen36-local-chat-api-02, qwen36-local-chat-api-04, qwen36-local-chat-stream-01, qwen36-standard-sdk-interop-01
//! Loopback-only, answer-only chat with a listener-local request budget.
use crate::{
    Error, PreparedModel, Stop, Token,
    chat_template::{ChatMessage, ChatOptions, ChatPrompt},
    qwen_tokenizer::QwenTokenizer,
    qwen_vocab::TEXT_IDS,
    qwen36_generate::FileBackedQwen36,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    io::{self, Read, Seek, Write},
    net::{Ipv4Addr, SocketAddrV4, TcpListener},
    sync::atomic::{AtomicBool, AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};
use tiny_http::{Header, Method, Request, Response, Server, StatusCode};

pub mod admission;
mod anthropic;
pub mod exposure;
pub mod exposure_scope;
mod lifecycle;
mod minicpm5;
mod models;
#[cfg(feature = "cuda")]
mod qwen35;
mod serve;
pub use lifecycle::{Lifecycle, Phase, Terminal};
pub use minicpm5::{MINICPM5_MODEL_ID, MiniCpm5Answer, serve_verified_minicpm5};
#[cfg(feature = "cuda")]
pub use qwen35::{QWEN35_MODEL_ID, Qwen35Answer, serve_verified_qwen35};
pub use serve::{inference_loop, serve_responsive, serve_until};

pub const MODEL_ID: &str = "qwen3.6-35b-a3b";
const CHAT_PATH: &str = "/v1/chat/completions";
/// Declared upper bound, in bytes, of the source text one token can cover for
/// the pinned byte-level BPE vocabularies. The accepted body bound is derived
/// from the served context with this factor: it bounds the buffer before
/// allocation, it is not a measurement of any tokenizer.
const MAX_TOKEN_BYTES: usize = 256;
/// The served context of a listener that does not declare one (the CPU
/// answer-only ceiling); a CUDA listener sets its own from the settings.
const DEFAULT_CONTEXT: usize = 1024;
const ANSWER: ChatOptions = ChatOptions {
    enable_thinking: false,
    preserve_thinking: false,
};

pub struct LoopbackChat {
    server: Server,
    port: u16,
    model: &'static str,
    created: u64,
    output_limit: Option<usize>,
    /// Served context in tokens; the body and output budgets close against it.
    context: usize,
    /// True while the one inference worker is serving a request.
    busy: AtomicBool,
    next: AtomicU64,
    admission: admission::Admission,
    demand: admission::Demand,
    exposure: exposure::Exposure,
}

pub struct QwenAnswer<'a, 'i, F> {
    pub model: &'a FileBackedQwen36<'i, F>,
    pub tokenizer: &'a QwenTokenizer,
}

pub trait ChatBackend {
    fn complete(&self, messages: &[ChatMessage<'_>], max_new: usize) -> Result<Answer, Failure>;
    /// Exact rendered input size, without opening a generation session.
    fn count_prompt(&self, _messages: &[ChatMessage<'_>]) -> Result<usize, Failure> {
        Err(Failure::UnsupportedCount)
    }
    /// Call `emit` while generating; stop on its first write error.
    fn stream(
        &self,
        _messages: &[ChatMessage<'_>],
        _max_new: usize,
        _emit: &mut dyn FnMut(&str) -> io::Result<()>,
    ) -> Result<StreamAnswer, StreamFailure> {
        Err(Failure::UnsupportedStream.into())
    }
}

pub struct Answer {
    pub text: String,
    pub prompt_tokens: usize,
    pub completion_tokens: usize,
    pub stop: Stop,
}

#[derive(Debug)]
pub enum Failure {
    Invalid(&'static str),
    Context,
    Backend,
    UnsupportedOutput,
    UnsupportedStream,
    UnsupportedCount,
    StreamBuffer,
}

pub struct StreamAnswer {
    pub prompt_tokens: usize,
    pub completion_tokens: usize,
    pub stop: Stop,
}

#[derive(Debug)]
pub enum StreamFailure {
    Inference(Failure),
    Write(io::Error),
}

impl From<Failure> for StreamFailure {
    fn from(value: Failure) -> Self {
        Self::Inference(value)
    }
}
impl From<Error> for StreamFailure {
    fn from(_: Error) -> Self {
        Failure::Backend.into()
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum ServeOutcome {
    Json(u16),
    StreamComplete(Stop),
    StreamFailed,
    StreamDisconnected,
}

impl<F, R> QwenAnswer<'_, '_, F>
where
    F: Fn() -> crate::Result<R>,
    R: Read + Seek + 'static,
{
    fn render_prompt(&self, messages: &[ChatMessage<'_>]) -> Result<ChatPrompt, Failure> {
        self.model
            .chat_prompt(self.tokenizer, messages, ANSWER)
            .map_err(|e| match e {
                Error::Request(msg) => Failure::Invalid(msg),
                _ => Failure::Backend,
            })
    }

    fn prompt(&self, messages: &[ChatMessage<'_>]) -> Result<ChatPrompt, Failure> {
        let prompt = self.render_prompt(messages)?;
        if prompt.ids.len() >= self.model.spec().max_context {
            return Err(Failure::Context);
        }
        Ok(prompt)
    }
}

impl<F, R> ChatBackend for QwenAnswer<'_, '_, F>
where
    F: Fn() -> crate::Result<R>,
    R: Read + Seek + 'static,
{
    fn count_prompt(&self, messages: &[ChatMessage<'_>]) -> Result<usize, Failure> {
        self.render_prompt(messages).map(|p| p.ids.len())
    }

    fn complete(&self, messages: &[ChatMessage<'_>], max_new: usize) -> Result<Answer, Failure> {
        let prompt = self.prompt(messages)?;
        let output = self
            .model
            .generate_chat_prompt(self.tokenizer, &prompt, max_new)
            .map_err(|_| Failure::Backend)?;
        // Do not represent protocol or reasoning control as assistant content,
        // including markers assembled from several ordinary generated pieces.
        // Same verdicts as the stream surface: any non-text row ID (control or
        // reserved) and any text-level marker/marker-prefix is unsupported.
        let marked = self
            .tokenizer
            .encode(&output.text)
            .map_err(|_| Failure::Backend)?;
        if output
            .generation
            .tokens
            .iter()
            .chain(&marked)
            .any(|&id| !TEXT_IDS.contains(&id))
        {
            return Err(Failure::UnsupportedOutput);
        }
        let markers: Vec<String> = self.tokenizer.control_tokens().collect();
        if contains_marker(&output.text, &markers)
            || marker_prefix_hold(&output.text, &markers, longest_marker(&markers)) != 0
        {
            return Err(Failure::UnsupportedOutput);
        }
        Ok(Answer {
            text: output.text,
            prompt_tokens: prompt.ids.len(),
            completion_tokens: output.generation.tokens.len(),
            stop: output.generation.stop,
        })
    }

    fn stream(
        &self,
        messages: &[ChatMessage<'_>],
        max_new: usize,
        emit: &mut dyn FnMut(&str) -> io::Result<()>,
    ) -> Result<StreamAnswer, StreamFailure> {
        let prompt = self.prompt(messages)?;
        let mut tokens = Vec::with_capacity(max_new);
        let mut text = SafeText::new(self.tokenizer);
        let generation =
            self.model
                .observe_chat_prompt(self.tokenizer, &prompt, max_new, |id: Token| {
                    if !TEXT_IDS.contains(&id) {
                        return Err(StreamFailure::from(Failure::UnsupportedOutput));
                    }
                    tokens.push(id);
                    text.send(&self.tokenizer.decode(&tokens)?, false, emit)
                })?;
        text.send(&self.tokenizer.decode(&tokens)?, true, emit)?;
        Ok(StreamAnswer {
            prompt_tokens: prompt.ids.len(),
            completion_tokens: generation.tokens.len(),
            stop: generation.stop,
        })
    }
}

fn longest_marker(markers: &[String]) -> usize {
    markers.iter().map(String::len).max().unwrap_or(0)
}

/// True when `text` contains a whole control marker.
fn contains_marker(text: &str, markers: &[String]) -> bool {
    markers.iter().any(|marker| text.contains(marker))
}

/// Length of the trailing suffix of `text` that is a proper prefix of some
/// control marker — text that cannot be emitted until the marker either
/// completes (rejected) or becomes impossible (emitted).
fn marker_prefix_hold(text: &str, markers: &[String], longest_marker: usize) -> usize {
    text.char_indices()
        .rev()
        .take_while(|(i, _)| text.len() - i < longest_marker)
        .filter_map(|(i, _)| {
            let suffix = &text[i..];
            markers
                .iter()
                .any(|marker| marker.starts_with(suffix))
                .then_some(suffix.len())
        })
        .max()
        .unwrap_or(0)
}

// Re-decode at most 32 accepted IDs with the pinned ByteLevel decoder. A
// trailing replacement may be an incomplete scalar; hold it until it is
// resolved or the generation ends. Hold proper marker prefixes as well.
struct SafeText {
    emitted: String,
    markers: Vec<String>,
    longest_marker: usize,
    bound: usize,
}

impl SafeText {
    fn new(tokenizer: &QwenTokenizer) -> Self {
        Self::from_markers(tokenizer.control_tokens().collect())
    }
    fn from_markers(markers: Vec<String>) -> Self {
        let longest_marker = longest_marker(&markers);
        Self {
            emitted: String::new(),
            markers,
            longest_marker,
            bound: admission::MAX_STREAM_BUFFER,
        }
    }

    fn send(
        &mut self,
        text: &str,
        terminal: bool,
        emit: &mut dyn FnMut(&str) -> io::Result<()>,
    ) -> Result<(), StreamFailure> {
        if contains_marker(text, &self.markers) || !text.starts_with(&self.emitted) {
            return Err(Failure::UnsupportedOutput.into());
        }
        let mut stable = text;
        if !terminal {
            stable = stable.trim_end_matches('\u{FFFD}');
        }
        let hold = marker_prefix_hold(stable, &self.markers, self.longest_marker);
        stable = &stable[..stable.len() - hold];
        if !stable.starts_with(&self.emitted) {
            return Err(Failure::UnsupportedOutput.into());
        }
        let delta = &stable[self.emitted.len()..];
        if self.emitted.len() + delta.len() > self.bound {
            return Err(Failure::StreamBuffer.into());
        }
        if !delta.is_empty() {
            emit(delta).map_err(StreamFailure::Write)?;
            self.emitted.push_str(delta);
        }
        if terminal && hold != 0 {
            return Err(Failure::UnsupportedOutput.into());
        }
        Ok(())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    model: String,
    messages: Vec<Message>,
    max_tokens: Option<usize>,
    max_completion_tokens: Option<usize>,
    #[serde(default)]
    stream: bool,
    stream_options: Option<StreamOptions>,
    n: Option<u32>,
    #[allow(dead_code)]
    temperature: Option<f32>,
    chat_template_kwargs: Option<Template>,
    // Standard fields a client always sends. They are declared so the request
    // is accepted; none of them changes the run, which is the model's own
    // greedy answer-only decode. An undeclared field is still rejected.
    tools: Option<Value>,
    #[allow(dead_code)]
    tool_choice: Option<Value>,
    #[allow(dead_code)]
    parallel_tool_calls: Option<Value>,
    #[allow(dead_code)]
    top_p: Option<Value>,
    #[allow(dead_code)]
    stop: Option<Value>,
    #[allow(dead_code)]
    seed: Option<Value>,
    #[allow(dead_code)]
    user: Option<Value>,
    #[allow(dead_code)]
    presence_penalty: Option<Value>,
    #[allow(dead_code)]
    frequency_penalty: Option<Value>,
    #[allow(dead_code)]
    logit_bias: Option<Value>,
    #[allow(dead_code)]
    logprobs: Option<Value>,
    #[allow(dead_code)]
    top_logprobs: Option<Value>,
    #[allow(dead_code)]
    response_format: Option<Value>,
    #[allow(dead_code)]
    metadata: Option<Value>,
    #[allow(dead_code)]
    store: Option<Value>,
    #[allow(dead_code)]
    service_tier: Option<Value>,
    #[allow(dead_code)]
    reasoning_effort: Option<Value>,
    #[allow(dead_code)]
    verbosity: Option<Value>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StreamOptions {
    #[serde(default)]
    include_usage: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Template {
    #[serde(default)]
    enable_thinking: bool,
}

pub struct Message {
    role: Role,
    content: String,
    /// The assistant call history as a JSON array, empty when the turn made
    /// no calls.
    calls: String,
}

/// The wire form of a message: `content` is a string or an ordered list of
/// typed parts, as the standard clients send it. Parts contribute their text
/// in order; message-level extras a client may attach are accepted and
/// ignored.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireMessage {
    role: Role,
    #[serde(default)]
    content: Content,
    #[allow(dead_code)]
    name: Option<Value>,
    tool_calls: Option<Vec<WireCall>>,
    #[allow(dead_code)]
    tool_call_id: Option<Value>,
}

/// One assistant tool call a client sends back in the history.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireCall {
    #[allow(dead_code)]
    id: Option<Value>,
    #[serde(rename = "type")]
    #[allow(dead_code)]
    kind: Option<Value>,
    function: WireFunction,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireFunction {
    name: String,
    arguments: Value,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Content {
    Text(String),
    Parts(Vec<Part>),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Part {
    #[serde(rename = "type")]
    #[allow(dead_code)]
    kind: Option<String>,
    text: Option<String>,
}

impl Default for Content {
    fn default() -> Self {
        Self::Text(String::new())
    }
}

impl<'de> Deserialize<'de> for Message {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let wire = WireMessage::deserialize(deserializer)?;
        let content = match wire.content {
            Content::Text(text) => text,
            Content::Parts(parts) => parts
                .into_iter()
                .filter_map(|part| part.text)
                .collect::<Vec<_>>()
                .join("\n"),
        };
        let calls: Vec<Value> = wire
            .tool_calls
            .unwrap_or_default()
            .into_iter()
            .map(|call| {
                let arguments = match call.function.arguments {
                    Value::String(text) => text,
                    other => other.to_string(),
                };
                json!({"name":call.function.name,"arguments":arguments})
            })
            .collect();
        let calls = if calls.is_empty() {
            String::new()
        } else {
            Value::Array(calls).to_string()
        };
        Ok(Self {
            role: wire.role,
            content,
            calls,
        })
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Role {
    System,
    Developer,
    User,
    Assistant,
    Tool,
}
impl Message {
    fn typed(&self) -> ChatMessage<'_> {
        match self.role {
            Role::System => ChatMessage::System(&self.content),
            Role::Developer => ChatMessage::Developer(&self.content),
            Role::User => ChatMessage::User(&self.content),
            Role::Assistant if !self.calls.is_empty() => ChatMessage::AssistantCalls {
                content: &self.content,
                calls: &self.calls,
            },
            Role::Assistant => ChatMessage::Assistant {
                content: &self.content,
                reasoning: None,
            },
            Role::Tool => ChatMessage::Tool(&self.content),
        }
    }
}

impl LoopbackChat {
    /// A port of zero asks the OS for an available loopback port. No nonlocal
    /// bind form exists in this API.
    pub fn bind(port: u16) -> io::Result<Self> {
        Self::bind_named(port, MODEL_ID)
    }
    pub fn bind_named(port: u16, model: &'static str) -> io::Result<Self> {
        let listener = TcpListener::bind(SocketAddrV4::new(Ipv4Addr::LOCALHOST, port))?;
        let port = listener.local_addr()?.port();
        let server = Server::from_listener(listener, None).map_err(io::Error::other)?;
        let created = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        Ok(Self {
            server,
            port,
            model,
            created,
            output_limit: None,
            context: DEFAULT_CONTEXT,
            busy: AtomicBool::new(false),
            next: AtomicU64::new(0),
            admission: admission::Admission::new(admission::AdmissionLimits::serial()),
            demand: admission::Demand::serial(),
            exposure: exposure::Exposure::loopback(),
        })
    }
    /// Declare the served context the budgets close against.
    pub fn with_context(mut self, context: usize) -> Self {
        self.context = context;
        self
    }
    #[cfg(feature = "cuda")]
    pub fn bind_qwen35(port: u16, settings: Settings) -> io::Result<Self> {
        let mut server = Self::bind_named(port, QWEN35_MODEL_ID)?;
        server.output_limit = Some(settings.max_new);
        server.context = settings.context;
        server.demand = admission::Demand::for_context(settings.context);
        Ok(server)
    }
    pub fn bind_minicpm5(port: u16, max_new: usize) -> io::Result<Self> {
        let mut server = Self::bind_named(port, MINICPM5_MODEL_ID)?;
        server.output_limit = Some(max_new);
        Ok(server)
    }
    pub fn port(&self) -> u16 {
        self.port
    }
    pub fn serve_one(&self, backend: &impl ChatBackend) -> io::Result<ServeOutcome> {
        self.serve_recorded(backend).map(|(outcome, _)| outcome)
    }
    /// Serve one request and report the single terminal outcome it recorded.
    pub fn serve_recorded(
        &self,
        backend: &impl ChatBackend,
    ) -> io::Result<(ServeOutcome, Terminal)> {
        let mut life = Lifecycle::new();
        let outcome = self.serve(&mut life, backend)?;
        let terminal = life.terminal().ok_or_else(|| {
            io::Error::other("request ended without recording a terminal outcome")
        })?;
        Ok((outcome, terminal))
    }
    fn serve(&self, life: &mut Lifecycle, backend: &impl ChatBackend) -> io::Result<ServeOutcome> {
        let req = self.server.recv()?;
        self.serve_request(life, backend, req)
    }

    /// The inference worker's per-request path. `serve` receives one request
    /// and calls this; the worker thread calls it for each forwarded request.
    fn serve_request(
        &self,
        life: &mut Lifecycle,
        backend: &impl ChatBackend,
        mut req: Request,
    ) -> io::Result<ServeOutcome> {
        let anthropic = anthropic::Route::of(req.url());
        if models::Route::of(req.url()).is_some() {
            return self.serve_control(life, req);
        }
        let body = match self.read_body(&mut req, anthropic.is_some()) {
            Ok(body) => body,
            Err(err) => {
                life.terminate(Terminal::from_status(err.0));
                return Ok(if anthropic.is_some() {
                    anthropic::respond_error(req, err, &self.request_stamp())
                } else {
                    respond(req, err)
                });
            }
        };
        if let Some(route) = anthropic {
            let outcome = anthropic::serve(
                req,
                route,
                &body,
                &self.request_stamp(),
                self,
                backend,
                life,
            );
            life.terminate(Terminal::from_outcome(&outcome));
            return Ok(outcome);
        }
        let (input, budget, tools) = match self.parse_openai(&req, &body) {
            Ok(parsed) => parsed,
            Err(err) => {
                life.terminate(Terminal::from_status(err.0));
                return Ok(respond(req, err));
            }
        };
        let mut messages: Vec<_> = input.messages.iter().map(Message::typed).collect();
        if let Some(schema) = tools.as_deref() {
            messages.insert(0, ChatMessage::Tools(schema));
        }
        let max_new = match self.budget(backend, &messages, budget) {
            Ok(max_new) => max_new,
            Err(response) => {
                life.terminate(Terminal::from_status(response.0));
                return Ok(respond(req, response));
            }
        };
        life.validated();
        let _permit = match self.try_admit(life) {
            Ok(permit) => permit,
            Err(response) => return Ok(respond(req, response)),
        };
        let (stamp, clock) = self.identity();
        let id = format!("chatcmpl-{stamp}");
        let include_usage = input.stream_options.is_some_and(|o| o.include_usage);
        life.admitted();
        life.running();
        if input.stream && tools.is_some() {
            // A declared tool may answer with a call, so the stream holds the
            // text until the turn is complete and then sends either content
            // or one complete tool_calls delta.
            let wire = Sse::new(req, id, clock, self.model);
            let mut held = String::new();
            let bound = self.admission.limits().max_stream_buffer_bytes;
            let overflow = std::cell::Cell::new(false);
            let result = backend.stream(&messages, max_new, &mut |text| {
                if held.len() + text.len() > bound {
                    overflow.set(true);
                    return Err(io::Error::other("stream buffer bound exceeded"));
                }
                held.push_str(text);
                Ok(())
            });
            let result = if overflow.get() {
                Err(StreamFailure::Inference(Failure::StreamBuffer))
            } else {
                result
            };
            let outcome = wire.end_tools(result, &held, &stamp, include_usage);
            life.terminate(Terminal::from_outcome(&outcome));
            return Ok(outcome);
        }
        if input.stream {
            let mut wire = Sse::new(req, id, clock, self.model);
            let result = drive_stream(backend, &messages, max_new, |text| wire.content(text));
            let outcome = wire.end(result, include_usage);
            life.terminate(Terminal::from_outcome(&outcome));
            return Ok(outcome);
        }
        let result = match backend.complete(&messages, max_new) {
            Err(err) => failed(err),
            Ok(answer) => {
                let (content, calls) = if tools.is_some() {
                    split_tool_calls(&answer.text)
                } else {
                    (answer.text.clone(), Vec::new())
                };
                let (finish, message) = if calls.is_empty() {
                    (
                        finish_reason(&answer.stop).0,
                        json!({"role":"assistant","content":content}),
                    )
                } else {
                    let calls: Vec<Value> = calls
                        .into_iter()
                        .enumerate()
                        .map(|(i, call)| tool_call_json(&stamp, i, &call))
                        .collect();
                    (
                        "tool_calls",
                        json!({"role":"assistant","content":Value::Null,"tool_calls":calls}),
                    )
                };
                life.terminate(Terminal::Stopped(Some(answer.stop)));
                (
                    200,
                    json!({
                        "id":id,"object":"chat.completion","created":clock,"model":self.model,
                        "choices":[{"index":0,"message":message,"finish_reason":finish}],
                        "usage":usage(answer.prompt_tokens, answer.completion_tokens),
                    }),
                    Some(finish_reason(&answer.stop).1),
                )
            }
        };
        life.terminate(Terminal::from_status(result.0));
        Ok(respond(req, result))
    }

    fn identity(&self) -> (String, u64) {
        let clock = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let seq = self.next.fetch_add(1, Ordering::Relaxed);
        (
            format!("rustilio-{}-{clock}-{seq}", std::process::id()),
            clock,
        )
    }

    fn request_stamp(&self) -> String {
        self.identity().0
    }

    fn require_local(&self, req: &Request) -> Result<(), JsonResponse> {
        if req.remote_addr().is_none_or(|a| !a.ip().is_loopback())
            || !matches!(one_header(req,"Host"), Some(h) if h==format!("127.0.0.1:{}",self.port)||h==format!("localhost:{}",self.port))
            || req.headers().iter().any(|h| h.field.equiv("Origin"))
        {
            return Err(error(
                403,
                "invalid_request_error",
                "local_only",
                "Only local non-browser clients are supported.",
            ));
        }
        Ok(())
    }

    fn read_body(&self, req: &mut Request, is_anthropic: bool) -> Result<Vec<u8>, JsonResponse> {
        if let Err(rejection) = self.exposure.authorize(
            self.port,
            req.remote_addr().map(|a| a.ip()),
            one_header(req, "Host"),
            one_header(req, "Authorization"),
        ) {
            return Err(rejection.into());
        }
        if req.headers().iter().any(|h| h.field.equiv("Origin")) {
            return Err(error(
                403,
                "invalid_request_error",
                "local_only",
                "Only local non-browser clients are supported.",
            ));
        }
        if req.url() != CHAT_PATH && !is_anthropic {
            return Err(error(
                404,
                "invalid_request_error",
                "not_found",
                "Route not found.",
            ));
        }
        if req.method() != &Method::Post {
            return Err(error(
                405,
                "invalid_request_error",
                "method_not_allowed",
                "Use POST for this route.",
            ));
        }
        if !one_header(req, "Content-Type")
            .and_then(|s| s.split(';').next())
            .is_some_and(|s| s.trim().eq_ignore_ascii_case("application/json"))
        {
            return Err(error(
                415,
                "invalid_request_error",
                "unsupported_media_type",
                "Use application/json.",
            ));
        }
        if req
            .headers()
            .iter()
            .any(|h| h.field.equiv("Transfer-Encoding"))
        {
            return Err(error(
                400,
                "invalid_request_error",
                "unsupported_transfer_encoding",
                "Send a bounded Content-Length.",
            ));
        }
        let Some(n) = one_header(req, "Content-Length").and_then(|s| s.parse::<usize>().ok())
        else {
            return Err(error(
                411,
                "invalid_request_error",
                "length_required",
                "Send a Content-Length.",
            ));
        };
        let cap = self.body_limit();
        if n > cap {
            return Err(error(
                413,
                "invalid_request_error",
                "request_too_large",
                &format!("Chat JSON exceeds the served context body bound of {cap} bytes."),
            ));
        }
        let mut body = Vec::with_capacity(n);
        if req
            .as_reader()
            .take(n as u64)
            .read_to_end(&mut body)
            .is_err()
            || body.len() != n
        {
            return Err(error(
                400,
                "invalid_request_error",
                "incomplete_body",
                "Could not read the complete request body.",
            ));
        }
        Ok(body)
    }

    fn parse_openai(
        &self,
        req: &Request,
        body: &[u8],
    ) -> Result<(Input, Option<usize>, Option<String>), JsonResponse> {
        let Ok(input) = serde_json::from_slice::<Input>(body) else {
            return Err(error(
                400,
                "invalid_request_error",
                "invalid_chat_request",
                "Malformed chat JSON or unsupported request field.",
            ));
        };
        if input.model != self.model {
            return Err(error(
                404,
                "invalid_request_error",
                "model_not_found",
                "The requested model is not loaded.",
            ));
        }
        if (!input.stream && input.stream_options.is_some())
            || input.n.is_some_and(|n| n != 1)
            || input
                .chat_template_kwargs
                .as_ref()
                .is_some_and(|t| t.enable_thinking)
        {
            return Err(error(
                400,
                "invalid_request_error",
                "unsupported_chat_option",
                "This endpoint answers one request at a time: n must be 1, stream_options require stream, and thinking is off.",
            ));
        }
        if [input.max_completion_tokens, input.max_tokens]
            .into_iter()
            .flatten()
            .any(|n| n == 0)
        {
            return Err(error(
                400,
                "invalid_request_error",
                "invalid_token_budget",
                "Set a positive token budget; the context bound is applied after the prompt is counted.",
            ));
        }
        // Both spellings are accepted only when they agree; one must not
        // silently win over the other.
        if let (Some(completion), Some(tokens)) = (input.max_completion_tokens, input.max_tokens)
            && completion != tokens
        {
            return Err(error(
                400,
                "invalid_request_error",
                "invalid_token_budget",
                "Conflicting token budgets: max_completion_tokens and max_tokens must match when both are set.",
            ));
        }
        let budget = input.max_completion_tokens.or(input.max_tokens);
        if input.messages.is_empty() || input.messages.len() > 128 {
            return Err(error(
                400,
                "invalid_request_error",
                "invalid_messages",
                "Provide 1 to 128 plain-text messages.",
            ));
        }
        if input.stream && req.http_version() != &tiny_http::HTTPVersion(1, 1) {
            return Err(error(
                400,
                "invalid_request_error",
                "unsupported_stream_http_version",
                "Streaming requires HTTP/1.1.",
            ));
        }
        let tools = match input.tools.as_ref() {
            None | Some(Value::Null) => None,
            Some(Value::Array(items)) if !items.is_empty() => {
                let mut schema = String::new();
                for item in items {
                    let named = item
                        .get("function")
                        .and_then(|f| f.get("name"))
                        .and_then(Value::as_str)
                        .is_some_and(|name| !name.is_empty());
                    if !named {
                        return Err(error(
                            400,
                            "invalid_request_error",
                            "invalid_tools",
                            "Each tool must be a function definition with a non-empty name.",
                        ));
                    }
                    if !schema.is_empty() {
                        schema.push('\n');
                    }
                    schema.push_str(&item.to_string());
                }
                Some(schema)
            }
            Some(_) => {
                return Err(error(
                    400,
                    "invalid_request_error",
                    "invalid_tools",
                    "tools must be a non-empty array of function definitions.",
                ));
            }
        };
        Ok((input, budget, tools))
    }
}

fn drive_stream(
    backend: &impl ChatBackend,
    messages: &[ChatMessage<'_>],
    max_new: usize,
    mut emit: impl FnMut(&str) -> io::Result<()>,
) -> Result<StreamAnswer, StreamFailure> {
    let mut write_failed = false;
    let result = backend.stream(messages, max_new, &mut |text| {
        if write_failed {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        let sent = emit(text);
        write_failed = sent.is_err();
        sent
    });
    if write_failed {
        Err(StreamFailure::Write(io::ErrorKind::BrokenPipe.into()))
    } else {
        result
    }
}

type JsonResponse = (u16, Value, Option<&'static str>);
fn respond(req: Request, response: JsonResponse) -> ServeOutcome {
    respond_with_id(req, response, None)
}
fn respond_with_id(
    req: Request,
    (status, body, stop): JsonResponse,
    id: Option<&str>,
) -> ServeOutcome {
    let mut response = Response::from_string(body.to_string())
        .with_status_code(StatusCode(status))
        .with_header(header("Content-Type", "application/json"))
        .with_header(header("Cache-Control", "no-store"))
        .with_header(header("X-Content-Type-Options", "nosniff"));
    if let Some(stop) = stop {
        response = response.with_header(header("X-Rustilio-Stop-Reason", stop));
    }
    if status == 405 {
        response = response.with_header(header("Allow", "POST"));
    }
    if let Some(id) = id {
        response = response.with_header(header("request-id", id));
    }
    let _ = req.respond(response);
    ServeOutcome::Json(status)
}
fn failure_description(err: Failure) -> (u16, &'static str, &'static str, &'static str) {
    match err {
        Failure::Invalid(msg) => (400, "invalid_request_error", "invalid_messages", msg),
        Failure::Context => (
            400,
            "invalid_request_error",
            "context_length_exceeded",
            "The chat prompt leaves no context room for an answer.",
        ),
        Failure::Backend => (
            503,
            "server_error",
            "inference_failed",
            "The model could not complete the request.",
        ),
        Failure::UnsupportedOutput => (
            502,
            "server_error",
            "unsupported_model_output",
            "The model returned output outside the answer-only contract.",
        ),
        Failure::UnsupportedCount => (
            501,
            "server_error",
            "unsupported_prompt_count",
            "This backend does not support prompt counting.",
        ),
        Failure::UnsupportedStream => (
            400,
            "invalid_request_error",
            "unsupported_chat_option",
            "This backend does not support streaming.",
        ),
        Failure::StreamBuffer => (
            502,
            "server_error",
            "stream_buffer_exceeded",
            "The per-stream buffer bound was exceeded.",
        ),
    }
}
fn failed(err: Failure) -> JsonResponse {
    let (status, kind, code, msg) = failure_description(err);
    error(status, kind, code, msg)
}
fn error(status: u16, kind: &str, code: &str, message: &str) -> JsonResponse {
    (
        status,
        json!({"error":{"type":kind,"code":code,"message":message}}),
        None,
    )
}
/// One parse of the model's answer for tool-call blocks in the pinned dialect.
struct OutCall {
    name: String,
    arguments: String,
}

/// The argument object as compact JSON, parsed from one call's parameters.
fn split_tool_calls(text: &str) -> (String, Vec<OutCall>) {
    const OPEN: &str = "<tool_call>";
    const CLOSE: &str = "</tool_call>";
    let mut calls = Vec::new();
    let mut content = String::new();
    let mut rest = text;
    while let Some(open) = rest.find(OPEN) {
        let after = &rest[open + OPEN.len()..];
        let Some(close) = after.find(CLOSE) else {
            // An unterminated call is answer text, not a call.
            content.push_str(&rest[open..]);
            rest = "";
            break;
        };
        match read_call(&after[..close]) {
            Some(call) => {
                content.push_str(&rest[..open]);
                calls.push(call);
            }
            None => content.push_str(&rest[..open + OPEN.len() + close + CLOSE.len()]),
        }
        rest = &after[close + CLOSE.len()..];
    }
    content.push_str(rest);
    (content.trim().to_string(), calls)
}

fn read_call(inner: &str) -> Option<OutCall> {
    let at = inner.find("<function=")? + "<function=".len();
    let end = at + inner[at..].find('>')?;
    let name = inner[at..end].trim();
    if name.is_empty() {
        return None;
    }
    let mut body = &inner[end + 1..];
    let mut arguments = serde_json::Map::new();
    while let Some(open) = body.find("<parameter=") {
        let key_at = open + "<parameter=".len();
        let key_end = key_at + body[key_at..].find('>')?;
        let key = body[key_at..key_end].trim().to_string();
        let after = &body[key_end + 1..];
        let value_end = after.find("</parameter>")?;
        let raw = after[..value_end].trim();
        let value =
            serde_json::from_str::<Value>(raw).unwrap_or_else(|_| Value::String(raw.to_string()));
        arguments.insert(key, value);
        body = &after[value_end + "</parameter>".len()..];
    }
    Some(OutCall {
        name: name.to_string(),
        arguments: Value::Object(arguments).to_string(),
    })
}

fn tool_call_json(stamp: &str, index: usize, call: &OutCall) -> Value {
    json!({
        "id":format!("call_{stamp}_{index}"),
        "type":"function",
        "function":{"name":call.name,"arguments":call.arguments},
    })
}

fn finish_reason(stop: &Stop) -> (&'static str, &'static str) {
    match stop {
        Stop::Eos => ("stop", "eos"),
        Stop::TokenLimit => ("length", "token_limit"),
        Stop::ContextLimit => ("length", "context_limit"),
    }
}
fn usage(prompt: usize, completion: usize) -> Value {
    json!({"prompt_tokens":prompt,"completion_tokens":completion,"total_tokens":prompt+completion})
}

struct EventWriter {
    req: Option<Request>,
    out: Option<Box<dyn Write + Send>>,
}
impl EventWriter {
    fn new(req: Request) -> Self {
        Self {
            req: Some(req),
            out: None,
        }
    }
    /// The admitted writer, or a broken pipe before `start`.
    fn out(&mut self) -> io::Result<&mut Box<dyn Write + Send>> {
        self.out
            .as_mut()
            .ok_or_else(|| io::Error::new(io::ErrorKind::BrokenPipe, "stream writer after start"))
    }
    /// True on admission. There is no successful transition after a write error.
    fn start(&mut self) -> io::Result<bool> {
        let Some(req) = self.req.take() else {
            return Ok(false);
        };
        let mut out = req.into_writer();
        let date = httpdate::fmt_http_date(SystemTime::now());
        write!(
            out,
            "HTTP/1.1 200 OK\r\nDate: {date}\r\nContent-Type: text/event-stream\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nTransfer-Encoding: chunked\r\n\r\n"
        )?;
        self.out = Some(out);
        Ok(true)
    }
    fn event(&mut self, name: Option<&'static str>, data: &str) -> io::Result<()> {
        let frame = if let Some(name) = name {
            format!("event: {name}\ndata: {data}\n\n")
        } else {
            format!("data: {data}\n\n")
        };
        let out = self.out()?;
        write!(out, "{:x}\r\n{frame}\r\n", frame.len())?;
        out.flush()
    }
    fn end_http(&mut self) -> io::Result<()> {
        let out = self.out()?;
        out.write_all(b"0\r\n\r\n")?;
        out.flush()
    }
}

struct Sse {
    writer: EventWriter,
    id: String,
    clock: u64,
    model: &'static str,
}
impl Sse {
    fn new(req: Request, id: String, clock: u64, model: &'static str) -> Self {
        Self {
            writer: EventWriter::new(req),
            id,
            clock,
            model,
        }
    }
    fn start(&mut self) -> io::Result<()> {
        if self.writer.start()? {
            self.event(
                &self
                    .frame(json!({"role":"assistant","content":""}), Value::Null)
                    .to_string(),
            )?;
        }
        Ok(())
    }
    fn event(&mut self, data: &str) -> io::Result<()> {
        self.writer.event(None, data)
    }
    fn done(&mut self) -> io::Result<()> {
        self.event("[DONE]")?;
        self.writer.end_http()
    }
    fn envelope(&self, choices: Value) -> Value {
        json!({"id":self.id,"object":"chat.completion.chunk","created":self.clock,"model":self.model,"choices":choices})
    }
    fn frame(&self, delta: Value, reason: Value) -> Value {
        self.envelope(json!([{"index":0,"delta":delta,"finish_reason":reason}]))
    }
    fn content(&mut self, text: &str) -> io::Result<()> {
        if text.is_empty() {
            return Ok(());
        }
        self.start()?;
        self.event(&self.frame(json!({"content":text}), Value::Null).to_string())
    }
    /// One complete tool_calls delta followed by the tool_calls finish.
    fn tool_calls(
        &mut self,
        answer: &StreamAnswer,
        calls: &[OutCall],
        stamp: &str,
        split_usage: bool,
    ) -> io::Result<()> {
        self.start()?;
        let calls: Vec<Value> = calls
            .iter()
            .enumerate()
            .map(|(i, call)| {
                let mut value = tool_call_json(stamp, i, call);
                value["index"] = json!(i);
                value
            })
            .collect();
        self.event(
            &self
                .frame(json!({"tool_calls":calls}), Value::Null)
                .to_string(),
        )?;
        self.finish(answer, "tool_calls", split_usage)
    }
    fn success(&mut self, answer: &StreamAnswer, split_usage: bool) -> io::Result<()> {
        self.start()?;
        self.finish(answer, finish_reason(&answer.stop).0, split_usage)
    }
    fn finish(
        &mut self,
        answer: &StreamAnswer,
        reason: &'static str,
        split_usage: bool,
    ) -> io::Result<()> {
        let mut finish = self.frame(json!({}), json!(reason));
        let usage = usage(answer.prompt_tokens, answer.completion_tokens);
        if split_usage {
            self.event(&finish.to_string())?;
            let mut tail = self.envelope(json!([]));
            tail["usage"] = usage;
            self.event(&tail.to_string())?;
        } else {
            finish["usage"] = usage;
            self.event(&finish.to_string())?;
        }
        self.done()
    }
    /// Close a held tool-capable stream: the held text is either the answer
    /// content or one complete tool_calls delta.
    fn end_tools(
        mut self,
        result: Result<StreamAnswer, StreamFailure>,
        held: &str,
        stamp: &str,
        split_usage: bool,
    ) -> ServeOutcome {
        match result {
            Ok(answer) => {
                let (content, calls) = split_tool_calls(held);
                let sent = if calls.is_empty() {
                    self.content(&content)
                        .and_then(|()| self.success(&answer, split_usage))
                } else {
                    self.tool_calls(&answer, &calls, stamp, split_usage)
                };
                match sent {
                    Ok(()) => ServeOutcome::StreamComplete(answer.stop),
                    Err(_) => ServeOutcome::StreamDisconnected,
                }
            }
            Err(StreamFailure::Write(_)) => ServeOutcome::StreamDisconnected,
            Err(StreamFailure::Inference(err)) => {
                let failed = failed(err);
                if let Some(req) = self.writer.req.take() {
                    return respond(req, failed);
                }
                if self
                    .event(&failed.1.to_string())
                    .and_then(|()| self.done())
                    .is_ok()
                {
                    ServeOutcome::StreamFailed
                } else {
                    ServeOutcome::StreamDisconnected
                }
            }
        }
    }
    fn end(
        mut self,
        result: Result<StreamAnswer, StreamFailure>,
        split_usage: bool,
    ) -> ServeOutcome {
        match result {
            Ok(answer) => match self.success(&answer, split_usage) {
                Ok(()) => ServeOutcome::StreamComplete(answer.stop),
                Err(_) => ServeOutcome::StreamDisconnected,
            },
            Err(StreamFailure::Write(_)) => ServeOutcome::StreamDisconnected,
            Err(StreamFailure::Inference(err)) => {
                let failed = failed(err);
                if let Some(req) = self.writer.req.take() {
                    return respond(req, failed);
                }
                if self
                    .event(&failed.1.to_string())
                    .and_then(|()| self.done())
                    .is_ok()
                {
                    ServeOutcome::StreamFailed
                } else {
                    ServeOutcome::StreamDisconnected
                }
            }
        }
    }
}
fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name.as_bytes(), value.as_bytes()).expect("static response header")
}
fn one_header<'a>(req: &'a Request, name: &'static str) -> Option<&'a str> {
    let mut matches = req.headers().iter().filter(|h| h.field.equiv(name));
    let found = matches.next()?;
    matches.next().is_none().then(|| found.value.as_str())
}

/// Open a whole packed artifact and authorize every later read of it: hashed
/// once at startup, then re-checked against the recorded dev/inode and stamp.
fn open_verified_pack(
    pack: &std::path::Path,
    pack_size: u64,
    pack_sha: &str,
) -> crate::Result<impl Fn() -> crate::Result<crate::verified_pack::VerifiedPack> + use<>> {
    use crate::verified_pack::{DigestTable, VerifiedPack};
    use std::fs::File;
    use std::os::unix::fs::MetadataExt;
    use std::sync::Arc;
    fn input(error: io::Error) -> Error {
        Error::Backend(format!("local chat setup: {error}"))
    }
    type Stamp = (u64, u64, u64, SystemTime, i64, i64);
    fn stamp(info: &std::fs::Metadata) -> io::Result<Stamp> {
        Ok((
            info.dev(),
            info.ino(),
            info.len(),
            info.modified()?,
            info.ctime(),
            info.ctime_nsec(),
        ))
    }
    let mut packed = File::open(pack).map_err(input)?;
    let info = packed.metadata().map_err(input)?;
    if !info.is_file() || info.len() != pack_size {
        return Err(Error::Request(
            "local chat requires the exact complete Qwen3.6 GGUF (only the pinned artifact is servable)",
        ));
    }
    let recorded = stamp(&info).map_err(input)?;
    let table = Arc::new(DigestTable::scan(&mut packed, info.len())?);
    if table.whole_hex() != pack_sha {
        return Err(Error::Request(
            "Qwen3.6 GGUF whole-file SHA-256 does not match the pinned artifact",
        ));
    }
    let pack = pack.to_path_buf();
    Ok(move || {
        let info = packed.metadata().map_err(input)?;
        if stamp(&info).map_err(input)? != recorded {
            return Err(Error::Request("the verified artifact file changed"));
        }
        let at_path = std::fs::metadata(&pack).map_err(input)?;
        if (at_path.dev(), at_path.ino()) != (recorded.0, recorded.1) {
            return Err(Error::Request("the verified artifact file changed"));
        }
        // Serve from a verified open file description of the artifact inode
        // (`/proc/self/fd` of the retained handle): the path is never resolved to
        // open a read handle, and each read re-hashes the chunks it serves from.
        VerifiedPack::reopen(&packed, (recorded.0, recorded.1), table.clone())
    })
}

/// Authorize only the exact whole packed artifact for the CLI. The in-process
/// adapter can also be constructed from an independently checked range source.
pub fn serve_verified_model(
    pack: &std::path::Path,
    tokenizer: &std::path::Path,
    port: u16,
    max_context: usize,
) -> crate::Result<()> {
    const PACK_SIZE: u64 = 22_853_663_008;
    const PACK_SHA: &str = "55983c5a75a1ab969824077b3bb3de4146e82a9234072b48ad4e8f92ad3fe9f1";
    fn input(error: io::Error) -> Error {
        Error::Backend(format!("local chat setup: {error}"))
    }
    if !(1..=1024).contains(&max_context) {
        return Err(Error::Request("Qwen3.6 CPU context must be 1 to 1024"));
    }
    let open = open_verified_pack(pack, PACK_SIZE, PACK_SHA)?;
    let tokenizer_path = tokenizer.to_path_buf();
    let server = LoopbackChat::bind(port)
        .map_err(input)?
        .with_context(max_context);
    println!(
        "Local text chat ready: http://127.0.0.1:{0}/v1/chat/completions or http://127.0.0.1:{0}/v1/messages",
        server.port()
    );
    // The prepared model owns `Rc`/`RefCell` state and is not `Send`, so it is
    // built and held entirely inside the inference worker thread; only the
    // `Send` pack opener crosses the thread boundary.
    serve::serve_responsive(&server, move |server, requests| {
        use crate::gguf::{Index, MAX_HEADER_BYTES};
        fn setup(error: Error) -> io::Error {
            io::Error::other(format!("local chat setup: {error:?}"))
        }
        let tokenizer = QwenTokenizer::load(&tokenizer_path).map_err(setup)?;
        let mut pack = open().map_err(setup)?;
        let mut prefix = Vec::new();
        (&mut pack)
            .take(MAX_HEADER_BYTES as u64)
            .read_to_end(&mut prefix)?;
        let index = Index::parse_prefix(&prefix, PACK_SIZE).map_err(setup)?;
        crate::chat_template::ChatTemplate::bind(&index).map_err(setup)?;
        let model = FileBackedQwen36::prepare(&index, open, max_context).map_err(setup)?;
        let backend = QwenAnswer {
            model: &model,
            tokenizer: &tokenizer,
        };
        serve::inference_loop(server, &backend, requests);
        Ok(())
    })
    .map_err(input)
}

#[cfg(feature = "cuda")]
mod settings;
#[cfg(test)]
mod tests;
#[cfg(feature = "cuda")]
pub use settings::{MAX_CONTEXT, Settings};
