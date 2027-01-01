// spec: product-accelerator-12
//! Explicit multi-device split plan, fail-closed validation, and single-device rollback.
//!
//! Multi-device execution is preceded by a written [`SplitPlan`] naming
//! per-device placement, [`PeerAccessAssumption`], [`FailurePolicy`], and an
//! explicit [`RollbackTarget`]. Product inference is GPU-only on open GGUF:
//! the CPU oracle is the test-phase numerical reference only and is never a
//! legal product fallback. Any establishment or mid-run fault stops fail-closed
//! with a placement error, preserves the failure record (never rewriting FAIL
//! as NOT_RUN), and requires explicit rollback to the declared single-device
//! target.

mod boundaries;
mod session;

pub use boundaries::{
    BoundaryError, DEEPSEEK_V41_FLASH_BYTES, DriverTrackQualification, EvidenceClass,
    FLASH_NEXT_A_BYTES, FLASH_NEXT_B_BYTES, GateDisposition, LING_MOE_ISOLATION_BYTES,
    NotRunRecord, PackBoundaryRequest, PackClassification, PackRole, check_p5_driver_tracks,
    classify_pack_boundary,
};
pub use session::{
    ActiveSplit, ObservedDevice, PlacementReport, RollbackOutcome, SplitEnvironment, SplitError,
};

use std::collections::BTreeSet;

/// One device's declared slice of a multi-device split plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceSlot {
    /// Device ordinal on the target host.
    pub ordinal: u32,
    /// Public qualified cell label (never a hostname, IP, username, or serial).
    pub cell_id: String,
    /// Half-open layer range `[start_layer, end_layer)` owned by this device.
    pub start_layer: u32,
    pub end_layer: u32,
    /// Physical resident weight bytes assigned to this device.
    pub weight_bytes: u64,
    /// Physical KV and activation budget bytes assigned to this device.
    pub kv_budget_bytes: u64,
    /// Whether this device holds a passing single-device qualification on its own cell.
    pub qualified_single_device: bool,
}

impl DeviceSlot {
    /// Total physical device bytes required by this slot.
    pub fn required_bytes(&self) -> Option<u64> {
        self.weight_bytes.checked_add(self.kv_budget_bytes)
    }
}

/// Peer-access assumption declared before any multi-device run starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PeerAccessAssumption {
    /// Direct GPU-to-GPU P2P links are required between every planned pair.
    DirectP2pRequired,
    /// Explicit host-RAM staged transfers between devices; no direct P2P assumed.
    HostStagedExplicit,
    /// Peer topology has not been verified on the declared cells; fails closed.
    Unverified,
}

impl PeerAccessAssumption {
    pub fn label(self) -> &'static str {
        match self {
            Self::DirectP2pRequired => "direct-p2p-required",
            Self::HostStagedExplicit => "host-staged-explicit",
            Self::Unverified => "unverified",
        }
    }
}

/// Failure handling declared by a split plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FailurePolicy {
    /// Stop immediately with a placement error, preserve the failure record,
    /// and require explicit caller-driven rollback.
    FailClosedExplicitRollback,
    /// Forbidden: silently shifting layers onto surviving devices.
    SilentRebalance,
    /// Forbidden: silently substituting the CPU reference oracle.
    SilentCpuFallback,
}

impl FailurePolicy {
    pub fn label(self) -> &'static str {
        match self {
            Self::FailClosedExplicitRollback => "fail-closed-explicit-rollback",
            Self::SilentRebalance => "silent-rebalance",
            Self::SilentCpuFallback => "silent-cpu-fallback",
        }
    }
}

/// Declared rollback target if a multi-device split cannot establish or fails mid-run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RollbackTarget {
    /// Explicit rollback to one qualified single-device product cell.
    SingleDevice { ordinal: u32, cell_id: String },
    /// Test-phase numerical reference oracle only — NEVER a legal product fallback.
    CpuOracleReferenceOnly,
}

impl RollbackTarget {
    /// True only for a legal GPU product rollback target.
    pub fn is_product_rollback(&self) -> bool {
        matches!(self, Self::SingleDevice { .. })
    }

    pub fn label(&self) -> String {
        match self {
            Self::SingleDevice { ordinal, cell_id } => {
                format!("single-device:{ordinal}:{cell_id}")
            }
            Self::CpuOracleReferenceOnly => "cpu-oracle-reference-only".to_owned(),
        }
    }
}

/// A written multi-device split plan declared before execution.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SplitPlan {
    /// Stable public identifier for the declared split plan.
    pub plan_id: String,
    /// Total layer count of the model graph being split.
    pub total_layers: u32,
    /// Ordered per-device layer and memory assignments (`>= 2` devices).
    pub slots: Vec<DeviceSlot>,
    /// Peer-access assumption for cross-device activation/state exchange.
    pub peer_access: PeerAccessAssumption,
    /// Failure handling policy; only [`FailurePolicy::FailClosedExplicitRollback`] is legal.
    pub failure_policy: FailurePolicy,
    /// Explicit rollback target; only [`RollbackTarget::SingleDevice`] is legal for product runs.
    pub rollback: RollbackTarget,
}

impl SplitPlan {
    /// Validate the static written split plan before any execution is attempted.
    pub fn validate(&self) -> Result<(), SplitError> {
        if self.plan_id.trim().is_empty() {
            return Err(SplitError::InvalidPlan("plan_id must be non-empty".into()));
        }
        if self.total_layers == 0 {
            return Err(SplitError::InvalidPlan(
                "total_layers must be greater than zero".into(),
            ));
        }
        if self.slots.len() < 2 {
            return Err(SplitError::InvalidPlan(
                "a multi-device split plan requires at least 2 devices".into(),
            ));
        }
        if self.peer_access == PeerAccessAssumption::Unverified {
            return Err(SplitError::PeerAccessUnverified);
        }
        if self.failure_policy != FailurePolicy::FailClosedExplicitRollback {
            return Err(SplitError::SilentFallbackForbidden(self.failure_policy));
        }
        match &self.rollback {
            RollbackTarget::CpuOracleReferenceOnly => {
                return Err(SplitError::CpuOracleNotProductFallback);
            }
            RollbackTarget::SingleDevice { cell_id, .. } if cell_id.trim().is_empty() => {
                return Err(SplitError::InvalidPlan(
                    "rollback single-device cell_id must be non-empty".into(),
                ));
            }
            RollbackTarget::SingleDevice { .. } => {}
        }

        let mut seen_ordinals = BTreeSet::new();
        let mut expected_start = 0u32;
        for slot in &self.slots {
            if slot.cell_id.trim().is_empty() {
                return Err(SplitError::InvalidPlan(format!(
                    "device {} cell_id must be non-empty",
                    slot.ordinal
                )));
            }
            if !seen_ordinals.insert(slot.ordinal) {
                return Err(SplitError::InvalidPlan(format!(
                    "duplicate device ordinal {}",
                    slot.ordinal
                )));
            }
            if !slot.qualified_single_device {
                return Err(SplitError::UnqualifiedDevice {
                    ordinal: slot.ordinal,
                    cell_id: slot.cell_id.clone(),
                });
            }
            if slot.start_layer >= slot.end_layer {
                return Err(SplitError::InvalidPlan(format!(
                    "device {} has empty or inverted layer range {}..{}",
                    slot.ordinal, slot.start_layer, slot.end_layer
                )));
            }
            if slot.start_layer != expected_start {
                return Err(SplitError::InvalidPlan(format!(
                    "layer placement gap or overlap before device {}: expected {}, found {}",
                    slot.ordinal, expected_start, slot.start_layer
                )));
            }
            if slot.weight_bytes == 0 {
                return Err(SplitError::InvalidPlan(format!(
                    "device {} weight_bytes must be positive",
                    slot.ordinal
                )));
            }
            slot.required_bytes().ok_or_else(|| {
                SplitError::InvalidPlan(format!("device {} byte budget overflow", slot.ordinal))
            })?;
            expected_start = slot.end_layer;
        }
        if expected_start != self.total_layers {
            return Err(SplitError::InvalidPlan(format!(
                "slots cover {expected_start} layers against declared total_layers {}",
                self.total_layers
            )));
        }
        Ok(())
    }
}
