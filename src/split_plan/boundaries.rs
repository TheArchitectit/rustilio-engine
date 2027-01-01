// spec: product-accelerator-12
//! Track boundaries, tri-state gate governance, and beyond-memory pack guards (TK-0077, TK-0078).
//!
//! Enforces:
//! - `nvdriver` stays a separately approved required track alongside stock
//!   controls and never replaces stock controls (`D-REV-4`).
//! - Flash-Next (~94 GB) and DeepSeek-V4.1-Flash (116.84 GB) stay separate 2/5
//!   admission rejects, never P5 cells or P5 tasks, and DeepSeek requires an
//!   engram manifest.
//! - Ling 8.41 GB is a MoE isolation test, not a beyond-memory reject.
//! - Gate values remain strictly tri-state (`PASS`, `FAIL`, `NOT_RUN`);
//!   evidence classes remain `measured`, `inspected`, `inferred`, `unverified`
//!   (`O-REV-4`, `product-accelerator-13`).

use std::fmt;

/// Flash-Next 3-shard set A byte sum (`94,525,391,424 B`, ~94.53 GB, 10/512 experts).
pub const FLASH_NEXT_A_BYTES: u64 = 94_525_391_424;
/// Flash-Next 3-shard set B byte sum (`93,944,958,144 B`, ~93.94 GB, 10/512 experts).
pub const FLASH_NEXT_B_BYTES: u64 = 93_944_958_144;
/// DeepSeek-V4.1-Flash 3-shard corrected byte sum (`116,838,698,912 B`, 116.84 GB, 6/384 experts).
pub const DEEPSEEK_V41_FLASH_BYTES: u64 = 116_838_698_912;
/// Ling Q8 MoE isolation test size (`8,410,000,000 B`, 8.41 GB, 8/128 experts; NOT beyond memory).
pub const LING_MOE_ISOLATION_BYTES: u64 = 8_410_000_000;

/// Tri-state gate disposition (`product-accelerator-04`, `product-accelerator-13`).
///
/// `BLOCKED` is workflow status mapped to `NotRun` with blocker, owner, and
/// expiry; `BEHAVIOR-PENDING` is a narrative note only, never a gate value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GateDisposition {
    Pass,
    Fail,
    NotRun,
}

impl GateDisposition {
    pub fn label(self) -> &'static str {
        match self {
            Self::Pass => "PASS",
            Self::Fail => "FAIL",
            Self::NotRun => "NOT_RUN",
        }
    }

    /// Parse only the three legal gate values; refuses `BLOCKED`, `SKIP`, and `BEHAVIOR-PENDING`.
    pub fn parse(raw: &str) -> Result<Self, BoundaryError> {
        match raw.trim() {
            "PASS" => Ok(Self::Pass),
            "FAIL" => Ok(Self::Fail),
            "NOT_RUN" => Ok(Self::NotRun),
            other => Err(BoundaryError::InvalidGateDisposition(other.to_owned())),
        }
    }
}

/// Evidence class vocabulary (`O-REV-4`, `product-accelerator-13`).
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

    /// Parse only the four legal evidence classes; refuses `NOT_RUN` and `BEHAVIOR-PENDING`.
    pub fn parse(raw: &str) -> Result<Self, BoundaryError> {
        match raw.trim() {
            "measured" => Ok(Self::Measured),
            "inspected" => Ok(Self::Inspected),
            "inferred" => Ok(Self::Inferred),
            "unverified" => Ok(Self::Unverified),
            other => Err(BoundaryError::InvalidEvidenceClass(other.to_owned())),
        }
    }
}

/// Structured `NOT_RUN` record requiring a named blocker, owner role, and expiry (TK-0077).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotRunRecord {
    pub task_id: String,
    pub disposition: GateDisposition,
    pub blocker: String,
    pub owner_role: String,
    pub expiry: String,
}

impl NotRunRecord {
    pub fn validate(&self) -> Result<(), BoundaryError> {
        if self.task_id.trim().is_empty() {
            return Err(BoundaryError::IncompleteNotRunRecord(
                "task_id must be non-empty".into(),
            ));
        }
        if self.disposition != GateDisposition::NotRun {
            return Err(BoundaryError::IncompleteNotRunRecord(format!(
                "NOT_RUN record must carry disposition NOT_RUN, got {}",
                self.disposition.label()
            )));
        }
        if self.blocker.trim().is_empty() {
            return Err(BoundaryError::IncompleteNotRunRecord(
                "blocker must be named".into(),
            ));
        }
        if self.owner_role.trim().is_empty() {
            return Err(BoundaryError::IncompleteNotRunRecord(
                "owner_role must be named".into(),
            ));
        }
        if self.expiry.trim().is_empty() {
            return Err(BoundaryError::IncompleteNotRunRecord(
                "expiry must be named".into(),
            ));
        }
        Ok(())
    }
}

/// Per-cell stock and alternate-driver (`nvdriver`) qualification status (`D-REV-4`, TK-0078).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DriverTrackQualification {
    pub cell_id: String,
    pub stock_controls: GateDisposition,
    pub nvdriver_same_cell: GateDisposition,
    pub nvdriver_separate_approval: bool,
    /// Must always be `false`: `nvdriver` is an additional requirement and never replaces stock.
    pub nvdriver_replaces_stock: bool,
}

/// Intended role proposed for a portfolio pack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackRole {
    /// Separate 2/5 admission reject test (not a P5 cell or P5 task).
    AdmissionRejectTwoOfFive,
    /// MoE isolation test (not beyond memory).
    MoeIsolationTest,
    /// P5 qualification cell / task.
    P5QualificationCell,
}

/// Request to classify a portfolio pack against TK-0078 track boundaries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackBoundaryRequest {
    pub pack_id: String,
    pub total_bytes: u64,
    pub proposed_role: PackRole,
    pub engram_manifest_present: bool,
    /// Optional `(present, total)` shard count when evaluating a partial set such as `(2, 5)`.
    pub partial_shards: Option<(u8, u8)>,
}

/// Verified boundary classification for a portfolio pack.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PackClassification {
    /// Kept as a separate beyond-memory admission reject; never admitted as a P5 cell/task.
    BeyondMemoryAdmissionReject {
        pack_id: String,
        total_bytes: u64,
        requires_engram_manifest: bool,
        p5_cell_allowed: bool,
    },
    /// MoE isolation test pack (not beyond memory).
    MoeIsolation {
        pack_id: String,
        total_bytes: u64,
        beyond_memory: bool,
    },
    /// Standard P5 qualification candidate pack.
    P5Candidate { pack_id: String, total_bytes: u64 },
}

/// Boundary and governance violations rejected fail-closed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BoundaryError {
    InvalidGateDisposition(String),
    InvalidEvidenceClass(String),
    IncompleteNotRunRecord(String),
    NvdriverCannotReplaceStock {
        cell_id: String,
    },
    NvdriverRequiresSeparateApproval {
        cell_id: String,
    },
    StockControlsNotPassing {
        cell_id: String,
        state: GateDisposition,
    },
    NvdriverSameCellNotPassing {
        cell_id: String,
        state: GateDisposition,
    },
    BeyondMemoryPackNotP5Cell {
        pack_id: String,
        total_bytes: u64,
    },
    EngramManifestRequired {
        pack_id: String,
    },
    PartialSetRejected {
        pack_id: String,
        present: u8,
        total: u8,
    },
    LingIsMoeIsolationNotBeyondMemory {
        pack_id: String,
        total_bytes: u64,
    },
}

impl fmt::Display for BoundaryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidGateDisposition(raw) => write!(
                f,
                "invalid gate disposition {raw:?}: only PASS, FAIL, or NOT_RUN are allowed"
            ),
            Self::InvalidEvidenceClass(raw) => write!(
                f,
                "invalid evidence class {raw:?}: only measured, inspected, inferred, or unverified are allowed"
            ),
            Self::IncompleteNotRunRecord(msg) => write!(f, "incomplete NOT_RUN record: {msg}"),
            Self::NvdriverCannotReplaceStock { cell_id } => write!(
                f,
                "cell {cell_id}: alternate driver (nvdriver) never replaces stock controls (D-REV-4)"
            ),
            Self::NvdriverRequiresSeparateApproval { cell_id } => write!(
                f,
                "cell {cell_id}: alternate driver (nvdriver) requires its own separate approval track"
            ),
            Self::StockControlsNotPassing { cell_id, state } => write!(
                f,
                "cell {cell_id}: stock controls are {}, expected PASS",
                state.label()
            ),
            Self::NvdriverSameCellNotPassing { cell_id, state } => write!(
                f,
                "cell {cell_id}: same-cell nvdriver gate is {}, expected PASS alongside stock controls",
                state.label()
            ),
            Self::BeyondMemoryPackNotP5Cell {
                pack_id,
                total_bytes,
            } => write!(
                f,
                "pack {pack_id} ({total_bytes} B) is a beyond-memory 2/5 admission reject, never a P5 cell or P5 task"
            ),
            Self::EngramManifestRequired { pack_id } => write!(
                f,
                "pack {pack_id} (DeepSeek 116.84 GB) requires an explicit engram manifest"
            ),
            Self::PartialSetRejected {
                pack_id,
                present,
                total,
            } => write!(
                f,
                "pack {pack_id} partial shard set ({present}/{total}) is a reject case, not a usable fit"
            ),
            Self::LingIsMoeIsolationNotBeyondMemory {
                pack_id,
                total_bytes,
            } => write!(
                f,
                "pack {pack_id} ({total_bytes} B) is a MoE isolation test, not a beyond-memory admission reject"
            ),
        }
    }
}

impl std::error::Error for BoundaryError {}

/// Enforce `D-REV-4` / TK-0078: every P5 qualification requires stock controls
/// PASS plus a separately approved current same-cell `nvdriver` PASS, and
/// `nvdriver` never replaces stock controls.
pub fn check_p5_driver_tracks(track: &DriverTrackQualification) -> Result<(), BoundaryError> {
    if track.nvdriver_replaces_stock {
        return Err(BoundaryError::NvdriverCannotReplaceStock {
            cell_id: track.cell_id.clone(),
        });
    }
    if !track.nvdriver_separate_approval {
        return Err(BoundaryError::NvdriverRequiresSeparateApproval {
            cell_id: track.cell_id.clone(),
        });
    }
    if track.stock_controls != GateDisposition::Pass {
        return Err(BoundaryError::StockControlsNotPassing {
            cell_id: track.cell_id.clone(),
            state: track.stock_controls,
        });
    }
    if track.nvdriver_same_cell != GateDisposition::Pass {
        return Err(BoundaryError::NvdriverSameCellNotPassing {
            cell_id: track.cell_id.clone(),
            state: track.nvdriver_same_cell,
        });
    }
    Ok(())
}

/// Enforce TK-0078 portfolio pack boundaries:
/// - Flash-Next (~94 GB) and DeepSeek (116.84 GB) stay separate 2/5 admission
///   rejects and cannot be promoted into P5 cells or P5 tasks.
/// - DeepSeek 116.84 GB requires an explicit engram manifest and rejects 2/5
///   partial engram sets as unusable.
/// - Ling 8.41 GB is classified as a MoE isolation test, never beyond memory.
pub fn classify_pack_boundary(
    req: &PackBoundaryRequest,
) -> Result<PackClassification, BoundaryError> {
    let lower = req.pack_id.to_ascii_lowercase();
    let is_deepseek = lower.contains("deepseek") || req.total_bytes == DEEPSEEK_V41_FLASH_BYTES;
    let is_flash_next = lower.contains("flash-next")
        || req.total_bytes == FLASH_NEXT_A_BYTES
        || req.total_bytes == FLASH_NEXT_B_BYTES;
    let is_ling = lower.contains("ling") || req.total_bytes == LING_MOE_ISOLATION_BYTES;

    if is_deepseek {
        if req.proposed_role != PackRole::AdmissionRejectTwoOfFive {
            return Err(BoundaryError::BeyondMemoryPackNotP5Cell {
                pack_id: req.pack_id.clone(),
                total_bytes: req.total_bytes,
            });
        }
        if let Some((present, total)) = req.partial_shards
            && present < total
        {
            return Err(BoundaryError::PartialSetRejected {
                pack_id: req.pack_id.clone(),
                present,
                total,
            });
        }
        if !req.engram_manifest_present {
            return Err(BoundaryError::EngramManifestRequired {
                pack_id: req.pack_id.clone(),
            });
        }
        return Ok(PackClassification::BeyondMemoryAdmissionReject {
            pack_id: req.pack_id.clone(),
            total_bytes: req.total_bytes,
            requires_engram_manifest: true,
            p5_cell_allowed: false,
        });
    }

    if is_flash_next {
        if req.proposed_role != PackRole::AdmissionRejectTwoOfFive {
            return Err(BoundaryError::BeyondMemoryPackNotP5Cell {
                pack_id: req.pack_id.clone(),
                total_bytes: req.total_bytes,
            });
        }
        if let Some((present, total)) = req.partial_shards
            && present < total
        {
            return Err(BoundaryError::PartialSetRejected {
                pack_id: req.pack_id.clone(),
                present,
                total,
            });
        }
        return Ok(PackClassification::BeyondMemoryAdmissionReject {
            pack_id: req.pack_id.clone(),
            total_bytes: req.total_bytes,
            requires_engram_manifest: false,
            p5_cell_allowed: false,
        });
    }

    if is_ling {
        if req.proposed_role == PackRole::AdmissionRejectTwoOfFive {
            return Err(BoundaryError::LingIsMoeIsolationNotBeyondMemory {
                pack_id: req.pack_id.clone(),
                total_bytes: req.total_bytes,
            });
        }
        return Ok(PackClassification::MoeIsolation {
            pack_id: req.pack_id.clone(),
            total_bytes: req.total_bytes,
            beyond_memory: false,
        });
    }

    if let Some((present, total)) = req.partial_shards
        && present < total
    {
        return Err(BoundaryError::PartialSetRejected {
            pack_id: req.pack_id.clone(),
            present,
            total,
        });
    }

    match req.proposed_role {
        PackRole::AdmissionRejectTwoOfFive => Ok(PackClassification::BeyondMemoryAdmissionReject {
            pack_id: req.pack_id.clone(),
            total_bytes: req.total_bytes,
            requires_engram_manifest: false,
            p5_cell_allowed: false,
        }),
        PackRole::MoeIsolationTest => Ok(PackClassification::MoeIsolation {
            pack_id: req.pack_id.clone(),
            total_bytes: req.total_bytes,
            beyond_memory: false,
        }),
        PackRole::P5QualificationCell => Ok(PackClassification::P5Candidate {
            pack_id: req.pack_id.clone(),
            total_bytes: req.total_bytes,
        }),
    }
}
