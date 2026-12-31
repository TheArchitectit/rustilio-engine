//! HTTP routes for the loopback settings page and its JSON API.
use super::store::{self, Document};
use super::{Handle, Route};
use crate::local_chat_api::exposure_scope::ExposureScope;
use crate::local_chat_api::{
    JsonResponse, LoopbackChat, Request, ServeOutcome, error, header, one_header,
};
use serde_json::{Value, json};
use std::io::Read;
use tiny_http::{Method, Response, StatusCode};

const MAX_BODY: usize = 64 * 1024;
const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

pub(super) fn serve(
    server: &LoopbackChat,
    handle: &Handle,
    req: Request,
    route: Route,
) -> ServeOutcome {
    if let Err(rejection) = authorize(server, &req) {
        return respond_json(req, rejection);
    }
    match route {
        Route::Page => respond_asset(req, "text/html; charset=utf-8", include_str!("page.html")),
        Route::Css => respond_asset(req, "text/css; charset=utf-8", include_str!("page.css")),
        Route::Script => respond_asset(
            req,
            "text/javascript; charset=utf-8",
            include_str!("page.js"),
        ),
        Route::Api => match req.method() {
            Method::Get => respond_json(req, (200, store::snapshot(handle), None)),
            Method::Put | Method::Post => save(handle, req),
            _ => method_not_allowed(req, "GET, PUT, POST"),
        },
    }
}

/// The browser surface is loopback-only even when the library's exposure
/// setting is wider. A present Origin must be this listener's own origin;
/// non-browser local clients may omit it.
fn authorize(server: &LoopbackChat, req: &Request) -> Result<(), JsonResponse> {
    if let Err(rejection) = server.exposure.authorize(
        server.port,
        req.remote_addr().map(|address| address.ip()),
        one_header(req, "Host"),
        one_header(req, "Authorization"),
    ) {
        return Err(rejection.into());
    }
    let local = req
        .remote_addr()
        .is_some_and(|address| address.ip().is_loopback());
    let host = one_header(req, "Host");
    let host_ok = matches!(host, Some(value) if value == format!("127.0.0.1:{}", server.port)
        || value == format!("localhost:{}", server.port));
    if !matches!(server.exposure.scope(), ExposureScope::Loopback) || !local || !host_ok {
        return Err(error(
            403,
            "invalid_request_error",
            "local_only",
            "The settings surface is available only on the loopback listener.",
        ));
    }
    if let Some(origin) = one_header(req, "Origin") {
        let own = origin == format!("http://127.0.0.1:{}", server.port)
            || origin == format!("http://localhost:{}", server.port);
        if !own {
            return Err(error(
                403,
                "invalid_request_error",
                "local_only",
                "The settings surface refuses a cross-origin request.",
            ));
        }
    }
    Ok(())
}

fn save(handle: &Handle, mut req: Request) -> ServeOutcome {
    let document = match read_document(&mut req) {
        Ok(document) => document,
        Err(rejection) => return respond_json(req, rejection),
    };
    match store::save(handle, &document) {
        Ok(changed) => respond_json(
            req,
            (
                200,
                json!({
                    "saved": true,
                    "restart_required": true,
                    "applies_on": "service restart",
                    "changed": changed,
                }),
                None,
            ),
        ),
        Err(message) => respond_json(
            req,
            error(400, "invalid_request_error", "invalid_settings", &message),
        ),
    }
}

fn read_document(req: &mut Request) -> Result<Document, JsonResponse> {
    let mut raw = Vec::new();
    req.as_reader()
        .take(MAX_BODY as u64 + 1)
        .read_to_end(&mut raw)
        .map_err(|_| {
            error(
                400,
                "invalid_request_error",
                "invalid_settings",
                "The settings body could not be read.",
            )
        })?;
    if raw.len() > MAX_BODY {
        return Err(error(
            413,
            "invalid_request_error",
            "invalid_settings",
            "The settings body is too large.",
        ));
    }
    let value: Value = serde_json::from_slice(&raw).map_err(|_| {
        error(
            400,
            "invalid_request_error",
            "invalid_settings",
            "The settings body must be one JSON object.",
        )
    })?;
    if !value.is_object() {
        return Err(error(
            400,
            "invalid_request_error",
            "invalid_settings",
            "The settings body must be one JSON object.",
        ));
    }
    serde_json::from_value(value).map_err(|err| {
        error(
            400,
            "invalid_request_error",
            "invalid_settings",
            &format!("invalid settings: {err}"),
        )
    })
}

fn method_not_allowed(req: Request, allow: &'static str) -> ServeOutcome {
    let (status, body, _) = error(
        405,
        "invalid_request_error",
        "method_not_allowed",
        "Use the documented method for this route.",
    );
    let response = Response::from_string(body.to_string())
        .with_status_code(StatusCode(status))
        .with_header(header("Content-Type", "application/json"))
        .with_header(header("Cache-Control", "no-store"))
        .with_header(header("X-Content-Type-Options", "nosniff"))
        .with_header(header("Allow", allow));
    let _ = req.respond(response);
    ServeOutcome::Json(status)
}

fn respond_json(req: Request, (status, body, _): JsonResponse) -> ServeOutcome {
    let response = Response::from_string(body.to_string())
        .with_status_code(StatusCode(status))
        .with_header(header("Content-Type", "application/json"))
        .with_header(header("Cache-Control", "no-store"))
        .with_header(header("X-Content-Type-Options", "nosniff"));
    let _ = req.respond(response);
    ServeOutcome::Json(status)
}

fn respond_asset(req: Request, content_type: &str, body: &str) -> ServeOutcome {
    let response = Response::from_string(body)
        .with_status_code(StatusCode(200))
        .with_header(header("Content-Type", content_type))
        .with_header(header("Cache-Control", "no-store"))
        .with_header(header("X-Content-Type-Options", "nosniff"))
        .with_header(header("Content-Security-Policy", CSP))
        .with_header(header("Referrer-Policy", "no-referrer"))
        .with_header(header("X-Frame-Options", "DENY"));
    let _ = req.respond(response);
    ServeOutcome::Json(200)
}
