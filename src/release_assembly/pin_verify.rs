// spec: product-release-07
//! Offline package pin verification and atomic state persistence helpers.

use crate::release_assembly::AssemblyError;
use crate::release_assembly::controller::{ModelPin, PackageSpec};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::unix::fs::MetadataExt;
use std::path::Path;

pub(super) struct PersistedState {
    pub(super) package_id: String,
    pub(super) selected_model_id: String,
    pub(super) backend_summary: String,
}

pub(super) fn reject_remote_uri(path: &Path) -> Result<(), AssemblyError> {
    let text = path.to_string_lossy();
    for prefix in ["http://", "https://", "ftp://", "hf://", "s3://"] {
        if text.starts_with(prefix) {
            return Err(AssemblyError::NetworkOrDownloadForbidden {
                detail: format!("remote URI {text} is disallowed in offline packages"),
            });
        }
    }
    Ok(())
}

pub(super) fn sha256_file_hex(path: &Path) -> Result<String, AssemblyError> {
    let mut file = File::open(path).map_err(|e| AssemblyError::Io {
        op: "open pinned file",
        detail: format!("{}: {e}", path.display()),
    })?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).map_err(|e| AssemblyError::Io {
            op: "read pinned file",
            detail: format!("{}: {e}", path.display()),
        })?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(hex, "{byte:02x}");
    }
    Ok(hex)
}

pub(super) fn verify_model_pin(model: &ModelPin) -> Result<(), AssemblyError> {
    reject_remote_uri(&model.artifact_path)?;
    let meta = fs::metadata(&model.artifact_path).map_err(|e| AssemblyError::IdentityMismatch {
        target: model.model_id.clone(),
        detail: format!("missing artifact {}: {e}", model.artifact_path.display()),
    })?;
    if !meta.is_file() {
        return Err(AssemblyError::IdentityMismatch {
            target: model.model_id.clone(),
            detail: "model path is not a regular file".to_owned(),
        });
    }
    if (meta.dev(), meta.ino(), meta.len())
        != (model.expected_dev, model.expected_ino, model.expected_len)
    {
        return Err(AssemblyError::IdentityMismatch {
            target: model.model_id.clone(),
            detail: format!(
                "inode/len ({}, {}, {}) != expected ({}, {}, {})",
                meta.dev(),
                meta.ino(),
                meta.len(),
                model.expected_dev,
                model.expected_ino,
                model.expected_len
            ),
        });
    }
    let actual_sha = sha256_file_hex(&model.artifact_path)?;
    if actual_sha != model.expected_sha256 {
        return Err(AssemblyError::IdentityMismatch {
            target: model.model_id.clone(),
            detail: format!(
                "sha256 {} != expected {}",
                actual_sha, model.expected_sha256
            ),
        });
    }
    Ok(())
}

pub(super) fn validate_package(pkg: &PackageSpec) -> Result<(), AssemblyError> {
    if !pkg.offline_only {
        return Err(AssemblyError::NetworkOrDownloadForbidden {
            detail: "package must declare offline_only=true".to_owned(),
        });
    }
    pkg.backend.validate()?;
    reject_remote_uri(&pkg.runtime.binary_path)?;
    let runtime_sha =
        sha256_file_hex(&pkg.runtime.binary_path).map_err(|e| AssemblyError::IdentityMismatch {
            target: pkg.runtime.version.clone(),
            detail: e.to_string(),
        })?;
    if runtime_sha != pkg.runtime.binary_sha256 {
        return Err(AssemblyError::IdentityMismatch {
            target: pkg.runtime.version.clone(),
            detail: format!(
                "runtime sha256 {} != expected {}",
                runtime_sha, pkg.runtime.binary_sha256
            ),
        });
    }
    if !pkg
        .models
        .iter()
        .any(|m| m.model_id == pkg.default_model_id)
    {
        return Err(AssemblyError::UnknownModel {
            model_id: pkg.default_model_id.clone(),
        });
    }
    for model in &pkg.models {
        verify_model_pin(model)?;
    }
    Ok(())
}

pub(super) fn write_state_atomic(
    state_dir: &Path,
    dst: &Path,
    package_id: &str,
    selected_model_id: &str,
    backend_summary: &str,
    state_label: &str,
) -> Result<(), AssemblyError> {
    let tmp = state_dir.join("package_state.kv.tmp");
    let body = format!(
        "package_id={package_id}\nselected_model_id={selected_model_id}\nbackend={backend_summary}\nstate={state_label}\n"
    );
    let mut file = File::create(&tmp).map_err(|e| AssemblyError::Io {
        op: "create temp state",
        detail: e.to_string(),
    })?;
    file.write_all(body.as_bytes())
        .map_err(|e| AssemblyError::Io {
            op: "write temp state",
            detail: e.to_string(),
        })?;
    file.sync_all().map_err(|e| AssemblyError::Io {
        op: "sync temp state",
        detail: e.to_string(),
    })?;
    fs::rename(&tmp, dst).map_err(|e| AssemblyError::Io {
        op: "rename state",
        detail: e.to_string(),
    })
}

pub(super) fn read_state(path: &Path) -> Result<PersistedState, AssemblyError> {
    let raw = fs::read_to_string(path).map_err(|e| AssemblyError::RestartStateLost {
        detail: format!("cannot read {}: {e}", path.display()),
    })?;
    let mut package_id = None;
    let mut selected_model_id = None;
    let mut backend_summary = None;
    for line in raw.lines() {
        if let Some((k, v)) = line.split_once('=') {
            match k {
                "package_id" => package_id = Some(v.to_owned()),
                "selected_model_id" => selected_model_id = Some(v.to_owned()),
                "backend" => backend_summary = Some(v.to_owned()),
                _ => {}
            }
        }
    }
    Ok(PersistedState {
        package_id: package_id.ok_or_else(|| AssemblyError::RestartStateLost {
            detail: "missing package_id in persisted state".to_owned(),
        })?,
        selected_model_id: selected_model_id.ok_or_else(|| AssemblyError::RestartStateLost {
            detail: "missing selected_model_id in persisted state".to_owned(),
        })?,
        backend_summary: backend_summary.ok_or_else(|| AssemblyError::RestartStateLost {
            detail: "missing backend in persisted state".to_owned(),
        })?,
    })
}
