// spec: product-release-07
//! Release candidate assembly, manifest/evidence ledger enforcement, and
//! offline packaged operator-control verification (P6.1a / SL-0018).
//!
//! Separates header-only candidate facts from fit/usable-context proofs,
//! enforces D-LI-06 (GPU-only product inference on open GGUF; CPU is an oracle
//! only, never a product backend or fallback), marks missing P0-P5 / P5.2
//! primary GPU cells `NOT_RUN` with owner/blocker/expiry, and verifies offline
//! packaged operator controls including restart and rollback.

pub mod candidate;
pub mod controller;
pub mod manifest;
mod pin_verify;

use crate::graph_state::admission::AdmissionError;
use std::fmt;

pub use candidate::{
    CandidateRecord, ContainerFormat, HeaderFacts, ProofState, QWEN4_ACTIVE_EXPERTS,
    QWEN4_CANDIDATE_ID, QWEN4_HARDLINK_COUNT, QWEN4_SINGLE_GGUF_BYTES, QWEN4_TOTAL_EXPERTS,
    SidecarCoupling, verify_hardlink_inode_group,
};
pub use controller::{
    BackendPin, LogEntry, ModelPin, OperatorPackageControl, PackageSpec, ProductBackendKind,
    RuntimePin, ServiceState, StatusSnapshot,
};
pub use manifest::{
    EvidenceClass, ExecutionBackend, GateStatus, LedgerEntry, LedgerStage, NotRunMeta,
    ReleaseManifest, ReleaseVerdict,
};

/// Typed errors for P6.1a release assembly and operator package controls.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AssemblyError {
    Io {
        op: &'static str,
        detail: String,
    },
    InvalidCandidate {
        detail: String,
    },
    HeaderFactNotProof {
        field: &'static str,
    },
    IncompleteIdentity {
        detail: &'static str,
    },
    HardlinkMismatch {
        path: String,
        expected_dev: u64,
        expected_ino: u64,
        observed_dev: u64,
        observed_ino: u64,
    },
    CpuProductFallbackForbidden {
        context: &'static str,
    },
    IncompleteNotRunMetadata {
        stage: LedgerStage,
        missing_field: &'static str,
    },
    UnmeasuredPassClaim {
        stage: LedgerStage,
        evidence_class: EvidenceClass,
    },
    NetworkOrDownloadForbidden {
        detail: String,
    },
    IdentityMismatch {
        target: String,
        detail: String,
    },
    UnknownModel {
        model_id: String,
    },
    FitRejected {
        model_id: String,
        error: AdmissionError,
    },
    RestartStateLost {
        detail: String,
    },
    NoPriorPackage,
    SilentSubstitution {
        field: &'static str,
        expected: String,
        observed: String,
    },
}

impl fmt::Display for AssemblyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { op, detail } => write!(f, "release assembly io during {op}: {detail}"),
            Self::InvalidCandidate { detail } => write!(f, "invalid candidate: {detail}"),
            Self::HeaderFactNotProof { field } => {
                write!(f, "header fact alone cannot satisfy {field} proof")
            }
            Self::IncompleteIdentity { detail } => {
                write!(f, "incomplete candidate identity: {detail}")
            }
            Self::HardlinkMismatch {
                path,
                expected_dev,
                expected_ino,
                observed_dev,
                observed_ino,
            } => write!(
                f,
                "hardlink {path} resolved to ({observed_dev}, {observed_ino}), expected ({expected_dev}, {expected_ino})"
            ),
            Self::CpuProductFallbackForbidden { context } => {
                write!(
                    f,
                    "CPU product backend or fallback is forbidden by D-LI-06 ({context})"
                )
            }
            Self::IncompleteNotRunMetadata {
                stage,
                missing_field,
            } => write!(
                f,
                "NOT_RUN entry for {} is missing required {missing_field}",
                stage.label()
            ),
            Self::UnmeasuredPassClaim {
                stage,
                evidence_class,
            } => write!(
                f,
                "PASS claim for {} requires measured evidence, found {}",
                stage.label(),
                evidence_class.label()
            ),
            Self::NetworkOrDownloadForbidden { detail } => {
                write!(f, "offline package forbids network/download: {detail}")
            }
            Self::IdentityMismatch { target, detail } => {
                write!(f, "pinned identity mismatch for {target}: {detail}")
            }
            Self::UnknownModel { model_id } => {
                write!(f, "model {model_id} is not pinned in the active package")
            }
            Self::FitRejected { model_id, error } => {
                write!(
                    f,
                    "model {model_id} fit rejected before allocation: {error}"
                )
            }
            Self::RestartStateLost { detail } => {
                write!(f, "restart failed to preserve saved state: {detail}")
            }
            Self::NoPriorPackage => write!(f, "rollback refused: no prior package is retained"),
            Self::SilentSubstitution {
                field,
                expected,
                observed,
            } => write!(
                f,
                "silent {field} substitution refused: expected {expected}, observed {observed}"
            ),
        }
    }
}

impl std::error::Error for AssemblyError {}
