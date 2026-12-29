// spec: qwen36-local-chat-api-04, qwen36-local-chat-api-05
//! OpenAI model listing over the shared loopback transport. It answers from
//! the bound model id and never opens a backend or runs inference.
use super::{JsonResponse, LoopbackChat, Request, ServeOutcome, error, header, respond};
use serde_json::{Value, json};
use tiny_http::{Method, Response, StatusCode};

pub(super) enum Route {
    List,
    One(String),
}

impl Route {
    pub(super) fn of(url: &str) -> Option<Self> {
        let path = url.split_once('?').map_or(url, |(path, _)| path);
        match path.trim_end_matches('/') {
            "/v1/models" => Some(Self::List),
            path => path
                .strip_prefix("/v1/models/")
                .map(|id| Self::One(id.to_string())),
        }
    }
}

pub(super) fn answer(route: Route, req: Request, chat: &LoopbackChat) -> ServeOutcome {
    if req.method() != &Method::Get {
        return allow_get(
            req,
            error(
                405,
                "invalid_request_error",
                "method_not_allowed",
                "Use GET for this route.",
            ),
        );
    }
    respond(
        req,
        match route {
            Route::List => (200, json!({"object":"list","data":[model(chat)]}), None),
            Route::One(id) if id == chat.model => (200, model(chat), None),
            Route::One(_) => error(
                404,
                "invalid_request_error",
                "model_not_found",
                "The requested model is not loaded.",
            ),
        },
    )
}

fn model(chat: &LoopbackChat) -> Value {
    // The served context, in tokens, is part of the listing: a client learns
    // the budget its request bodies and output tokens close against here.
    json!({"id":chat.model,"object":"model","created":chat.created,"owned_by":"rustilio","context_window":chat.context})
}

/// The shared responder advertises POST on a 405; this route's only method is GET.
fn allow_get(req: Request, body: JsonResponse) -> ServeOutcome {
    let (status, body, _) = body;
    let response = Response::from_string(body.to_string())
        .with_status_code(StatusCode(status))
        .with_header(header("Content-Type", "application/json"))
        .with_header(header("Cache-Control", "no-store"))
        .with_header(header("X-Content-Type-Options", "nosniff"))
        .with_header(header("Allow", "GET"));
    let _ = req.respond(response);
    ServeOutcome::Json(status)
}
