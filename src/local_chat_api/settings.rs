//! The runtime settings of the local chat endpoint. The settings file is read
//! once at launch, so an operator (or a later service unit or web surface)
//! changes the endpoint by editing the file and restarting it. Environment
//! variables override the file, and the launch arguments are the last resort.

use crate::qwen35_kv::KvType;
use serde::Deserialize;
use std::path::PathBuf;

/// The largest session context the serve path accepts. The context is the KV
/// setting: storage grows with it, so it is capped before allocation.
pub const MAX_CONTEXT: usize = crate::qwen35_operators::MAX_TEXT_POSITIONS;

/// The KV types the settings accept, named as llama.cpp names them.
const KV_TYPES: &str = "F16, Q8_0, Q5_1, Q5_0, Q4_1, Q4_0";

/// The settings for one CUDA listener.
#[derive(Clone, Copy)]
pub struct Settings {
    /// Session context in tokens; KV storage grows as positions are used.
    pub(super) context: usize,
    /// The run budget for one request. A request without a budget runs to it.
    pub(super) max_new: usize,
    /// The K/V block type the attention layers store their cache in.
    pub(super) kv: KvType,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct File {
    context: Option<usize>,
    max_new: Option<usize>,
    kv_type: Option<String>,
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
            Some(Err(e)) if named.is_some() || e.kind() != std::io::ErrorKind::NotFound => {
                return Err(format!("cannot read chat settings: {}", e.kind()));
            }
            Some(Ok(raw)) => {
                serde_json::from_str::<File>(&raw).map_err(|e| format!("settings file: {e}"))?
            }
            _ => File::default(),
        };
        let context = positive("RUSTILIO_CHAT_CONTEXT")?
            .or(file.context)
            .unwrap_or(cli_context);
        let kv = std::env::var("RUSTILIO_CHAT_KV_TYPE").ok().or(file.kv_type);
        Self::new(
            context,
            positive("RUSTILIO_CHAT_MAX_NEW")?.or(file.max_new),
            kv.as_deref(),
        )
    }

    pub fn new(context: usize, max_new: Option<usize>, kv: Option<&str>) -> Result<Self, String> {
        if !(1..=MAX_CONTEXT).contains(&context) {
            return Err(format!("context must be 1 to {MAX_CONTEXT}"));
        }
        let max_new = max_new.unwrap_or(context);
        if !(1..=context).contains(&max_new) {
            return Err(String::from(
                "max_new must be positive and no greater than the context",
            ));
        }
        let kv = match kv {
            None => KvType::Q4_0,
            Some(name) => {
                KvType::parse(name).ok_or_else(|| format!("kv_type must be one of {KV_TYPES}"))?
            }
        };
        Ok(Self {
            context,
            max_new,
            kv,
        })
    }
}

fn default_path() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config/rustilio/chat.json"))
}

fn positive(name: &str) -> Result<Option<usize>, String> {
    match std::env::var(name) {
        Err(std::env::VarError::NotPresent) => Ok(None),
        Err(_) => Err(format!("{name} must be a positive integer")),
        Ok(raw) => match raw.trim().parse::<usize>() {
            Ok(n) if n > 0 => Ok(Some(n)),
            _ => Err(format!("{name} must be a positive integer")),
        },
    }
}
