// spec: product-accelerator-12
//! Off-device split establishment seam, placement reporting, fail-closed step
//! monitoring, and explicit single-device rollback.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use super::{
    BoundaryError, DeviceSlot, DriverTrackQualification, FailurePolicy, GateDisposition,
    PeerAccessAssumption, RollbackTarget, SplitPlan, check_p5_driver_tracks,
};

/// Observed state of one device offered to split establishment (off-device seam).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObservedDevice {
    pub ordinal: u32,
    pub cell_id: String,
    pub free_bytes: u64,
    pub healthy: bool,
}

/// Injectable environment seam used to test establishment and failure paths off-device.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SplitEnvironment {
    /// Whether same-cell single-device real-model parity has passed.
    pub single_device_parity_pass: bool,
    /// Whether per-cell H2D/D2H transfer measurements exist.
    pub single_device_transfer_measured: bool,
    /// Driver-track qualification for the planned cells (stock + same-cell nvdriver).
    pub driver_tracks: Vec<DriverTrackQualification>,
    /// Observed devices available at establishment time.
    pub available_devices: Vec<ObservedDevice>,
    /// Verified direct P2P pairs `(ordinal_a, ordinal_b)` (order-insensitive).
    pub p2p_pairs: Vec<(u32, u32)>,
}

/// Placement report emitted once a declared split is established.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlacementReport {
    pub plan_id: String,
    pub slots: Vec<DeviceSlot>,
    pub peer_access: PeerAccessAssumption,
    pub rollback: RollbackTarget,
}

impl PlacementReport {
    /// Stable single-line audit summary of the exact placement used.
    pub fn line(&self) -> String {
        let slots = self
            .slots
            .iter()
            .map(|s| {
                format!(
                    "dev{}:{}:layers={}..{}:weights={}B:kv={}B",
                    s.ordinal,
                    s.cell_id,
                    s.start_layer,
                    s.end_layer,
                    s.weight_bytes,
                    s.kv_budget_bytes
                )
            })
            .collect::<Vec<_>>()
            .join(",");
        format!(
            "split-placement: plan={} devices={} peer_access={} rollback={} slots=[{}]",
            self.plan_id,
            self.slots.len(),
            self.peer_access.label(),
            self.rollback.label(),
            slots
        )
    }
}

/// Explicit rollback outcome after a fail-closed split stop.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RollbackOutcome {
    pub plan_id: String,
    pub target_ordinal: u32,
    pub target_cell_id: String,
    /// Original failure preserved verbatim; never rewritten to `NOT_RUN`.
    pub preserved_failure: SplitError,
    /// Gate disposition preserved as `Fail` on failure; never downgraded.
    pub preserved_disposition: GateDisposition,
}

impl RollbackOutcome {
    pub fn summary_line(&self) -> String {
        format!(
            "split-rollback: plan={} target=single-device:{}:{} disposition={} preserved_failure=\"{}\"",
            self.plan_id,
            self.target_ordinal,
            self.target_cell_id,
            self.preserved_disposition.label(),
            self.preserved_failure
        )
    }
}

/// Fail-closed placement, validation, and runtime errors for multi-device splits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SplitError {
    InvalidPlan(String),
    CpuOracleNotProductFallback,
    SilentFallbackForbidden(FailurePolicy),
    PeerAccessUnverified,
    UnqualifiedDevice {
        ordinal: u32,
        cell_id: String,
    },
    PrerequisiteUnmet(String),
    DriverTrackRejected(BoundaryError),
    DeviceUnavailable {
        ordinal: u32,
        reason: String,
    },
    InsufficientDeviceMemory {
        ordinal: u32,
        required_bytes: u64,
        available_bytes: u64,
    },
    PeerAccessUnavailable {
        from: u32,
        to: u32,
    },
    MidRunDeviceFailure {
        ordinal: u32,
        detail: String,
    },
    AlreadyFailedClosed {
        original: Box<SplitError>,
    },
    RollbackWithoutFailure,
}

impl fmt::Display for SplitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPlan(msg) => write!(f, "invalid split plan: {msg}"),
            Self::CpuOracleNotProductFallback => write!(
                f,
                "CPU oracle is a test-phase reference only and cannot be a product rollback target"
            ),
            Self::SilentFallbackForbidden(policy) => write!(
                f,
                "failure policy {} is forbidden: split execution must fail closed with explicit rollback",
                policy.label()
            ),
            Self::PeerAccessUnverified => write!(
                f,
                "peer-access assumptions are unverified: cannot establish multi-device split"
            ),
            Self::UnqualifiedDevice { ordinal, cell_id } => write!(
                f,
                "device {ordinal} ({cell_id}) lacks single-device qualification on its own cell"
            ),
            Self::PrerequisiteUnmet(reason) => {
                write!(f, "split prerequisite unmet (fail closed): {reason}")
            }
            Self::DriverTrackRejected(err) => {
                write!(f, "driver track boundary rejected split: {err}")
            }
            Self::DeviceUnavailable { ordinal, reason } => {
                write!(f, "planned device {ordinal} unavailable: {reason}")
            }
            Self::InsufficientDeviceMemory {
                ordinal,
                required_bytes,
                available_bytes,
            } => write!(
                f,
                "planned device {ordinal} requires {required_bytes} B but only {available_bytes} B is free"
            ),
            Self::PeerAccessUnavailable { from, to } => write!(
                f,
                "direct P2P link unavailable between planned devices {from} and {to}"
            ),
            Self::MidRunDeviceFailure { ordinal, detail } => write!(
                f,
                "mid-run failure on planned device {ordinal}: {detail} (stopped fail-closed; follow explicit rollback)"
            ),
            Self::AlreadyFailedClosed { original } => write!(
                f,
                "split session is already stopped fail-closed: {original}"
            ),
            Self::RollbackWithoutFailure => write!(
                f,
                "explicit failure rollback requested on an active split with no recorded failure"
            ),
        }
    }
}

impl std::error::Error for SplitError {}

impl SplitPlan {
    /// Establish the split plan against an observed environment seam.
    ///
    /// Fails closed on any unmet prerequisite, missing/unhealthy device,
    /// insufficient memory, or missing P2P link. Never silently changes
    /// placement and never silently falls back to single-device or CPU.
    pub fn establish(&self, env: &SplitEnvironment) -> Result<ActiveSplit, SplitError> {
        self.validate()?;
        if !env.single_device_parity_pass {
            return Err(SplitError::PrerequisiteUnmet(
                "single-device real-model parity PASS is required before multi-device split".into(),
            ));
        }
        if !env.single_device_transfer_measured {
            return Err(SplitError::PrerequisiteUnmet(
                "per-cell H2D/D2H transfer measurements are required before multi-device split"
                    .into(),
            ));
        }
        let tracks: BTreeMap<&str, &DriverTrackQualification> = env
            .driver_tracks
            .iter()
            .map(|t| (t.cell_id.as_str(), t))
            .collect();
        let observed: BTreeMap<u32, &ObservedDevice> = env
            .available_devices
            .iter()
            .map(|d| (d.ordinal, d))
            .collect();

        for slot in &self.slots {
            let track = tracks.get(slot.cell_id.as_str()).ok_or_else(|| {
                SplitError::PrerequisiteUnmet(format!(
                    "no driver track record for planned cell {}",
                    slot.cell_id
                ))
            })?;
            check_p5_driver_tracks(track).map_err(SplitError::DriverTrackRejected)?;

            let dev = observed
                .get(&slot.ordinal)
                .ok_or_else(|| SplitError::DeviceUnavailable {
                    ordinal: slot.ordinal,
                    reason: "device not present in environment".into(),
                })?;
            if !dev.healthy {
                return Err(SplitError::DeviceUnavailable {
                    ordinal: slot.ordinal,
                    reason: "device reported unhealthy".into(),
                });
            }
            if dev.cell_id != slot.cell_id {
                return Err(SplitError::DeviceUnavailable {
                    ordinal: slot.ordinal,
                    reason: format!(
                        "cell mismatch: planned {} but observed {}",
                        slot.cell_id, dev.cell_id
                    ),
                });
            }
            let required = slot.required_bytes().ok_or_else(|| {
                SplitError::InvalidPlan(format!("device {} byte budget overflow", slot.ordinal))
            })?;
            if dev.free_bytes < required {
                return Err(SplitError::InsufficientDeviceMemory {
                    ordinal: slot.ordinal,
                    required_bytes: required,
                    available_bytes: dev.free_bytes,
                });
            }
        }

        if self.peer_access == PeerAccessAssumption::DirectP2pRequired {
            let pairs: BTreeSet<(u32, u32)> = env
                .p2p_pairs
                .iter()
                .map(|&(a, b)| if a <= b { (a, b) } else { (b, a) })
                .collect();
            for (i, left) in self.slots.iter().enumerate() {
                for right in &self.slots[i + 1..] {
                    let key = if left.ordinal <= right.ordinal {
                        (left.ordinal, right.ordinal)
                    } else {
                        (right.ordinal, left.ordinal)
                    };
                    if !pairs.contains(&key) {
                        return Err(SplitError::PeerAccessUnavailable {
                            from: left.ordinal,
                            to: right.ordinal,
                        });
                    }
                }
            }
        }

        Ok(ActiveSplit {
            plan: self.clone(),
            failed: None,
        })
    }
}

/// An established multi-device split whose placement is immutable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActiveSplit {
    plan: SplitPlan,
    failed: Option<SplitError>,
}

impl ActiveSplit {
    /// Report the exact declared placement used by this split.
    pub fn placement_report(&self) -> PlacementReport {
        PlacementReport {
            plan_id: self.plan.plan_id.clone(),
            slots: self.plan.slots.clone(),
            peer_access: self.plan.peer_access,
            rollback: self.plan.rollback.clone(),
        }
    }

    /// True if a mid-run failure has stopped this split fail-closed.
    pub fn is_failed_closed(&self) -> bool {
        self.failed.is_some()
    }

    /// Advance one step against the currently healthy device ordinals.
    ///
    /// If any planned device is missing mid-run, transitions to fail-closed,
    /// preserves the failure error, and never alters placement or falls back.
    pub fn execute_step(
        &mut self,
        healthy_ordinals: &[u32],
    ) -> Result<PlacementReport, SplitError> {
        if let Some(original) = &self.failed {
            return Err(SplitError::AlreadyFailedClosed {
                original: Box::new(original.clone()),
            });
        }
        for slot in &self.plan.slots {
            if !healthy_ordinals.contains(&slot.ordinal) {
                let err = SplitError::MidRunDeviceFailure {
                    ordinal: slot.ordinal,
                    detail: format!(
                        "device {} ({}) lost during execution",
                        slot.ordinal, slot.cell_id
                    ),
                };
                self.failed = Some(err.clone());
                return Err(err);
            }
        }
        Ok(self.placement_report())
    }

    /// Follow the declared single-device rollback explicitly after a failure.
    ///
    /// Preserves the failure record and `GateDisposition::Fail`; never rewrites
    /// a failure as `NOT_RUN` and never selects the CPU oracle as a fallback.
    pub fn rollback_explicit(&self) -> Result<RollbackOutcome, SplitError> {
        let Some(original) = &self.failed else {
            return Err(SplitError::RollbackWithoutFailure);
        };
        match &self.plan.rollback {
            RollbackTarget::SingleDevice { ordinal, cell_id } => Ok(RollbackOutcome {
                plan_id: self.plan.plan_id.clone(),
                target_ordinal: *ordinal,
                target_cell_id: cell_id.clone(),
                preserved_failure: original.clone(),
                preserved_disposition: GateDisposition::Fail,
            }),
            RollbackTarget::CpuOracleReferenceOnly => Err(SplitError::CpuOracleNotProductFallback),
        }
    }
}
