//! Loopback-only, answer-only, non-streaming chat using the prepared Qwen3.6 runtime.
use crate::{
    Error, PreparedModel, Stop,
    qwen36_chat::{ChatMessage, ChatOptions},
    qwen36_generate::FileBackedQwen36,
    qwen36_tokenizer::Qwen36Tokenizer,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    io::{self, Read, Seek},
    net::{Ipv4Addr, SocketAddrV4, TcpListener},
    time::{SystemTime, UNIX_EPOCH},
};
use tiny_http::{Header, Method, Request, Response, Server, StatusCode};

pub const MODEL_ID: &str = "qwen3.6-35b-a3b";
const CHAT_PATH: &str = "/v1/chat/completions";
const MAX_BODY: usize = 64 * 1024;
const MAX_NEW: usize = 32;
const ANSWER: ChatOptions = ChatOptions {
    enable_thinking: false,
    preserve_thinking: false,
};

pub struct LoopbackChat {
    server: Server,
    port: u16,
    next: std::cell::Cell<u64>,
}

pub struct QwenAnswer<'a, 'i, F> {
    pub model: &'a FileBackedQwen36<'i, F>,
    pub tokenizer: &'a Qwen36Tokenizer,
}

pub trait ChatBackend {
    fn complete(&self, messages: &[ChatMessage<'_>], max_new: usize) -> Result<Answer, Failure>;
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
}

impl<F, R> ChatBackend for QwenAnswer<'_, '_, F>
where
    F: Fn() -> crate::Result<R>,
    R: Read + Seek + 'static,
{
    fn complete(&self, messages: &[ChatMessage<'_>], max_new: usize) -> Result<Answer, Failure> {
        let prompt = self
            .model
            .chat_prompt(self.tokenizer, messages, ANSWER)
            .map_err(|e| match e {
                Error::Request(msg) => Failure::Invalid(msg),
                _ => Failure::Backend,
            })?;
        if prompt.ids.len() >= self.model.spec().max_context {
            return Err(Failure::Context);
        }
        let output = self
            .model
            .generate_chat_prompt(self.tokenizer, &prompt, max_new)
            .map_err(|_| Failure::Backend)?;
        // Do not represent protocol or reasoning control as assistant content,
        // including markers assembled from several ordinary generated pieces.
        let marked = self
            .tokenizer
            .encode(&output.text)
            .map_err(|_| Failure::Backend)?;
        if output
            .generation
            .tokens
            .iter()
            .chain(&marked)
            .any(|&id| (248044..=248069).contains(&id))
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
    n: Option<u32>,
    temperature: Option<f32>,
    chat_template_kwargs: Option<Template>,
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
    /// A port of zero asks the OS for an available loopback port. No nonlocal
    /// bind form exists in this API.
    pub fn bind(port: u16) -> io::Result<Self> {
        let listener = TcpListener::bind(SocketAddrV4::new(Ipv4Addr::LOCALHOST, port))?;
        let port = listener.local_addr()?.port();
        let server = Server::from_listener(listener, None).map_err(io::Error::other)?;
        Ok(Self {
            server,
            port,
            next: std::cell::Cell::new(0),
        })
    }
    pub fn port(&self) -> u16 {
        self.port
    }
    pub fn serve_one(&self, backend: &impl ChatBackend) -> io::Result<()> {
        let mut req = self.server.recv()?;
        let (status, json, stop) = self.handle(&mut req, backend);
        let mut response = Response::from_string(json.to_string())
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
        // A disconnected loopback client must not end the server loop.
        let _ = req.respond(response);
        Ok(())
    }
    fn handle(
        &self,
        req: &mut Request,
        backend: &impl ChatBackend,
    ) -> (u16, Value, Option<&'static str>) {
        if req.remote_addr().is_none_or(|a| !a.ip().is_loopback())
            || !matches!(one_header(req,"Host"), Some(h) if h==format!("127.0.0.1:{}",self.port)||h==format!("localhost:{}",self.port))
            || req.headers().iter().any(|h| h.field.equiv("Origin"))
        {
            return error(
                403,
                "invalid_request_error",
                "local_only",
                "Only local non-browser clients are supported.",
            );
        }
        if req.url() != CHAT_PATH {
            return error(
                404,
                "invalid_request_error",
                "not_found",
                "Route not found.",
            );
        }
        if req.method() != &Method::Post {
            return error(
                405,
                "invalid_request_error",
                "method_not_allowed",
                "Use POST for this route.",
            );
        }
        if !one_header(req, "Content-Type")
            .and_then(|s| s.split(';').next())
            .is_some_and(|s| s.trim().eq_ignore_ascii_case("application/json"))
        {
            return error(
                415,
                "invalid_request_error",
                "unsupported_media_type",
                "Use application/json.",
            );
        }
        if req
            .headers()
            .iter()
            .any(|h| h.field.equiv("Transfer-Encoding"))
        {
            return error(
                400,
                "invalid_request_error",
                "unsupported_transfer_encoding",
                "Send a bounded Content-Length.",
            );
        }
        let Some(n) = one_header(req, "Content-Length").and_then(|s| s.parse::<usize>().ok())
        else {
            return error(
                411,
                "invalid_request_error",
                "length_required",
                "Send a Content-Length.",
            );
        };
        if n > MAX_BODY {
            return error(
                413,
                "invalid_request_error",
                "request_too_large",
                "Chat JSON exceeds 64 KiB.",
            );
        }
        let mut body = Vec::with_capacity(n);
        if req
            .as_reader()
            .take(n as u64)
            .read_to_end(&mut body)
            .is_err()
            || body.len() != n
        {
            return error(
                400,
                "invalid_request_error",
                "incomplete_body",
                "Could not read the complete request body.",
            );
        }
        let Ok(input) = serde_json::from_slice::<Input>(&body) else {
            return error(
                400,
                "invalid_request_error",
                "invalid_chat_request",
                "Malformed chat JSON or unsupported request field.",
            );
        };
        if input.model != MODEL_ID {
            return error(
                404,
                "invalid_request_error",
                "model_not_found",
                "The requested model is not loaded.",
            );
        }
        if input.stream
            || input.n.is_some_and(|n| n != 1)
            || input.temperature.is_some_and(|t| t != 0.)
            || input
                .chat_template_kwargs
                .is_some_and(|t| t.enable_thinking)
        {
            return error(
                400,
                "invalid_request_error",
                "unsupported_chat_option",
                "This endpoint supports one greedy, non-streaming, answer-only completion.",
            );
        }
        if [input.max_completion_tokens, input.max_tokens]
            .into_iter()
            .flatten()
            .any(|n| !(1..=MAX_NEW).contains(&n))
        {
            return error(
                400,
                "invalid_request_error",
                "invalid_token_budget",
                "Set a positive token budget no greater than 32.",
            );
        }
        let Some(max_new) = input.max_completion_tokens.or(input.max_tokens) else {
            return error(
                400,
                "invalid_request_error",
                "token_budget_required",
                "Specify max_completion_tokens or max_tokens.",
            );
        };
        let messages: Vec<_> = input.messages.iter().map(Message::typed).collect();
        if messages.is_empty() || messages.len() > 128 {
            return error(
                400,
                "invalid_request_error",
                "invalid_messages",
                "Provide 1 to 128 plain-text messages.",
            );
        }
        let answer = match backend.complete(&messages, max_new) {
            Ok(answer) => answer,
            Err(Failure::Invalid(msg)) => {
                return error(400, "invalid_request_error", "invalid_messages", msg);
            }
            Err(Failure::Context) => {
                return error(
                    400,
                    "invalid_request_error",
                    "context_length_exceeded",
                    "The chat prompt leaves no context room for an answer.",
                );
            }
            Err(Failure::Backend) => {
                return error(
                    503,
                    "server_error",
                    "inference_failed",
                    "The model could not complete the request.",
                );
            }
            Err(Failure::UnsupportedOutput) => {
                return error(
                    502,
                    "server_error",
                    "unsupported_model_output",
                    "The model returned output outside the answer-only contract.",
                );
            }
        };
        let (finish, why) = match answer.stop {
            Stop::Eos => ("stop", "eos"),
            Stop::TokenLimit => ("length", "token_limit"),
            Stop::ContextLimit => ("length", "context_limit"),
        };
        let clock = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let seq = self.next.get();
        self.next.set(seq.wrapping_add(1));
        let id = format!("chatcmpl-rustilio-{}-{clock}-{seq}", std::process::id());
        (
            200,
            json!({
                "id":id,"object":"chat.completion","created":clock,"model":MODEL_ID,
                "choices":[{"index":0,"message":{"role":"assistant","content":answer.text},"finish_reason":finish}],
                "usage":{"prompt_tokens":answer.prompt_tokens,"completion_tokens":answer.completion_tokens,"total_tokens":answer.prompt_tokens+answer.completion_tokens},
            }),
            Some(why),
        )
    }
}

fn error(status: u16, kind: &str, code: &str, message: &str) -> (u16, Value, Option<&'static str>) {
    (
        status,
        json!({"error":{"type":kind,"code":code,"message":message}}),
        None,
    )
}
fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name.as_bytes(), value.as_bytes()).expect("static response header")
}
fn one_header<'a>(req: &'a Request, name: &'static str) -> Option<&'a str> {
    let mut matches = req.headers().iter().filter(|h| h.field.equiv(name));
    let found = matches.next()?;
    matches.next().is_none().then(|| found.value.as_str())
}

/// Authorize only the exact whole packed artifact for the CLI. The in-process
/// adapter can also be constructed from an independently checked range source.
pub fn serve_verified_model(
    pack: &std::path::Path,
    tokenizer: &std::path::Path,
    port: u16,
    max_context: usize,
) -> crate::Result<()> {
    use crate::{gguf::Index, qwen36_chat::Qwen36Chat};
    use sha2::{Digest, Sha256};
    use std::fs::File;
    const PACK_SIZE: u64 = 22_853_663_008;
    const PACK_SHA: &str = "55983c5a75a1ab969824077b3bb3de4146e82a9234072b48ad4e8f92ad3fe9f1";
    fn input(error: io::Error) -> Error {
        Error::Backend(format!("local chat setup: {error}"))
    }
    if !(1..=1024).contains(&max_context) {
        return Err(Error::Request("Qwen3.6 CPU context must be 1 to 1024"));
    }
    let pack = pack.canonicalize().map_err(input)?;
    let mut packed = File::open(&pack).map_err(input)?;
    let info = packed.metadata().map_err(input)?;
    if !info.is_file() || info.len() != PACK_SIZE {
        return Err(Error::Request(
            "local chat requires the exact complete Qwen3.6 GGUF",
        ));
    }
    let modified = info.modified().map_err(input)?;
    let tokenizer = Qwen36Tokenizer::load(tokenizer)?;
    let mut sha = Sha256::new();
    io::copy(&mut packed, &mut sha).map_err(input)?;
    if format!("{:x}", sha.finalize()) != PACK_SHA {
        return Err(Error::Request(
            "Qwen3.6 GGUF whole-file SHA-256 does not match",
        ));
    }
    let open = || {
        let f = File::open(&pack).map_err(input)?;
        let info = f.metadata().map_err(input)?;
        if info.len() != PACK_SIZE || info.modified().map_err(input)? != modified {
            return Err(Error::Request("the verified Qwen3.6 file changed"));
        }
        Ok(f)
    };
    open()?;
    let index = Index::inspect(&pack)?;
    Qwen36Chat::bind(&index)?;
    let model = FileBackedQwen36::prepare(&index, open, max_context)?;
    let backend = QwenAnswer {
        model: &model,
        tokenizer: &tokenizer,
    };
    let server = LoopbackChat::bind(port).map_err(input)?;
    println!(
        "Local text chat ready: http://127.0.0.1:{}/v1/chat/completions",
        server.port()
    );
    loop {
        server.serve_one(&backend).map_err(input)?;
    }
}
