// spec: product-measurement-03
//! Admission against the P3.2a resource contract.
//!
//! The terms and the fail-before-allocation rule are the ones written in
//! `openspec/changes/product-measurement/resource-contract.md` (Sec. 4 and
//! Sec. 7). Weights are physical resident bytes; a required term that is not
//! declared is `Unknown`, never zero; an over-budget or unknown demand is
//! refused before any tensor byte is read. The contract names the limiting
//! term as the one nearest its own budget or over it; no per-term budget is
//! declared here, so the limiting term reported is the largest term.

use std::fmt;

/// A physical tier of the contract.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    Gpu,
    Ram,
    Ssd,
}

impl Tier {
    pub fn label(self) -> &'static str {
        match self {
            Self::Gpu => "gpu",
            Self::Ram => "ram",
            Self::Ssd => "ssd",
        }
    }
}

/// One demand term. `Unknown` is a declared gap, not a zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Term {
    Known(u64),
    Unknown(&'static str),
}

impl Term {
    pub fn known(bytes: u64) -> Self {
        Self::Known(bytes)
    }

    pub fn value(self) -> Option<u64> {
        match self {
            Self::Known(bytes) => Some(bytes),
            Self::Unknown(_) => None,
        }
    }
}

/// Peak demand terms at one declared context step, in the contract's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Demand {
    pub weights: Term,
    pub kv: Term,
    pub recurrent: Term,
    pub scratch: Term,
    pub read_ahead: Term,
    pub output: Term,
    pub sliding_window: Term,
    pub engram: Term,
    pub nextn: Term,
    pub safety: Term,
}

impl Demand {
    /// Every term with its contract name, in the contract's order.
    pub fn terms(&self) -> [(&'static str, Term); 10] {
        [
            ("weights", self.weights),
            ("kv", self.kv),
            ("recurrent", self.recurrent),
            ("sliding_window", self.sliding_window),
            ("engram", self.engram),
            ("nextn", self.nextn),
            ("scratch", self.scratch),
            ("read_ahead", self.read_ahead),
            ("output", self.output),
            ("safety", self.safety),
        ]
    }
}

/// A usable budget for one tier at one declared step. `usable_bytes` is the
/// capacity minus reserves as the contract defines them. `step_tokens` labels
/// the closure's result; no demand term is derived from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Budget {
    pub tier: Tier,
    pub usable_bytes: u64,
    pub step_tokens: u32,
}

/// An accepted plan's per-tier result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Occupancy {
    pub tier: Tier,
    pub step_tokens: u32,
    pub total_bytes: u64,
    pub limiting: &'static str,
    pub budget_bytes: u64,
}

/// A refused admission.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AdmissionError {
    UnknownTerm {
        tier: Tier,
        step_tokens: u32,
        term: &'static str,
        reason: &'static str,
    },
    OverBudget {
        tier: Tier,
        step_tokens: u32,
        limiting: &'static str,
        demand_bytes: u64,
        budget_bytes: u64,
    },
    Overflow {
        tier: Tier,
        step_tokens: u32,
    },
    /// A step's buffers need more than the plan admits under one term.
    SessionTerm {
        term: &'static str,
        needed_bytes: u64,
        admitted_bytes: u64,
    },
}

impl AdmissionError {
    pub fn term(&self) -> &'static str {
        match self {
            Self::UnknownTerm { term, .. } => term,
            Self::OverBudget { limiting, .. } => limiting,
            Self::Overflow { .. } => "total",
            Self::SessionTerm { term, .. } => term,
        }
    }
}

impl fmt::Display for AdmissionError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownTerm {
                tier,
                step_tokens,
                term,
                reason,
            } => write!(
                out,
                "admission refused on {} at {step_tokens} tokens: term {term} is unknown ({reason})",
                tier.label()
            ),
            Self::OverBudget {
                tier,
                step_tokens,
                limiting,
                demand_bytes,
                budget_bytes,
            } => write!(
                out,
                "admission refused on {} at {step_tokens} tokens: demand {demand_bytes} B exceeds budget {budget_bytes} B, limiting term {limiting}",
                tier.label()
            ),
            Self::Overflow { tier, step_tokens } => write!(
                out,
                "admission refused on {} at {step_tokens} tokens: demand byte total overflows",
                tier.label()
            ),
            Self::SessionTerm {
                term,
                needed_bytes,
                admitted_bytes,
            } => write!(
                out,
                "admission refused: a step needs {needed_bytes} B under the {term} term, which admits {admitted_bytes} B"
            ),
        }
    }
}

impl std::error::Error for AdmissionError {}

/// The closure check: refuse any unknown term, then refuse a peak demand that
/// exceeds the budget. The returned occupancy names the limiting term.
pub fn close(budget: &Budget, demand: &Demand) -> Result<Occupancy, AdmissionError> {
    let mut total = 0u64;
    let mut limiting = ("weights", 0u64);
    for (name, term) in demand.terms() {
        let bytes = match term {
            Term::Known(bytes) => bytes,
            Term::Unknown(reason) => {
                return Err(AdmissionError::UnknownTerm {
                    tier: budget.tier,
                    step_tokens: budget.step_tokens,
                    term: name,
                    reason,
                });
            }
        };
        if bytes > limiting.1 {
            limiting = (name, bytes);
        }
        total = total.checked_add(bytes).ok_or(AdmissionError::Overflow {
            tier: budget.tier,
            step_tokens: budget.step_tokens,
        })?;
    }
    if total > budget.usable_bytes {
        return Err(AdmissionError::OverBudget {
            tier: budget.tier,
            step_tokens: budget.step_tokens,
            limiting: limiting.0,
            demand_bytes: total,
            budget_bytes: budget.usable_bytes,
        });
    }
    Ok(Occupancy {
        tier: budget.tier,
        step_tokens: budget.step_tokens,
        total_bytes: total,
        limiting: limiting.0,
        budget_bytes: budget.usable_bytes,
    })
}
