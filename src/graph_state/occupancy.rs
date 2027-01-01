// spec: product-measurement-04, product-measurement-13, product-measurement-11
//! Physical occupancy accounting, backing-file hardlink dedupe, and tier counters (P3.2b).
//!
//! Separates physical resident occupancy from logical referenced bytes, deduplicates
//! backing-file aliases by `(dev, ino)`, charges every live allocation/replica/staging
//! buffer/resident cache page in its physical pool, counts shared pages once only when
//! sharing is proven, flags ambiguous values so they never masquerade as headroom, and
//! rejects snapshots when any required counter is missing instead of defaulting to zero.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::artifact::FileIdentity;
use crate::residency::CacheStats;

pub use super::occupancy_types::{
    AllocationKind, AmbiguityFlag, CounterReading, LiveAllocation, ObservationPoint,
    OccupancyError, PhysicalPool, PoolAccounting, SharingState, TierCounterInputs,
};

/// One deduplicated backing file entry keyed by `(dev, ino)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackingEntry {
    pub dev: u64,
    pub ino: u64,
    pub size_bytes: u64,
    pub aliases: BTreeSet<String>,
    pub access_count: u64,
}

/// Storage inventory that deduplicates hardlink aliases by `(dev, ino)` while
/// counting accesses separately from path aliases.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BackingInventory {
    entries: BTreeMap<(u64, u64), BackingEntry>,
    logical_alias_bytes: u64,
}

impl BackingInventory {
    pub fn new() -> Self {
        Self::default()
    }

    /// Record a backing file alias from a P1.1 `FileIdentity`.
    pub fn record_identity(&mut self, alias_label: impl Into<String>, identity: &FileIdentity) {
        let (dev, ino) = identity.residency();
        self.record_raw(alias_label, dev, ino, identity.len);
    }

    /// Record a real filesystem path by reading its `(dev, ino, len)` metadata.
    pub fn record_path(
        &mut self,
        alias_label: impl Into<String>,
        path: impl AsRef<Path>,
    ) -> Result<(u64, u64), OccupancyError> {
        use std::os::unix::fs::MetadataExt;
        let meta = std::fs::metadata(path.as_ref()).map_err(|e| OccupancyError::Io {
            detail: e.to_string(),
        })?;
        let key = (meta.dev(), meta.ino());
        self.record_raw(alias_label, key.0, key.1, meta.len());
        Ok(key)
    }

    /// Record a `(dev, ino, size_bytes)` backing entry under an alias label.
    pub fn record_raw(
        &mut self,
        alias_label: impl Into<String>,
        dev: u64,
        ino: u64,
        size_bytes: u64,
    ) {
        let label = alias_label.into();
        let entry = self
            .entries
            .entry((dev, ino))
            .or_insert_with(|| BackingEntry {
                dev,
                ino,
                size_bytes,
                aliases: BTreeSet::new(),
                access_count: 0,
            });
        if entry.aliases.insert(label) {
            self.logical_alias_bytes = self.logical_alias_bytes.saturating_add(size_bytes);
        }
    }

    /// Record a data access against a known `(dev, ino)` backing file.
    pub fn record_access(&mut self, dev: u64, ino: u64) -> bool {
        if let Some(entry) = self.entries.get_mut(&(dev, ino)) {
            entry.access_count = entry.access_count.saturating_add(1);
            true
        } else {
            false
        }
    }

    pub fn unique_file_count(&self) -> usize {
        self.entries.len()
    }

    pub fn physical_storage_bytes(&self) -> u64 {
        self.entries.values().map(|e| e.size_bytes).sum()
    }

    pub fn logical_alias_bytes(&self) -> u64 {
        self.logical_alias_bytes
    }

    pub fn total_accesses(&self) -> u64 {
        self.entries.values().map(|e| e.access_count).sum()
    }

    pub fn entry(&self, dev: u64, ino: u64) -> Option<&BackingEntry> {
        self.entries.get(&(dev, ino))
    }
}

/// Compute physical and logical occupancy across a set of live allocations.
/// Virtual mappings add to logical bytes only; proven shared pages are charged
/// once; unproven shared pages are charged conservatively and flagged ambiguous.
pub fn account_pool(
    pool: PhysicalPool,
    allocations: &[LiveAllocation],
) -> Result<PoolAccounting, OccupancyError> {
    let mut physical = 0u64;
    let mut logical = 0u64;
    let mut proven_deduped = 0u64;
    let mut unproven = 0u64;
    let mut seen_shared: BTreeMap<String, u64> = BTreeMap::new();
    let mut ambiguities = Vec::new();

    for alloc in allocations.iter().filter(|a| a.pool == pool) {
        logical = logical
            .checked_add(alloc.bytes)
            .ok_or(OccupancyError::Overflow { pool })?;
        if alloc.kind == AllocationKind::VirtualMapping {
            continue;
        }
        match &alloc.sharing {
            SharingState::Exclusive => {
                physical = physical
                    .checked_add(alloc.bytes)
                    .ok_or(OccupancyError::Overflow { pool })?;
            }
            SharingState::ProvenShared { shared_id } => {
                if let Some(&existing) = seen_shared.get(shared_id) {
                    proven_deduped = proven_deduped.saturating_add(alloc.bytes.min(existing));
                    if alloc.bytes > existing {
                        let extra = alloc.bytes - existing;
                        physical = physical
                            .checked_add(extra)
                            .ok_or(OccupancyError::Overflow { pool })?;
                        seen_shared.insert(shared_id.clone(), alloc.bytes);
                    }
                } else {
                    physical = physical
                        .checked_add(alloc.bytes)
                        .ok_or(OccupancyError::Overflow { pool })?;
                    seen_shared.insert(shared_id.clone(), alloc.bytes);
                }
            }
            SharingState::UnprovenShared { reason } => {
                physical = physical
                    .checked_add(alloc.bytes)
                    .ok_or(OccupancyError::Overflow { pool })?;
                unproven = unproven
                    .checked_add(alloc.bytes)
                    .ok_or(OccupancyError::Overflow { pool })?;
                ambiguities.push(AmbiguityFlag {
                    pool,
                    subject: alloc.label.clone(),
                    conservative_bytes: alloc.bytes,
                    reason: reason.clone(),
                });
            }
        }
    }

    Ok(PoolAccounting {
        pool,
        physical_bytes: physical,
        logical_referenced_bytes: logical,
        proven_shared_deduped_bytes: proven_deduped,
        unproven_sharing_bytes: unproven,
        ambiguities,
    })
}

/// Validated per-tier occupancy and IO counter snapshot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TierSnapshot {
    pub pool: PhysicalPool,
    pub budget_bytes: u64,
    pub physical_bytes: u64,
    pub logical_referenced_bytes: u64,
    pub bytes_read: u64,
    pub hits: u64,
    pub misses_or_faults: u64,
    pub peak_physical_bytes: u64,
    pub steady_physical_bytes: u64,
    pub observation_point: ObservationPoint,
    pub ambiguities: Vec<AmbiguityFlag>,
}

impl TierSnapshot {
    /// Validate every required counter; any `Missing` reading rejects the snapshot.
    pub fn build(inputs: TierCounterInputs) -> Result<Self, OccupancyError> {
        let pool = inputs.pool;
        let budget_bytes = inputs.budget_bytes.require(pool)?;
        let physical_bytes = inputs.physical_bytes.require(pool)?;
        let logical_referenced_bytes = inputs.logical_referenced_bytes.require(pool)?;
        let bytes_read = inputs.bytes_read.require(pool)?;
        let hits = inputs.hits.require(pool)?;
        let misses_or_faults = inputs.misses_or_faults.require(pool)?;
        let peak_physical_bytes = inputs.peak_physical_bytes.require(pool)?;
        let steady_physical_bytes = inputs.steady_physical_bytes.require(pool)?;
        if peak_physical_bytes < steady_physical_bytes {
            return Err(OccupancyError::InvalidObservation {
                detail: "peak physical occupancy cannot be less than steady physical occupancy",
            });
        }
        Ok(Self {
            pool,
            budget_bytes,
            physical_bytes,
            logical_referenced_bytes,
            bytes_read,
            hits,
            misses_or_faults,
            peak_physical_bytes,
            steady_physical_bytes,
            observation_point: inputs.observation_point,
            ambiguities: inputs.ambiguities,
        })
    }

    /// Build a RAM cache snapshot directly from P4 `residency::CacheStats`.
    pub fn from_residency_cache(
        stats: &CacheStats,
        logical_referenced_bytes: u64,
        peak_physical_bytes: u64,
        observation_point: ObservationPoint,
        ambiguities: Vec<AmbiguityFlag>,
    ) -> Result<Self, OccupancyError> {
        Self::build(TierCounterInputs {
            pool: PhysicalPool::Ram,
            budget_bytes: CounterReading::Observed(stats.budget_bytes),
            physical_bytes: CounterReading::Observed(stats.used_bytes),
            logical_referenced_bytes: CounterReading::Observed(logical_referenced_bytes),
            bytes_read: CounterReading::Observed(stats.bytes_read),
            hits: CounterReading::Observed(stats.hits),
            misses_or_faults: CounterReading::Observed(stats.misses),
            peak_physical_bytes: CounterReading::Observed(
                peak_physical_bytes.max(stats.used_bytes),
            ),
            steady_physical_bytes: CounterReading::Observed(stats.used_bytes),
            observation_point,
            ambiguities,
        })
    }

    /// Conservative headroom in bytes: ambiguous bytes are NEVER reported as headroom.
    pub fn conservative_headroom_bytes(&self) -> Option<u64> {
        if !self.ambiguities.is_empty() {
            return None;
        }
        self.budget_bytes.checked_sub(self.peak_physical_bytes)
    }

    /// Reject any attempt to offer logical bytes in place of physical occupancy.
    pub fn reject_logical_as_physical(&self, offered_bytes: u64) -> Result<(), OccupancyError> {
        if offered_bytes == self.logical_referenced_bytes
            && self.logical_referenced_bytes != self.physical_bytes
        {
            return Err(OccupancyError::LogicalOfferedAsPhysical {
                pool: self.pool,
                physical_bytes: self.physical_bytes,
                logical_bytes: self.logical_referenced_bytes,
            });
        }
        Ok(())
    }
}

/// Admission check for a shared CPU/GPU physical pool across concurrent requests.
pub fn check_shared_pool_admission(
    shared_budget_bytes: u64,
    step_tokens: u32,
    concurrent_requests: usize,
    allocations: &[LiveAllocation],
) -> Result<PoolAccounting, OccupancyError> {
    let accounting = account_pool(PhysicalPool::SharedCpuGpu, allocations)?;
    if accounting.physical_bytes > shared_budget_bytes {
        return Err(OccupancyError::SharedPoolOvercommit {
            pool: PhysicalPool::SharedCpuGpu,
            step_tokens,
            conservative_peak_bytes: accounting.physical_bytes,
            budget_bytes: shared_budget_bytes,
            unproven_sharing_bytes: accounting.unproven_sharing_bytes,
            concurrent_requests,
        });
    }
    Ok(accounting)
}

/// Re-evaluates occupancy counters across a declared long-context step schedule.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StepScheduleTracker {
    snapshots: Vec<TierSnapshot>,
}

impl StepScheduleTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record(&mut self, snapshot: TierSnapshot) {
        self.snapshots.push(snapshot);
    }

    pub fn snapshots(&self) -> &[TierSnapshot] {
        &self.snapshots
    }

    pub fn peak_across_steps(&self, pool: PhysicalPool) -> Option<&TierSnapshot> {
        self.snapshots
            .iter()
            .filter(|s| s.pool == pool)
            .max_by_key(|s| s.peak_physical_bytes)
    }
}
