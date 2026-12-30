// spec: product-efficiency-06
//! Route execution with declared segment boundaries: cancellation is checked
//! at every boundary and releases the run's tier allocations, spill and re-read
//! bytes are counted at their transfers, and a budget fallback is a visible
//! tier action only. An unapproved precision, layout, context or tensor-set
//! reduction is refused and never substitutes for a fallback.

use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::graph_state::admission::Tier;

use super::TierPlan;
use super::spill::{SpillSink, SpillStats};

/// Shared cancellation flag. The requester sets it; a run observes it only at
/// a declared segment boundary, so a segment that started always completes.
#[derive(Clone, Debug, Default)]
pub struct CancelToken(Arc<AtomicBool>);

impl CancelToken {
    /// A fresh token with cancellation clear.
    pub fn new() -> Self {
        Self::default()
    }

    /// Request cancellation; the run stops at its next segment boundary.
    pub fn request(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    /// Whether cancellation has been requested.
    pub fn is_requested(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// One declared segment of a route: its placement and its identity. `precision`
/// and `layout` are the segment's declared identity; no budget action in this
/// module ever changes them, and the run holds them only in its immutable
/// [`Route`] declaration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Segment {
    id: String,
    tier: Tier,
    bytes: u64,
    precision: String,
    layout: String,
}

impl Segment {
    /// A declared segment. The byte count is the allocation, spill and re-read
    /// accounting unit; the labels are identity, not knobs.
    pub fn new(
        id: impl Into<String>,
        tier: Tier,
        bytes: u64,
        precision: impl Into<String>,
        layout: impl Into<String>,
    ) -> Result<Self, BudgetError> {
        let id = id.into();
        let precision = precision.into();
        let layout = layout.into();
        if id.is_empty() {
            return Err(BudgetError::InvalidDeclaration {
                subject: String::new(),
                reason: "a segment must name its id",
            });
        }
        if bytes == 0 {
            return Err(BudgetError::InvalidDeclaration {
                subject: id,
                reason: "a segment must declare nonzero bytes",
            });
        }
        if precision.is_empty() || layout.is_empty() {
            return Err(BudgetError::InvalidDeclaration {
                subject: id,
                reason: "a segment must declare its precision and layout",
            });
        }
        Ok(Self {
            id,
            tier,
            bytes,
            precision,
            layout,
        })
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn tier(&self) -> Tier {
        self.tier
    }

    pub fn bytes(&self) -> u64 {
        self.bytes
    }

    pub fn precision(&self) -> &str {
        &self.precision
    }

    pub fn layout(&self) -> &str {
        &self.layout
    }
}

/// The declared route: read order, per-segment placement and the run's
/// immutable identity (the context length plus every segment's precision and
/// layout labels). Nothing in this module mutates a declaration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Route {
    id: String,
    context_tokens: u64,
    segments: Vec<Segment>,
}

impl Route {
    /// A route with at least one segment and no repeated segment id.
    pub fn new(
        id: impl Into<String>,
        context_tokens: u64,
        segments: Vec<Segment>,
    ) -> Result<Self, BudgetError> {
        let id = id.into();
        if id.is_empty() {
            return Err(BudgetError::InvalidDeclaration {
                subject: String::new(),
                reason: "a route must name its id",
            });
        }
        if segments.is_empty() {
            return Err(BudgetError::InvalidDeclaration {
                subject: id,
                reason: "a route must declare at least one segment",
            });
        }
        for (index, segment) in segments.iter().enumerate() {
            if segments[..index].iter().any(|other| other.id == segment.id) {
                return Err(BudgetError::InvalidDeclaration {
                    subject: segment.id.clone(),
                    reason: "a route must not repeat a segment id",
                });
            }
        }
        Ok(Self {
            id,
            context_tokens,
            segments,
        })
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn context_tokens(&self) -> u64 {
        self.context_tokens
    }

    pub fn segments(&self) -> &[Segment] {
        &self.segments
    }

    /// Planned bytes across the whole route.
    pub fn total_bytes(&self) -> u64 {
        self.segments.iter().map(|segment| segment.bytes).sum()
    }

    /// Planned bytes on one tier.
    pub fn tier_bytes(&self, tier: Tier) -> u64 {
        self.segments
            .iter()
            .filter(|segment| segment.tier == tier)
            .map(|segment| segment.bytes)
            .sum()
    }
}

/// A proposed precision, layout, context or tensor-set reduction. The engine
/// refuses every variant: none of these is a fallback.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IllegalReduction {
    /// A precision substitution, for example a lower quant to make bytes fit.
    Precision { from: String, to: String },
    /// A block-layout or packing change.
    Layout { from: String, to: String },
    /// A context-length reduction.
    Context { from: u64, to: u64 },
    /// Dropping tensors to make the remainder fit, for example a partial
    /// engram-table set offered as a usable fit.
    SkippedTensors { dropped: Vec<String> },
}

impl fmt::Display for IllegalReduction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Precision { from, to } => write!(f, "precision reduction {from} -> {to}"),
            Self::Layout { from, to } => write!(f, "layout change {from} -> {to}"),
            Self::Context { from, to } => write!(f, "context reduction {from} -> {to}"),
            Self::SkippedTensors { dropped } => {
                write!(f, "tensor-set reduction dropping {}", dropped.join(", "))
            }
        }
    }
}

/// A candidate budget fallback. Only [`FallbackCandidate::Spill`] is a legal
/// visible fallback; the reduction candidates are refused and never become a
/// decision.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FallbackCandidate {
    /// Move bytes to a slower tier under a declared ceiling.
    Spill {
        spill_tier: Tier,
        max_spill_bytes: u64,
    },
    /// Not a fallback: a precision substitution.
    ReducePrecision { from: String, to: String },
    /// Not a fallback: a layout change.
    ChangeLayout { from: String, to: String },
    /// Not a fallback: a context reduction.
    ShrinkContext { from: u64, to: u64 },
    /// Not a fallback: dropping tensors from the plan.
    SkipTensors { dropped: Vec<String> },
}

/// The declared spill policy: a visible tier action only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpillPolicy {
    /// Where overflow goes. Must differ from the tier being relieved.
    pub spill_tier: Tier,
    /// Ceiling on the bytes one run may spill before the decision is reject.
    pub max_spill_bytes: u64,
}

/// A fallback the engine took. This is the whole vocabulary of a fallback:
/// precision, layout, context and the tensor set cannot appear here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FallbackAction {
    /// `bytes` of one segment moved from `from` to `to`.
    Spill {
        segment: String,
        from: Tier,
        to: Tier,
        bytes: u64,
    },
}

/// The visible budget decision at one boundary, recorded in the run's result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BudgetDecision {
    /// The declared visible fallback was taken and is reported.
    Fallback(FallbackAction),
    /// The run was refused with a budget error naming the tier.
    Reject(BudgetError),
}

/// Why a run refuses. Every budget variant names the tier it names in the
/// result; a refusal is visible and reversible, never a silent reduction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BudgetError {
    /// Live usage exceeds the plan's budget after admission and no legal
    /// fallback absorbs the overrun.
    BudgetExhausted {
        tier: Tier,
        requested_bytes: u64,
        live_bytes: u64,
        budget_bytes: u64,
    },
    /// The declared spill policy cannot absorb the overrun.
    SpillUnavailable {
        tier: Tier,
        spill_tier: Tier,
        needed_bytes: u64,
        spill_headroom_bytes: u64,
    },
    /// A proposed precision, layout, context or tensor-set reduction is not a
    /// fallback and is refused.
    IllegalFallback { reduction: IllegalReduction },
    /// A route or segment declaration is invalid; nothing runs.
    InvalidDeclaration {
        subject: String,
        reason: &'static str,
    },
    /// The payload handed to a boundary does not match the declared segment.
    LengthMismatch {
        segment: String,
        declared_bytes: u64,
        actual_bytes: u64,
    },
    /// The named segment holds no spilled bytes to re-read.
    NotSpilled { segment: String },
    /// The spill tier failed a transfer; nothing is counted on failure.
    SpillIo { segment: String, detail: String },
}

impl fmt::Display for BudgetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BudgetExhausted {
                tier,
                requested_bytes,
                live_bytes,
                budget_bytes,
            } => write!(
                f,
                "budget exhausted on {}: requested {requested_bytes} B with {live_bytes} B live against a {budget_bytes} B budget",
                tier.label()
            ),
            Self::SpillUnavailable {
                tier,
                spill_tier,
                needed_bytes,
                spill_headroom_bytes,
            } => write!(
                f,
                "spill fallback cannot absorb the overrun on {}: need {needed_bytes} B, the {} spill tier can take {spill_headroom_bytes} B more",
                tier.label(),
                spill_tier.label()
            ),
            Self::IllegalFallback { reduction } => {
                write!(f, "fallback refused: {reduction} is not a fallback")
            }
            Self::InvalidDeclaration { subject, reason } => {
                write!(f, "invalid declaration for {subject}: {reason}")
            }
            Self::LengthMismatch {
                segment,
                declared_bytes,
                actual_bytes,
            } => write!(
                f,
                "segment {segment} payload is {actual_bytes} B but the plan declares {declared_bytes} B"
            ),
            Self::NotSpilled { segment } => {
                write!(f, "segment {segment} holds no spilled bytes to re-read")
            }
            Self::SpillIo { segment, detail } => {
                write!(f, "spill transfer failed on {segment}: {detail}")
            }
        }
    }
}

impl std::error::Error for BudgetError {}

/// Why a run stopped at its last boundary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StopReason {
    /// Every segment executed.
    Complete,
    /// Cancellation observed at this boundary; allocations released.
    Cancelled,
    /// The run refused at this boundary and released its allocations.
    Rejected(BudgetError),
}

impl StopReason {
    /// A short label for logs and reports.
    pub fn label(&self) -> &'static str {
        match self {
            Self::Complete => "complete",
            Self::Cancelled => "cancelled",
            Self::Rejected(_) => "rejected",
        }
    }
}

/// What happened at one segment boundary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Boundary {
    /// The named segment started at this boundary and holds its declared bytes
    /// on `tier`.
    Advanced {
        segment: String,
        tier: Tier,
        bytes: u64,
    },
    /// The run stopped at this boundary. `next` is the segment that never
    /// started, when one remains.
    Stopped {
        reason: StopReason,
        next: Option<String>,
    },
}

/// What became of one declared segment in the run's result. Every declared
/// segment appears; a fallback never drops one silently.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SegmentOutcome {
    /// The segment ran at its boundary and keeps its declared identity.
    Executed {
        /// Whether its bytes later moved to the spill tier.
        spilled: bool,
    },
    /// The run stopped before this segment started. It is reported, never
    /// dropped and never marked as a fit.
    NotStarted,
}

/// One declared segment's record in the run's result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SegmentRecord {
    pub id: String,
    pub tier: Tier,
    pub precision: String,
    pub layout: String,
    pub bytes: u64,
    pub outcome: SegmentOutcome,
}

/// The visible result of one route run: what completed, what spilled and came
/// back, what released, and every budget decision taken.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RouteRunReport {
    pub run_id: String,
    pub context_tokens: u64,
    pub stop: Option<StopReason>,
    pub completed_segments: Vec<String>,
    pub completed_bytes: u64,
    pub spilled_bytes: u64,
    pub reread_bytes: u64,
    pub released_bytes: u64,
    pub live_bytes: u64,
    pub decisions: Vec<BudgetDecision>,
    pub segments: Vec<SegmentRecord>,
}

impl RouteRunReport {
    /// Whether the result still carries the declared identity byte for byte:
    /// every segment's precision and layout labels, its bytes and tier, and the
    /// declared context length. A fallback never substitutes any of them.
    pub fn identity_preserved(&self, declared: &Route) -> bool {
        self.context_tokens == declared.context_tokens()
            && self.segments.len() == declared.segments().len()
            && self
                .segments
                .iter()
                .zip(declared.segments())
                .all(|(record, segment)| {
                    record.id == segment.id()
                        && record.tier == segment.tier()
                        && record.precision == segment.precision()
                        && record.layout == segment.layout()
                        && record.bytes == segment.bytes()
                })
    }

    /// One line, stable key order, for the server log.
    pub fn line(&self) -> String {
        let stop = match &self.stop {
            Some(reason) => reason.label(),
            None => "running",
        };
        format!(
            "route-run: run_id={} stop={} completed_bytes={} spilled_bytes={} reread_bytes={} released_bytes={} live_bytes={}",
            self.run_id,
            stop,
            self.completed_bytes,
            self.spilled_bytes,
            self.reread_bytes,
            self.released_bytes,
            self.live_bytes
        )
    }
}

/// The pre-allocation fit result: per-tier planned bytes admitted against the
/// plan's declared budgets and reject threshold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RouteAdmission {
    pub gpu_bytes: u64,
    pub ram_bytes: u64,
    pub ssd_bytes: u64,
    pub total_bytes: u64,
    pub reject_threshold_bytes: u64,
}

/// Live allocation ledger for the three tiers of one host. A run reserves
/// before it holds its segment bytes and releases at the boundary where it
/// stops; a reservation that would exceed a tier's budget is refused naming the
/// tier. Sessions share the ledger and keep their own counters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TierLedger {
    gpu_budget_bytes: u64,
    ram_budget_bytes: u64,
    ssd_budget_bytes: u64,
    gpu_used_bytes: u64,
    ram_used_bytes: u64,
    ssd_used_bytes: u64,
}

impl TierLedger {
    /// A ledger with the three declared tier budgets.
    pub fn new(gpu_budget_bytes: u64, ram_budget_bytes: u64, ssd_budget_bytes: u64) -> Self {
        Self {
            gpu_budget_bytes,
            ram_budget_bytes,
            ssd_budget_bytes,
            gpu_used_bytes: 0,
            ram_used_bytes: 0,
            ssd_used_bytes: 0,
        }
    }

    /// The ledger a [`TierPlan`] declares: GPU weight bytes, the RAM cache
    /// budget and the SSD backing as the three tier budgets. A plan that does
    /// not know its device set declares no device bytes, so the GPU tier admits
    /// nothing there: an unknown budget fails closed instead of guessing one.
    pub fn from_plan(plan: &TierPlan) -> Self {
        Self::new(
            plan.gpu_bytes.unwrap_or(0),
            plan.ram_budget_bytes,
            plan.ssd_backing_bytes,
        )
    }

    /// The declared budget of one tier.
    pub fn budget(&self, tier: Tier) -> u64 {
        match tier {
            Tier::Gpu => self.gpu_budget_bytes,
            Tier::Ram => self.ram_budget_bytes,
            Tier::Ssd => self.ssd_budget_bytes,
        }
    }

    /// The live bytes charged to one tier.
    pub fn used(&self, tier: Tier) -> u64 {
        match tier {
            Tier::Gpu => self.gpu_used_bytes,
            Tier::Ram => self.ram_used_bytes,
            Tier::Ssd => self.ssd_used_bytes,
        }
    }

    /// The headroom left on one tier.
    pub fn available(&self, tier: Tier) -> u64 {
        self.budget(tier).saturating_sub(self.used(tier))
    }

    /// Whether a reservation of `bytes` would fit the tier's budget.
    pub fn can_reserve(&self, tier: Tier, bytes: u64) -> bool {
        self.used(tier).saturating_add(bytes) <= self.budget(tier)
    }

    /// Charge `bytes` to one tier, or refuse naming the tier.
    pub fn reserve(&mut self, tier: Tier, bytes: u64) -> Result<(), BudgetError> {
        if !self.can_reserve(tier, bytes) {
            return Err(BudgetError::BudgetExhausted {
                tier,
                requested_bytes: bytes,
                live_bytes: self.used(tier),
                budget_bytes: self.budget(tier),
            });
        }
        match tier {
            Tier::Gpu => self.gpu_used_bytes += bytes,
            Tier::Ram => self.ram_used_bytes += bytes,
            Tier::Ssd => self.ssd_used_bytes += bytes,
        }
        Ok(())
    }

    /// Give `bytes` back to one tier. Teardown is idempotent and saturating.
    pub fn release(&mut self, tier: Tier, bytes: u64) {
        match tier {
            Tier::Gpu => self.gpu_used_bytes = self.gpu_used_bytes.saturating_sub(bytes),
            Tier::Ram => self.ram_used_bytes = self.ram_used_bytes.saturating_sub(bytes),
            Tier::Ssd => self.ssd_used_bytes = self.ssd_used_bytes.saturating_sub(bytes),
        }
    }
}

#[derive(Debug)]
struct SegmentState {
    resident: Option<Vec<u8>>,
    spilled: bool,
    spill_tier: Option<Tier>,
    executed: bool,
}

/// One run of a [`Route`]. Cancellation is observed at every segment boundary;
/// a run that stops (cancel or reject) releases every allocation it holds. The
/// run's counters are its own: two interleaved runs sharing a [`TierLedger`]
/// and a spill sink never share plans or counters.
pub struct RouteRun {
    route: Route,
    cancel: CancelToken,
    policy: Option<SpillPolicy>,
    spill_stats: SpillStats,
    cursor: usize,
    states: Vec<SegmentState>,
    decisions: Vec<BudgetDecision>,
    stop: Option<StopReason>,
    completed: Vec<String>,
    completed_bytes: u64,
    released_bytes: u64,
}

impl RouteRun {
    /// A run of `route` under `cancel`, with no fallback policy declared.
    pub fn new(route: Route, cancel: CancelToken) -> Self {
        let states = route
            .segments()
            .iter()
            .map(|_| SegmentState {
                resident: None,
                spilled: false,
                spill_tier: None,
                executed: false,
            })
            .collect();
        Self {
            route,
            cancel,
            policy: None,
            spill_stats: SpillStats::default(),
            cursor: 0,
            states,
            decisions: Vec::new(),
            stop: None,
            completed: Vec::new(),
            completed_bytes: 0,
            released_bytes: 0,
        }
    }

    pub fn route(&self) -> &Route {
        &self.route
    }

    pub fn cancel_token(&self) -> &CancelToken {
        &self.cancel
    }

    /// The declared spill policy, when one is accepted.
    pub fn policy(&self) -> Option<SpillPolicy> {
        self.policy
    }

    /// Whether the run stopped at some boundary.
    pub fn is_finished(&self) -> bool {
        self.stop.is_some()
    }

    /// Accept a declared fallback. A precision, layout, context or tensor-set
    /// reduction is not a fallback: it is refused and the policy is unchanged.
    pub fn declare_fallback(
        &mut self,
        candidate: FallbackCandidate,
    ) -> Result<SpillPolicy, BudgetError> {
        let policy = match candidate {
            FallbackCandidate::Spill {
                spill_tier,
                max_spill_bytes,
            } => SpillPolicy {
                spill_tier,
                max_spill_bytes,
            },
            FallbackCandidate::ReducePrecision { from, to } => {
                return Err(BudgetError::IllegalFallback {
                    reduction: IllegalReduction::Precision { from, to },
                });
            }
            FallbackCandidate::ChangeLayout { from, to } => {
                return Err(BudgetError::IllegalFallback {
                    reduction: IllegalReduction::Layout { from, to },
                });
            }
            FallbackCandidate::ShrinkContext { from, to } => {
                return Err(BudgetError::IllegalFallback {
                    reduction: IllegalReduction::Context { from, to },
                });
            }
            FallbackCandidate::SkipTensors { dropped } => {
                return Err(BudgetError::IllegalFallback {
                    reduction: IllegalReduction::SkippedTensors { dropped },
                });
            }
        };
        self.policy = Some(policy);
        Ok(policy)
    }

    /// The pre-allocation fit check: every tier's planned bytes must fit the
    /// plan's declared tier budget, and the route's total must not exceed the
    /// plan's declared reject threshold. Nothing is allocated and nothing is
    /// read, so a refused plan holds no bytes. A tier the plan leaves unknown
    /// declares no bytes, so placement there is refused: an unknown budget is
    /// never read as an unlimited one.
    pub fn admit(&self, plan: &TierPlan) -> Result<RouteAdmission, BudgetError> {
        for tier in [Tier::Gpu, Tier::Ram, Tier::Ssd] {
            let planned = self.route.tier_bytes(tier);
            let budget = match tier {
                Tier::Gpu => plan.gpu_bytes.unwrap_or(0),
                Tier::Ram => plan.ram_budget_bytes,
                Tier::Ssd => plan.ssd_backing_bytes,
            };
            if planned > budget {
                return Err(BudgetError::BudgetExhausted {
                    tier,
                    requested_bytes: planned,
                    live_bytes: 0,
                    budget_bytes: budget,
                });
            }
        }
        let total_bytes = self.route.total_bytes();
        if total_bytes > plan.reject_threshold_bytes {
            let mut limiting = Tier::Gpu;
            for tier in [Tier::Ram, Tier::Ssd] {
                if self.route.tier_bytes(tier) > self.route.tier_bytes(limiting) {
                    limiting = tier;
                }
            }
            return Err(BudgetError::BudgetExhausted {
                tier: limiting,
                requested_bytes: total_bytes,
                live_bytes: 0,
                budget_bytes: plan.reject_threshold_bytes,
            });
        }
        Ok(RouteAdmission {
            gpu_bytes: self.route.tier_bytes(Tier::Gpu),
            ram_bytes: self.route.tier_bytes(Tier::Ram),
            ssd_bytes: self.route.tier_bytes(Tier::Ssd),
            total_bytes,
            reject_threshold_bytes: plan.reject_threshold_bytes,
        })
    }

    /// Cross one segment boundary. Cancellation is checked first: a requested
    /// cancel stops the run at this boundary, releases every allocation it
    /// holds and leaves the next segment unstarted. Otherwise the next
    /// segment's declared bytes are allocated on their tier; when live usage
    /// would exceed the tier budget after admission the run takes the declared
    /// spill fallback or rejects with a budget error naming the tier. `data` is
    /// the segment's resident bytes as read by the caller; it is inspected only
    /// at a boundary that executes a segment.
    pub fn advance(
        &mut self,
        ledger: &mut TierLedger,
        sink: &mut dyn SpillSink,
        data: &[u8],
    ) -> Result<Boundary, BudgetError> {
        if let Some(reason) = &self.stop {
            return Ok(Boundary::Stopped {
                reason: reason.clone(),
                next: self.next_id(),
            });
        }
        if self.cursor >= self.route.segments().len() {
            self.stop = Some(StopReason::Complete);
            return Ok(Boundary::Stopped {
                reason: StopReason::Complete,
                next: None,
            });
        }
        if self.cancel.is_requested() {
            self.release_all(ledger, sink);
            self.stop = Some(StopReason::Cancelled);
            return Ok(Boundary::Stopped {
                reason: StopReason::Cancelled,
                next: self.next_id(),
            });
        }
        let item = self.route.segments()[self.cursor].clone();
        if data.len() as u64 != item.bytes {
            let error = BudgetError::LengthMismatch {
                segment: item.id.clone(),
                declared_bytes: item.bytes,
                actual_bytes: data.len() as u64,
            };
            self.fail(ledger, sink, error.clone());
            return Err(error);
        }
        if let Err(error) = self.ensure_capacity(ledger, sink, item.tier, item.bytes) {
            self.fail(ledger, sink, error.clone());
            return Err(error);
        }
        if let Err(error) = ledger.reserve(item.tier, item.bytes) {
            self.fail(ledger, sink, error.clone());
            return Err(error);
        }
        self.states[self.cursor].resident = Some(data.to_vec());
        self.states[self.cursor].executed = true;
        self.completed.push(item.id.clone());
        self.completed_bytes += item.bytes;
        self.cursor += 1;
        Ok(Boundary::Advanced {
            segment: item.id,
            tier: item.tier,
            bytes: item.bytes,
        })
    }

    /// Move one spilled segment's bytes back from the spill tier to its home
    /// tier. The transfer is counted as re-read bytes on this run; the spill
    /// entry is consumed. The entry's recorded length is reconciled against the
    /// declared segment before the transfer, and a failed home-tier reservation
    /// or sink failure also leaves the entry in place and counts nothing.
    pub fn reread(
        &mut self,
        ledger: &mut TierLedger,
        sink: &mut dyn SpillSink,
        segment: &str,
    ) -> Result<&[u8], BudgetError> {
        let Some(index) = self
            .route
            .segments()
            .iter()
            .position(|item| item.id == segment)
        else {
            return Err(BudgetError::InvalidDeclaration {
                subject: segment.to_owned(),
                reason: "no such segment in the route",
            });
        };
        if !self.states[index].spilled {
            return Err(BudgetError::NotSpilled {
                segment: segment.to_owned(),
            });
        }
        let item = self.route.segments()[index].clone();
        if !ledger.can_reserve(item.tier, item.bytes) {
            return Err(BudgetError::BudgetExhausted {
                tier: item.tier,
                requested_bytes: item.bytes,
                live_bytes: ledger.used(item.tier),
                budget_bytes: ledger.budget(item.tier),
            });
        }
        let Some(spilled_len) = sink.spilled_len(&item.id) else {
            return Err(BudgetError::NotSpilled {
                segment: segment.to_owned(),
            });
        };
        if spilled_len != item.bytes {
            return Err(BudgetError::SpillIo {
                segment: item.id.clone(),
                detail: "spill entry length disagrees with the declared segment".to_owned(),
            });
        }
        let spill_tier = match self.states[index].spill_tier {
            Some(spill_tier) => spill_tier,
            None => item.tier,
        };
        let data = sink
            .reread(&item.id)
            .map_err(|error| BudgetError::SpillIo {
                segment: item.id.clone(),
                detail: error.to_string(),
            })?;
        ledger.reserve(item.tier, item.bytes)?;
        ledger.release(spill_tier, item.bytes);
        self.spill_stats.reread_bytes += item.bytes;
        self.spill_stats.reread_events += 1;
        self.states[index].spilled = false;
        self.states[index].spill_tier = None;
        self.states[index].resident = Some(data);
        self.states[index]
            .resident
            .as_deref()
            .ok_or(BudgetError::NotSpilled {
                segment: segment.to_owned(),
            })
    }

    /// Release every allocation this run holds: resident buffers are dropped
    /// and spilled entries are discarded from the spill tier, and the ledger
    /// charges are released. Counter history is kept, so the report still
    /// names the completed and spilled bytes after teardown.
    pub fn release_all(&mut self, ledger: &mut TierLedger, sink: &mut dyn SpillSink) {
        let Self {
            route,
            states,
            released_bytes,
            ..
        } = self;
        for (index, state) in states.iter_mut().enumerate() {
            let item = &route.segments()[index];
            if state.resident.take().is_some() {
                ledger.release(item.tier, item.bytes);
                *released_bytes += item.bytes;
            }
            if state.spilled {
                state.spilled = false;
                if let Some(spill_tier) = state.spill_tier.take() {
                    let _ = sink.discard(&item.id);
                    ledger.release(spill_tier, item.bytes);
                    *released_bytes += item.bytes;
                }
            }
        }
    }

    /// The visible result of the run so far.
    pub fn report(&self) -> RouteRunReport {
        let segments = self
            .route
            .segments()
            .iter()
            .zip(&self.states)
            .map(|(item, state)| SegmentRecord {
                id: item.id.clone(),
                tier: item.tier,
                precision: item.precision.clone(),
                layout: item.layout.clone(),
                bytes: item.bytes,
                outcome: if !state.executed {
                    SegmentOutcome::NotStarted
                } else {
                    SegmentOutcome::Executed {
                        spilled: state.spilled,
                    }
                },
            })
            .collect();
        let live_bytes = self
            .states
            .iter()
            .enumerate()
            .map(|(index, state)| {
                if state.resident.is_some() || state.spilled {
                    self.route.segments()[index].bytes
                } else {
                    0
                }
            })
            .sum();
        RouteRunReport {
            run_id: self.route.id().to_owned(),
            context_tokens: self.route.context_tokens(),
            stop: self.stop.clone(),
            completed_segments: self.completed.clone(),
            completed_bytes: self.completed_bytes,
            spilled_bytes: self.spill_stats.spilled_bytes,
            reread_bytes: self.spill_stats.reread_bytes,
            released_bytes: self.released_bytes,
            live_bytes,
            decisions: self.decisions.clone(),
            segments,
        }
    }

    /// The segment that would run at the next boundary, when one remains.
    fn next_id(&self) -> Option<String> {
        self.route
            .segments()
            .get(self.cursor)
            .map(|segment| segment.id.clone())
    }

    /// Record a refusal: release every allocation, keep the decision visible in
    /// the result, and stop the run.
    fn fail(&mut self, ledger: &mut TierLedger, sink: &mut dyn SpillSink, error: BudgetError) {
        self.release_all(ledger, sink);
        self.decisions.push(BudgetDecision::Reject(error.clone()));
        self.stop = Some(StopReason::Rejected(error));
    }

    /// Make room on `tier` for `needed` bytes. When live usage would exceed the
    /// budget after admission, spill this run's oldest resident segments on
    /// `tier` through the declared policy until the request fits, or refuse
    /// with a budget error naming the tier.
    fn ensure_capacity(
        &mut self,
        ledger: &mut TierLedger,
        sink: &mut dyn SpillSink,
        tier: Tier,
        needed: u64,
    ) -> Result<(), BudgetError> {
        if ledger.can_reserve(tier, needed) {
            return Ok(());
        }
        let policy = match self.policy {
            Some(policy) => policy,
            None => {
                return Err(BudgetError::BudgetExhausted {
                    tier,
                    requested_bytes: needed,
                    live_bytes: ledger.used(tier),
                    budget_bytes: ledger.budget(tier),
                });
            }
        };
        while !ledger.can_reserve(tier, needed) {
            let Some(victim_index) = self.spillable_victim(ledger, tier, policy) else {
                let any_resident = self.states.iter().enumerate().any(|(index, state)| {
                    state.executed
                        && state.resident.is_some()
                        && self.route.segments()[index].tier == tier
                });
                return if any_resident {
                    Err(BudgetError::SpillUnavailable {
                        tier,
                        spill_tier: policy.spill_tier,
                        needed_bytes: needed,
                        spill_headroom_bytes: self.spill_headroom(ledger, tier, policy),
                    })
                } else {
                    Err(BudgetError::BudgetExhausted {
                        tier,
                        requested_bytes: needed,
                        live_bytes: ledger.used(tier),
                        budget_bytes: ledger.budget(tier),
                    })
                };
            };
            let item = self.route.segments()[victim_index].clone();
            let Some(data) = self.states[victim_index].resident.take() else {
                return Err(BudgetError::BudgetExhausted {
                    tier,
                    requested_bytes: needed,
                    live_bytes: ledger.used(tier),
                    budget_bytes: ledger.budget(tier),
                });
            };
            // The spill tier room was checked before the transfer; reserve it
            // first so a failed write leaves the home allocation untouched.
            if let Err(error) = ledger.reserve(policy.spill_tier, item.bytes) {
                self.states[victim_index].resident = Some(data);
                return Err(error);
            }
            match sink.spill(&item.id, item.bytes, &data) {
                Ok(written) => {
                    ledger.release(tier, item.bytes);
                    self.states[victim_index].spilled = true;
                    self.states[victim_index].spill_tier = Some(policy.spill_tier);
                    self.spill_stats.spilled_bytes += written;
                    self.spill_stats.spill_events += 1;
                    self.decisions
                        .push(BudgetDecision::Fallback(FallbackAction::Spill {
                            segment: item.id.clone(),
                            from: tier,
                            to: policy.spill_tier,
                            bytes: written,
                        }));
                }
                Err(error) => {
                    ledger.release(policy.spill_tier, item.bytes);
                    self.states[victim_index].resident = Some(data);
                    return Err(BudgetError::SpillIo {
                        segment: item.id.clone(),
                        detail: error.to_string(),
                    });
                }
            }
        }
        Ok(())
    }

    /// The oldest segment this run can still spill onto the policy's tier: a
    /// resident segment on `tier` whose bytes fit the declared spill ceiling
    /// and the spill tier's remaining budget.
    fn spillable_victim(
        &self,
        ledger: &TierLedger,
        tier: Tier,
        policy: SpillPolicy,
    ) -> Option<usize> {
        (0..self.states.len()).find(|&index| {
            let state = &self.states[index];
            let item = &self.route.segments()[index];
            let within_ceiling =
                self.spill_stats.spilled_bytes.saturating_add(item.bytes) <= policy.max_spill_bytes;
            state.executed
                && state.resident.is_some()
                && item.tier == tier
                && policy.spill_tier != tier
                && within_ceiling
                && ledger.can_reserve(policy.spill_tier, item.bytes)
        })
    }

    /// How many more bytes the declared policy could still spill from `tier`.
    fn spill_headroom(&self, ledger: &TierLedger, tier: Tier, policy: SpillPolicy) -> u64 {
        if policy.spill_tier == tier {
            return 0;
        }
        let ceiling_room = policy
            .max_spill_bytes
            .saturating_sub(self.spill_stats.spilled_bytes);
        ceiling_room.min(ledger.available(policy.spill_tier))
    }
}
