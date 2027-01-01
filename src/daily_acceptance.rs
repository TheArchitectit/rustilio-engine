// spec: product-release-04, product-release-05, product-release-06
//! Daily-use acceptance gate engine (P6.1b / SL-0018 / PT-0019).
//!
//! Combines candidate completeness & GPU P5.2 primary gating
//! (`product-release-04`), observed quality/tool/error gates against an
//! independent oracle (`product-release-05`), and predeclared sustained
//! performance + measured-counter per-tier envelope admission
//! (`product-release-06`). Emits `PASS` only if every gate passes; otherwise
//! records `FAIL` or `NOT_RUN` with cell, blocker, owner, and expiry.

pub mod candidate;
pub mod performance;
pub mod quality;

use crate::graph_state::admission::AdmissionError;
use std::fmt;

pub use candidate::{
    CandidateCompleteness, GpuP5Evidence, PhaseMeasurement, evaluate_candidate_gate,
};
pub use performance::{
    EnvelopeCheck, SampleSource, SustainedMethod, SustainedReport, SustainedRun, SustainedSample,
    ThermalState, TierCounterEnvelope, check_envelope_before_allocation,
    evaluate_sustained_performance,
};
pub use quality::{
    ContextBand, ErrorCase, ErrorCaseKind, QualityCase, QualityToolErrorSuite, ToolCallCase,
    evaluate_quality_tool_error,
};

/// Tri-state release gate status (`PASS`, `FAIL`, `NOT_RUN`). No `SKIP` and no
/// `BLOCKED` gate value; workflow `BLOCKED` maps explicitly to `NOT_RUN`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GateState {
    Pass,
    Fail,
    NotRun,
}

impl GateState {
    pub fn from_workflow_status(status: &str) -> Result<Self, AcceptanceError> {
        match status.trim().to_ascii_uppercase().as_str() {
            "PASS" => Ok(Self::Pass),
            "FAIL" => Ok(Self::Fail),
            "NOT_RUN" | "BLOCKED" => Ok(Self::NotRun),
            other => Err(AcceptanceError::InvalidInput {
                detail: format!("unknown workflow status {other}"),
            }),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Pass => "PASS",
            Self::Fail => "FAIL",
            Self::NotRun => "NOT_RUN",
        }
    }
}

/// Mandatory metadata carried by every `NOT_RUN` gate outcome.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotRunRecord {
    pub cell: String,
    pub blocker: String,
    pub owner: String,
    pub expiry: String,
}

impl NotRunRecord {
    pub fn new(
        cell: impl Into<String>,
        blocker: impl Into<String>,
        owner: impl Into<String>,
        expiry: impl Into<String>,
    ) -> Result<Self, AcceptanceError> {
        let rec = Self {
            cell: cell.into(),
            blocker: blocker.into(),
            owner: owner.into(),
            expiry: expiry.into(),
        };
        if rec.cell.trim().is_empty()
            || rec.blocker.trim().is_empty()
            || rec.owner.trim().is_empty()
            || rec.expiry.trim().is_empty()
        {
            return Err(AcceptanceError::InvalidInput {
                detail: "NOT_RUN record requires non-empty cell, blocker, owner, and expiry"
                    .to_owned(),
            });
        }
        Ok(rec)
    }
}

/// Outcome of a single acceptance sub-gate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GateOutcome {
    Pass,
    Fail { reason: String },
    NotRun(NotRunRecord),
}

impl GateOutcome {
    pub fn state(&self) -> GateState {
        match self {
            Self::Pass => GateState::Pass,
            Self::Fail { .. } => GateState::Fail,
            Self::NotRun(_) => GateState::NotRun,
        }
    }
}

/// Typed errors raised by acceptance evaluators on invalid or forbidden inputs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AcceptanceError {
    InvalidInput { detail: String },
    CpuProductFallbackForbidden { context: &'static str },
    NonComparativeRun { reason: &'static str },
    RequestedMaxUsedAsDecodeCount,
    EnvelopeRejectedBeforeAllocation { error: AdmissionError },
}

impl fmt::Display for AcceptanceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidInput { detail } => write!(f, "invalid acceptance input: {detail}"),
            Self::CpuProductFallbackForbidden { context } => {
                write!(
                    f,
                    "CPU product backend/serving/fallback forbidden by D-LI-06 ({context})"
                )
            }
            Self::NonComparativeRun { reason } => {
                write!(f, "performance run is non-comparative: {reason}")
            }
            Self::RequestedMaxUsedAsDecodeCount => {
                write!(
                    f,
                    "requested max_tokens must not be used as the decoded-token count"
                )
            }
            Self::EnvelopeRejectedBeforeAllocation { error } => {
                write!(f, "envelope rejected before allocation: {error}")
            }
        }
    }
}

impl std::error::Error for AcceptanceError {}

/// Conjunction verdict across all P6.1b daily-use acceptance gates.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DailyAcceptanceVerdict {
    pub state: GateState,
    pub failures: Vec<String>,
    pub not_run: Vec<NotRunRecord>,
}

/// Evaluate the daily-use acceptance conjunction. Emits `PASS` ONLY if every
/// sub-gate passes; any `FAIL` yields `FAIL`; any missing/unobserved cell
/// yields `NOT_RUN` with all named records (never daily-usable or released).
pub fn evaluate_daily_acceptance(outcomes: &[GateOutcome]) -> DailyAcceptanceVerdict {
    let mut failures = Vec::new();
    let mut not_run = Vec::new();
    for outcome in outcomes {
        match outcome {
            GateOutcome::Pass => {}
            GateOutcome::Fail { reason } => failures.push(reason.clone()),
            GateOutcome::NotRun(rec) => not_run.push(rec.clone()),
        }
    }
    let state = if !failures.is_empty() {
        GateState::Fail
    } else if !not_run.is_empty() || outcomes.is_empty() {
        GateState::NotRun
    } else {
        GateState::Pass
    };
    DailyAcceptanceVerdict {
        state,
        failures,
        not_run,
    }
}
