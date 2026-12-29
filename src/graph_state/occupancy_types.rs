// spec: product-measurement-04, product-measurement-13
//! Core types for P3.2b physical occupancy accounting, hardlink dedupe, and tier counters.

use std::fmt;

use crate::graph_state::admission::Tier;

/// Physical memory pool that backs live allocations.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PhysicalPool {
    Gpu,
    Ram,
    Ssd,
    SharedCpuGpu,
}

impl PhysicalPool {
    pub fn label(self) -> &'static str {
        match self {
            Self::Gpu => "gpu",
            Self::Ram => "ram",
            Self::Ssd => "ssd",
            Self::SharedCpuGpu => "shared_cpu_gpu",
        }
    }
}

impl From<Tier> for PhysicalPool {
    fn from(tier: Tier) -> Self {
        match tier {
            Tier::Gpu => Self::Gpu,
            Tier::Ram => Self::Ram,
            Tier::Ssd => Self::Ssd,
        }
    }
}

/// Named point in the lifecycle where an occupancy snapshot is sampled.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ObservationPoint {
    AfterPrepare,
    BeforePrefill { step_tokens: u32 },
    DecodeStep { step_tokens: u32 },
    SteadyState { step_tokens: u32 },
    Named(String),
}

impl ObservationPoint {
    pub fn label(&self) -> String {
        match self {
            Self::AfterPrepare => "after_prepare".to_owned(),
            Self::BeforePrefill { step_tokens } => format!("before_prefill@{step_tokens}"),
            Self::DecodeStep { step_tokens } => format!("decode_step@{step_tokens}"),
            Self::SteadyState { step_tokens } => format!("steady_state@{step_tokens}"),
            Self::Named(name) => name.clone(),
        }
    }
}

/// Whether a counter value was observed or is absent. A missing counter rejects
/// the snapshot rather than reading zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CounterReading<T> {
    Observed(T),
    Missing(&'static str),
}

impl<T> CounterReading<T> {
    pub fn require(self, pool: PhysicalPool) -> Result<T, OccupancyError> {
        match self {
            Self::Observed(value) => Ok(value),
            Self::Missing(counter) => Err(OccupancyError::MissingCounter { pool, counter }),
        }
    }
}

/// Flag attached to any value whose physical ownership or sharing is not proven.
/// Ambiguous bytes are excluded from headroom calculations.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AmbiguityFlag {
    pub pool: PhysicalPool,
    pub subject: String,
    pub conservative_bytes: u64,
    pub reason: String,
}

/// Typed occupancy and counter accounting failures.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OccupancyError {
    MissingCounter {
        pool: PhysicalPool,
        counter: &'static str,
    },
    LogicalOfferedAsPhysical {
        pool: PhysicalPool,
        physical_bytes: u64,
        logical_bytes: u64,
    },
    SharedPoolOvercommit {
        pool: PhysicalPool,
        step_tokens: u32,
        conservative_peak_bytes: u64,
        budget_bytes: u64,
        unproven_sharing_bytes: u64,
        concurrent_requests: usize,
    },
    InvalidObservation {
        detail: &'static str,
    },
    Io {
        detail: String,
    },
    Overflow {
        pool: PhysicalPool,
    },
}

impl fmt::Display for OccupancyError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingCounter { pool, counter } => write!(
                out,
                "snapshot rejected on {}: required counter `{counter}` is missing (never read as zero)",
                pool.label()
            ),
            Self::LogicalOfferedAsPhysical {
                pool,
                physical_bytes,
                logical_bytes,
            } => write!(
                out,
                "invalid budget check on {}: logical referenced bytes ({logical_bytes} B) cannot stand in for physical occupancy ({physical_bytes} B)",
                pool.label()
            ),
            Self::SharedPoolOvercommit {
                pool,
                step_tokens,
                conservative_peak_bytes,
                budget_bytes,
                unproven_sharing_bytes,
                concurrent_requests,
            } => write!(
                out,
                "admission refused on {} at {step_tokens} tokens ({concurrent_requests} concurrent requests): conservative peak {conservative_peak_bytes} B (unproven sharing {unproven_sharing_bytes} B) exceeds shared budget {budget_bytes} B",
                pool.label()
            ),
            Self::InvalidObservation { detail } => {
                write!(out, "invalid occupancy observation: {detail}")
            }
            Self::Io { detail } => write!(out, "backing file stat failed: {detail}"),
            Self::Overflow { pool } => {
                write!(out, "byte counter overflow on pool {}", pool.label())
            }
        }
    }
}

impl std::error::Error for OccupancyError {}

/// Classification of an allocation or mapping attached to a physical pool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AllocationKind {
    ResidentWeights,
    DeviceReplica,
    StagingBuffer,
    ResidentCachePage,
    RequestState,
    /// A virtual mapping contributes logical referenced bytes only, never physical occupancy.
    VirtualMapping,
}

/// Sharing status for a live allocation that overlaps another reference.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SharingState {
    /// Distinct physical allocation owned exclusively in this pool.
    Exclusive,
    /// Proven shared backing page/allocation keyed by a verified shared ID.
    ProvenShared { shared_id: String },
    /// Sharing is suspected or claimed but unproven; charged conservatively and flagged.
    UnprovenShared { reason: String },
}

/// One live allocation or virtual mapping tracked in a pool ledger.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveAllocation {
    pub label: String,
    pub pool: PhysicalPool,
    pub kind: AllocationKind,
    pub bytes: u64,
    pub sharing: SharingState,
}

/// Per-pool physical/logical breakdown derived from live allocations.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PoolAccounting {
    pub pool: PhysicalPool,
    pub physical_bytes: u64,
    pub logical_referenced_bytes: u64,
    pub proven_shared_deduped_bytes: u64,
    pub unproven_sharing_bytes: u64,
    pub ambiguities: Vec<AmbiguityFlag>,
}

/// Raw counter inputs for one tier snapshot; every field must be `Observed`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TierCounterInputs {
    pub pool: PhysicalPool,
    pub budget_bytes: CounterReading<u64>,
    pub physical_bytes: CounterReading<u64>,
    pub logical_referenced_bytes: CounterReading<u64>,
    pub bytes_read: CounterReading<u64>,
    pub hits: CounterReading<u64>,
    pub misses_or_faults: CounterReading<u64>,
    pub peak_physical_bytes: CounterReading<u64>,
    pub steady_physical_bytes: CounterReading<u64>,
    pub observation_point: ObservationPoint,
    pub ambiguities: Vec<AmbiguityFlag>,
}
