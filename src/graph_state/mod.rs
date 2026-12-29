//! Graph ownership, operator matching and admission.
//!
//! The split this module enforces: `PreparedGraph` is immutable model state
//! (weights, matched operator bindings, admitted sizes); `Session` owns every
//! mutable byte a request can touch and borrows the graph immutably. A tensor
//! is matched to a declared operator before any weight byte is read, and the
//! P3.2a closure refuses an over-budget or unknown-term load before the first
//! read. The family the plan names is opened there too, from the tensor facts
//! alone; its executor is the only code that turns tokens into logits.

pub mod admission;
pub mod capability;
mod dispatch;
pub mod executors;
pub mod family;
mod graph;
pub mod occupancy;
mod occupancy_types;
mod session;

use std::fmt;

pub use admission::{AdmissionError, Budget, Demand, Occupancy, Term, Tier, close};
pub use capability::{
    BackendKind, Kernel, MatchError, OperatorCapability, ShapeConstraint, TensorRequirement,
    match_tensor,
};
pub use family::{
    FamilyError, FamilyExecutor, FamilyFactory, FamilyId, FamilyTerms, RequestState, StepLengths,
    open_family,
};
pub use graph::{GraphPlan, PreparedGraph, StatePlan, TensorSource, prepare};
pub use occupancy::{
    AllocationKind, AmbiguityFlag, BackingEntry, BackingInventory, CounterReading, LiveAllocation,
    ObservationPoint, OccupancyError, PhysicalPool, PoolAccounting, SharingState,
    StepScheduleTracker, TierCounterInputs, TierSnapshot, account_pool,
    check_shared_pool_admission,
};
pub use session::Session;

/// A graph-state failure. Every variant names what was refused.
#[derive(Debug)]
pub enum GraphError {
    /// The declared plan is unusable (missing operator set, primary tensor).
    Plan(String),
    /// A tensor has no covering operator declaration.
    Match(MatchError),
    /// Admission refused the plan before allocation.
    Admission(AdmissionError),
    /// The plan's family does not take the graph.
    Family(FamilyError),
    /// A matched tensor body could not be read.
    Read { tensor: String, detail: String },
    /// The session is unusable after an error or an over-granted request.
    Session(String),
    /// A kernel refused to execute for this backend.
    Backend(String),
}

impl fmt::Display for GraphError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Plan(detail) => write!(out, "graph plan: {detail}"),
            Self::Match(error) => write!(out, "{error}"),
            Self::Admission(error) => write!(out, "{error}"),
            Self::Family(error) => write!(out, "{error}"),
            Self::Read { tensor, detail } => {
                write!(out, "tensor {tensor}: weight body read failed: {detail}")
            }
            Self::Session(detail) => write!(out, "{detail}"),
            Self::Backend(detail) => write!(out, "{detail}"),
        }
    }
}

impl std::error::Error for GraphError {}

impl From<MatchError> for GraphError {
    fn from(error: MatchError) -> Self {
        Self::Match(error)
    }
}

impl From<AdmissionError> for GraphError {
    fn from(error: AdmissionError) -> Self {
        Self::Admission(error)
    }
}

impl From<crate::Error> for GraphError {
    fn from(error: crate::Error) -> Self {
        Self::Backend(error.to_string())
    }
}

/// Result type for the graph-state module.
pub type GraphResult<T> = std::result::Result<T, GraphError>;
