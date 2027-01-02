// spec: product-release-04, product-release-05, product-release-06
//! Integration tests for PT-0019 (SL-0018 / P6.1b — Daily-use acceptance):
//! candidate completeness & GPU P5.2 primary gate (`product-release-04`),
//! observed quality/tool/error gates (`product-release-05`), and predeclared
//! sustained performance + pre-allocation counter envelope (`product-release-06`).

#![cfg(unix)]

use rustilio_engine::Stop;
use rustilio_engine::artifact::{Coverage, DigestState, FileIdentity, Timestamp};
use rustilio_engine::daily_acceptance::{
    AcceptanceError, CandidateCompleteness, ContextBand, ErrorCase, ErrorCaseKind, GateOutcome,
    GateState, GpuP5Evidence, PhaseMeasurement, QualityCase, QualityToolErrorSuite, SampleSource,
    SustainedMethod, SustainedRun, SustainedSample, ThermalState, TierCounterEnvelope,
    ToolCallCase, check_envelope_before_allocation, evaluate_candidate_gate,
    evaluate_daily_acceptance, evaluate_quality_tool_error, evaluate_sustained_performance,
};
use rustilio_engine::graph_state::admission::{AdmissionError, Budget, Tier};
use std::collections::BTreeMap;

fn complete_identity(measured: bool) -> FileIdentity {
    let ts = Timestamp {
        seconds: 1_798_761_600,
        nanos: 0,
    };
    FileIdentity {
        dev: 7,
        ino: 123_456,
        len: 38_576_714_016,
        mtime: ts,
        ctime: ts,
        digest: if measured {
            DigestState::WholeFile([0xcd; 32])
        } else {
            DigestState::NotMeasured
        },
        coverage: if measured {
            Coverage::WholeFile
        } else {
            Coverage::SparseHeader
        },
    }
}

fn measured_p0_p4() -> Vec<PhaseMeasurement> {
    ["P0", "P1", "P2", "P3", "P4"]
        .into_iter()
        .map(|phase| PhaseMeasurement {
            phase,
            measured: true,
            evidence_path: format!("openspec/evidence/{phase}.md"),
        })
        .collect()
}

fn valid_candidate() -> CandidateCompleteness {
    CandidateCompleteness {
        candidate_id: "qwen4-35b-a3b".into(),
        identity: complete_identity(true),
        complete_header_coverage: true,
        declared_header_context: 262_144,
        measured_usable_context: Some(32_768),
        fit_measured: true,
        sidecar_pairing_proven: true,
        p0_to_p4: measured_p0_p4(),
        gpu_p5: Some(GpuP5Evidence {
            cell: "declared-gpu-cell".into(),
            device_id: "gpu-0".into(),
            driver_lane: "stock+nvdriver".into(),
            same_cell_p5_2_primary_measured: true,
            cpu_product_fallback: false,
            open_gguf: true,
        }),
        owner: "qa-engineer".into(),
        expiry: "2027-02-01".into(),
    }
}

fn valid_quality_suite() -> QualityToolErrorSuite {
    let mut args = BTreeMap::new();
    args.insert("city".into(), "Boston".into());
    QualityToolErrorSuite {
        cell: "declared-gpu-cell".into(),
        owner: "qa-engineer".into(),
        expiry: "2027-02-01".into(),
        quality_cases: vec![
            QualityCase {
                prompt_id: "floor-p1".into(),
                seed: 42,
                band: ContextBand::Floor,
                context_tokens: 2048,
                observed: true,
                stop: Stop::Eos,
                oracle_tokens: vec![10, 20, 30],
                actual_tokens: vec![10, 20, 30],
                oracle_logits: vec![1.0, 2.0, -0.5],
                actual_logits: vec![1.0001, 2.0, -0.5001],
                atol: 1e-3,
                rtol: 1e-3,
            },
            QualityCase {
                prompt_id: "ceil-p1".into(),
                seed: 42,
                band: ContextBand::Ceiling,
                context_tokens: 32_768,
                observed: true,
                stop: Stop::Eos,
                oracle_tokens: vec![7, 8, 9],
                actual_tokens: vec![7, 8, 9],
                oracle_logits: vec![0.25, -1.5, 3.0],
                actual_logits: vec![0.25, -1.5002, 3.0],
                atol: 1e-3,
                rtol: 1e-3,
            },
        ],
        tool_case: Some(ToolCallCase {
            observed: true,
            template_or_header_only: false,
            expected_tool: "get_weather".into(),
            observed_tool: "get_weather".into(),
            expected_args: args.clone(),
            observed_args: args,
            stop_token_observed: true,
        }),
        error_cases: ErrorCaseKind::REQUIRED
            .into_iter()
            .map(|kind| ErrorCase {
                kind,
                observed: true,
                failed_closed: true,
                substituted_cpu: false,
            })
            .collect(),
    }
}

fn valid_method() -> SustainedMethod {
    SustainedMethod {
        declared_before_run: true,
        declared_context_tokens: 32_768,
        thermal_state: ThermalState::Warm,
        percentiles: vec![50, 95, 99],
        min_prefill_tok_s: 100.0,
        max_ttft_ms: 500.0,
        min_decode_tok_s: 20.0,
    }
}

fn valid_run() -> SustainedRun {
    SustainedRun {
        cell: "declared-gpu-cell".into(),
        candidate_sha256: "cd".repeat(32),
        declared_context_tokens: 32_768,
        source: SampleSource::MeasuredSustainedRun,
        samples: vec![
            SustainedSample {
                prefill_tokens: 1000,
                prefill_ms: 4000.0,
                ttft_ms: 250.0,
                requested_max_tokens: 512,
                actual_predicted_tokens: 120,
                decode_ms: 4000.0,
                used_requested_max_as_decode_count: false,
            },
            SustainedSample {
                prefill_tokens: 1000,
                prefill_ms: 5000.0,
                ttft_ms: 300.0,
                requested_max_tokens: 512,
                actual_predicted_tokens: 100,
                decode_ms: 4000.0,
                used_requested_max_as_decode_count: false,
            },
            SustainedSample {
                prefill_tokens: 1000,
                prefill_ms: 4500.0,
                ttft_ms: 280.0,
                requested_max_tokens: 512,
                actual_predicted_tokens: 110,
                decode_ms: 4000.0,
                used_requested_max_as_decode_count: false,
            },
        ],
    }
}

#[test]
fn candidate_completeness_and_gpu_p5_2_gate_enforces_not_run_and_d_li_06() {
    assert_eq!(
        GateState::from_workflow_status("BLOCKED").expect("map"),
        GateState::NotRun
    );
    let ok = valid_candidate();
    assert_eq!(evaluate_candidate_gate(&ok), GateOutcome::Pass);

    // Header-only (unmeasured digest / sparse coverage) records NOT_RUN with owner/expiry.
    let mut header_only = ok.clone();
    header_only.identity = complete_identity(false);
    assert!(matches!(
        evaluate_candidate_gate(&header_only),
        GateOutcome::NotRun(ref r) if r.owner == "qa-engineer" && r.expiry == "2027-02-01"
    ));

    // Missing usable-context measurement stays NOT_RUN even with declared header context.
    let mut no_ctx = ok.clone();
    no_ctx.measured_usable_context = None;
    assert_eq!(evaluate_candidate_gate(&no_ctx).state(), GateState::NotRun);

    // Missing P4 measurement stays NOT_RUN.
    let mut no_p4 = ok.clone();
    no_p4.p0_to_p4.pop();
    assert_eq!(evaluate_candidate_gate(&no_p4).state(), GateState::NotRun);

    // Absent GPU P5.2 primary path stays NOT_RUN; CPU fallback fails closed.
    let mut no_gpu = ok.clone();
    no_gpu.gpu_p5 = None;
    assert_eq!(evaluate_candidate_gate(&no_gpu).state(), GateState::NotRun);

    let mut cpu_fb = ok;
    cpu_fb.gpu_p5.as_mut().expect("gpu").cpu_product_fallback = true;
    assert_eq!(evaluate_candidate_gate(&cpu_fb).state(), GateState::Fail);
}

#[test]
fn quality_tool_and_error_gates_require_observed_oracle_eos_and_fail_closed() {
    let ok = valid_quality_suite();
    assert_eq!(evaluate_quality_tool_error(&ok), GateOutcome::Pass);

    // Token-cap stop instead of real EOS fails the quality gate.
    let mut cap_stop = ok.clone();
    cap_stop.quality_cases[0].stop = Stop::TokenLimit;
    assert_eq!(
        evaluate_quality_tool_error(&cap_stop).state(),
        GateState::Fail
    );

    // Logit drift beyond declared tolerance fails.
    let mut bad_logits = ok.clone();
    bad_logits.quality_cases[1].actual_logits[0] = 9.0;
    assert_eq!(
        evaluate_quality_tool_error(&bad_logits).state(),
        GateState::Fail
    );

    // Template/header-only tool claim is refused.
    let mut tmpl = ok.clone();
    tmpl.tool_case
        .as_mut()
        .expect("tool")
        .template_or_header_only = true;
    assert_eq!(evaluate_quality_tool_error(&tmpl).state(), GateState::Fail);

    // Missing stop token or arg mismatch fails tool gate.
    let mut no_stop = ok.clone();
    no_stop
        .tool_case
        .as_mut()
        .expect("tool")
        .stop_token_observed = false;
    assert_eq!(
        evaluate_quality_tool_error(&no_stop).state(),
        GateState::Fail
    );

    // Unobserved error case stays NOT_RUN; CPU substitution on backend failure fails closed.
    let mut skipped_err = ok.clone();
    skipped_err.error_cases[2].observed = false;
    assert_eq!(
        evaluate_quality_tool_error(&skipped_err).state(),
        GateState::NotRun
    );

    let mut cpu_sub = ok;
    cpu_sub.error_cases[3].substituted_cpu = true;
    assert_eq!(
        evaluate_quality_tool_error(&cpu_sub).state(),
        GateState::Fail
    );
}

#[test]
fn sustained_performance_uses_actual_decoded_tokens_and_rejects_non_comparative() {
    let method = valid_method();
    let run = valid_run();
    let report = evaluate_sustained_performance(&method, &run).expect("sustained pass");
    assert_eq!(report.sample_count, 3);
    assert_eq!(report.total_actual_predicted_tokens, 330);
    // p50 decode rate is 110 / 4.0s = 27.5 tok/s (NOT requested_max 512 / 4.0s = 128 tok/s).
    assert!((report.decode_tok_s_by_pct[&50] - 27.5).abs() < 1e-6);

    // Requested max_tokens used as decode count is rejected.
    let mut bad_count = run.clone();
    bad_count.samples[0].used_requested_max_as_decode_count = true;
    assert_eq!(
        evaluate_sustained_performance(&method, &bad_count),
        Err(AcceptanceError::RequestedMaxUsedAsDecodeCount)
    );

    // Non-comparative sources (projected, sparse, different config, single warm) stay open.
    for src in [
        SampleSource::ProjectedFromHeader,
        SampleSource::SparseCarrier,
        SampleSource::DifferentConfiguration,
        SampleSource::SingleWarmSample,
    ] {
        let mut r = run.clone();
        r.source = src;
        assert!(matches!(
            evaluate_sustained_performance(&method, &r),
            Err(AcceptanceError::NonComparativeRun { .. })
        ));
    }

    // Method not declared before run is rejected.
    let mut late = method;
    late.declared_before_run = false;
    assert!(matches!(
        evaluate_sustained_performance(&late, &run),
        Err(AcceptanceError::NonComparativeRun { .. })
    ));
}

#[test]
fn measured_counter_envelope_and_daily_verdict_fail_before_allocation_or_stay_not_run() {
    let budget = Budget {
        tier: Tier::Gpu,
        usable_bytes: 15_000_000_000,
        step_tokens: 32_768,
    };
    let ok_env = TierCounterEnvelope {
        budget,
        weights_counter_bytes: Some(10_000_000_000),
        kv_counter_bytes: Some(2_000_000_000),
        recurrent_counter_bytes: 256_000_000,
        scratch_counter_bytes: Some(512_000_000),
        read_ahead_counter_bytes: 64_000_000,
        output_counter_bytes: 32_000_000,
        safety_reserve_bytes: 512_000_000,
    };
    let admitted = check_envelope_before_allocation(&ok_env, "gpu-0", "qa-eng", "2027-02-01")
        .expect("admitted");
    assert_eq!(admitted.outcome, GateOutcome::Pass);
    assert_eq!(admitted.allocations_performed, 0);

    // Over-budget fails BEFORE allocation.
    let mut over = ok_env;
    over.weights_counter_bytes = Some(14_000_000_000);
    assert!(matches!(
        check_envelope_before_allocation(&over, "gpu-0", "qa-eng", "2027-02-01"),
        Err(AcceptanceError::EnvelopeRejectedBeforeAllocation {
            error: AdmissionError::OverBudget {
                limiting: "weights",
                ..
            }
        })
    ));

    // Missing counter stays NOT_RUN with owner/blocker/expiry.
    let mut unmeasured = ok_env;
    unmeasured.kv_counter_bytes = None;
    let res = check_envelope_before_allocation(&unmeasured, "gpu-0", "qa-eng", "2027-02-01")
        .expect("not_run outcome");
    assert_eq!(res.outcome.state(), GateState::NotRun);
    assert_eq!(res.allocations_performed, 0);

    // Conjunction verdict: PASS only when every gate passes; any NOT_RUN holds verdict NOT_RUN.
    let all_pass = evaluate_daily_acceptance(&[GateOutcome::Pass, admitted.outcome]);
    assert_eq!(all_pass.state, GateState::Pass);

    let with_gap = evaluate_daily_acceptance(&[GateOutcome::Pass, res.outcome]);
    assert_eq!(with_gap.state, GateState::NotRun);
    assert_eq!(with_gap.not_run.len(), 1);
}
