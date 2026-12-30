//! Request-body reading and the OpenAI text subset parse, split out of the
//! adapter root (`src/local_chat_api.rs`) so that file stays under its size
//! budget. Both are inherent methods on the listener the root declares; they
//! read only the fields and helpers the root and `serve.rs` already expose.
use super::{CHAT_PATH, Input, JsonResponse, LoopbackChat, error, one_header};
use serde_json::Value;
use std::io::Read;
use tiny_http::{Method, Request};

impl LoopbackChat {
    pub(super) fn read_body(
        &self,
        req: &mut Request,
        is_anthropic: bool,
    ) -> Result<Vec<u8>, JsonResponse> {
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

    pub(super) fn parse_openai(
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
