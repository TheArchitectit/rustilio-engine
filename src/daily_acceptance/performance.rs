// spec: product-release-06
//! Sustained performance against predeclared baselines and measured-counter
//! per-tier envelope admission (TK-0085 / TK-0086).

use crate::daily_acceptance::{AcceptanceError, GateOutcome, NotRunRecord};
use crate::graph_state::admission::{Budget, Demand, Occupancy, Term, close};
use std::collections::BTreeMap;

/// Declared cache/thermal state before measurement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThermalState {
    Cold,
    Warm,
}

/// Provenance of a performance measurement. Only `MeasuredSustainedRun` is
/// comparative; all other sources stay non-comparative and hold the gate open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SampleSource {
    MeasuredSustainedRun,
    ProjectedFromHeader,
    SparseCarrier,
    DifferentConfiguration,
    SingleWarmSample,
}

/// Predeclared baselines, methodology, thermal state, and percentile set.
#[derive(Clone, Debug, PartialEq)]
pub struct SustainedMethod {
    pub declared_before_run: bool,
    pub declared_context_tokens: u32,
    pub thermal_state: ThermalState,
    pub percentiles: Vec<u8>,
    pub min_prefill_tok_s: f64,
    pub max_ttft_ms: f64,
    pub min_decode_tok_s: f64,
}

/// One measured sustained-run sample. Decode rate MUST derive from
/// `actual_predicted_tokens`, never `requested_max_tokens`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SustainedSample {
    pub prefill_tokens: u64,
    pub prefill_ms: f64,
    pub ttft_ms: f64,
    pub requested_max_tokens: u64,
    pub actual_predicted_tokens: u64,
    pub decode_ms: f64,
    pub used_requested_max_as_decode_count: bool,
}

/// A sustained performance run on one exact pinned candidate and cell.
#[derive(Clone, Debug, PartialEq)]
pub struct SustainedRun {
    pub cell: String,
    pub candidate_sha256: String,
    pub declared_context_tokens: u32,
    pub source: SampleSource,
    pub samples: Vec<SustainedSample>,
}

/// Computed percentile report from a comparative sustained run.
#[derive(Clone, Debug, PartialEq)]
pub struct SustainedReport {
    pub sample_count: usize,
    pub total_actual_predicted_tokens: u64,
    pub prefill_tok_s_by_pct: BTreeMap<u8, f64>,
    pub ttft_ms_by_pct: BTreeMap<u8, f64>,
    pub decode_tok_s_by_pct: BTreeMap<u8, f64>,
}

/// Evaluate `product-release-06` sustained performance against predeclared
/// baselines, rejecting projected, sparse, mismatched, single-warm, or
/// requested-max-derived decode rates.
pub fn evaluate_sustained_performance(
    method: &SustainedMethod,
    run: &SustainedRun,
) -> Result<SustainedReport, AcceptanceError> {
    if !method.declared_before_run {
        return Err(AcceptanceError::NonComparativeRun {
            reason: "baselines and methodology must be declared before measurement",
        });
    }
    if method.percentiles.is_empty() || method.percentiles.iter().any(|&p| p == 0 || p > 100) {
        return Err(AcceptanceError::InvalidInput {
            detail: "percentiles must be non-empty values in 1..=100".to_owned(),
        });
    }
    match run.source {
        SampleSource::MeasuredSustainedRun => {}
        SampleSource::ProjectedFromHeader => {
            return Err(AcceptanceError::NonComparativeRun {
                reason: "result projected from headers is non-comparative",
            });
        }
        SampleSource::SparseCarrier => {
            return Err(AcceptanceError::NonComparativeRun {
                reason: "result from a sparse carrier is non-comparative",
            });
        }
        SampleSource::DifferentConfiguration => {
            return Err(AcceptanceError::NonComparativeRun {
                reason: "result from a different configuration is non-comparative",
            });
        }
        SampleSource::SingleWarmSample => {
            return Err(AcceptanceError::NonComparativeRun {
                reason: "single warm sample is non-comparative",
            });
        }
    }
    if run.declared_context_tokens != method.declared_context_tokens {
        return Err(AcceptanceError::NonComparativeRun {
            reason: "run context does not match declared baseline context",
        });
    }
    if run.samples.len() < 2 {
        return Err(AcceptanceError::NonComparativeRun {
            reason: "sustained run requires at least 2 samples",
        });
    }

    let mut prefill_rates = Vec::with_capacity(run.samples.len());
    let mut ttfts = Vec::with_capacity(run.samples.len());
    let mut decode_rates = Vec::with_capacity(run.samples.len());
    let mut total_actual = 0u64;

    for sample in &run.samples {
        if sample.used_requested_max_as_decode_count {
            return Err(AcceptanceError::RequestedMaxUsedAsDecodeCount);
        }
        if sample.actual_predicted_tokens == 0
            || sample.prefill_tokens == 0
            || !sample.prefill_ms.is_finite()
            || !sample.ttft_ms.is_finite()
            || !sample.decode_ms.is_finite()
            || sample.prefill_ms <= 0.0
            || sample.ttft_ms < 0.0
            || sample.decode_ms <= 0.0
        {
            return Err(AcceptanceError::InvalidInput {
                detail: "samples require positive actual tokens and finite positive timings"
                    .to_owned(),
            });
        }
        total_actual = total_actual.saturating_add(sample.actual_predicted_tokens);
        prefill_rates.push(sample.prefill_tokens as f64 / (sample.prefill_ms / 1000.0));
        ttfts.push(sample.ttft_ms);
        decode_rates.push(sample.actual_predicted_tokens as f64 / (sample.decode_ms / 1000.0));
    }

    prefill_rates.sort_by(f64::total_cmp);
    ttfts.sort_by(f64::total_cmp);
    decode_rates.sort_by(f64::total_cmp);

    let mut prefill_tok_s_by_pct = BTreeMap::new();
    let mut ttft_ms_by_pct = BTreeMap::new();
    let mut decode_tok_s_by_pct = BTreeMap::new();
    for &p in &method.percentiles {
        prefill_tok_s_by_pct.insert(p, percentile(&prefill_rates, p));
        ttft_ms_by_pct.insert(p, percentile(&ttfts, p));
        decode_tok_s_by_pct.insert(p, percentile(&decode_rates, p));
    }

    let p50_prefill = percentile(&prefill_rates, 50);
    let p95_ttft = percentile(&ttfts, 95);
    let p50_decode = percentile(&decode_rates, 50);
    if p50_prefill < method.min_prefill_tok_s
        || p95_ttft > method.max_ttft_ms
        || p50_decode < method.min_decode_tok_s
    {
        return Err(AcceptanceError::InvalidInput {
            detail: format!(
                "sustained metrics missed baseline (prefill={p50_prefill:.2}, ttft_p95={p95_ttft:.2}, decode={p50_decode:.2})"
            ),
        });
    }

    Ok(SustainedReport {
        sample_count: run.samples.len(),
        total_actual_predicted_tokens: total_actual,
        prefill_tok_s_by_pct,
        ttft_ms_by_pct,
        decode_tok_s_by_pct,
    })
}

fn percentile(sorted: &[f64], p: u8) -> f64 {
    let idx = ((usize::from(p) * sorted.len()).div_ceil(100)).saturating_sub(1);
    sorted[idx.min(sorted.len() - 1)]
}

/// Per-tier byte counters measured for envelope closure (TK-0086).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TierCounterEnvelope {
    pub budget: Budget,
    pub weights_counter_bytes: Option<u64>,
    pub kv_counter_bytes: Option<u64>,
    pub recurrent_counter_bytes: u64,
    pub scratch_counter_bytes: Option<u64>,
    pub read_ahead_counter_bytes: u64,
    pub output_counter_bytes: u64,
    pub safety_reserve_bytes: u64,
}

/// Outcome of pre-allocation per-tier envelope admission.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnvelopeCheck {
    pub occupancy: Option<Occupancy>,
    pub allocations_performed: u64,
    pub outcome: GateOutcome,
}

/// Derive per-tier demand from measured counters and fail BEFORE allocation if
/// any required counter is absent or total demand exceeds the tier budget.
pub fn check_envelope_before_allocation(
    env: &TierCounterEnvelope,
    cell: &str,
    owner: &str,
    expiry: &str,
) -> Result<EnvelopeCheck, AcceptanceError> {
    let demand = Demand {
        weights: env
            .weights_counter_bytes
            .map_or(Term::Unknown("weights counter unmeasured"), Term::known),
        kv: env
            .kv_counter_bytes
            .map_or(Term::Unknown("kv counter unmeasured"), Term::known),
        recurrent: Term::known(env.recurrent_counter_bytes),
        scratch: env
            .scratch_counter_bytes
            .map_or(Term::Unknown("scratch counter unmeasured"), Term::known),
        read_ahead: Term::known(env.read_ahead_counter_bytes),
        output: Term::known(env.output_counter_bytes),
        sliding_window: Term::known(0),
        engram: Term::known(0),
        nextn: Term::known(0),
        safety: Term::known(env.safety_reserve_bytes),
    };

    match close(&env.budget, &demand) {
        Ok(occ) => Ok(EnvelopeCheck {
            occupancy: Some(occ),
            allocations_performed: 0,
            outcome: GateOutcome::Pass,
        }),
        Err(err @ crate::graph_state::admission::AdmissionError::UnknownTerm { .. }) => {
            Ok(EnvelopeCheck {
                occupancy: None,
                allocations_performed: 0,
                outcome: GateOutcome::NotRun(NotRunRecord {
                    cell: cell.to_owned(),
                    blocker: err.to_string(),
                    owner: owner.to_owned(),
                    expiry: expiry.to_owned(),
                }),
            })
        }
        Err(error) => Err(AcceptanceError::EnvelopeRejectedBeforeAllocation { error }),
    }
}
