// spec: qwen36-local-chat-api-05, qwen36-local-chat-api-06
//! Responsive serving on worker threads.
//!
//! One accept loop owns the listener and answers the control routes
//! (`GET /v1/models`) directly, so a listing is answered while an inference is
//! in flight. Every inference request is handed to one worker thread that owns
//! the prepared model: the model holds `Rc`/`RefCell` state and is not `Send`,
//! so it is built and held entirely inside that thread. Exactly one inference
//! runs at a time; while it does, a further inference request is refused with
//! the documented retryable overload class (`capacity_contention`, 429) rather
//! than left unanswered, and the next request after the first completes is
//! accepted. The security surface is unchanged: the control route still runs
//! behind the exposure and local-client guard, and the inference path is the
//! same `serve_request` the serial surface uses.

#[cfg(feature = "cuda")]
use super::settings_ui;
use super::{
    ChatBackend, ChatMessage, JsonResponse, Lifecycle, LoopbackChat, Request, ServeOutcome,
    Terminal, anthropic, error, models, one_header, respond,
};
use std::{
    io,
    sync::{
        atomic::Ordering,
        mpsc::{Receiver, Sender, channel},
    },
    time::Duration,
};

/// How long a blocking accept waits between stop checks.
const ACCEPT_TICK: Duration = Duration::from_millis(50);

/// Serve the listener forever: the accept loop answers control routes and
/// forwards inference requests to the worker built by `worker`.
pub fn serve_responsive<F>(server: &LoopbackChat, worker: F) -> io::Result<()>
where
    F: FnOnce(&LoopbackChat, Receiver<Request>) -> io::Result<()> + Send,
{
    serve_until(server, worker, || false)
}

/// Like [`serve_responsive`], but the accept loop stops once `stop` returns
/// true; closing the queue then lets the worker finish and the scope joins.
/// This exists so a test can bound the accept loop without a signal handler.
pub fn serve_until<F, S>(server: &LoopbackChat, worker: F, stop: S) -> io::Result<()>
where
    F: FnOnce(&LoopbackChat, Receiver<Request>) -> io::Result<()> + Send,
    S: Fn() -> bool + Sync,
{
    std::thread::scope(|scope| {
        let (tx, rx) = channel::<Request>();
        let handle = scope.spawn(move || worker(server, rx));
        let accepted = accept_loop(server, &tx, &stop);
        drop(tx);
        let worked = handle
            .join()
            .map_err(|_| io::Error::other("the inference worker panicked"))?;
        accepted.and(worked)
    })
}

/// The worker's request loop: one inference at a time, releasing the busy slot
/// before the next request is served. A worker built for a real model calls
/// this after constructing that model on the worker thread.
pub fn inference_loop<B: ChatBackend>(
    server: &LoopbackChat,
    backend: &B,
    requests: Receiver<Request>,
) {
    for req in requests {
        let mut life = Lifecycle::new();
        let _ = server.serve_request(&mut life, backend, req);
        server.release_inference_slot();
    }
}

fn accept_loop(
    server: &LoopbackChat,
    tx: &Sender<Request>,
    stop: &(impl Fn() -> bool + Sync),
) -> io::Result<()> {
    loop {
        if stop() {
            return Ok(());
        }
        let Some(req) = server.recv_timeout(ACCEPT_TICK)? else {
            continue;
        };
        #[cfg(feature = "cuda")]
        if settings_ui::Route::of(req.url()).is_some() {
            let mut life = Lifecycle::new();
            server.serve_settings_ui(&mut life, req)?;
            continue;
        }
        if models::Route::of(req.url()).is_some() {
            let mut life = Lifecycle::new();
            server.serve_control(&mut life, req)?;
            continue;
        }
        if !is_inference(req.url()) {
            // Not a chat, Messages or count route: the documented 404, but only
            // after the same local guard the served routes use, so a non-local
            // caller still gets its 403 before the path is even classified.
            match server.authorize_request(&req) {
                Ok(()) => respond(
                    req,
                    super::error(
                        404,
                        "invalid_request_error",
                        "not_found",
                        "Route not found.",
                    ),
                ),
                Err(err) => respond(req, err),
            };
            continue;
        }
        if server.take_inference_slot() {
            if let Err(send_error) = tx.send(req) {
                // The worker is gone: answer the request with the existing
                // inference-failure class instead of dropping it unanswered.
                server.release_inference_slot();
                answer_inference_failure(server, send_error.0);
                return Ok(());
            }
        } else {
            answer_overload(server, req);
        }
    }
}

fn is_inference(url: &str) -> bool {
    let path = url.split_once('?').map_or(url, |(path, _)| path);
    path.trim_end_matches('/') == super::CHAT_PATH || anthropic::Route::of(url).is_some()
}

/// The documented retryable overload: one inference is in flight and this
/// surface queues none, so the identical request can succeed later. A non-local
/// caller is answered by the local guard first, so the overload never leaks the
/// existence of a busy worker to a foreign client.
fn answer_overload(server: &LoopbackChat, req: Request) {
    if let Err(err) = server.authorize_request(&req) {
        answer_route_error(server, req, err);
        return;
    }
    let response = super::error(
        429,
        "invalid_request_error",
        "capacity_contention",
        "One inference is already in flight and this surface queues none; the identical request can succeed later.",
    );
    answer_route_error(server, req, response);
}

/// The existing inference-failure class, for a request the accept loop cannot
/// forward because the worker is gone.
fn answer_inference_failure(server: &LoopbackChat, req: Request) {
    if let Err(err) = server.authorize_request(&req) {
        answer_route_error(server, req, err);
        return;
    }
    let response = super::error(
        503,
        "server_error",
        "inference_failed",
        "The inference worker is no longer running; the request could not be completed.",
    );
    answer_route_error(server, req, response);
}

/// Answer a control-plane refusal with the envelope the route's family uses.
fn answer_route_error(server: &LoopbackChat, req: Request, response: JsonResponse) {
    if anthropic::Route::of(req.url()).is_some() {
        let stamp = server.request_stamp();
        anthropic::respond_error(req, response, &stamp);
    } else {
        respond(req, response);
    }
}

impl LoopbackChat {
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

    /// Answer the loopback settings page or its JSON API on any thread. The
    /// route never opens the inference backend.
    #[cfg(feature = "cuda")]
    pub(super) fn serve_settings_ui(
        &self,
        life: &mut Lifecycle,
        req: Request,
    ) -> io::Result<ServeOutcome> {
        let Some(route) = settings_ui::Route::of(req.url()) else {
            return Err(io::Error::other(
                "settings handler received a non-settings route",
            ));
        };
        let outcome = match self.settings_ui.as_ref() {
            Some(handle) => settings_ui::serve(self, handle, req, route),
            None => respond(
                req,
                error(
                    404,
                    "invalid_request_error",
                    "not_found",
                    "Route not found.",
                ),
            ),
        };
        life.terminate(Terminal::from_outcome(&outcome));
        Ok(outcome)
    }

    /// Answer a control route (`GET /v1/models`) on any thread; it reads only
    /// the bound identity and never opens the backend.
    pub(super) fn serve_control(
        &self,
        life: &mut Lifecycle,
        req: Request,
    ) -> io::Result<ServeOutcome> {
        let Some(route) = models::Route::of(req.url()) else {
            return Err(io::Error::other(
                "control handler received a non-control route",
            ));
        };
        let outcome = match self.require_local(&req) {
            Ok(()) => models::answer(route, req, self),
            Err(err) => respond(req, err),
        };
        life.terminate(Terminal::from_outcome(&outcome));
        Ok(outcome)
    }

    /// The accepted request-body byte bound: the served context times the
    /// declared per-token source-byte ceiling. Both terms are finite, so the
    /// buffer is bounded before allocation.
    pub(super) fn body_limit(&self) -> usize {
        self.context.saturating_mul(super::MAX_TOKEN_BYTES)
    }

    /// The effective generation budget: an explicit positive budget that fits
    /// the remaining context after the prompt, or the remaining context (capped
    /// by the configured default) when none is given. An explicit budget that
    /// cannot fit is refused with the served context named; a prompt that
    /// leaves no room is refused the same way.
    pub(super) fn budget(
        &self,
        backend: &impl ChatBackend,
        messages: &[ChatMessage<'_>],
        explicit: Option<usize>,
    ) -> Result<usize, JsonResponse> {
        let context = self.context;
        let default = self.output_limit.unwrap_or(context).min(context);
        match backend.count_prompt(messages) {
            Ok(prompt) => {
                let remaining = context.saturating_sub(prompt);
                match explicit {
                    Some(requested) if requested > remaining => Err(context_refusal(context)),
                    Some(requested) => Ok(requested),
                    None if remaining == 0 => Err(context_refusal(context)),
                    None => Ok(default.min(remaining)),
                }
            }
            Err(_) => match explicit {
                Some(requested) if requested > context => Err(context_refusal(context)),
                Some(requested) => Ok(requested),
                None => Ok(default),
            },
        }
    }

    /// Receive one request, or `None` when the tick elapsed without one.
    fn recv_timeout(&self, timeout: Duration) -> io::Result<Option<Request>> {
        self.server.recv_timeout(timeout)
    }

    /// Run the same exposure, credential and local-client guard the served
    /// routes run, so a control-plane answer never skips the credential path.
    pub(super) fn authorize_request(&self, req: &Request) -> Result<(), JsonResponse> {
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
        Ok(())
    }

    /// Claim the single inference slot; false when one is already in flight.
    fn take_inference_slot(&self) -> bool {
        self.busy
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    }

    /// Release the slot so the next inference request is accepted.
    fn release_inference_slot(&self) {
        self.busy.store(false, Ordering::Release);
    }
}

/// The refusal for a request that cannot fit the served context, naming it.
pub(super) fn context_refusal(context: usize) -> JsonResponse {
    error(
        400,
        "invalid_request_error",
        "context_length_exceeded",
        &format!(
            "The request does not fit the served context of {context} tokens; reduce the prompt or the requested output tokens."
        ),
    )
}
