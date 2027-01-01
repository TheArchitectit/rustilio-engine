// spec: product-release-05
//! Observed quality, structured tool-call, and fail-closed error gates
//! (TK-0083 / TK-0084). Tokens and logits are compared against an independent
//! oracle at context floor and ceiling with real EOS; templates/headers never
//! count as tool compliance; error paths never silently substitute CPU.

use crate::daily_acceptance::{GateOutcome, NotRunRecord};
use crate::{Stop, check_parity};
use std::collections::BTreeMap;

/// Context position exercised by a fixed-prompt quality case.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContextBand {
    Floor,
    Ceiling,
}

/// One fixed-prompt, fixed-seed oracle comparison case (TK-0083).
#[derive(Clone, Debug, PartialEq)]
pub struct QualityCase {
    pub prompt_id: String,
    pub seed: u64,
    pub band: ContextBand,
    pub context_tokens: u32,
    pub observed: bool,
    pub stop: Stop,
    pub oracle_tokens: Vec<u32>,
    pub actual_tokens: Vec<u32>,
    pub oracle_logits: Vec<f32>,
    pub actual_logits: Vec<f32>,
    pub atol: f32,
    pub rtol: f32,
}

/// Observed structured tool-call parse, argument fidelity, and stop token (TK-0084).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolCallCase {
    pub observed: bool,
    pub template_or_header_only: bool,
    pub expected_tool: String,
    pub observed_tool: String,
    pub expected_args: BTreeMap<String, String>,
    pub observed_args: BTreeMap<String, String>,
    pub stop_token_observed: bool,
}

/// Required negative / error-boundary categories (TK-0084).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorCaseKind {
    MalformedInput,
    ContextOverflow,
    MissingSidecar,
    BackendFailure,
}

impl ErrorCaseKind {
    pub const REQUIRED: [Self; 4] = [
        Self::MalformedInput,
        Self::ContextOverflow,
        Self::MissingSidecar,
        Self::BackendFailure,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::MalformedInput => "malformed_input",
            Self::ContextOverflow => "context_overflow",
            Self::MissingSidecar => "missing_sidecar",
            Self::BackendFailure => "backend_failure",
        }
    }
}

/// Observed error-boundary case proving fail-closed behavior with zero CPU fallback.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ErrorCase {
    pub kind: ErrorCaseKind,
    pub observed: bool,
    pub failed_closed: bool,
    pub substituted_cpu: bool,
}

/// Combined quality, tool, and error gate suite for `product-release-05`.
#[derive(Clone, Debug, PartialEq)]
pub struct QualityToolErrorSuite {
    pub cell: String,
    pub owner: String,
    pub expiry: String,
    pub quality_cases: Vec<QualityCase>,
    pub tool_case: Option<ToolCallCase>,
    pub error_cases: Vec<ErrorCase>,
}

fn not_run(suite: &QualityToolErrorSuite, blocker: impl Into<String>) -> GateOutcome {
    GateOutcome::NotRun(NotRunRecord {
        cell: suite.cell.clone(),
        blocker: blocker.into(),
        owner: suite.owner.clone(),
        expiry: suite.expiry.clone(),
    })
}

/// Evaluate `product-release-05`: requires observed Floor and Ceiling quality
/// cases matching independent oracle tokens & logits within tolerance with real
/// `Stop::Eos`, an observed structured tool call (never template/header-only),
/// and all four error cases failing closed without CPU substitution.
pub fn evaluate_quality_tool_error(suite: &QualityToolErrorSuite) -> GateOutcome {
    let mut saw_floor = false;
    let mut saw_ceiling = false;

    for case in &suite.quality_cases {
        if !case.observed {
            return not_run(
                suite,
                format!("quality case {} was not observed", case.prompt_id),
            );
        }
        match case.band {
            ContextBand::Floor => saw_floor = true,
            ContextBand::Ceiling => saw_ceiling = true,
        }
        if case.stop != Stop::Eos {
            return GateOutcome::Fail {
                reason: format!(
                    "quality case {} stopped with {:?}, not real EOS",
                    case.prompt_id, case.stop
                ),
            };
        }
        if case.oracle_tokens.is_empty() || case.oracle_tokens != case.actual_tokens {
            return GateOutcome::Fail {
                reason: format!(
                    "quality case {} token sequence disagrees with independent oracle",
                    case.prompt_id
                ),
            };
        }
        if let Err(err) = check_parity(
            &case.oracle_logits,
            &case.actual_logits,
            case.atol,
            case.rtol,
        ) {
            return GateOutcome::Fail {
                reason: format!(
                    "quality case {} logits outside declared tolerance: {err}",
                    case.prompt_id
                ),
            };
        }
    }

    if !saw_floor || !saw_ceiling {
        return not_run(
            suite,
            "quality gate requires observed cases at both declared context floor and ceiling",
        );
    }

    let Some(tool) = &suite.tool_case else {
        return not_run(suite, "structured tool-call case is absent");
    };
    if !tool.observed {
        return not_run(suite, "structured tool-call case was not observed");
    }
    if tool.template_or_header_only {
        return GateOutcome::Fail {
            reason: "template or header metadata cannot count as tool compliance".to_owned(),
        };
    }
    if tool.expected_tool != tool.observed_tool || tool.expected_args != tool.observed_args {
        return GateOutcome::Fail {
            reason: "structured tool call parse or argument fidelity mismatch".to_owned(),
        };
    }
    if !tool.stop_token_observed {
        return GateOutcome::Fail {
            reason: "structured tool call did not observe its stop token".to_owned(),
        };
    }

    for kind in ErrorCaseKind::REQUIRED {
        let Some(err_case) = suite.error_cases.iter().find(|c| c.kind == kind) else {
            return not_run(suite, format!("error case {} is absent", kind.label()));
        };
        if !err_case.observed {
            return not_run(
                suite,
                format!("error case {} was skipped/unobserved", kind.label()),
            );
        }
        if err_case.substituted_cpu {
            return GateOutcome::Fail {
                reason: format!(
                    "error case {} silently substituted CPU (forbidden by D-LI-06)",
                    kind.label()
                ),
            };
        }
        if !err_case.failed_closed {
            return GateOutcome::Fail {
                reason: format!("error case {} did not fail closed", kind.label()),
            };
        }
    }

    GateOutcome::Pass
}
