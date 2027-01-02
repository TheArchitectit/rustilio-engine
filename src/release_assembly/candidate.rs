// spec: product-release-07
//! Pinned candidate record for Qwen4 35B-A3B header facts and explicit
//! separation from fit and usable-context proofs (TK-0079).

use crate::artifact::{Coverage, DigestState, FileIdentity};
use crate::release_assembly::AssemblyError;
use crate::residency::policy::QWEN4_FILE_BYTES;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

/// Pinned primary candidate identifier for Qwen4 35B-A3B.
pub const QWEN4_CANDIDATE_ID: &str = "qwen4-35b-a3b";
/// Exact pinned single-GGUF length for Qwen4 35B-A3B (`38,576,714,016 B`).
pub const QWEN4_SINGLE_GGUF_BYTES: u64 = QWEN4_FILE_BYTES;
/// Expected hardlink count pointing to the single Qwen4 backing inode.
pub const QWEN4_HARDLINK_COUNT: usize = 3;
/// Pinned active routed experts per token for Qwen4 35B-A3B.
pub const QWEN4_ACTIVE_EXPERTS: u16 = 8;
/// Pinned total routed experts for Qwen4 35B-A3B.
pub const QWEN4_TOTAL_EXPERTS: u16 = 256;

/// Container format of a release candidate. Product release is open GGUF only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContainerFormat {
    OpenGguf,
    NativePack,
}

/// Sidecar coupling truth. Pairing by filename, directory, or proximity is refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SidecarCoupling {
    /// Required companion weights/components (e.g. embedded nextn) live inside the single GGUF.
    EmbeddedInSingleAsset,
    /// Sidecar coupled explicitly via header metadata digest/id.
    HeaderCoupled { companion_id: String },
    /// Sidecar coupling is unproven and must fail closed.
    Unproven { reason: String },
}

/// Header-derived architecture and tensor facts. Never proof of fit or usable context.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeaderFacts {
    pub declared_context_tokens: u32,
    pub advisory_file_type_label: String,
    pub observed_tensor_types: Vec<String>,
    pub active_experts: u16,
    pub total_experts: u16,
    pub has_ssm: bool,
    pub has_attention: bool,
    pub has_embedded_nextn: bool,
    pub sidecar_coupling: SidecarCoupling,
}

/// Separate proof state distinguishing unmeasured header metadata from measured cells.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProofState {
    /// Only header facts exist; fit and usable context remain unproven.
    UnprovenHeaderOnly,
    /// Measured on an exact declared GPU cell.
    Measured {
        cell: String,
        value: u64,
        evidence_path: String,
    },
}

/// Pinned release candidate record (TK-0079).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CandidateRecord {
    pub candidate_id: String,
    pub container: ContainerFormat,
    pub identity: FileIdentity,
    pub hardlink_aliases: Vec<String>,
    pub header_facts: HeaderFacts,
    pub fit_proof: ProofState,
    pub usable_context_proof: ProofState,
}

impl CandidateRecord {
    /// Construct the pinned Qwen4 35B-A3B header-fact record (`38,576,714,016 B`,
    /// 3 hardlinks on 1 inode, 8/256 experts, SSM + attention, embedded nextn)
    /// with fit and usable-context proofs explicitly `UnprovenHeaderOnly`.
    pub fn qwen4_header_pin(
        identity: FileIdentity,
        hardlink_aliases: Vec<String>,
        declared_context_tokens: u32,
        advisory_file_type_label: impl Into<String>,
        observed_tensor_types: Vec<String>,
    ) -> Result<Self, AssemblyError> {
        if identity.len != QWEN4_SINGLE_GGUF_BYTES {
            return Err(AssemblyError::InvalidCandidate {
                detail: format!(
                    "Qwen4 35B-A3B length must be {} B, got {} B",
                    QWEN4_SINGLE_GGUF_BYTES, identity.len
                ),
            });
        }
        if hardlink_aliases.len() != QWEN4_HARDLINK_COUNT {
            return Err(AssemblyError::InvalidCandidate {
                detail: format!(
                    "Qwen4 35B-A3B expects {} hardlink aliases on 1 inode, got {}",
                    QWEN4_HARDLINK_COUNT,
                    hardlink_aliases.len()
                ),
            });
        }
        if observed_tensor_types.is_empty() {
            return Err(AssemblyError::InvalidCandidate {
                detail: "observed tensor types from the tensor table must be non-empty".to_owned(),
            });
        }
        Ok(Self {
            candidate_id: QWEN4_CANDIDATE_ID.to_owned(),
            container: ContainerFormat::OpenGguf,
            identity,
            hardlink_aliases,
            header_facts: HeaderFacts {
                declared_context_tokens,
                advisory_file_type_label: advisory_file_type_label.into(),
                observed_tensor_types,
                active_experts: QWEN4_ACTIVE_EXPERTS,
                total_experts: QWEN4_TOTAL_EXPERTS,
                has_ssm: true,
                has_attention: true,
                has_embedded_nextn: true,
                sidecar_coupling: SidecarCoupling::EmbeddedInSingleAsset,
            },
            fit_proof: ProofState::UnprovenHeaderOnly,
            usable_context_proof: ProofState::UnprovenHeaderOnly,
        })
    }

    /// Check whether the candidate satisfies every identity, completeness,
    /// sidecar, fit, and usable-context requirement for entering release gates.
    pub fn validate_for_release_gate(&self) -> Result<(), AssemblyError> {
        if self.container != ContainerFormat::OpenGguf {
            return Err(AssemblyError::InvalidCandidate {
                detail: "product release candidate must be open GGUF".to_owned(),
            });
        }
        if self.identity.coverage != Coverage::WholeFile {
            return Err(AssemblyError::IncompleteIdentity {
                detail: "sparse header coverage is insufficient; whole-file coverage required",
            });
        }
        if matches!(self.identity.digest, DigestState::NotMeasured) {
            return Err(AssemblyError::IncompleteIdentity {
                detail: "whole-file SHA-256 digest is not measured",
            });
        }
        if self.hardlink_aliases.is_empty() {
            return Err(AssemblyError::IncompleteIdentity {
                detail: "hardlink alias list is empty",
            });
        }
        if let SidecarCoupling::Unproven { reason } = &self.header_facts.sidecar_coupling {
            return Err(AssemblyError::InvalidCandidate {
                detail: format!("unproven sidecar coupling: {reason}"),
            });
        }
        if matches!(self.fit_proof, ProofState::UnprovenHeaderOnly) {
            return Err(AssemblyError::HeaderFactNotProof { field: "fit" });
        }
        if matches!(self.usable_context_proof, ProofState::UnprovenHeaderOnly) {
            return Err(AssemblyError::HeaderFactNotProof {
                field: "usable_context",
            });
        }
        Ok(())
    }
}

/// Verify on the filesystem that every alias path resolves to the exact same
/// backing `(dev, ino, len)` inode (e.g. 3 hardlinks on 1 inode).
pub fn verify_hardlink_inode_group(paths: &[&Path]) -> Result<(u64, u64, u64), AssemblyError> {
    let first = paths
        .first()
        .ok_or_else(|| AssemblyError::InvalidCandidate {
            detail: "at least one hardlink path is required".to_owned(),
        })?;
    let base_meta = std::fs::metadata(first).map_err(|e| AssemblyError::Io {
        op: "stat hardlink base",
        detail: e.to_string(),
    })?;
    let expected = (base_meta.dev(), base_meta.ino(), base_meta.len());
    for path in &paths[1..] {
        let meta = std::fs::metadata(path).map_err(|e| AssemblyError::Io {
            op: "stat hardlink alias",
            detail: e.to_string(),
        })?;
        if (meta.dev(), meta.ino()) != (expected.0, expected.1) {
            return Err(AssemblyError::HardlinkMismatch {
                path: path.display().to_string(),
                expected_dev: expected.0,
                expected_ino: expected.1,
                observed_dev: meta.dev(),
                observed_ino: meta.ino(),
            });
        }
    }
    Ok(expected)
}
