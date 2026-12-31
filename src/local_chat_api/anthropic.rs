// spec: qwen36-anthropic-local-messages-01
//! Plain-text Anthropic Messages over the shared local chat transport.
use super::{
    ChatBackend, ChatMessage, EventWriter, JsonResponse, Request, ServeOutcome, Stop, StreamAnswer,
    StreamFailure, drive_stream, error, failed, finish_reason, one_header, respond,
    respond_with_id,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::io;

#[derive(Clone, Copy)]
pub(super) enum Route {
    Messages,
    Count,
}

impl Route {
    pub(super) fn of(url: &str) -> Option<Self> {
        let path = url.split_once('?').map_or(url, |(path, _)| path);
        match path.trim_end_matches('/') {
            "/v1/messages" | "/v1/v1/messages" => Some(Self::Messages),
            "/v1/messages/count_tokens" | "/v1/v1/messages/count_tokens" => Some(Self::Count),
            _ => None,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    model: String,
    system: Option<Text>,
    messages: Vec<Message>,
    thinking: Option<Thinking>,
    max_tokens: Option<usize>,
    stream: Option<bool>,
    temperature: Option<f32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Message {
    role: Role,
    content: Text,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Role {
    User,
    Assistant,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Text {
    String(String),
    Blocks(Vec<Block>),
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum Block {
    Text { text: String },
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum Thinking {
    Disabled {},
}

impl Text {
    fn flatten(self) -> Result<String, JsonResponse> {
        match self {
            Self::String(s) => Ok(s),
            Self::Blocks(blocks) if !blocks.is_empty() => Ok(blocks
                .into_iter()
                .map(|Block::Text { text }| text)
                .collect()),
            Self::Blocks(_) => Err(invalid(
                "invalid_messages",
                "Send a string or at least one text block.",
            )),
        }
    }
}

struct Dialog {
    system: Option<String>,
    turns: Vec<(Role, String)>,
    /// The requested budget, if any; `None` runs the remaining context.
    max_tokens: Option<usize>,
    stream: bool,
}

impl Dialog {
    fn typed(&self) -> Vec<ChatMessage<'_>> {
        self.system
            .as_deref()
            .map(ChatMessage::System)
            .into_iter()
            .chain(self.turns.iter().map(|(role, text)| match role {
                Role::User => ChatMessage::User(text),
                Role::Assistant => ChatMessage::Assistant {
                    content: text,
                    reasoning: None,
                },
            }))
            .collect()
    }
}

fn invalid(code: &str, message: &str) -> JsonResponse {
    error(400, "invalid_request_error", code, message)
}

fn read(
    req: &Request,
    route: Route,
    body: &[u8],
    server: &super::LoopbackChat,
) -> Result<Dialog, JsonResponse> {
    if req
        .url()
        .split_once('?')
        .is_some_and(|(_, query)| !query.is_empty() && query != "beta=true")
    {
        return Err(invalid(
            "unsupported_query",
            "Only the standard Messages route or its beta=true routing alias is supported.",
        ));
    }
    if req
        .headers()
        .iter()
        .any(|h| h.field.equiv("anthropic-beta"))
    {
        return Err(invalid(
            "unsupported_beta",
            "Anthropic beta features are not enabled.",
        ));
    }
    if req
        .headers()
        .iter()
        .any(|h| h.field.equiv("anthropic-version"))
        && !matches!(
            one_header(req, "anthropic-version"),
            Some("2023-06-01" | "2026-10-21")
        )
    {
        return Err(invalid(
            "unsupported_anthropic_version",
            "Use anthropic-version 2023-06-01 or 2026-10-21 for this text subset.",
        ));
    }
    let input: Input = serde_json::from_slice(body).map_err(|_| {
        invalid(
            "invalid_messages_request",
            "Malformed Messages JSON or unsupported request field, block or thinking mode.",
        )
    })?;
    if input.model != server.model {
        return Err(error(
            404,
            "invalid_request_error",
            "model_not_found",
            "The requested model is not loaded.",
        ));
    }
    let max_tokens = match route {
        Route::Messages => match input.max_tokens {
            Some(0) => {
                return Err(invalid(
                    "invalid_token_budget",
                    "Set max_tokens to a positive integer; the context bound is applied after the prompt is counted.",
                ));
            }
            other => other,
        },
        Route::Count
            if input.max_tokens.is_some()
                || input.stream.is_some()
                || input.temperature.is_some() =>
        {
            return Err(invalid(
                "unsupported_count_option",
                "Token counting only accepts model, text messages, system, and disabled thinking.",
            ));
        }
        Route::Count => None,
    };
    if input.temperature.is_some_and(|t| t != 0.) {
        return Err(invalid(
            "unsupported_sampling",
            "Only greedy decoding is supported.",
        ));
    }
    let stream = input.stream.unwrap_or(false);
    if stream && req.http_version() != &tiny_http::HTTPVersion(1, 1) {
        return Err(invalid(
            "unsupported_stream_http_version",
            "Streaming requires HTTP/1.1.",
        ));
    }
    if input.messages.len() + usize::from(input.system.is_some()) > 128
        || !matches!(input.messages.last().map(|m| m.role), Some(Role::User))
        || input.messages.iter().enumerate().any(|(i, m)| {
            m.role
                != if i % 2 == 0 {
                    Role::User
                } else {
                    Role::Assistant
                }
        })
    {
        return Err(invalid(
            "invalid_messages",
            "Use a bounded alternating text history beginning and ending with a user turn.",
        ));
    }
    // No thinking variants other than Disabled deserialize. Omission follows
    // the explicitly answer-only policy, analogous to Strata's on_request mode.
    let _thinking = input.thinking;
    let system = input.system.map(Text::flatten).transpose()?;
    let turns = input
        .messages
        .into_iter()
        .map(|m| Ok((m.role, m.content.flatten()?)))
        .collect::<Result<_, JsonResponse>>()?;
    Ok(Dialog {
        system,
        turns,
        max_tokens,
        stream,
    })
}

pub(super) fn respond_error(
    req: Request,
    (status, response, _): JsonResponse,
    stamp: &str,
) -> ServeOutcome {
    let request_id = format!("req_{stamp}");
    let mut detail = response["error"].clone();
    detail["type"] = json!(match status {
        403 => "permission_error",
        404 => "not_found_error",
        413 => "request_too_large",
        // The pinned server preserves server_error on its own 502/503 path.
        502 | 503 => "server_error",
        500..=599 => "api_error",
        _ => "invalid_request_error",
    });
    respond_with_id(
        req,
        (
            status,
            json!({"type":"error","error":detail,"request_id":request_id}),
            None,
        ),
        Some(&request_id),
    )
}

pub(super) fn serve(
    req: Request,
    route: Route,
    body: &[u8],
    stamp: &str,
    server: &super::LoopbackChat,
    backend: &impl ChatBackend,
    life: &mut super::Lifecycle,
) -> ServeOutcome {
    let model = server.model;
    let dialog = match read(&req, route, body, server) {
        Ok(parsed) => parsed,
        Err(err) => {
            life.terminate(super::Terminal::from_status(err.0));
            return respond_error(req, err, stamp);
        }
    };
    life.validated();
    let _permit = match server.try_admit(life) {
        Ok(permit) => permit,
        Err(response) => return respond_error(req, response, stamp),
    };
    life.admitted();
    life.running();
    let typed = dialog.typed();
    if matches!(route, Route::Count) {
        return match backend.count_prompt(&typed) {
            Ok(tokens) => {
                life.terminate(super::Terminal::Stopped(None));
                respond(req, (200, json!({"input_tokens":tokens}), None))
            }
            Err(err) => {
                let response = failed(err);
                life.terminate(super::Terminal::from_status(response.0));
                respond_error(req, response, stamp)
            }
        };
    }
    let max_tokens = match server.budget(backend, &typed, dialog.max_tokens) {
        Ok(max_tokens) => max_tokens,
        Err(response) => {
            life.terminate(super::Terminal::from_status(response.0));
            return respond_error(req, response, stamp);
        }
    };
    let id = format!("msg_{stamp}");
    // This request's own rows carry this id: entering the scope before the
    // backend runs makes its cache pair join the served row printed below.
    let _request = super::served::scope(&id);
    if dialog.stream {
        let prompt_tokens = match backend.count_prompt(&typed) {
            Ok(tokens) => tokens,
            Err(err) => {
                let response = failed(err);
                life.terminate(super::Terminal::from_status(response.0));
                return respond_error(req, response, stamp);
            }
        };
        let first_content: super::served::FirstContent =
            std::rc::Rc::new(std::cell::Cell::new(None));
        let mut wire =
            MessagesStream::new(req, id.clone(), prompt_tokens, model, first_content.clone());
        let result = drive_stream(backend, &typed, max_tokens, |text| wire.content(text));
        let served = result.as_ref().ok().map(super::ServedAnswer::from);
        let outcome = wire.end(stamp, result);
        life.terminate(super::Terminal::from_outcome(&outcome));
        super::report_served(&id, life, &first_content, served, "stream");
        return outcome;
    }
    match backend.complete(&typed, max_tokens) {
        Ok(answer) => {
            let blocks = if answer.text.is_empty() {
                json!([])
            } else {
                json!([{"type":"text","text":answer.text}])
            };
            life.terminate(super::Terminal::Stopped(Some(answer.stop)));
            let none: super::served::FirstContent = std::rc::Rc::new(std::cell::Cell::new(None));
            super::report_served(
                &id,
                life,
                &none,
                Some(super::ServedAnswer::from(&answer)),
                "json",
            );
            respond(
                req,
                (
                    200,
                    message(
                        &id,
                        model,
                        blocks,
                        Some(&answer.stop),
                        answer.prompt_tokens,
                        answer.completion_tokens,
                    ),
                    Some(finish_reason(&answer.stop).1),
                ),
            )
        }
        Err(err) => {
            let response = failed(err);
            life.terminate(super::Terminal::from_status(response.0));
            respond_error(req, response, stamp)
        }
    }
}

fn message(
    id: &str,
    model: &'static str,
    content: Value,
    stop: Option<&Stop>,
    prompt: usize,
    completion: usize,
) -> Value {
    json!({"id":id,"type":"message","role":"assistant","model":model,"content":content,
        "stop_reason":stop.map(stop_reason),"stop_sequence":null,"usage":usage(prompt,completion)})
}

fn stop_reason(stop: &Stop) -> &'static str {
    match stop {
        Stop::Eos => "end_turn",
        Stop::TokenLimit | Stop::ContextLimit => "max_tokens",
    }
}

fn usage(prompt: usize, completion: usize) -> Value {
    // This runtime does not implement a prompt cache. Do not claim that the
    // prefill created or read cache entries just to match Strata's accounting.
    json!({"input_tokens":prompt,"output_tokens":completion,"cache_creation_input_tokens":0,"cache_read_input_tokens":0})
}

struct MessagesStream {
    out: EventWriter,
    id: String,
    model: &'static str,
    prompt: usize,
    block_open: bool,
    /// Same first-token observation as the OpenAI surface: the first text delta
    /// is the only honest first-token point.
    first_content: super::served::FirstContent,
}

impl MessagesStream {
    fn new(
        req: Request,
        id: String,
        prompt: usize,
        model: &'static str,
        first_content: super::served::FirstContent,
    ) -> Self {
        Self {
            out: EventWriter::new(req),
            id,
            model,
            prompt,
            block_open: false,
            first_content,
        }
    }

    fn send(&mut self, name: &'static str, data: Value) -> io::Result<()> {
        self.out.event(Some(name), &data.to_string())
    }

    fn start(&mut self) -> io::Result<()> {
        if self.out.start()? {
            self.send("message_start",json!({"type":"message_start","message":message(&self.id,self.model,json!([]),None,self.prompt,0)}))?;
        }
        Ok(())
    }

    fn content(&mut self, text: &str) -> io::Result<()> {
        if text.is_empty() {
            return Ok(());
        }
        self.start()?;
        if !self.block_open {
            self.send("content_block_start",json!({"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}))?;
            self.block_open = true;
        }
        self.send("content_block_delta",json!({"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":text}}))?;
        if self.first_content.get().is_none() {
            self.first_content.set(Some(std::time::Instant::now()));
        }
        Ok(())
    }

    fn success(&mut self, answer: &StreamAnswer) -> io::Result<()> {
        self.start()?;
        if self.block_open {
            self.send(
                "content_block_stop",
                json!({"type":"content_block_stop","index":0}),
            )?;
        }
        self.send("message_delta",json!({"type":"message_delta","delta":{"stop_reason":stop_reason(&answer.stop),"stop_sequence":null},"usage":usage(self.prompt,answer.completion_tokens)}))?;
        self.send("message_stop", json!({"type":"message_stop"}))?;
        self.out.end_http()
    }

    fn inference_failed(&mut self, stamp: &str, response: JsonResponse) -> ServeOutcome {
        if let Some(req) = self.out.req.take() {
            return respond_error(req, response, stamp);
        }
        let mut detail = response.1["error"].clone();
        detail["type"] = json!("api_error");
        if self
            .send("error", json!({"type":"error","error":detail}))
            .and_then(|()| self.out.end_http())
            .is_ok()
        {
            ServeOutcome::StreamFailed
        } else {
            ServeOutcome::StreamDisconnected
        }
    }

    fn end(mut self, stamp: &str, result: Result<StreamAnswer, StreamFailure>) -> ServeOutcome {
        match result {
            // A divergent count must not yield a successful response with
            // inconsistent token accounting, even with a custom backend.
            Ok(answer) if answer.prompt_tokens != self.prompt => self.inference_failed(
                stamp,
                error(
                    503,
                    "server_error",
                    "inconsistent_prompt_count",
                    "The prompt count did not match generation.",
                ),
            ),
            Ok(answer) => match self.success(&answer) {
                Ok(()) => ServeOutcome::StreamComplete(answer.stop),
                Err(_) => ServeOutcome::StreamDisconnected,
            },
            Err(StreamFailure::Inference(err)) => self.inference_failed(stamp, failed(err)),
            Err(StreamFailure::Write(_)) => ServeOutcome::StreamDisconnected,
        }
    }
}
