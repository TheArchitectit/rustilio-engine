//! Filesystem-backed probe seam for the driver module.
//!
//! `ProbeSources` has two methods so tests can inject a map-backed reader; no
//! test opens a file, mutates the environment, or needs a GPU.
// spec: drv-sel-01, drv-sel-04, drv-sel-06

use super::{DriverInfo, ENV_DRIVER, classify, enforce, parse_policy};
use crate::{Error, Result};
use std::env::VarError;

const PROC_VERSION: &str = "/proc/driver/nvidia/version";
const MODULE_NVDRIVER: &str = "/sys/module/nvidia_rs";
const MODULE_PROPRIETARY: &str = "/sys/module/nvidia/initstate";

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

/// Read through the injected sources, then classify. Cannot fail.
pub fn detect(sources: &impl ProbeSources) -> DriverInfo {
    let version = sources.read_first_line(PROC_VERSION).ok();
    classify(
        version.as_deref(),
        sources.exists(MODULE_NVDRIVER),
        sources.exists(MODULE_PROPRIETARY),
    )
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
