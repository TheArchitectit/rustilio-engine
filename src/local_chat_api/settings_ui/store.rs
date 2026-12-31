//! The settings document, its validation and its atomic on-disk replacement.
use super::Handle;
use crate::local_chat_api::settings::{KernelSetting, Settings};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::{SystemTime, UNIX_EPOCH};

/// One complete settings document. Saving always writes every field, so the
/// file is a single authority rather than a mix of hidden defaults.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Document {
    pub(super) context: usize,
    pub(super) max_new: usize,
    pub(super) kv_type: String,
    pub(super) decode_kernel: String,
    pub(super) prefill_kernel: String,
    pub(super) q6k_chunks: u32,
    pub(super) ssd_path: String,
    pub(super) ssd_bytes: u64,
}

impl Document {
    pub(super) fn from_settings(settings: &Settings) -> Self {
        Self {
            context: settings.context,
            max_new: settings.max_new,
            kv_type: settings.kv.name().to_string(),
            decode_kernel: kernel_name(settings.tuning.decode).to_string(),
            prefill_kernel: kernel_name(settings.tuning.prefill).to_string(),
            q6k_chunks: settings.tuning.chunks,
            ssd_path: settings.ssd_path.clone().unwrap_or_default(),
            ssd_bytes: settings.ssd_bytes,
        }
    }

    /// Validate with the same constructors the listener uses, so the page can
    /// never persist a document `Settings::load` would refuse.
    pub(super) fn validate(&self) -> Result<(), String> {
        Settings::new(self.context, Some(self.max_new), Some(&self.kv_type))?;
        KernelSetting::parse(&self.decode_kernel)?;
        KernelSetting::parse(&self.prefill_kernel)?;
        if self.q6k_chunks > 32 {
            return Err(String::from("q6k_chunks must be 0 to 32"));
        }
        if !self.ssd_path.is_empty() != (self.ssd_bytes > 0) {
            return Err(String::from(
                "ssd_path and ssd_bytes must be set together (path and a positive byte count)",
            ));
        }
        Ok(())
    }

    fn json(&self) -> String {
        let mut text = serde_json::to_string_pretty(self).expect("settings serialize");
        text.push('\n');
        text
    }
}

fn kernel_name(value: KernelSetting) -> &'static str {
    match value {
        KernelSetting::Auto => "auto",
        KernelSetting::Fused => "fused",
        KernelSetting::Split => "split",
    }
}

/// The effective values, the raw file (when readable) and the environment
/// overrides that would shadow a saved value on the next launch.
pub(super) fn snapshot(handle: &Handle) -> Value {
    let file = handle.path.as_deref().and_then(|path| {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
    });
    json!({
        "path": handle.path,
        "effective": Document::from_settings(&handle.settings),
        "file": file,
        "provenance": provenance(file.as_ref()),
        "env_overrides": env_overrides(),
        "restart_required": handle.restart_required.load(Ordering::Relaxed),
        "applies_on": "service restart",
    })
}

/// Per-setting provenance: an environment override wins, then the file, then
/// the built-in or launch default. The page renders this beside each field.
fn provenance(file: Option<&Value>) -> Value {
    let object = file.and_then(Value::as_object);
    let in_file = |key: &str| object.is_some_and(|values| values.contains_key(key));
    let chat_env = |key: &str| std::env::var_os(key).is_some();
    let q6k_env = |key: &str, active: &str| std::env::var(key).is_ok_and(|value| value != active);
    let source = |key: &str, environment: bool| {
        if environment {
            "environment"
        } else if in_file(key) {
            "file"
        } else {
            "default"
        }
    };
    json!({
        "context": source("context", chat_env("RUSTILIO_CHAT_CONTEXT")),
        "max_new": source("max_new", chat_env("RUSTILIO_CHAT_MAX_NEW")),
        "kv_type": source("kv_type", chat_env("RUSTILIO_CHAT_KV_TYPE")),
        "decode_kernel": source(
            "decode_kernel",
            chat_env("RUSTILIO_CHAT_DECODE_KERNEL") || q6k_env("RUSTILIO_Q6K_DECODE", "auto"),
        ),
        "prefill_kernel": source(
            "prefill_kernel",
            chat_env("RUSTILIO_CHAT_PREFILL_KERNEL") || q6k_env("RUSTILIO_Q6K_PREFILL", "auto"),
        ),
        "q6k_chunks": source(
            "q6k_chunks",
            chat_env("RUSTILIO_CHAT_Q6K_CHUNKS") || q6k_env("RUSTILIO_Q6K_CHUNKS", "0"),
        ),
        "ssd_path": source("ssd_path", chat_env("RUSTILIO_CHAT_SSD_PATH")),
        "ssd_bytes": source("ssd_bytes", chat_env("RUSTILIO_CHAT_SSD_BYTES")),
    })
}

fn env_overrides() -> Vec<&'static str> {
    let mut names = Vec::new();
    for (name, key) in [
        ("context", "RUSTILIO_CHAT_CONTEXT"),
        ("max_new", "RUSTILIO_CHAT_MAX_NEW"),
        ("kv_type", "RUSTILIO_CHAT_KV_TYPE"),
        ("decode_kernel", "RUSTILIO_CHAT_DECODE_KERNEL"),
        ("prefill_kernel", "RUSTILIO_CHAT_PREFILL_KERNEL"),
        ("q6k_chunks", "RUSTILIO_CHAT_Q6K_CHUNKS"),
        ("ssd_path", "RUSTILIO_CHAT_SSD_PATH"),
        ("ssd_bytes", "RUSTILIO_CHAT_SSD_BYTES"),
    ] {
        if std::env::var_os(key).is_some() {
            names.push(name);
        }
    }
    for (name, key, active) in [
        ("decode_kernel", "RUSTILIO_Q6K_DECODE", "auto"),
        ("prefill_kernel", "RUSTILIO_Q6K_PREFILL", "auto"),
        ("q6k_chunks", "RUSTILIO_Q6K_CHUNKS", "0"),
    ] {
        if std::env::var(key).is_ok_and(|value| value != active) && !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

/// Validate, write atomically, then mark the running process as stale. A
/// validation or write failure leaves the previous file untouched.
pub(super) fn save(handle: &Handle, document: &Document) -> Result<Vec<&'static str>, String> {
    document.validate()?;
    let path = handle
        .path
        .as_deref()
        .ok_or_else(|| String::from("settings path is unavailable"))?;
    let changed = changed(&Document::from_settings(&handle.settings), document);
    write_atomic(path, &document.json()).map_err(|err| format!("cannot write settings: {err}"))?;
    handle.restart_required.store(true, Ordering::Relaxed);
    Ok(changed)
}

fn changed(before: &Document, after: &Document) -> Vec<&'static str> {
    let mut names = Vec::new();
    if before.context != after.context {
        names.push("context");
    }
    if before.max_new != after.max_new {
        names.push("max_new");
    }
    if before.kv_type != after.kv_type {
        names.push("kv_type");
    }
    if before.decode_kernel != after.decode_kernel {
        names.push("decode_kernel");
    }
    if before.prefill_kernel != after.prefill_kernel {
        names.push("prefill_kernel");
    }
    if before.q6k_chunks != after.q6k_chunks {
        names.push("q6k_chunks");
    }
    if before.ssd_path != after.ssd_path {
        names.push("ssd_path");
    }
    if before.ssd_bytes != after.ssd_bytes {
        names.push("ssd_bytes");
    }
    names
}

/// Write beside the destination and rename, so a crash or a full disk cannot
/// leave a truncated settings file. The temporary file is owner-only.
fn write_atomic(path: &Path, contents: &str) -> io::Result<()> {
    let directory = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(directory)?;
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| String::from("chat.json"));
    let temporary: PathBuf = directory.join(format!(
        ".{file_name}.{}.{}.tmp",
        std::process::id(),
        unique
    ));
    let result = write_temporary(&temporary, contents).and_then(|()| fs::rename(&temporary, path));
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
        return result;
    }
    // The rename already replaced the file. A directory sync makes the entry
    // durable where the filesystem supports it; a failure there must not
    // report a save that did not happen.
    let _ = File::open(directory).and_then(|directory| directory.sync_all());
    Ok(())
}

fn write_temporary(path: &Path, contents: &str) -> io::Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    file.write_all(contents.as_bytes())?;
    file.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document() -> Document {
        Document {
            context: 4096,
            max_new: 512,
            kv_type: "Q8_0".into(),
            decode_kernel: "fused".into(),
            prefill_kernel: "split".into(),
            q6k_chunks: 7,
            ssd_path: String::new(),
            ssd_bytes: 0,
        }
    }

    #[test]
    fn a_valid_document_round_trips_and_an_invalid_one_is_refused() {
        let doc = document();
        doc.validate().expect("valid document");
        let parsed: Document = serde_json::from_str(&doc.json()).expect("json");
        assert_eq!(parsed, doc);

        let mut bad = doc.clone();
        bad.q6k_chunks = 33;
        assert!(bad.validate().is_err());
        bad = doc.clone();
        bad.decode_kernel = "fast".into();
        assert!(bad.validate().is_err());
        bad = doc;
        bad.max_new = bad.context + 1;
        assert!(bad.validate().is_err());
    }

    #[test]
    fn unknown_fields_are_refused() {
        assert!(
            serde_json::from_str::<Document>(r#"{"context":1,"max_new":1,"kv_type":"Q4_0","decode_kernel":"auto","prefill_kernel":"auto","q6k_chunks":0,"ssd_path":"","ssd_bytes":0,"extra":1}"#)
                .is_err()
        );
    }

    #[test]
    fn an_atomic_write_replaces_the_file_and_leaves_no_temporary() {
        let directory = std::env::temp_dir().join(format!(
            "rustilio-settings-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&directory).unwrap();
        let path = directory.join("chat.json");
        fs::write(&path, "old\n").unwrap();
        write_atomic(&path, "new\n").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "new\n");
        let leftovers: Vec<_> = fs::read_dir(&directory)
            .unwrap()
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty());
        let _ = fs::remove_dir_all(&directory);
    }
}
