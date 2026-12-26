//! HTTP response assembly for the loopback chat surface: JSON bodies, the
//! shared header set, and the status/kind/code vocabulary both transports use.

use crate::Stop;
use crate::local_chat_api::{Failure, ServeOutcome};
use serde_json::{Value, json};
use tiny_http::{Header, Request, Response, StatusCode};

pub(crate) type JsonResponse = (u16, Value, Option<&'static str>);

pub(crate) fn respond(req: Request, response: JsonResponse) -> ServeOutcome {
    respond_with_id(req, response, None)
}

pub(crate) fn respond_with_id(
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

pub(crate) fn failure_description(err: Failure) -> (u16, &'static str, &'static str, &'static str) {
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

pub(crate) fn failed(err: Failure) -> JsonResponse {
    let (status, kind, code, msg) = failure_description(err);
    error(status, kind, code, msg)
}

pub(crate) fn error(status: u16, kind: &str, code: &str, message: &str) -> JsonResponse {
    (
        status,
        json!({"error":{"type":kind,"code":code,"message":message}}),
        None,
    )
}

pub(crate) fn finish_reason(stop: &Stop) -> (&'static str, &'static str) {
    match stop {
        Stop::Eos => ("stop", "eos"),
        Stop::TokenLimit => ("length", "token_limit"),
        Stop::ContextLimit => ("length", "context_limit"),
    }
}

pub(crate) fn usage(prompt: usize, completion: usize) -> Value {
    json!({"prompt_tokens":prompt,"completion_tokens":completion,"total_tokens":prompt+completion})
}

pub(crate) fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name.as_bytes(), value.as_bytes()).expect("static response header")
}

pub(crate) fn one_header<'a>(req: &'a Request, name: &'static str) -> Option<&'a str> {
    let mut matches = req.headers().iter().filter(|h| h.field.equiv(name));
    let found = matches.next()?;
    matches.next().is_none().then(|| found.value.as_str())
}
