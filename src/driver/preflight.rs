//! Dispatch-free G0 offline preflight for the CUDA backend.
//!
//! Unifies the kernel-driver identity probe and the NVRTC candidate selection
//! into one stage-named refusal that runs before any device-context creation. It
//! never selects a backend and never dispatches: a refusal is reachable with no
//! CUDA library and no device.
//!
//! The NVRTC selection reported here is the dispatch-free observable under the
//! order policy: an explicit pin is tried first-only, otherwise the first
//! ordered candidate whose library compiled the kernel source wins. It makes no
//! device-acceptance claim; the runtime `nvrtc_compat::select` after context
//! creation remains the acceptance authority (named gap
//! `device-acceptance-not-in-G0`).
// spec: drv-pf-01, drv-pf-02, drv-pf-03, drv-pf-04, drv-pf-05, drv-pf-06,
// spec: drv-pf-07, drv-pf-08, drv-pf-09, drv-pf-10, drv-pf-11, drv-pf-12

use crate::driver::{
    DriverInfo, DriverKind, DriverPolicy, ENV_DRIVER, ProbeSources, detect, enforce, parse_policy,
};
use crate::nvrtc_compat::order_candidates;
use crate::{Error, Result};
use std::env::VarError;
use std::path::{Path, PathBuf};

/// The kernel-driver environment assertion was unparseable.
pub const STAGE_DRIVER_IDENTITY: &str = "preflight/driver-identity";
/// No ordered NVRTC candidate compiled the kernel source.
pub const STAGE_NVRTC_GENERATION: &str = "preflight/nvrtc-generation";
/// The explicit NVRTC pin failed its first-only attempt.
pub const STAGE_NVRTC_PIN: &str = "preflight/nvrtc-pin";
/// The driver identity was unknown or mismatched.
pub const STAGE_IDENTITY: &str = "preflight/identity";

/// Injectable NVRTC candidate seam.
///
/// Candidate discovery and compilation are behind this trait so the preflight
/// touches no library directly; ordering still canonicalizes discovered paths.
/// Production uses [`SystemNvrtcSources`]; a double proves refusal only.
pub trait NvrtcSources {
    /// Every candidate library the local install exposes, unordered.
    fn discovered(&self) -> Vec<PathBuf>;
    /// Compile `source` for `architecture` with the library at `path`.
    fn compile(&self, path: &Path, source: &str, architecture: &str) -> Result<()>;
}

/// Real discovery and NVRTC compilation. The only OS-touching implementation.
pub struct SystemNvrtcSources;

impl NvrtcSources for SystemNvrtcSources {
    fn discovered(&self) -> Vec<PathBuf> {
        crate::nvrtc_compat::discover()
    }

    fn compile(&self, path: &Path, source: &str, architecture: &str) -> Result<()> {
        crate::nvrtc_compat::compile_with(path, source, architecture).map(|_| ())
    }
}

/// A passed preflight: the observed driver identity and the NVRTC selection.
///
/// The NVRTC selection is the dispatch-free observable under the order policy
/// (explicit pin first-only; otherwise the first ordered candidate that
/// compiled the kernel source). It makes no device-acceptance claim; the named
/// gap `device-acceptance-not-in-G0` covers whether the driver accepts the
/// emitted PTX, and the runtime `nvrtc_compat::select` after context creation
/// remains the acceptance authority.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preflight {
    driver: DriverInfo,
    nvrtc: NvrtcSelection,
}

impl Preflight {
    /// The observed kernel-driver identity that satisfied the policy.
    pub fn driver(&self) -> &DriverInfo {
        &self.driver
    }

    /// How the NVRTC library was chosen, dispatch-free.
    pub fn nvrtc(&self) -> &NvrtcSelection {
        &self.nvrtc
    }
}

/// Which NVRTC library the dispatch-free selection settled on.
///
/// This is the dispatch-free observable under the order policy (explicit pin
/// first-only; otherwise the first ordered candidate that compiled the kernel
/// source). It makes no device-acceptance claim: the named gap
/// `device-acceptance-not-in-G0` covers what a device load would prove, and the
/// runtime `nvrtc_compat::select` after context creation remains the
/// acceptance authority.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NvrtcSelection {
    /// The explicit `RUSTILIO_NVRTC` library, which compiled first-only.
    Pinned(PathBuf),
    /// The first ordered discovered candidate that compiled the kernel source.
    Discovered(PathBuf),
}

/// Run the offline preflight: identity, then NVRTC pin or generation.
///
/// Stage-named refusals preserve the `Error` variant family: identity failures
/// are `Error::Driver`, NVRTC failures are `Error::Backend` whatever variant
/// the injected [`NvrtcSources`] seam returned, and every refusal's display text
/// starts with its stage string. No device dispatch of any kind occurs.
pub fn preflight(
    sources: &impl ProbeSources,
    nvrtc: &impl NvrtcSources,
    raw_driver: std::result::Result<String, VarError>,
    raw_nvrtc: Option<PathBuf>,
) -> Result<Preflight> {
    let policy = match raw_driver {
        Ok(value) => {
            parse_policy(Some(&value)).map_err(|err| staged(STAGE_DRIVER_IDENTITY, err))?
        }
        Err(VarError::NotPresent) => {
            parse_policy(None).map_err(|err| staged(STAGE_DRIVER_IDENTITY, err))?
        }
        Err(VarError::NotUnicode(_)) => {
            return Err(Error::Driver(format!(
                "{STAGE_DRIVER_IDENTITY}: {ENV_DRIVER} is not valid UTF-8; use auto, proprietary, or nvdriver"
            )));
        }
    };
    let driver = detect(sources);
    if let Err(err) = enforce(policy, &driver) {
        // Require(Unknown) and an unconfirmed observation are identity-stage
        // failures; two known kinds that disagree are driver-identity failures.
        let stage = match (policy, driver.kind()) {
            (DriverPolicy::Require(DriverKind::Unknown), _) => STAGE_IDENTITY,
            (_, DriverKind::Unknown) => STAGE_IDENTITY,
            _ => STAGE_DRIVER_IDENTITY,
        };
        return Err(staged(stage, err));
    }
    let nvrtc = resolve_nvrtc(nvrtc, raw_nvrtc)?;
    Ok(Preflight { driver, nvrtc })
}

/// Select an NVRTC library without a device: pin first-only, else ordered.
fn resolve_nvrtc(nvrtc: &impl NvrtcSources, pin: Option<PathBuf>) -> Result<NvrtcSelection> {
    if let Some(pin) = pin {
        // First-only: a failing pin never advances to a discovered candidate,
        // and the refusal names the pin that was tried.
        nvrtc
            .compile(&pin, crate::cuda::KERNEL, crate::cuda::ADA_ARCH)
            .map_err(|err| {
                staged_backend(STAGE_NVRTC_PIN, format!("{}: {err}", pin.display()))
            })?;
        return Ok(NvrtcSelection::Pinned(pin));
    }
    let ordered = order_candidates(None, nvrtc.discovered());
    if ordered.is_empty() {
        return Err(staged_backend(
            STAGE_NVRTC_GENERATION,
            "CUDA NVRTC: no libnvrtc candidate found; set RUSTILIO_NVRTC",
        ));
    }
    let mut failures: Vec<String> = Vec::new();
    for path in &ordered {
        match nvrtc.compile(path, crate::cuda::KERNEL, crate::cuda::ADA_ARCH) {
            Ok(()) => return Ok(NvrtcSelection::Discovered(path.clone())),
            Err(err) => failures.push(format!("{}: {err}", path.display())),
        }
    }
    Err(staged_backend(
        STAGE_NVRTC_GENERATION,
        format!(
            "CUDA NVRTC: no candidate toolkit compiled the kernel source\n{}",
            failures.join("\n")
        ),
    ))
}

/// Prefix a refusal with its stage string, keeping the error variant family.
fn staged(stage: &str, err: Error) -> Error {
    match err {
        Error::Driver(text) => Error::Driver(format!("{stage}: {text}")),
        // Every other variant on an identity-stage error is carried as a
        // stage-named Backend refusal, so no error escapes without its stage
        // string. NVRTC stages use `staged_backend` instead.
        other => Error::Backend(format!("{stage}: {other}")),
    }
}

/// Prefix an NVRTC refusal with its stage string, forcing `Error::Backend`.
///
/// The NVRTC stages must yield `Backend` regardless of the seam error variant:
/// a public `NvrtcSources` may return `Error::Driver` (or any other variant).
fn staged_backend(stage: &str, detail: impl std::fmt::Display) -> Error {
    Error::Backend(format!("{stage}: {detail}"))
}
