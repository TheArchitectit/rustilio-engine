// spec: product-release-09
//! Loopback-only web settings surface. The page and its JSON API are served
//! from the same listener as the chat endpoint, but behind a browser-safe
//! guard: loopback peer, exact Host, and an Origin (when present) that names
//! this same listener. The inference routes keep their stricter non-browser
//! guard. Accepted changes are written atomically to the settings file and
//! apply on the next service restart.

use super::{LoopbackChat, Request, ServeOutcome, Settings};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

mod routes;
mod store;

/// One route in the loopback settings surface.
pub(super) enum Route {
    Page,
    Css,
    Script,
    Api,
}

impl Route {
    pub(super) fn of(url: &str) -> Option<Self> {
        let path = url.split_once('?').map_or(url, |(path, _)| path);
        match path.trim_end_matches('/') {
            "/settings" => Some(Self::Page),
            "/settings/page.css" => Some(Self::Css),
            "/settings/page.js" => Some(Self::Script),
            "/settings/api" => Some(Self::Api),
            _ => None,
        }
    }
}

/// The settings state the listener exposes. The effective values are the
/// ones this process started with; a saved change is reported as pending
/// until the service restarts.
pub(super) struct Handle {
    pub(super) path: Option<PathBuf>,
    pub(super) settings: Settings,
    pub(super) restart_required: AtomicBool,
}

impl Handle {
    pub(super) fn new(settings: Settings) -> Self {
        Self {
            path: super::settings::settings_path(),
            settings,
            restart_required: AtomicBool::new(false),
        }
    }
}

pub(super) fn serve(
    server: &LoopbackChat,
    handle: &Handle,
    req: Request,
    route: Route,
) -> ServeOutcome {
    routes::serve(server, handle, req, route)
}
