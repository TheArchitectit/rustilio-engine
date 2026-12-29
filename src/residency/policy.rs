// spec: product-efficiency-07, product-efficiency-08, product-efficiency-12
//! Separated expert-bank and row-table placement/coalescing policies, shared-cache
//! accounting, and declared tall-table lead/reject cell geometry helpers.

use std::collections::BTreeMap;
use std::fmt;

use super::gather::{GatherError, TableDescriptor};

/// Policy exclusively governing row-table gathers (per-layer / lookup embeddings).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowTablePolicy {
    pub page_bytes: u64,
    pub coalescing_window_bytes: u64,
    pub working_set_budget_bytes: u64,
    pub read_ahead_bytes: u64,
    pub allow_whole_table_promotion: bool,
}

/// Policy exclusively governing routed expert-bank sub-tensor reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExpertBankPolicy {
    pub bank_read_ahead_bytes: u64,
    pub bank_cache_budget_bytes: u64,
    pub accounting_unit: &'static str,
}

impl ExpertBankPolicy {
    pub fn new(bank_read_ahead_bytes: u64, bank_cache_budget_bytes: u64) -> Self {
        Self {
            bank_read_ahead_bytes,
            bank_cache_budget_bytes,
            accounting_unit: "per_expert_packed_subtensor",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PolicyError {
    MissingRowTablePolicy,
    MissingExpertBankPolicy,
    ZeroBudget {
        policy: &'static str,
    },
    ZeroPageOrWindow {
        field: &'static str,
    },
    FullPlanRejected {
        model: &'static str,
        required_bytes: u64,
        envelope_budget_bytes: u64,
    },
}

impl fmt::Display for PolicyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingRowTablePolicy => {
                write!(f, "placement plan rejected: row-table policy not declared")
            }
            Self::MissingExpertBankPolicy => {
                write!(
                    f,
                    "placement plan rejected: expert-bank policy not declared"
                )
            }
            Self::ZeroBudget { policy } => {
                write!(
                    f,
                    "placement plan rejected: {policy} budget must be nonzero"
                )
            }
            Self::ZeroPageOrWindow { field } => {
                write!(f, "placement plan rejected: {field} must be nonzero")
            }
            Self::FullPlanRejected {
                model,
                required_bytes,
                envelope_budget_bytes,
            } => write!(
                f,
                "full placement plan rejected for {model}: {required_bytes} B exceeds envelope {envelope_budget_bytes} B"
            ),
        }
    }
}

impl std::error::Error for PolicyError {}

/// Placement plan enforcing independent expert-bank and row-table policies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SplitPlacementPlan {
    row_policy: RowTablePolicy,
    expert_policy: ExpertBankPolicy,
    shared_cache_budget_bytes: u64,
}

impl SplitPlacementPlan {
    /// Reject before allocation if either policy is omitted or invalid.
    pub fn new(
        row_policy: Option<RowTablePolicy>,
        expert_policy: Option<ExpertBankPolicy>,
        shared_cache_budget_bytes: u64,
    ) -> Result<Self, PolicyError> {
        let row_policy = row_policy.ok_or(PolicyError::MissingRowTablePolicy)?;
        let expert_policy = expert_policy.ok_or(PolicyError::MissingExpertBankPolicy)?;
        if row_policy.page_bytes == 0 {
            return Err(PolicyError::ZeroPageOrWindow {
                field: "row_policy.page_bytes",
            });
        }
        if row_policy.coalescing_window_bytes == 0 {
            return Err(PolicyError::ZeroPageOrWindow {
                field: "row_policy.coalescing_window_bytes",
            });
        }
        if row_policy.working_set_budget_bytes == 0 {
            return Err(PolicyError::ZeroBudget {
                policy: "row_table",
            });
        }
        if expert_policy.bank_cache_budget_bytes == 0 {
            return Err(PolicyError::ZeroBudget {
                policy: "expert_bank",
            });
        }
        if shared_cache_budget_bytes == 0 {
            return Err(PolicyError::ZeroBudget {
                policy: "shared_cache",
            });
        }
        Ok(Self {
            row_policy,
            expert_policy,
            shared_cache_budget_bytes,
        })
    }

    pub fn row_policy(&self) -> RowTablePolicy {
        self.row_policy
    }

    pub fn expert_policy(&self) -> ExpertBankPolicy {
        self.expert_policy
    }

    pub fn shared_cache_budget_bytes(&self) -> u64 {
        self.shared_cache_budget_bytes
    }

    /// Change row coalescing window without mutating expert-bank policy.
    pub fn set_row_coalescing_window(&mut self, bytes: u64) -> Result<(), PolicyError> {
        if bytes == 0 {
            return Err(PolicyError::ZeroPageOrWindow {
                field: "row_policy.coalescing_window_bytes",
            });
        }
        self.row_policy.coalescing_window_bytes = bytes;
        Ok(())
    }

    /// Change expert-bank read-ahead without mutating row-table policy.
    pub fn set_expert_read_ahead(&mut self, bytes: u64) {
        self.expert_policy.bank_read_ahead_bytes = bytes;
    }
}

/// One packed per-expert sub-tensor (the hit/miss and read-ahead accounting unit).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ExpertSubtensor {
    pub layer: u32,
    pub expert_id: u32,
    pub offset: u64,
    pub nbytes: u64,
}

/// Per-layer expert-bank route trace, strictly separate from row-table gathers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExpertRouteTrace {
    pub layer: u32,
    pub selected_expert_ids: Vec<u32>,
    pub packed_ranges: Vec<(u64, u64)>,
    pub hits: u64,
    pub misses: u64,
    pub bytes_transferred: u64,
    pub read_ahead_bytes: u64,
    pub shared_cache_evictions: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum CacheEntryKey {
    Expert(u32, u32),
    RowPage(u64),
}

/// Shared-cache tracker that accounts for evictions across both expert banks and
/// row pages without letting either policy retune the other's parameters.
pub struct SharedPolicyCache {
    plan: SplitPlacementPlan,
    entries: BTreeMap<CacheEntryKey, (u64, u64)>,
    used_bytes: u64,
    tick: u64,
    pub expert_evictions_by_rows: u64,
    pub row_evictions_by_experts: u64,
}

impl SharedPolicyCache {
    pub fn new(plan: SplitPlacementPlan) -> Self {
        Self {
            plan,
            entries: BTreeMap::new(),
            used_bytes: 0,
            tick: 0,
            expert_evictions_by_rows: 0,
            row_evictions_by_experts: 0,
        }
    }

    pub fn plan(&self) -> &SplitPlacementPlan {
        &self.plan
    }

    pub fn plan_mut(&mut self) -> &mut SplitPlacementPlan {
        &mut self.plan
    }

    pub fn used_bytes(&self) -> u64 {
        self.used_bytes
    }

    /// Record a routed layer's selected per-expert packed sub-tensors.
    pub fn record_expert_route(
        &mut self,
        layer: u32,
        experts: &[ExpertSubtensor],
    ) -> ExpertRouteTrace {
        let mut selected_expert_ids = Vec::with_capacity(experts.len());
        let mut packed_ranges = Vec::with_capacity(experts.len());
        let mut hits = 0u64;
        let mut misses = 0u64;
        let mut bytes_transferred = 0u64;
        let mut read_ahead_bytes = 0u64;
        let ev_before = self.row_evictions_by_experts;

        let ra = self.plan.expert_policy().bank_read_ahead_bytes;
        for e in experts {
            selected_expert_ids.push(e.expert_id);
            packed_ranges.push((e.offset, e.offset + e.nbytes));
            let key = CacheEntryKey::Expert(layer, e.expert_id);
            if let Some((_, tick)) = self.entries.get_mut(&key) {
                self.tick += 1;
                *tick = self.tick;
                hits += 1;
            } else {
                misses += 1;
                let charge = e.nbytes.saturating_add(ra);
                bytes_transferred += charge;
                read_ahead_bytes += ra;
                self.insert(key, e.nbytes, true);
            }
        }
        ExpertRouteTrace {
            layer,
            selected_expert_ids,
            packed_ranges,
            hits,
            misses,
            bytes_transferred,
            read_ahead_bytes,
            shared_cache_evictions: self.row_evictions_by_experts - ev_before,
        }
    }

    /// Record row-table page fetches sharing the same host cache budget.
    pub fn record_row_pages(&mut self, page_offsets: &[u64]) -> (u64, u64, u64) {
        let mut hits = 0u64;
        let mut misses = 0u64;
        let ev_before = self.expert_evictions_by_rows;
        let pbytes = self.plan.row_policy().page_bytes;
        for &p in page_offsets {
            let key = CacheEntryKey::RowPage(p);
            if let Some((_, tick)) = self.entries.get_mut(&key) {
                self.tick += 1;
                *tick = self.tick;
                hits += 1;
            } else {
                misses += 1;
                self.insert(key, pbytes, false);
            }
        }
        (hits, misses, self.expert_evictions_by_rows - ev_before)
    }

    fn insert(&mut self, key: CacheEntryKey, bytes: u64, by_expert: bool) {
        let budget = self.plan.shared_cache_budget_bytes();
        if let Some((old, _)) = self.entries.remove(&key) {
            self.used_bytes -= old;
        }
        while self.used_bytes + bytes > budget {
            let Some((&victim, _)) = self.entries.iter().min_by_key(|(_, (_, tick))| *tick) else {
                break;
            };
            if let Some((old, _)) = self.entries.remove(&victim) {
                self.used_bytes -= old;
                match (by_expert, victim) {
                    (true, CacheEntryKey::RowPage(_)) => self.row_evictions_by_experts += 1,
                    (false, CacheEntryKey::Expert(_, _)) => self.expert_evictions_by_rows += 1,
                    _ => {}
                }
            }
        }
        if bytes <= budget {
            self.tick += 1;
            self.used_bytes += bytes;
            self.entries.insert(key, (bytes, self.tick));
        }
    }
}

/// Declared geometry constants for P4.2a tall-table lead and reject cells (no allocation).
pub const QWEN4_FILE_BYTES: u64 = 38_576_714_016;
pub const QWEN4_PLE_BYTES: u64 = 14_080_315_392;
pub const QWEN4_PLE_ROW_BYTES: u64 = 88;
pub const QWEN4_PLE_ROWS: u64 = QWEN4_PLE_BYTES / QWEN4_PLE_ROW_BYTES; // 160_003_584

pub const FLASH_NEXT_Q5_1_FULL_BYTES: u64 = 94_525_391_424;
pub const FLASH_NEXT_Q5_1_SHARD_BYTES: u64 = 38_400_184_320;
pub const FLASH_NEXT_Q5_1_ROW_BYTES: u64 = 120;
pub const FLASH_NEXT_Q5_1_ROWS: u64 = FLASH_NEXT_Q5_1_SHARD_BYTES / FLASH_NEXT_Q5_1_ROW_BYTES;

pub const FLASH_NEXT_Q4_1_FULL_BYTES: u64 = 93_944_958_144;
pub const FLASH_NEXT_Q4_1_SHARD_BYTES: u64 = 32_000_153_600;
pub const FLASH_NEXT_Q4_1_ROW_BYTES: u64 = 100;
pub const FLASH_NEXT_Q4_1_ROWS: u64 = FLASH_NEXT_Q4_1_SHARD_BYTES / FLASH_NEXT_Q4_1_ROW_BYTES;

/// Ratified GPU (15 GiB) + RAM (52 GiB) combined physical envelope ceiling (67 GiB).
pub const RATIFIED_GPU_PLUS_RAM_ENVELOPE_BYTES: u64 = (15u64 + 52u64) << 30;

pub fn qwen4_ple_descriptor(tensor_offset: u64) -> Result<TableDescriptor, GatherError> {
    TableDescriptor::new(
        "per_layer_token_embd.weight",
        "qwen4_ple_q5_0",
        tensor_offset,
        QWEN4_PLE_BYTES,
        QWEN4_PLE_ROW_BYTES,
        QWEN4_PLE_ROWS,
        QWEN4_FILE_BYTES,
    )
}

pub fn flash_next_q5_1_descriptor() -> Result<TableDescriptor, GatherError> {
    TableDescriptor::new(
        "flash_next.lookup.q5_1",
        "flash_next_q5_1",
        0,
        FLASH_NEXT_Q5_1_SHARD_BYTES,
        FLASH_NEXT_Q5_1_ROW_BYTES,
        FLASH_NEXT_Q5_1_ROWS,
        FLASH_NEXT_Q5_1_SHARD_BYTES,
    )
}

pub fn flash_next_q4_1_descriptor() -> Result<TableDescriptor, GatherError> {
    TableDescriptor::new(
        "flash_next.lookup.q4_1",
        "flash_next_q4_1",
        0,
        FLASH_NEXT_Q4_1_SHARD_BYTES,
        FLASH_NEXT_Q4_1_ROW_BYTES,
        FLASH_NEXT_Q4_1_ROWS,
        FLASH_NEXT_Q4_1_SHARD_BYTES,
    )
}

/// Full-model placement check ensuring Flash-Next 3-shard plans stay rejected.
pub fn check_full_plan_envelope(
    model: &'static str,
    required_bytes: u64,
    envelope_budget_bytes: u64,
) -> Result<(), PolicyError> {
    if required_bytes > envelope_budget_bytes {
        return Err(PolicyError::FullPlanRejected {
            model,
            required_bytes,
            envelope_budget_bytes,
        });
    }
    Ok(())
}
