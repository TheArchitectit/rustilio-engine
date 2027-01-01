//! The runtime settings of the local chat endpoint. The settings file is read
//! once at launch, so an operator (or a later service unit or web surface)
//! changes the endpoint by editing the file and restarting it. Environment
//! variables override the file, and the launch arguments are the last resort.

use crate::kv_cache::KvType;
use serde::Deserialize;
use std::path::PathBuf;

/// The largest session context the serve path accepts. The context is the KV
/// setting: storage grows with it, so it is capped before allocation.
pub const MAX_CONTEXT: usize = crate::packed_operators::MAX_TEXT_POSITIONS;

/// The KV types the settings accept, named as llama.cpp names them.
const KV_TYPES: &str = "F16, Q8_0, Q5_1, Q5_0, Q4_1, Q4_0";

/// The Q6_K kernel choice a listener requests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum KernelSetting {
    Auto,
    Fused,
    Split,
}

impl KernelSetting {
    pub(super) fn parse(value: &str) -> Result<Self, String> {
        match value {
            "auto" => Ok(Self::Auto),
            "fused" => Ok(Self::Fused),
            "split" => Ok(Self::Split),
            _ => Err(String::from("kernel must be auto, fused or split")),
        }
    }
}

/// Kernel tuning from the settings file. `Auto` leaves the choice to the
/// backend's VRAM-based policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Tuning {
    pub(super) decode: KernelSetting,
    pub(super) prefill: KernelSetting,
    pub(super) chunks: u32,
}

impl Default for Tuning {
    fn default() -> Self {
        Self {
            decode: KernelSetting::Auto,
            prefill: KernelSetting::Auto,
            chunks: 0,
        }
    }
}

/// The settings for one CUDA listener.
#[derive(Clone)]
pub struct Settings {
    /// Session context in tokens; KV storage grows as positions are used.
    pub(super) context: usize,
    /// The run budget for one request. A request without a budget runs to it.
    pub(super) max_new: usize,
    /// The K/V block type the attention layers store their cache in.
    pub(super) kv: KvType,
    /// Q6_K kernel tuning; an explicit choice is never changed by auto.
    pub(super) tuning: Tuning,
    /// Optional file-backed SSD tier path. `None` keeps the RAM-only cache.
    pub(super) ssd_path: Option<String>,
    /// SSD tier byte ceiling; zero when no SSD tier is configured.
    pub(super) ssd_bytes: u64,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct File {
    context: Option<usize>,
    max_new: Option<usize>,
    kv_type: Option<String>,
    decode_kernel: Option<String>,
    prefill_kernel: Option<String>,
    q6k_chunks: Option<u32>,
    ssd_path: Option<String>,
    ssd_bytes: Option<u64>,
}

impl Settings {
    /// Resolve the settings: a positive environment override, then the
    /// settings file, then the launch argument. A file named in
    /// `RUSTILIO_CHAT_SETTINGS` that cannot be read or parsed is an error; the
    /// default location is optional.
    pub fn load(cli_context: usize) -> Result<Self, String> {
        let named = configured_path();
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
        let decode = std::env::var("RUSTILIO_CHAT_DECODE_KERNEL")
            .ok()
            .or(file.decode_kernel);
        let prefill = std::env::var("RUSTILIO_CHAT_PREFILL_KERNEL")
            .ok()
            .or(file.prefill_kernel);
        let chunks = match std::env::var("RUSTILIO_CHAT_Q6K_CHUNKS") {
            Ok(raw) => Some(
                raw.trim()
                    .parse::<u32>()
                    .map_err(|_| String::from("RUSTILIO_CHAT_Q6K_CHUNKS must be 0 to 32"))?,
            ),
            Err(std::env::VarError::NotPresent) => file.q6k_chunks,
            Err(_) => return Err(String::from("RUSTILIO_CHAT_Q6K_CHUNKS must be 0 to 32")),
        };
        let tuning = Tuning {
            decode: decode
                .as_deref()
                .map(KernelSetting::parse)
                .transpose()?
                .unwrap_or(KernelSetting::Auto),
            prefill: prefill
                .as_deref()
                .map(KernelSetting::parse)
                .transpose()?
                .unwrap_or(KernelSetting::Auto),
            chunks: chunks.unwrap_or(0),
        };
        if tuning.chunks > 32 {
            return Err(String::from("q6k_chunks must be 0 to 32"));
        }
        let ssd_path = std::env::var(crate::residency::ENV_SSD_PATH)
            .ok()
            .or(file.ssd_path)
            .filter(|path| !path.is_empty());
        let ssd_bytes = match std::env::var(crate::residency::ENV_SSD_BYTES) {
            Ok(raw) => raw
                .trim()
                .parse::<u64>()
                .map_err(|_| String::from("RUSTILIO_CHAT_SSD_BYTES must be a byte count"))?,
            Err(std::env::VarError::NotPresent) => file.ssd_bytes.unwrap_or(0),
            Err(_) => return Err(String::from("RUSTILIO_CHAT_SSD_BYTES must be a byte count")),
        };
        validate_ssd(ssd_path.as_deref(), ssd_bytes)?;
        let mut settings = Self::new(
            context,
            positive("RUSTILIO_CHAT_MAX_NEW")?.or(file.max_new),
            kv.as_deref(),
        )?;
        settings.tuning = tuning;
        settings.ssd_path = ssd_path;
        settings.ssd_bytes = ssd_bytes;
        Ok(settings)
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
            tuning: Tuning::default(),
            ssd_path: None,
            ssd_bytes: 0,
        })
    }
}

fn default_path() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config/rustilio/chat.json"))
}

/// The SSD pair is all-or-nothing: a path needs a positive byte ceiling and
/// a ceiling needs a path.
pub(super) fn validate_ssd(path: Option<&str>, bytes: u64) -> Result<(), String> {
    let has_path = path.is_some_and(|path| !path.is_empty());
    if has_path != (bytes > 0) {
        return Err(String::from(
            "ssd_path and ssd_bytes must be set together (path and a positive byte count)",
        ));
    }
    Ok(())
}

fn configured_path() -> Option<PathBuf> {
    std::env::var_os("RUSTILIO_CHAT_SETTINGS").map(PathBuf::from)
}

/// The settings file the listener reads: the explicit environment path, or
/// the per-user default. The web surface writes the same path.
pub(super) fn settings_path() -> Option<PathBuf> {
    configured_path().or_else(default_path)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kernel_settings_parse_explicit_choices() {
        let file: File = serde_json::from_str(
            r#"{"kv_type":"Q8_0","decode_kernel":"fused","prefill_kernel":"split","q6k_chunks":7}"#,
        )
        .expect("settings JSON");
        assert_eq!(file.kv_type.as_deref(), Some("Q8_0"));
        assert_eq!(
            KernelSetting::parse(file.decode_kernel.as_deref().unwrap()).unwrap(),
            KernelSetting::Fused
        );
        assert_eq!(
            KernelSetting::parse(file.prefill_kernel.as_deref().unwrap()).unwrap(),
            KernelSetting::Split
        );
        assert_eq!(file.q6k_chunks, Some(7));
    }

    #[test]
    fn an_unknown_kernel_is_refused() {
        assert!(KernelSetting::parse("fast").is_err());
    }

    #[test]
    fn unknown_file_fields_are_refused() {
        assert!(serde_json::from_str::<File>(r#"{"context":1,"surprise":1}"#).is_err());
    }

    #[test]
    fn the_ssd_pair_is_all_or_nothing() {
        assert!(validate_ssd(None, 0).is_ok());
        assert!(validate_ssd(Some("/tmp/tier.bin"), 1).is_ok());
        assert!(validate_ssd(Some("/tmp/tier.bin"), 0).is_err());
        assert!(validate_ssd(None, 1).is_err());
        assert!(validate_ssd(Some(""), 0).is_ok());
    }

    #[test]
    fn auto_tuning_does_not_change_explicit_listener_settings() {
        let mut settings = Settings::new(8192, Some(777), Some("Q8_0")).expect("settings");
        settings.tuning = Tuning {
            decode: KernelSetting::Auto,
            prefill: KernelSetting::Auto,
            chunks: 0,
        };
        // Resolving kernel policy is a separate value: it cannot rewrite the
        // listener's context, output budget or KV type.
        let _resolved = crate::CudaTuning::default().resolve(4 * (1 << 30));
        assert_eq!(settings.context, 8192);
        assert_eq!(settings.max_new, 777);
        assert_eq!(settings.kv, KvType::Q8_0);
        assert_eq!(settings.tuning, Tuning::default());
    }
}
