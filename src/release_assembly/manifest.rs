// spec: product-release-07
//! Release manifest and P0-P5 / P5.2 evidence ledger assembler (TK-0080).

use crate::release_assembly::{AssemblyError, CandidateRecord};
use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

/// Tri-state gate status (`PASS`, `FAIL`, `NOT_RUN`). No `SKIP` and no `BLOCKED` gate value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GateStatus {
    Pass,
    Fail,
    NotRun,
}

impl GateStatus {
    /// Map workflow status strings into tri-state gate values; `BLOCKED` maps to `NOT_RUN`.
    pub fn from_workflow_status(status: &str) -> Result<Self, AssemblyError> {
        match status.trim().to_ascii_uppercase().as_str() {
            "PASS" => Ok(Self::Pass),
            "FAIL" => Ok(Self::Fail),
            "NOT_RUN" | "BLOCKED" => Ok(Self::NotRun),
            other => Err(AssemblyError::InvalidCandidate {
                detail: format!("unknown gate/workflow status {other}"),
            }),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Pass => "PASS",
            Self::Fail => "FAIL",
            Self::NotRun => "NOT_RUN",
        }
    }
}

/// O-REV-4 exact four-class evidence vocabulary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvidenceClass {
    Measured,
    Inspected,
    Inferred,
    Unverified,
}

impl EvidenceClass {
    pub fn label(self) -> &'static str {
        match self {
            Self::Measured => "measured",
            Self::Inspected => "inspected",
            Self::Inferred => "inferred",
            Self::Unverified => "unverified",
        }
    }
}

/// Ordered release ledger stages required before P6.1 release readiness.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LedgerStage {
    P0Evidence,
    P1Core,
    P2Loopback,
    P3Measurement,
    P4Efficiency,
    P5Accelerator,
    P5_2PrimaryGpu,
    P6_1aPackagingControls,
}

impl LedgerStage {
    pub const REQUIRED: [Self; 8] = [
        Self::P0Evidence,
        Self::P1Core,
        Self::P2Loopback,
        Self::P3Measurement,
        Self::P4Efficiency,
        Self::P5Accelerator,
        Self::P5_2PrimaryGpu,
        Self::P6_1aPackagingControls,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::P0Evidence => "P0-evidence",
            Self::P1Core => "P1-core",
            Self::P2Loopback => "P2-loopback",
            Self::P3Measurement => "P3-measurement",
            Self::P4Efficiency => "P4-efficiency",
            Self::P5Accelerator => "P5-accelerator",
            Self::P5_2PrimaryGpu => "P5.2-primary-gpu",
            Self::P6_1aPackagingControls => "P6.1a-packaging-controls",
        }
    }

    pub fn requires_gpu_product_backend(self) -> bool {
        matches!(self, Self::P5Accelerator | Self::P5_2PrimaryGpu)
    }
}

/// Backend classification enforcing D-LI-06 (GPU product path vs CPU test-phase oracle).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExecutionBackend {
    GpuOpenGguf {
        device_id: String,
        driver_lane: String,
    },
    CpuOracleOnly,
}

/// Mandatory metadata for every `NOT_RUN` cell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotRunMeta {
    pub owner: String,
    pub blocker: String,
    pub expiry: String,
}

impl NotRunMeta {
    pub fn validate(&self, stage: LedgerStage) -> Result<(), AssemblyError> {
        if self.owner.trim().is_empty() {
            return Err(AssemblyError::IncompleteNotRunMetadata {
                stage,
                missing_field: "owner",
            });
        }
        if self.blocker.trim().is_empty() {
            return Err(AssemblyError::IncompleteNotRunMetadata {
                stage,
                missing_field: "blocker",
            });
        }
        if self.expiry.trim().is_empty() {
            return Err(AssemblyError::IncompleteNotRunMetadata {
                stage,
                missing_field: "expiry",
            });
        }
        Ok(())
    }
}

/// One row of the P0-P5 / P6.1a release evidence ledger.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LedgerEntry {
    pub stage: LedgerStage,
    pub cell: String,
    pub status: GateStatus,
    pub evidence_class: EvidenceClass,
    pub backend: ExecutionBackend,
    pub command: String,
    pub evidence_path: String,
    pub not_run: Option<NotRunMeta>,
}

/// Release verdict computed from candidate identity/proofs and the P0-P5 ledger.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseVerdict {
    pub status: GateStatus,
    pub not_run_cells: Vec<(LedgerStage, NotRunMeta)>,
    pub blocking_reasons: Vec<String>,
}

/// Assembled release manifest and evidence ledger (TK-0080).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseManifest {
    pub runtime_version: String,
    pub runtime_commit: String,
    pub candidate: CandidateRecord,
    pub entries: BTreeMap<LedgerStage, LedgerEntry>,
    pub open_gaps: Vec<String>,
}

impl ReleaseManifest {
    /// Assemble the ledger from supplied stage entries, rejecting CPU product
    /// fallbacks on GPU stages and auto-populating any missing P0-P5/P5.2 cell
    /// as `NOT_RUN` with explicit owner, blocker, and expiry.
    pub fn assemble(
        runtime_version: impl Into<String>,
        runtime_commit: impl Into<String>,
        candidate: CandidateRecord,
        supplied: Vec<LedgerEntry>,
        default_owner: impl Into<String>,
        default_expiry: impl Into<String>,
    ) -> Result<Self, AssemblyError> {
        let default_owner = default_owner.into();
        let default_expiry = default_expiry.into();
        let mut entries = BTreeMap::new();
        let mut open_gaps = Vec::new();

        for entry in supplied {
            if entry.stage.requires_gpu_product_backend()
                && entry.status == GateStatus::Pass
                && matches!(entry.backend, ExecutionBackend::CpuOracleOnly)
            {
                return Err(AssemblyError::CpuProductFallbackForbidden {
                    context: entry.stage.label(),
                });
            }
            if entry.status == GateStatus::Pass && entry.evidence_class != EvidenceClass::Measured {
                return Err(AssemblyError::UnmeasuredPassClaim {
                    stage: entry.stage,
                    evidence_class: entry.evidence_class,
                });
            }
            if entry.status == GateStatus::NotRun {
                let meta =
                    entry
                        .not_run
                        .as_ref()
                        .ok_or(AssemblyError::IncompleteNotRunMetadata {
                            stage: entry.stage,
                            missing_field: "not_run",
                        })?;
                meta.validate(entry.stage)?;
                open_gaps.push(format!("{}: {}", entry.stage.label(), meta.blocker));
            }
            entries.insert(entry.stage, entry);
        }

        for stage in LedgerStage::REQUIRED {
            if let Entry::Vacant(slot) = entries.entry(stage) {
                let meta = NotRunMeta {
                    owner: default_owner.clone(),
                    blocker: format!("missing measured {} evidence cell", stage.label()),
                    expiry: default_expiry.clone(),
                };
                meta.validate(stage)?;
                open_gaps.push(format!("{}: {}", stage.label(), meta.blocker));
                slot.insert(LedgerEntry {
                    stage,
                    cell: "unassigned-cell".to_owned(),
                    status: GateStatus::NotRun,
                    evidence_class: EvidenceClass::Unverified,
                    backend: if stage.requires_gpu_product_backend() {
                        ExecutionBackend::GpuOpenGguf {
                            device_id: "unassigned-gpu".to_owned(),
                            driver_lane: "unassigned-driver".to_owned(),
                        }
                    } else {
                        ExecutionBackend::CpuOracleOnly
                    },
                    command: String::new(),
                    evidence_path: String::new(),
                    not_run: Some(meta),
                });
            }
        }

        Ok(Self {
            runtime_version: runtime_version.into(),
            runtime_commit: runtime_commit.into(),
            candidate,
            entries,
            open_gaps,
        })
    }

    /// Evaluate conjunction readiness. Any missing GPU/P5.2 cell or unproven
    /// header-only candidate keeps the verdict `NOT_RUN`; never claims release.
    pub fn evaluate_release_readiness(&self) -> ReleaseVerdict {
        let mut not_run_cells = Vec::new();
        let mut blocking_reasons = Vec::new();
        let mut any_fail = false;

        if let Err(err) = self.candidate.validate_for_release_gate() {
            blocking_reasons.push(err.to_string());
        }

        for stage in LedgerStage::REQUIRED {
            match self.entries.get(&stage) {
                Some(entry) => match entry.status {
                    GateStatus::Pass => {}
                    GateStatus::Fail => {
                        any_fail = true;
                        blocking_reasons.push(format!("{} gate failed", stage.label()));
                    }
                    GateStatus::NotRun => {
                        if let Some(meta) = &entry.not_run {
                            not_run_cells.push((stage, meta.clone()));
                            blocking_reasons.push(format!(
                                "{} is NOT_RUN (owner={}, blocker={}, expiry={})",
                                stage.label(),
                                meta.owner,
                                meta.blocker,
                                meta.expiry
                            ));
                        }
                    }
                },
                None => {
                    blocking_reasons.push(format!("{} is missing from ledger", stage.label()));
                }
            }
        }

        let status = if any_fail {
            GateStatus::Fail
        } else if !blocking_reasons.is_empty() {
            GateStatus::NotRun
        } else {
            GateStatus::Pass
        };

        ReleaseVerdict {
            status,
            not_run_cells,
            blocking_reasons,
        }
    }
}
