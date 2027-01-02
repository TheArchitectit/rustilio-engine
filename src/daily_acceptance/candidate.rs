// spec: product-release-04
//! Candidate completeness, P0-P4 measurement presence, and mandatory same-cell
//! GPU P5.2 primary gate (D-LI-06: GPU-only product inference on open GGUF).

use crate::artifact::{Coverage, DigestState, FileIdentity};
use crate::daily_acceptance::{GateOutcome, NotRunRecord};

/// Measured P0-P4 phase evidence record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PhaseMeasurement {
    pub phase: &'static str,
    pub measured: bool,
    pub evidence_path: String,
}

/// Mandatory same-cell GPU P5 / P5.2 primary evidence record (D-LI-06).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GpuP5Evidence {
    pub cell: String,
    pub device_id: String,
    pub driver_lane: String,
    pub same_cell_p5_2_primary_measured: bool,
    pub cpu_product_fallback: bool,
    pub open_gguf: bool,
}

/// Full candidate completeness and prerequisite input for `product-release-04`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CandidateCompleteness {
    pub candidate_id: String,
    pub identity: FileIdentity,
    pub complete_header_coverage: bool,
    pub declared_header_context: u32,
    pub measured_usable_context: Option<u32>,
    pub fit_measured: bool,
    pub sidecar_pairing_proven: bool,
    pub p0_to_p4: Vec<PhaseMeasurement>,
    pub gpu_p5: Option<GpuP5Evidence>,
    pub owner: String,
    pub expiry: String,
}

fn not_run(cell: &str, blocker: impl Into<String>, owner: &str, expiry: &str) -> GateOutcome {
    GateOutcome::NotRun(NotRunRecord {
        cell: cell.to_owned(),
        blocker: blocker.into(),
        owner: owner.to_owned(),
        expiry: expiry.to_owned(),
    })
}

/// Gate `product-release-04`: requires complete owned identity (dev/ino/len/
/// whole-file SHA-256/complete header coverage), measured usable context and
/// fit (header metadata alone never satisfies them), actual P0-P4 measurements,
/// and measured same-cell GPU P5.2 primary evidence with no CPU fallback.
pub fn evaluate_candidate_gate(input: &CandidateCompleteness) -> GateOutcome {
    let cell = input
        .gpu_p5
        .as_ref()
        .map(|g| g.cell.as_str())
        .unwrap_or("unassigned-gpu-cell");

    if input.candidate_id.trim().is_empty() || input.identity.len == 0 {
        return not_run(
            cell,
            "missing owned candidate id or byte length",
            &input.owner,
            &input.expiry,
        );
    }
    if matches!(input.identity.digest, DigestState::NotMeasured) {
        return not_run(
            cell,
            "whole-file SHA-256 digest is absent (header-only identity insufficient)",
            &input.owner,
            &input.expiry,
        );
    }
    if input.identity.coverage != Coverage::WholeFile || !input.complete_header_coverage {
        return not_run(
            cell,
            "complete header and whole-file coverage are required",
            &input.owner,
            &input.expiry,
        );
    }
    if !input.sidecar_pairing_proven {
        return not_run(
            cell,
            "sidecar pairing is unproven (header metadata alone cannot prove pairing)",
            &input.owner,
            &input.expiry,
        );
    }
    if !input.fit_measured {
        return not_run(
            cell,
            "envelope fit is unmeasured (header metadata alone cannot prove fit)",
            &input.owner,
            &input.expiry,
        );
    }
    if input.measured_usable_context.is_none() || input.declared_header_context == 0 {
        return not_run(
            cell,
            "usable context is unmeasured (declared header context is not usable-context proof)",
            &input.owner,
            &input.expiry,
        );
    }

    for required in ["P0", "P1", "P2", "P3", "P4"] {
        let present = input
            .p0_to_p4
            .iter()
            .any(|m| m.phase == required && m.measured && !m.evidence_path.trim().is_empty());
        if !present {
            return not_run(
                cell,
                format!("missing actual measured {required} evidence"),
                &input.owner,
                &input.expiry,
            );
        }
    }

    let Some(gpu) = &input.gpu_p5 else {
        return not_run(
            cell,
            "GPU P5 / same-cell P5.2 primary path absent (D-LI-06 forbids CPU release)",
            &input.owner,
            &input.expiry,
        );
    };
    if gpu.cpu_product_fallback {
        return GateOutcome::Fail {
            reason: "D-LI-06 violation: CPU product backend, serving, or fallback is forbidden"
                .to_owned(),
        };
    }
    if !gpu.open_gguf {
        return GateOutcome::Fail {
            reason: "product inference requires open GGUF candidate".to_owned(),
        };
    }
    if !gpu.same_cell_p5_2_primary_measured
        || gpu.device_id.trim().is_empty()
        || gpu.driver_lane.trim().is_empty()
    {
        return not_run(
            &gpu.cell,
            "same-cell P5.2 primary GPU qualification result is absent",
            &input.owner,
            &input.expiry,
        );
    }

    GateOutcome::Pass
}
