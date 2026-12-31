// spec: product-efficiency-15
//! The declared per-tensor placement set: which tensors a run keeps on the
//! device, and which it streams through the tiered host source.
//!
//! The set is derived from a device budget before the backend exists, so the
//! printed plan and the loader read one declaration. The set names tensors by
//! their artifact names, verbatim, and holds no per-model facts.

use std::collections::BTreeMap;

use crate::gguf::Index;
use crate::graph_state::admission::Tier;

/// The device-budget override, in weight bytes. Absent means the run derives
/// its device set without a weight ceiling.
pub const ENV_DEVICE_BUDGET: &str = "RUSTILIO_DEVICE_WEIGHTS_BYTES";

/// The declared device budget: the environment's byte figure where it is a
/// valid one. A malformed figure is refused rather than read as unbounded.
pub fn declared_device_budget() -> Result<Option<u64>, PlacementError> {
    match std::env::var(ENV_DEVICE_BUDGET) {
        Ok(text) => text
            .trim()
            .parse::<u64>()
            .map(Some)
            .map_err(|_| PlacementError::Budget { text: text.clone() }),
        Err(std::env::VarError::NotPresent) => Ok(None),
        Err(std::env::VarError::NotUnicode(_)) => Err(PlacementError::Budget {
            text: format!("{ENV_DEVICE_BUDGET} is not valid UTF-8"),
        }),
    }
}

/// Every tensor a run places, by artifact name. A tensor absent from the set
/// has no declared tier, and the loader refuses it rather than guessing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlacementSet {
    tiers: BTreeMap<String, Tier>,
}

impl PlacementSet {
    pub fn empty() -> Self {
        Self::default()
    }

    /// Declare one tensor's tier. A later declaration replaces an earlier one.
    pub fn place(&mut self, name: impl Into<String>, tier: Tier) {
        self.tiers.insert(name.into(), tier);
    }

    /// The declared tier, or `None` where the set says nothing about the name.
    pub fn tier_of(&self, name: &str) -> Option<Tier> {
        self.tiers.get(name).copied()
    }

    /// The declared tier, refused where the set places nothing under the name.
    pub fn tier_required(&self, name: &str) -> Result<Tier, PlacementError> {
        self.tier_of(name).ok_or_else(|| PlacementError::Unknown {
            tensor: name.to_owned(),
        })
    }

    pub fn len(&self) -> usize {
        self.tiers.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tiers.is_empty()
    }

    /// The names declared on `tier`, in artifact-name order.
    pub fn names_on(&self, tier: Tier) -> impl Iterator<Item = &str> {
        self.tiers
            .iter()
            .filter(move |(_, placed)| **placed == tier)
            .map(|(name, _)| name.as_str())
    }

    /// The weight bytes the device holds under this set.
    pub fn gpu_bytes(&self, index: &Index) -> Result<u64, PlacementError> {
        self.bytes_on(index, Tier::Gpu)
    }

    /// The weight bytes the tiered host source serves under this set.
    pub fn streamed_bytes(&self, index: &Index) -> Result<u64, PlacementError> {
        self.bytes_on(index, Tier::Ram)
    }

    fn bytes_on(&self, index: &Index, tier: Tier) -> Result<u64, PlacementError> {
        self.names_on(tier).try_fold(0u64, |total, name| {
            let span = index
                .tensors
                .get(name)
                .ok_or_else(|| PlacementError::Unknown {
                    tensor: name.to_owned(),
                })?;
            Ok(total.saturating_add(span.nbytes()))
        })
    }

    /// Place the widest candidates on the device while the budget holds, and
    /// stream the rest. Widest first is the order that leaves the fewest bytes
    /// for the source to serve per call; the tie-break on the name keeps the
    /// result independent of any hash or file order. Admission stops at the
    /// first tensor the remaining budget cannot hold, so the admitted set is a
    /// prefix of the widest-first order and no streamed tensor is wider than an
    /// admitted one. Iteration over the set itself is alphabetical, so this
    /// order is a fill rule, not a read order.
    pub fn admit_within(candidates: &[(&str, u64)], budget_bytes: u64) -> Self {
        let mut order: Vec<(&str, u64)> = candidates.to_vec();
        order.sort_by(|(a_name, a_bytes), (b_name, b_bytes)| {
            b_bytes.cmp(a_bytes).then_with(|| a_name.cmp(b_name))
        });
        let mut set = Self::empty();
        let mut admitted = 0u64;
        let mut full = false;
        for (name, bytes) in order {
            let fits = !full && admitted.saturating_add(bytes) <= budget_bytes;
            if fits {
                admitted = admitted.saturating_add(bytes);
                set.place(name, Tier::Gpu);
            } else {
                full = true;
                set.place(name, Tier::Ram);
            }
        }
        set
    }

    /// Refuse a set that places more device bytes than the budget declares,
    /// naming the tier and the widest tensor that does not fit under it.
    pub fn check_device_budget(
        &self,
        index: &Index,
        budget_bytes: u64,
    ) -> Result<(), PlacementError> {
        let admitted = self.gpu_bytes(index)?;
        if admitted <= budget_bytes {
            return Ok(());
        }
        let mut device: Vec<(&str, u64)> = self
            .names_on(Tier::Gpu)
            .map(|name| Ok((name, index.tensors[name].nbytes())))
            .collect::<Result<_, PlacementError>>()?;
        device.sort_by(|(a_name, a_bytes), (b_name, b_bytes)| {
            b_bytes.cmp(a_bytes).then_with(|| a_name.cmp(b_name))
        });
        let (tensor, required_bytes) = device.first().copied().unwrap_or(("", admitted));
        Err(PlacementError::OverBudget {
            tensor: tensor.to_owned(),
            required_bytes,
            available_bytes: budget_bytes,
            tier: Tier::Gpu,
        })
    }

    /// One line, stable key order: the admitted device set and the bytes the
    /// source serves instead. It is a summary of the set, not a digest of it.
    pub fn line(&self, index: &Index) -> Result<String, PlacementError> {
        Ok(format!(
            "placement-set: device_tensors={} device_bytes={} streamed_tensors={} streamed_bytes={}",
            self.names_on(Tier::Gpu).count(),
            self.gpu_bytes(index)?,
            self.names_on(Tier::Ram).count(),
            self.streamed_bytes(index)?,
        ))
    }
}

/// Why a set cannot be used: a name it places nothing under, or a budget its
/// device tensors exceed. Both name the tensor and, for a budget, the tier.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlacementError {
    Unknown {
        tensor: String,
    },
    OverBudget {
        tensor: String,
        required_bytes: u64,
        available_bytes: u64,
        tier: Tier,
    },
    Budget {
        text: String,
    },
}

impl std::fmt::Display for PlacementError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unknown { tensor } => {
                write!(f, "tensor {tensor} is not placed by the declared set")
            }
            Self::OverBudget {
                tensor,
                required_bytes,
                available_bytes,
                tier,
            } => write!(
                f,
                "tensor {tensor} ({required_bytes} B) overruns the {} budget ({available_bytes} B)",
                tier.label(),
            ),
            Self::Budget { text } => write!(
                f,
                "the device budget {text} is not a byte count the plan can read"
            ),
        }
    }
}

impl std::error::Error for PlacementError {}
