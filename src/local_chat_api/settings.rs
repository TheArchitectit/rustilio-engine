//! The runtime settings of the local chat endpoint. The settings file is read
//! once at launch, so an operator (or a later service unit or web surface)
//! changes the endpoint by editing the file and restarting it. Environment
//! variables override the file, and the launch arguments are the last resort.

use serde::Deserialize;
use std::path::PathBuf;
use std::sync::OnceLock;

/// The largest session context the serve path accepts. The context is the KV
/// setting: storage grows with it, so it is capped before allocation.
pub const MAX_CONTEXT: usize = crate::qwen35_operators::MAX_TEXT_POSITIONS;

/// The settings in force for the process.
#[derive(Clone, Copy)]
pub struct Settings {
    /// Session context in tokens; the KV cache is allocated for it.
    pub context: usize,
    /// The run budget for one request. A request without a budget runs to it.
    pub max_new: usize,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct File {
    context: Option<usize>,
    max_new: Option<usize>,
}

impl Settings {
    /// Resolve the settings: a positive environment override, then the
    /// settings file, then the launch argument. A file named in
    /// `RUSTILIO_CHAT_SETTINGS` that cannot be read or parsed is an error; the
    /// default location is optional.
    pub fn load(cli_context: usize) -> Result<Self, String> {
        let named = std::env::var_os("RUSTILIO_CHAT_SETTINGS").map(PathBuf::from);
        let path = named.clone().or_else(default_path);
        let file = match path.as_deref().map(std::fs::read_to_string) {
            None | Some(Err(_)) if named.is_some() => {
                return Err(String::from(
                    "the settings file named by RUSTILIO_CHAT_SETTINGS cannot be read",
                ));
            }
            Some(Ok(raw)) => {
                serde_json::from_str::<File>(&raw).map_err(|e| format!("settings file: {e}"))?
            }
            _ => File::default(),
        };
        let context = positive("RUSTILIO_CHAT_CONTEXT")?
            .or(file.context)
            .unwrap_or(cli_context);
        if !(1..=MAX_CONTEXT).contains(&context) {
            return Err(format!("context must be 1 to {MAX_CONTEXT}"));
        }
        let max_new = positive("RUSTILIO_CHAT_MAX_NEW")?
            .or(file.max_new)
            .unwrap_or(context);
        if !(1..=context).contains(&max_new) {
            return Err(String::from(
                "max_new must be positive and no greater than the context",
            ));
        }
        Ok(Self { context, max_new })
    }

    /// Install the resolved settings for the request path to read.
    pub fn install(self) {
        let _ = ACTIVE.set(self);
    }
}

fn default_path() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config/rustilio/chat.json"))
}

fn positive(name: &str) -> Result<Option<usize>, String> {
    match std::env::var(name) {
        Err(_) => Ok(None),
        Ok(raw) => match raw.trim().parse::<usize>() {
            Ok(n) if n > 0 => Ok(Some(n)),
            _ => Err(format!("{name} must be a positive integer")),
        },
    }
}

static ACTIVE: OnceLock<Settings> = OnceLock::new();

/// The per-request budget ceiling in force for this process.
pub fn max_new_limit() -> usize {
    ACTIVE.get().map_or(MAX_CONTEXT, |s| s.max_new)
}
