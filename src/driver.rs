//! Kernel-driver identity probe for the CUDA backend.
//!
//! The CUDA userspace library (`libcuda.so`) is the same on the proprietary
//! driver and on nvdriver; only the kernel module behind it differs. This
//! module observes which one is present and enforces an optional operator
//! assertion. It never selects a backend: `src/cuda.rs` stays fail-closed and
//! never substitutes CPU work for an explicit CUDA request.
//!
//! Research and acceptance status: `docs/research/alternate-driver-support/`.
// spec: drv-sel-01, drv-sel-02, drv-sel-04, drv-sel-06

use crate::{Error, Result};
use std::env::VarError;

/// Environment variable that asserts the expected kernel driver.
pub const ENV_DRIVER: &str = "RUSTILIO_CUDA_DRIVER";

const PROC_VERSION: &str = "/proc/driver/nvidia/version";
const MODULE_NVDRIVER: &str = "/sys/module/nvidia_rs";
const MODULE_PROPRIETARY: &str = "/sys/module/nvidia/initstate";

/// nvdriver's `/proc` banner marker (`kernel-open/nvidia/rmapi_node.c`).
const NVDRIVER_MARKER: &str = "(nvdriver clean-room Rust)";
/// Prefix both drivers print; checked *after* the marker.
const NVRM_PREFIX: &str = "NVRM version:";

/// Diagnostic detail is capped so a hostile procfs cannot bloat a log.
const MAX_DETAIL: usize = 160;

/// Which kernel driver is expected to sit under the CUDA userspace library.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DriverKind {
    Proprietary,
    Nvdriver,
    Unknown,
}

impl DriverKind {
    /// Stable, lowercase name used in diagnostics.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Proprietary => "proprietary",
            Self::Nvdriver => "nvdriver",
            Self::Unknown => "unknown",
        }
    }
}

/// Which observation produced the answer, strongest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DriverSource {
    /// `/proc/driver/nvidia/version` — the kernel module's own banner.
    ProcVersion,
    /// `/sys/module/...` presence, used only when the banner is unreadable.
    ModulePresence,
    /// Nothing readable; the kind is `Unknown`.
    None,
}

impl DriverSource {
    fn as_str(self) -> &'static str {
        match self {
            Self::ProcVersion => "proc_version",
            Self::ModulePresence => "module",
            Self::None => "none",
        }
    }
}

/// The probe outcome. Always present; a failed observation is `Unknown`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DriverInfo {
    kind: DriverKind,
    source: DriverSource,
    detail: String,
}

impl DriverInfo {
    fn new(kind: DriverKind, source: DriverSource, detail: impl Into<String>) -> Self {
        Self {
            kind,
            source,
            detail: sanitise(detail.into()),
        }
    }

    /// The observed driver kind, or `Unknown`.
    pub fn kind(&self) -> DriverKind {
        self.kind
    }

    /// The observation that produced [`kind`](Self::kind).
    pub fn source(&self) -> DriverSource {
        self.source
    }

    /// One sanitised line: the banner text, or a short reason.
    pub fn detail(&self) -> &str {
        &self.detail
    }

    /// `"nvdriver (proc_version)"` — for `Cuda::description` and `check-cuda`.
    pub fn summary(&self) -> String {
        format!("{} ({})", self.kind.as_str(), self.source.as_str())
    }
}

/// Keep detail output single-line, control-free and bounded before it reaches a log.
fn sanitise(detail: String) -> String {
    let line = detail.lines().next().unwrap_or_default().trim();
    line.chars()
        .filter(|c| !c.is_control())
        .take(MAX_DETAIL)
        .collect()
}

/// Append a diagnostic note without letting the banner truncate it away.
fn sanitise_with_note(detail: &str, note: &str) -> String {
    let line = detail.lines().next().unwrap_or_default().trim();
    let room = MAX_DETAIL.saturating_sub(note.chars().count());
    let mut out: String = line
        .chars()
        .filter(|c| !c.is_control())
        .take(room)
        .collect();
    out.push_str(note);
    out
}

/// The two file primitives the probe needs. Tests inject a map-backed impl.
pub trait ProbeSources {
    /// First line of `path`, trailing whitespace removed.
    fn read_first_line(&self, path: &str) -> std::io::Result<String>;
    fn exists(&self, path: &str) -> bool;
}

/// Real filesystem. The only type in this module that touches the OS.
pub struct SystemSources;

impl ProbeSources for SystemSources {
    fn read_first_line(&self, path: &str) -> std::io::Result<String> {
        let text = std::fs::read_to_string(path)?;
        Ok(text
            .lines()
            .next()
            .unwrap_or_default()
            .trim_end()
            .to_string())
    }

    fn exists(&self, path: &str) -> bool {
        std::path::Path::new(path).exists()
    }
}

/// Pure, total classification. No I/O; "cannot tell" is `Unknown`, not an error.
pub fn classify(
    version: Option<&str>,
    nvdriver_module: bool,
    proprietary_live: bool,
) -> DriverInfo {
    let Some(version) = version else {
        return if nvdriver_module {
            DriverInfo::new(
                DriverKind::Nvdriver,
                DriverSource::ModulePresence,
                "nvidia_rs module present",
            )
        } else if proprietary_live {
            DriverInfo::new(
                DriverKind::Proprietary,
                DriverSource::ModulePresence,
                "nvidia module live",
            )
        } else {
            DriverInfo::new(
                DriverKind::Unknown,
                DriverSource::None,
                "no readable driver identity",
            )
        };
    };

    // Marker before the shared `NVRM version:` prefix: nvdriver's banner is
    // both, and checking the prefix first would misclassify every nvdriver host.
    let (kind, detail) = if version.contains(NVDRIVER_MARKER) {
        (DriverKind::Nvdriver, version)
    } else if version.starts_with(NVRM_PREFIX) {
        (DriverKind::Proprietary, version)
    } else {
        (DriverKind::Unknown, "unrecognised version banner")
    };
    let note = if modules_disagree(kind, nvdriver_module, proprietary_live) {
        "; modules disagree"
    } else {
        ""
    };
    DriverInfo::new(
        kind,
        DriverSource::ProcVersion,
        sanitise_with_note(detail, note),
    )
}

fn modules_disagree(kind: DriverKind, nvdriver_module: bool, proprietary_live: bool) -> bool {
    match kind {
        DriverKind::Nvdriver => !nvdriver_module,
        // A proprietary banner with nvdriver's module loaded is a disagreement
        // even when /sys/module/nvidia exists (nvdriver presents it as a link).
        DriverKind::Proprietary => nvdriver_module || !proprietary_live,
        DriverKind::Unknown => false,
    }
}

/// What the operator asserted, if anything.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DriverPolicy {
    /// Accept whatever the probe finds. Default.
    Auto,
    /// Fail unless the probe confirms this kind.
    Require(DriverKind),
}

/// Parse the raw environment value. `Ok(Auto)` when unset; unknown values fail.
pub fn parse_policy(raw: Option<&str>) -> Result<DriverPolicy> {
    let Some(raw) = raw else {
        return Ok(DriverPolicy::Auto);
    };
    let value = raw.trim();
    if value.is_empty() {
        return Err(Error::Driver(format!(
            "{ENV_DRIVER} is set but empty; use auto, proprietary, or nvdriver"
        )));
    }
    if value.eq_ignore_ascii_case("auto") {
        return Ok(DriverPolicy::Auto);
    }
    if value.eq_ignore_ascii_case("proprietary") {
        return Ok(DriverPolicy::Require(DriverKind::Proprietary));
    }
    if value.eq_ignore_ascii_case("nvdriver") {
        return Ok(DriverPolicy::Require(DriverKind::Nvdriver));
    }
    Err(Error::Driver(format!(
        "{ENV_DRIVER}={value:?} is not recognised; use auto, proprietary, or nvdriver"
    )))
}

/// Read through the injected sources, then classify. Cannot fail.
pub fn detect(sources: &impl ProbeSources) -> DriverInfo {
    let version = sources.read_first_line(PROC_VERSION).ok();
    classify(
        version.as_deref(),
        sources.exists(MODULE_NVDRIVER),
        sources.exists(MODULE_PROPRIETARY),
    )
}

/// Pure policy check. `Auto` never fails; `Require` fails on ignorance or mismatch.
pub fn enforce(policy: DriverPolicy, info: &DriverInfo) -> Result<()> {
    let DriverPolicy::Require(expected) = policy else {
        return Ok(());
    };
    // Unreachable through `parse_policy`, but `DriverPolicy` is public: a
    // `Require(Unknown)` must not silently pass on an unknown host.
    if expected == DriverKind::Unknown {
        return Err(Error::Driver(
            "internal error: the unknown driver kind cannot be required".into(),
        ));
    }
    if info.kind() == expected {
        return Ok(());
    }
    if info.kind() == DriverKind::Unknown {
        return Err(Error::Driver(format!(
            "{ENV_DRIVER} requires {} but the probe could not confirm the kernel driver",
            expected.as_str()
        )));
    }
    Err(Error::Driver(format!(
        "{ENV_DRIVER} requires {} but the probe found {}",
        expected.as_str(),
        info.kind().as_str()
    )))
}

/// Read the environment through `raw` (fetched by the caller), probe and enforce.
///
/// Taking the `Result` rather than calling `std::env::var` here keeps a
/// non-UTF-8 value a hard error instead of a silently dropped `None` (which
/// would mean `Auto`, i.e. silent fallback).
pub fn resolve_from(
    sources: &impl ProbeSources,
    raw: std::result::Result<String, VarError>,
) -> Result<DriverInfo> {
    let policy = match raw {
        Ok(value) => parse_policy(Some(&value))?,
        Err(VarError::NotPresent) => parse_policy(None)?,
        Err(VarError::NotUnicode(_)) => {
            return Err(Error::Driver(format!(
                "{ENV_DRIVER} is not valid UTF-8; use auto, proprietary, or nvdriver"
            )));
        }
    };
    let info = detect(sources);
    enforce(policy, &info)?;
    Ok(info)
}
