// spec: qwen36-local-chat-api-01, qwen36-local-chat-api-02, qwen36-local-chat-stream-01, qwen36-standard-sdk-interop-01
//! Loopback-only, answer-only chat using the prepared Qwen3.6 runtime.
use crate::{
    Error, PreparedModel, Stop, Token,
    qwen36_chat::{ChatMessage, ChatOptions, ChatPrompt},
    qwen36_generate::FileBackedQwen36,
    qwen36_tokenizer::{Qwen36Tokenizer, TEXT_IDS},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    io::{self, Read, Seek, Write},
    net::{Ipv4Addr, SocketAddrV4, TcpListener},
    time::{SystemTime, UNIX_EPOCH},
};
use tiny_http::{Header, Method, Request, Response, Server, StatusCode};

mod anthropic;
#[cfg(feature = "cuda")]
mod qwen35;
#[cfg(feature = "cuda")]
pub use qwen35::{QWEN35_MODEL_ID, Qwen35Answer, serve_verified_qwen35};

pub const MODEL_ID: &str = "qwen3.6-35b-a3b";
const CHAT_PATH: &str = "/v1/chat/completions";
const MAX_BODY: usize = 64 * 1024;
const MAX_NEW: usize = 96;
const ANSWER: ChatOptions = ChatOptions {
    enable_thinking: false,
    preserve_thinking: false,
};

/// A request peer is accepted from loopback always, and from the shared
/// address block `100.64.0.0/10` only when the server was explicitly bound to a
/// non-loopback address: a mesh-bind operator has opted into mesh clients, and
/// the Host check still requires the bound address.
fn peer_allowed(peer: std::net::IpAddr, bind_ip: Ipv4Addr) -> bool {
    if peer.is_loopback() {
        return true;
    }
    let std::net::IpAddr::V4(v4) = peer else {
        return false;
    };
    let [first, second, ..] = v4.octets();
    !bind_ip.is_loopback() && first == 100 && (64..=127).contains(&second)
}

pub struct LoopbackChat {
    server: Server,
    port: u16,
    bind_ip: Ipv4Addr,
    model: &'static str,
    next: std::cell::Cell<u64>,
}

pub struct QwenAnswer<'a, 'i, F> {
    pub model: &'a FileBackedQwen36<'i, F>,
    pub tokenizer: &'a Qwen36Tokenizer,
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
}

impl SafeText {
    fn new(tokenizer: &Qwen36Tokenizer) -> Self {
        Self::from_markers(tokenizer.control_tokens().collect())
    }
    fn from_markers(markers: Vec<String>) -> Self {
        let longest_marker = longest_marker(&markers);
        Self {
            emitted: String::new(),
            markers,
            longest_marker,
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
    temperature: Option<f32>,
    chat_template_kwargs: Option<Template>,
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Message {
    role: Role,
    content: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Role {
    System,
    Developer,
    User,
    Assistant,
}
impl Message {
    fn typed(&self) -> ChatMessage<'_> {
        match self.role {
            Role::System => ChatMessage::System(&self.content),
            Role::Developer => ChatMessage::Developer(&self.content),
            Role::User => ChatMessage::User(&self.content),
            Role::Assistant => ChatMessage::Assistant {
                content: &self.content,
                reasoning: None,
            },
        }
    }
}

impl LoopbackChat {
    /// A port of zero asks the OS for an available loopback port. The bind
    /// address is loopback unless `RUSTILIO_CHAT_BIND` names another IPv4
    /// address (for example a private mesh address); a request is still
    /// accepted only when its Host header names the bound address or loopback,
    /// so the anti-rebinding guard holds on either bind form.
    pub fn bind(port: u16) -> io::Result<Self> {
        Self::bind_named(port, MODEL_ID)
    }
    pub fn bind_named(port: u16, model: &'static str) -> io::Result<Self> {
        let bind_ip = match std::env::var("RUSTILIO_CHAT_BIND") {
            Ok(raw) => raw.parse::<Ipv4Addr>().map_err(|_| {
                io::Error::other("RUSTILIO_CHAT_BIND must be a dotted IPv4 address")
            })?,
            Err(_) => Ipv4Addr::LOCALHOST,
        };
        let listener = TcpListener::bind(SocketAddrV4::new(bind_ip, port))?;
        let port = listener.local_addr()?.port();
        let server = Server::from_listener(listener, None).map_err(io::Error::other)?;
        Ok(Self {
            server,
            port,
            bind_ip,
            model,
            next: std::cell::Cell::new(0),
        })
    }
    pub fn port(&self) -> u16 {
        self.port
    }
    pub fn serve_one(&self, backend: &impl ChatBackend) -> io::Result<ServeOutcome> {
        let mut req = self.server.recv()?;
        let anthropic = anthropic::Route::of(req.url());
        let body = match self.read_body(&mut req, anthropic.is_some()) {
            Ok(body) => body,
            Err(err) => {
                return Ok(if anthropic.is_some() {
                    anthropic::respond_error(req, err, &self.request_stamp())
                } else {
                    respond(req, err)
                });
            }
        };
        if let Some(route) = anthropic {
            return Ok(anthropic::serve(
                req,
                route,
                &body,
                &self.request_stamp(),
                self.model,
                backend,
            ));
        }
        let (input, max_new) = match Self::parse_openai(&req, &body, self.model) {
            Ok(parsed) => parsed,
            Err(err) => return Ok(respond(req, err)),
        };
        let messages: Vec<_> = input.messages.iter().map(Message::typed).collect();
        let (stamp, clock) = self.identity();
        let id = format!("chatcmpl-{stamp}");
        if input.stream {
            let mut wire = Sse::new(req, id, clock, self.model);
            let result = drive_stream(backend, &messages, max_new, |text| wire.content(text));
            return Ok(wire.end(
                result,
                input.stream_options.is_some_and(|o| o.include_usage),
            ));
        }
        let result = match backend.complete(&messages, max_new) {
            Err(err) => failed(err),
            Ok(answer) => {
                let (finish, why) = finish_reason(&answer.stop);
                (
                    200,
                    json!({
                        "id":id,"object":"chat.completion","created":clock,"model":self.model,
                        "choices":[{"index":0,"message":{"role":"assistant","content":answer.text},"finish_reason":finish}],
                        "usage":usage(answer.prompt_tokens, answer.completion_tokens),
                    }),
                    Some(why),
                )
            }
        };
        Ok(respond(req, result))
    }

    fn identity(&self) -> (String, u64) {
        let clock = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let seq = self.next.get();
        self.next.set(seq.wrapping_add(1));
        (
            format!("rustilio-{}-{clock}-{seq}", std::process::id()),
            clock,
        )
    }

    fn request_stamp(&self) -> String {
        self.identity().0
    }

    fn read_body(&self, req: &mut Request, is_anthropic: bool) -> Result<Vec<u8>, JsonResponse> {
        if req
            .remote_addr()
            .is_none_or(|a| !peer_allowed(a.ip(), self.bind_ip))
            || !matches!(one_header(req,"Host"), Some(h) if h==format!("127.0.0.1:{}",self.port)||h==format!("localhost:{}",self.port)||h==format!("{}:{}",self.bind_ip,self.port))
            || req.headers().iter().any(|h| h.field.equiv("Origin"))
        {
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
        if n > MAX_BODY {
            return Err(error(
                413,
                "invalid_request_error",
                "request_too_large",
                "Chat JSON exceeds 64 KiB.",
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
        req: &Request,
        body: &[u8],
        model: &'static str,
    ) -> Result<(Input, usize), JsonResponse> {
        let Ok(input) = serde_json::from_slice::<Input>(body) else {
            return Err(error(
                400,
                "invalid_request_error",
                "invalid_chat_request",
                "Malformed chat JSON or unsupported request field.",
            ));
        };
        if input.model != model {
            return Err(error(
                404,
                "invalid_request_error",
                "model_not_found",
                "The requested model is not loaded.",
            ));
        }
        if (!input.stream && input.stream_options.is_some())
            || input.n.is_some_and(|n| n != 1)
            || input.temperature.is_some_and(|t| t != 0.)
            || input
                .chat_template_kwargs
                .as_ref()
                .is_some_and(|t| t.enable_thinking)
        {
            return Err(error(
                400,
                "invalid_request_error",
                "unsupported_chat_option",
                "This endpoint supports one greedy, answer-only completion.",
            ));
        }
        if [input.max_completion_tokens, input.max_tokens]
            .into_iter()
            .flatten()
            .any(|n| !(1..=MAX_NEW).contains(&n))
        {
            return Err(error(
                400,
                "invalid_request_error",
                "invalid_token_budget",
                "Set a positive token budget no greater than 96.",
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
        let Some(max_new) = input.max_completion_tokens.or(input.max_tokens) else {
            return Err(error(
                400,
                "invalid_request_error",
                "token_budget_required",
                "Specify max_completion_tokens or max_tokens.",
            ));
        };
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
        Ok((input, max_new))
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
    fn success(&mut self, answer: &StreamAnswer, split_usage: bool) -> io::Result<()> {
        self.start()?;
        let mut finish = self.frame(json!({}), json!(finish_reason(&answer.stop).0));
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
    use crate::gguf::{Index, MAX_HEADER_BYTES};
    use crate::qwen36_chat::Qwen36Chat;
    const PACK_SIZE: u64 = 22_853_663_008;
    const PACK_SHA: &str = "55983c5a75a1ab969824077b3bb3de4146e82a9234072b48ad4e8f92ad3fe9f1";
    fn input(error: io::Error) -> Error {
        Error::Backend(format!("local chat setup: {error}"))
    }
    if !(1..=1024).contains(&max_context) {
        return Err(Error::Request("Qwen3.6 CPU context must be 1 to 1024"));
    }
    let open = open_verified_pack(pack, PACK_SIZE, PACK_SHA)?;
    let tokenizer = Qwen36Tokenizer::load(tokenizer)?;
    let mut pack = open()?;
    let mut prefix = Vec::new();
    (&mut pack)
        .take(MAX_HEADER_BYTES as u64)
        .read_to_end(&mut prefix)
        .map_err(input)?;
    let index = Index::parse_prefix(&prefix, PACK_SIZE)?;
    Qwen36Chat::bind(&index)?;
    let model = FileBackedQwen36::prepare(&index, open, max_context)?;
    let backend = QwenAnswer {
        model: &model,
        tokenizer: &tokenizer,
    };
    let server = LoopbackChat::bind(port).map_err(input)?;
    println!(
        "Local text chat ready: http://127.0.0.1:{0}/v1/chat/completions or http://127.0.0.1:{0}/v1/messages",
        server.port()
    );
    loop {
        server.serve_one(&backend).map_err(input)?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{IpAddr, Ipv4Addr};

    #[test]
    fn a_mesh_peer_is_admitted_only_on_an_explicit_mesh_bind() {
        let peer = IpAddr::V4(Ipv4Addr::new(100, 102, 35, 8));
        let loopback_bind = Ipv4Addr::LOCALHOST;
        let mesh_bind = Ipv4Addr::new(100, 102, 35, 72);
        assert!(!peer_allowed(peer, loopback_bind));
        assert!(peer_allowed(peer, mesh_bind));
        assert!(peer_allowed(IpAddr::V4(Ipv4Addr::LOCALHOST), loopback_bind));
        assert!(!peer_allowed(
            IpAddr::V4(Ipv4Addr::new(192, 168, 1, 9)),
            mesh_bind
        ));
    }

    #[test]
    fn text_gate_withholds_fragmented_control_and_incomplete_scalars() {
        let new = || SafeText::from_markers(vec!["<think>".into(), "</think>".into()]);
        let mut got = Vec::new();
        let mut gate = new();
        {
            let mut emit = |s: &str| {
                got.push(s.to_string());
                Ok(())
            };
            gate.send("Hello <thi", false, &mut emit).unwrap();
            assert!(matches!(
                gate.send("Hello <think>", false, &mut emit),
                Err(StreamFailure::Inference(Failure::UnsupportedOutput))
            ));
        }
        assert_eq!(got, ["Hello "]);

        got.clear();
        let mut gate = new();
        {
            let mut emit = |s: &str| {
                got.push(s.to_string());
                Ok(())
            };
            gate.send("ok\u{FFFD}", false, &mut emit).unwrap();
            gate.send("ok✓<th", false, &mut emit).unwrap();
            gate.send("ok✓<the", false, &mut emit).unwrap();
            gate.send("ok✓<the", true, &mut emit).unwrap();
        }
        assert_eq!(got, ["ok", "✓", "<the"]);

        let mut gate = new();
        let mut emit = |_: &str| -> io::Result<()> { panic!("incomplete marker cannot escape") };
        assert!(matches!(
            gate.send("</thi", true, &mut emit),
            Err(StreamFailure::Inference(Failure::UnsupportedOutput))
        ));
    }

    #[test]
    fn json_and_stream_share_the_terminal_answer_only_verdict() {
        let markers = vec!["<think>".to_string(), "</think>".to_string()];
        let longest = longest_marker(&markers);
        let table = [
            ("hello", false),
            ("hello <think>", true),
            ("hello <think", true),
            ("x</think", true),
            ("ends with <", true),
            ("<", true),
            ("a < b", false),
            ("<think>ok</think>", true),
            ("price <10 and <20", false),
        ];
        for (text, expect_reject) in table {
            // JSON surface: whole-text policy.
            let json_rejects =
                contains_marker(text, &markers) || marker_prefix_hold(text, &markers, longest) != 0;
            // Stream surface: SafeText at terminal.
            let mut gate = SafeText::from_markers(markers.clone());
            let mut emit = |_: &str| Ok(());
            let stream_rejects = matches!(
                gate.send(text, true, &mut emit),
                Err(StreamFailure::Inference(Failure::UnsupportedOutput))
            );
            assert_eq!(json_rejects, stream_rejects, "verdict split for {text:?}");
            assert_eq!(json_rejects, expect_reject, "policy drift for {text:?}");
        }
    }

    #[test]
    fn answer_only_rejects_control_and_reserved_rows() {
        assert!(TEXT_IDS.contains(&0));
        assert!(TEXT_IDS.contains(&248043));
        assert!(!TEXT_IDS.contains(&248044));
        assert!(!TEXT_IDS.contains(&248069));
        // Reserved output rows without raw-tokenizer entries.
        assert!(!TEXT_IDS.contains(&248070));
        assert!(!TEXT_IDS.contains(&248319));
        assert!(!TEXT_IDS.contains(&248320));
    }

    #[test]
    fn verified_pack_rejects_wrong_digest_and_later_rewrites() {
        use sha2::{Digest, Sha256};
        use std::os::unix::fs::MetadataExt;
        fn must_fail<T>(result: Result<T, Error>, what: &str) -> Error {
            match result {
                Err(e) => e,
                Ok(_) => panic!("{what}: must fail closed"),
            }
        }
        let dir =
            std::env::temp_dir().join(format!("rustilio-verified-pack-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("pack.bin");
        std::fs::write(&path, b"verified bytes").unwrap();
        let good_sha = format!("{:x}", Sha256::digest(b"verified bytes"));

        // Wrong digest and wrong size fail closed before any handle is issued.
        let err = must_fail(open_verified_pack(&path, 14, "00"), "wrong digest");
        assert!(matches!(err, Error::Request(_)), "{err:?}");
        let err = must_fail(open_verified_pack(&path, 15, &good_sha), "wrong size");
        assert!(matches!(err, Error::Request(_)), "{err:?}");

        let open = match open_verified_pack(&path, 14, &good_sha) {
            Ok(open) => open,
            Err(e) => panic!("right digest must verify: {e:?}"),
        };
        let original = std::fs::metadata(&path).unwrap();
        let mut got = String::new();
        match open() {
            Ok(mut f) => {
                let seen = f.file().metadata().unwrap();
                assert_eq!(
                    (seen.dev(), seen.ino()),
                    (original.dev(), original.ino()),
                    "the factory must hand out the verified inode, not a path reopen"
                );
                f.read_to_string(&mut got).unwrap();
            }
            Err(e) => panic!("fresh open must succeed: {e:?}"),
        }
        assert_eq!(got, "verified bytes");

        // In-place rewrite with mtime restored fails closed — at the open-time
        // ctime check on the retained handle, or, if a coarse-timestamp tick
        // hides that, at the read when the served chunk is re-hashed. Either is
        // honest; at least one must fire.
        let before = original.modified().unwrap();
        {
            let mut w = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
            w.write_all(b"tampered bytes").unwrap();
            w.set_modified(before).unwrap();
        }
        let rewritten = std::fs::metadata(&path).unwrap();
        assert_eq!(rewritten.len(), original.len(), "same size, same inode");
        let ino = rewritten.ino();
        assert_eq!(ino, original.ino(), "in-place rewrite keeps the inode");
        assert_eq!(
            rewritten.modified().unwrap(),
            before,
            "mtime was restored; rejection must come from ctime or the re-hashed read"
        );
        match open() {
            Err(err) => assert!(matches!(err, Error::Request(_)), "{err:?}"),
            Ok(mut pack) => {
                let mut sink = String::new();
                let err = pack
                    .read_to_string(&mut sink)
                    .expect_err("in-place rewrite must fail closed at the factory or the read");
                assert_eq!(err.kind(), std::io::ErrorKind::InvalidData, "{err:?}");
            }
        }

        // A pristine verified pack: same-size path swap onto a different inode
        // with mtime restored fails immediately on dev/ino identity alone.
        let swap_dir = dir.join("swap");
        std::fs::create_dir_all(&swap_dir).unwrap();
        let swap_path = swap_dir.join("pack.bin");
        std::fs::write(&swap_path, b"verified bytes").unwrap();
        let swap_open = match open_verified_pack(&swap_path, 14, &good_sha) {
            Ok(open) => open,
            Err(e) => panic!("right digest must verify: {e:?}"),
        };
        let swap_original = std::fs::metadata(&swap_path).unwrap();
        let before_swap = swap_original.modified().unwrap();
        let swap = swap_dir.join("other.bin");
        std::fs::write(&swap, b"tampered bytes").unwrap();
        {
            let w = std::fs::OpenOptions::new().write(true).open(&swap).unwrap();
            w.set_modified(before_swap).unwrap();
        }
        let replacement = std::fs::metadata(&swap).unwrap();
        let len = replacement.len();
        assert_eq!(len, swap_original.len(), "replacement must be same size");
        assert_eq!(
            replacement.modified().unwrap(),
            before_swap,
            "replacement mtime was restored"
        );
        assert_ne!(
            replacement.ino(),
            swap_original.ino(),
            "replacement must be a new inode"
        );
        std::fs::rename(&swap, &swap_path).unwrap();
        let err = must_fail(swap_open(), "same-size path swap");
        assert!(matches!(err, Error::Request(_)), "{err:?}");

        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    #[ignore = "requires the pinned official Qwen3.6 tokenizer.json (RUSTILIO_QWEN36_TOKENIZER)"]
    fn every_control_marker_reencodes_to_its_own_id() {
        let path = std::env::var("RUSTILIO_QWEN36_TOKENIZER").unwrap();
        let tokenizer = Qwen36Tokenizer::load(std::path::Path::new(&path)).unwrap();
        for (id, marker) in crate::qwen36_tokenizer::CONTROL_IDS.zip(tokenizer.control_tokens()) {
            let enc = tokenizer.encode(&marker).unwrap();
            assert_eq!(enc, [id], "marker {marker:?}");
        }
    }
}
