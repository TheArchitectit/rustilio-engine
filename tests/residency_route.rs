// completion audit wiring (2027-01-01): requirements this file proves.
// spec: product-efficiency-13
//   product-efficiency-13 - Tier plan enforcement

// spec: product-efficiency-06
//! Integration tests for PT-0013 route execution: cancellation at segment
//! boundaries with allocation release, spill and re-read byte accounting,
//! post-admission overrun fallback versus reject, fallback identity, and two
//! interleaved sessions keeping separate state.

use rustilio_engine::graph_state::admission::Tier;
use rustilio_engine::residency::route::{
    Boundary, BudgetDecision, BudgetError, CancelToken, FallbackAction, FallbackCandidate,
    IllegalReduction, Route, RouteRun, Segment, SegmentOutcome, StopReason, TierLedger,
};
use rustilio_engine::residency::spill::{SpillError, SpillSink, SpillStore};
use rustilio_engine::residency::{RangeCache, TierPlan};
use std::io::Cursor;

fn seg(id: &str, tier: Tier, bytes: u64) -> Segment {
    Segment::new(id, tier, bytes, "q6_k", "row-major").expect("segment declaration")
}

fn payload(n: u64) -> Vec<u8> {
    (0..n).map(|i| (i % 251) as u8).collect()
}

fn store() -> SpillStore<Cursor<Vec<u8>>> {
    SpillStore::new(Cursor::new(Vec::new())).expect("in-memory spill store")
}

/// The pinned Qwen3.8 2B Q6_K device set and its widest call's peak scratch,
/// derived in 0025c Sec. 2: the 24 base blocks' Q6_K projections plus the tied head.
const DEVICE_WEIGHTS_BYTES: u64 = 1_543_234_560;
const DEVICE_SCRATCH_BYTES: u64 = 8_941_600;

fn plan(ram_budget_bytes: u64) -> TierPlan {
    TierPlan {
        artifact_bytes: 1 << 20,
        gpu_bytes: Some(DEVICE_WEIGHTS_BYTES),
        gpu_scratch_bytes: Some(DEVICE_SCRATCH_BYTES),
        ram_budget_bytes,
        ssd_backing_bytes: 1 << 20,
        window_bytes: 4096,
        reject_threshold_bytes: 1 << 20,
    }
}

#[test]
fn cancel_mid_route_stops_at_boundary_and_releases_allocations() {
    let route = Route::new(
        "route-mid-cancel",
        4096,
        vec![
            seg("weights", Tier::Gpu, 100),
            seg("kv", Tier::Ram, 200),
            seg("experts", Tier::Ssd, 300),
        ],
    )
    .unwrap();
    let token = CancelToken::new();
    let mut run = RouteRun::new(route.clone(), token.clone());
    let mut ledger = TierLedger::new(1 << 20, 1 << 20, 1 << 20);
    let mut sink = store();

    let first = run.advance(&mut ledger, &mut sink, &payload(100)).unwrap();
    assert!(matches!(first, Boundary::Advanced { .. }));
    assert_eq!(ledger.used(Tier::Gpu), 100);
    assert!(!run.is_finished());

    token.request();
    let stop = run.advance(&mut ledger, &mut sink, &payload(200)).unwrap();
    assert_eq!(
        stop,
        Boundary::Stopped {
            reason: StopReason::Cancelled,
            next: Some("kv".to_owned()),
        }
    );
    assert!(run.is_finished());
    assert_eq!(ledger.used(Tier::Gpu), 0);
    assert_eq!(ledger.used(Tier::Ram), 0);
    assert_eq!(ledger.used(Tier::Ssd), 0);

    let report = run.report();
    assert_eq!(report.stop, Some(StopReason::Cancelled));
    assert_eq!(report.completed_segments, vec!["weights".to_owned()]);
    assert_eq!(report.completed_bytes, 100);
    assert_eq!(report.released_bytes, 100);
    assert_eq!(report.live_bytes, 0);
    assert_eq!(report.segments[1].outcome, SegmentOutcome::NotStarted);
    assert_eq!(report.segments[2].outcome, SegmentOutcome::NotStarted);
    assert!(report.identity_preserved(&route));

    // The run is terminal: a further boundary repeats the cancellation.
    let again = run.advance(&mut ledger, &mut sink, &payload(300)).unwrap();
    assert_eq!(
        again,
        Boundary::Stopped {
            reason: StopReason::Cancelled,
            next: Some("kv".to_owned()),
        }
    );
}

#[test]
fn cancel_before_first_boundary_allocates_nothing() {
    let route = Route::new(
        "route-early-cancel",
        512,
        vec![seg("weights", Tier::Gpu, 64), seg("kv", Tier::Ram, 32)],
    )
    .unwrap();
    let token = CancelToken::new();
    token.request();
    let mut run = RouteRun::new(route.clone(), token);
    let mut ledger = TierLedger::new(1 << 20, 1 << 20, 1 << 20);
    let mut sink = store();

    let stop = run.advance(&mut ledger, &mut sink, &payload(64)).unwrap();
    assert_eq!(
        stop,
        Boundary::Stopped {
            reason: StopReason::Cancelled,
            next: Some("weights".to_owned()),
        }
    );
    assert_eq!(ledger.used(Tier::Gpu), 0);
    assert_eq!(ledger.used(Tier::Ram), 0);
    let report = run.report();
    assert_eq!(report.completed_bytes, 0);
    assert_eq!(report.released_bytes, 0);
    assert_eq!(report.live_bytes, 0);
    assert!(
        report
            .segments
            .iter()
            .all(|record| record.outcome == SegmentOutcome::NotStarted)
    );
}

#[test]
fn post_admission_overrun_spills_and_counts_transfer_bytes() {
    let route = Route::new(
        "route-spill",
        2048,
        vec![seg("a", Tier::Ram, 100), seg("b", Tier::Ram, 250)],
    )
    .unwrap();
    let mut run = RouteRun::new(route.clone(), CancelToken::new());
    // Admission fits the declared plan; the live ledger is tighter, so the
    // overrun is only visible after admission.
    let admission = run.admit(&plan(400)).unwrap();
    assert_eq!(admission.ram_bytes, 350);
    let mut ledger = TierLedger::new(1 << 20, 300, 1 << 20);
    let mut sink = store();
    let policy = run
        .declare_fallback(FallbackCandidate::Spill {
            spill_tier: Tier::Ssd,
            max_spill_bytes: 1024,
        })
        .unwrap();
    assert_eq!(policy.spill_tier, Tier::Ssd);

    run.advance(&mut ledger, &mut sink, &payload(100)).unwrap();
    let second = run.advance(&mut ledger, &mut sink, &payload(250)).unwrap();
    assert!(matches!(second, Boundary::Advanced { .. }));

    assert_eq!(ledger.used(Tier::Ram), 250);
    assert_eq!(ledger.used(Tier::Ssd), 100);
    assert!(sink.contains("a"));
    assert_eq!(sink.spilled_len("a"), Some(100));

    let report = run.report();
    assert_eq!(report.spilled_bytes, 100);
    assert_eq!(report.reread_bytes, 0);
    assert_eq!(report.live_bytes, 350);
    assert_eq!(report.completed_bytes, 350);
    assert_eq!(
        report.decisions,
        vec![BudgetDecision::Fallback(FallbackAction::Spill {
            segment: "a".to_owned(),
            from: Tier::Ram,
            to: Tier::Ssd,
            bytes: 100,
        })]
    );
    assert_eq!(
        report.segments[0].outcome,
        SegmentOutcome::Executed { spilled: true }
    );
    assert_eq!(
        report.segments[1].outcome,
        SegmentOutcome::Executed { spilled: false }
    );
    assert!(report.identity_preserved(&route));
    // The store counts the same transfer the run reports.
    assert_eq!(sink.stats().spilled_bytes, 100);
}

#[test]
fn overrun_without_declared_policy_rejects_naming_the_tier() {
    let route = Route::new(
        "route-reject",
        1024,
        vec![seg("a", Tier::Ram, 100), seg("b", Tier::Ram, 250)],
    )
    .unwrap();
    let mut run = RouteRun::new(route.clone(), CancelToken::new());
    assert!(run.policy().is_none());
    let mut ledger = TierLedger::new(1 << 20, 300, 1 << 20);
    let mut sink = store();

    run.advance(&mut ledger, &mut sink, &payload(100)).unwrap();
    let error = run
        .advance(&mut ledger, &mut sink, &payload(250))
        .unwrap_err();
    assert_eq!(
        error,
        BudgetError::BudgetExhausted {
            tier: Tier::Ram,
            requested_bytes: 250,
            live_bytes: 100,
            budget_bytes: 300,
        }
    );
    assert_eq!(ledger.used(Tier::Ram), 0);
    let report = run.report();
    assert_eq!(report.stop, Some(StopReason::Rejected(error)));
    assert_eq!(report.decisions.len(), 1);
    assert!(matches!(report.decisions[0], BudgetDecision::Reject(_)));
    assert_eq!(report.released_bytes, 100);
    assert!(report.identity_preserved(&route));
}

#[test]
fn overrun_past_spill_ceiling_rejects_with_spill_unavailable() {
    let route = Route::new(
        "route-ceiling",
        1024,
        vec![seg("a", Tier::Ram, 100), seg("b", Tier::Ram, 250)],
    )
    .unwrap();
    let mut run = RouteRun::new(route.clone(), CancelToken::new());
    run.declare_fallback(FallbackCandidate::Spill {
        spill_tier: Tier::Ssd,
        max_spill_bytes: 50,
    })
    .unwrap();
    let mut ledger = TierLedger::new(1 << 20, 300, 1 << 20);
    let mut sink = store();

    run.advance(&mut ledger, &mut sink, &payload(100)).unwrap();
    let error = run
        .advance(&mut ledger, &mut sink, &payload(250))
        .unwrap_err();
    assert_eq!(
        error,
        BudgetError::SpillUnavailable {
            tier: Tier::Ram,
            spill_tier: Tier::Ssd,
            needed_bytes: 250,
            spill_headroom_bytes: 50,
        }
    );
    assert!(!sink.contains("a"));
    assert_eq!(ledger.used(Tier::Ram), 0);
    assert_eq!(sink.stats().spilled_bytes, 0);
    let report = run.report();
    assert_eq!(report.stop, Some(StopReason::Rejected(error)));
    assert!(
        report
            .decisions
            .iter()
            .all(|decision| !matches!(decision, BudgetDecision::Fallback(_)))
    );
    assert!(report.identity_preserved(&route));
}

#[test]
fn spill_tier_equal_to_home_tier_rejects_instead_of_spilling() {
    let route = Route::new(
        "route-same-tier",
        1024,
        vec![seg("a", Tier::Ram, 100), seg("b", Tier::Ram, 250)],
    )
    .unwrap();
    let mut run = RouteRun::new(route.clone(), CancelToken::new());
    run.declare_fallback(FallbackCandidate::Spill {
        spill_tier: Tier::Ram,
        max_spill_bytes: 1 << 20,
    })
    .unwrap();
    let mut ledger = TierLedger::new(1 << 20, 300, 1 << 20);
    let mut sink = store();
    run.advance(&mut ledger, &mut sink, &payload(100)).unwrap();
    let error = run
        .advance(&mut ledger, &mut sink, &payload(250))
        .unwrap_err();
    assert_eq!(
        error,
        BudgetError::SpillUnavailable {
            tier: Tier::Ram,
            spill_tier: Tier::Ram,
            needed_bytes: 250,
            spill_headroom_bytes: 0,
        }
    );
    assert_eq!(ledger.used(Tier::Ram), 0);
}

#[test]
fn reread_restores_bytes_after_another_session_released_its_share() {
    let shared = Route::new(
        "route-shared",
        2048,
        vec![seg("a1", Tier::Ram, 100), seg("a2", Tier::Ram, 200)],
    )
    .unwrap();
    let other = Route::new(
        "route-other",
        2048,
        vec![seg("b1", Tier::Ram, 100), seg("b2", Tier::Ram, 50)],
    )
    .unwrap();
    let mut a = RouteRun::new(shared.clone(), CancelToken::new());
    let other_token = CancelToken::new();
    let mut b = RouteRun::new(other.clone(), other_token.clone());
    a.declare_fallback(FallbackCandidate::Spill {
        spill_tier: Tier::Ssd,
        max_spill_bytes: 1024,
    })
    .unwrap();
    let mut ledger = TierLedger::new(1 << 20, 300, 1 << 20);
    let mut sink = store();

    a.advance(&mut ledger, &mut sink, &payload(100)).unwrap();
    b.advance(&mut ledger, &mut sink, &payload(100)).unwrap();
    assert_eq!(ledger.used(Tier::Ram), 200);

    a.advance(&mut ledger, &mut sink, &payload(200)).unwrap();
    assert!(sink.contains("a1"));
    assert_eq!(ledger.used(Tier::Ram), 300);
    assert_eq!(ledger.used(Tier::Ssd), 100);

    // No home-tier room yet: the re-read fails closed and keeps the entry.
    let error = a.reread(&mut ledger, &mut sink, "a1").unwrap_err();
    assert_eq!(
        error,
        BudgetError::BudgetExhausted {
            tier: Tier::Ram,
            requested_bytes: 100,
            live_bytes: 300,
            budget_bytes: 300,
        }
    );
    assert!(sink.contains("a1"));
    assert_eq!(a.report().reread_bytes, 0);

    // The other session cancels and gives its allocation back.
    other_token.request();
    let stop = b.advance(&mut ledger, &mut sink, &payload(50)).unwrap();
    assert_eq!(
        stop,
        Boundary::Stopped {
            reason: StopReason::Cancelled,
            next: Some("b2".to_owned()),
        }
    );
    assert_eq!(ledger.used(Tier::Ram), 200);

    let restored = a.reread(&mut ledger, &mut sink, "a1").unwrap().to_vec();
    assert_eq!(restored, payload(100));
    assert!(!sink.contains("a1"));
    assert_eq!(ledger.used(Tier::Ram), 300);
    assert_eq!(ledger.used(Tier::Ssd), 0);
    let report = a.report();
    assert_eq!(report.reread_bytes, 100);
    assert_eq!(report.spilled_bytes, 100);
    assert_eq!(
        report.segments[0].outcome,
        SegmentOutcome::Executed { spilled: false }
    );
    assert!(report.identity_preserved(&shared));
    // A second re-read has nothing to restore.
    assert_eq!(
        a.reread(&mut ledger, &mut sink, "a1").unwrap_err(),
        BudgetError::NotSpilled {
            segment: "a1".to_owned()
        }
    );
}

#[test]
fn every_reduction_is_refused_as_a_fallback_and_identity_is_kept() {
    let route = Route::new(
        "route-identity",
        4096,
        vec![seg("weights", Tier::Gpu, 100), seg("kv", Tier::Ram, 128)],
    )
    .unwrap();
    let mut run = RouteRun::new(route.clone(), CancelToken::new());

    assert_eq!(
        run.declare_fallback(FallbackCandidate::ReducePrecision {
            from: "q6_k".to_owned(),
            to: "q4_k".to_owned(),
        }),
        Err(BudgetError::IllegalFallback {
            reduction: IllegalReduction::Precision {
                from: "q6_k".to_owned(),
                to: "q4_k".to_owned(),
            },
        })
    );
    assert_eq!(
        run.declare_fallback(FallbackCandidate::ChangeLayout {
            from: "row-major".to_owned(),
            to: "block".to_owned(),
        }),
        Err(BudgetError::IllegalFallback {
            reduction: IllegalReduction::Layout {
                from: "row-major".to_owned(),
                to: "block".to_owned(),
            },
        })
    );
    assert_eq!(
        run.declare_fallback(FallbackCandidate::ShrinkContext {
            from: 4096,
            to: 2048
        }),
        Err(BudgetError::IllegalFallback {
            reduction: IllegalReduction::Context {
                from: 4096,
                to: 2048
            },
        })
    );
    assert_eq!(
        run.declare_fallback(FallbackCandidate::SkipTensors {
            dropped: vec!["engram".to_owned()],
        }),
        Err(BudgetError::IllegalFallback {
            reduction: IllegalReduction::SkippedTensors {
                dropped: vec!["engram".to_owned()],
            },
        })
    );
    assert!(run.policy().is_none());

    let mut ledger = TierLedger::new(1 << 20, 1 << 20, 1 << 20);
    let mut sink = store();
    run.advance(&mut ledger, &mut sink, &payload(100)).unwrap();
    run.advance(&mut ledger, &mut sink, &payload(128)).unwrap();
    assert_eq!(
        run.advance(&mut ledger, &mut sink, &[]).unwrap(),
        Boundary::Stopped {
            reason: StopReason::Complete,
            next: None,
        }
    );
    let report = run.report();
    assert!(report.identity_preserved(&route));
    assert_eq!(report.segments[0].precision, "q6_k");
    assert_eq!(report.segments[0].layout, "row-major");
    assert_eq!(report.segments[1].precision, "q6_k");
    assert_eq!(report.segments[1].layout, "row-major");
    assert_eq!(report.stop, Some(StopReason::Complete),);
}

#[test]
fn interleaved_sessions_keep_separate_plans_and_counters() {
    let route_a = Route::new(
        "session-a",
        2048,
        vec![
            seg("weights", Tier::Gpu, 100),
            seg("kv", Tier::Ram, 200),
            seg("experts", Tier::Gpu, 10),
        ],
    )
    .unwrap();
    let route_b = Route::new(
        "session-b",
        1024,
        vec![seg("weights", Tier::Gpu, 80), seg("kv", Tier::Ram, 120)],
    )
    .unwrap();
    let token_a = CancelToken::new();
    let token_b = CancelToken::new();
    let mut a = RouteRun::new(route_a.clone(), token_a.clone());
    let mut b = RouteRun::new(route_b.clone(), token_b);
    let mut ledger = TierLedger::new(1 << 20, 1 << 20, 1 << 20);
    let mut sink = store();

    a.advance(&mut ledger, &mut sink, &payload(100)).unwrap();
    b.advance(&mut ledger, &mut sink, &payload(80)).unwrap();
    a.advance(&mut ledger, &mut sink, &payload(200)).unwrap();

    // Cancelling one session touches neither the other's state nor its bytes.
    token_a.request();
    let stopped = a.advance(&mut ledger, &mut sink, &payload(200)).unwrap();
    assert!(matches!(
        stopped,
        Boundary::Stopped {
            reason: StopReason::Cancelled,
            ..
        }
    ));
    let report_a = a.report();
    let report_b = b.report();
    assert_eq!(report_a.run_id, "session-a");
    assert_eq!(report_b.run_id, "session-b");
    assert_eq!(report_a.completed_bytes, 300);
    assert_eq!(report_b.completed_bytes, 80);
    assert_eq!(report_a.released_bytes, 300);
    assert_eq!(report_b.released_bytes, 0);
    assert_eq!(report_a.live_bytes, 0);
    assert_eq!(report_b.live_bytes, 80);
    assert!(report_b.identity_preserved(&route_b));

    // The surviving session still crosses its boundary and completes.
    b.advance(&mut ledger, &mut sink, &payload(120)).unwrap();
    let complete = b.advance(&mut ledger, &mut sink, &[]).unwrap();
    assert_eq!(
        complete,
        Boundary::Stopped {
            reason: StopReason::Complete,
            next: None,
        }
    );
    assert_eq!(b.report().completed_bytes, 200);
    assert_eq!(ledger.used(Tier::Gpu), 80);
    assert_eq!(ledger.used(Tier::Ram), 120);
}

#[test]
fn payload_length_mismatch_rejects_and_releases() {
    let route = Route::new("route-length", 512, vec![seg("weights", Tier::Gpu, 64)]).unwrap();
    let mut run = RouteRun::new(route.clone(), CancelToken::new());
    let mut ledger = TierLedger::new(1 << 20, 1 << 20, 1 << 20);
    let mut sink = store();
    let error = run
        .advance(&mut ledger, &mut sink, &payload(63))
        .unwrap_err();
    assert_eq!(
        error,
        BudgetError::LengthMismatch {
            segment: "weights".to_owned(),
            declared_bytes: 64,
            actual_bytes: 63,
        }
    );
    assert_eq!(ledger.used(Tier::Gpu), 0);
    assert_eq!(run.report().stop, Some(StopReason::Rejected(error)));
}

#[test]
fn spill_store_refuses_a_declared_length_mismatch() {
    let mut sink = store();
    // Three payload bytes offered against a declared four is refused before any
    // write, so the tier holds nothing and no bytes are counted.
    let error = sink.spill("segment", 4, &payload(3)).unwrap_err();
    assert_eq!(
        error,
        SpillError::LengthMismatch {
            segment: "segment".to_owned(),
            expected: 4,
            actual: 3,
        }
    );
    assert!(!sink.contains("segment"));
    assert_eq!(sink.spilled_len("segment"), None);
    assert_eq!(sink.stats().spilled_bytes, 0);
    assert_eq!(sink.stats().spill_events, 0);
}

#[test]
fn a_declared_device_set_admits_the_weights_it_places() {
    // The same placement the plan used to refuse with a zero budget: with the
    // device weight bytes declared, the GPU tier is a budget like any other.
    let route = Route::new(
        "route-device-fit",
        4096,
        vec![seg("weights", Tier::Gpu, DEVICE_WEIGHTS_BYTES)],
    )
    .unwrap();
    // The plan the product call site emits: no hand-set threshold, the declared
    // device set is one of the three terms the constructor restates it from.
    let declared = TierPlan::for_run(DEVICE_WEIGHTS_BYTES, &RangeCache::new(1 << 20, 4096))
        .with_device(DEVICE_WEIGHTS_BYTES, DEVICE_SCRATCH_BYTES);
    let run = RouteRun::new(route, CancelToken::new());
    let admission = run.admit(&declared).unwrap();
    assert_eq!(admission.gpu_bytes, DEVICE_WEIGHTS_BYTES);
    assert_eq!(
        admission.reject_threshold_bytes,
        DEVICE_WEIGHTS_BYTES + (1 << 20)
    );
    assert_eq!(
        TierLedger::from_plan(&declared).budget(Tier::Gpu),
        DEVICE_WEIGHTS_BYTES
    );
}

#[test]
fn the_plans_own_threshold_admits_the_device_set_it_declares() {
    // The record's first defect, as a route: `for_run` set the reject threshold
    // to the RAM budget alone, while `admit` admits against GPU + RAM + SSD. A
    // plan that declares 1.44 GiB of device weights beside a RAM-only threshold
    // passes the GPU arm and is then refused by the route-total arm as if the
    // route were a 1.44 GiB overflow — the placement it just printed, refused.
    let declared = TierPlan::for_run(DEVICE_WEIGHTS_BYTES, &RangeCache::new(1 << 20, 4096))
        .with_device(DEVICE_WEIGHTS_BYTES, DEVICE_SCRATCH_BYTES);
    let route = Route::new(
        "route-device-fit-by-threshold",
        4096,
        vec![seg("weights", Tier::Gpu, DEVICE_WEIGHTS_BYTES)],
    )
    .unwrap();
    let run = RouteRun::new(route.clone(), CancelToken::new());
    let admission = run.admit(&declared).expect("the declared set is admitted");

    // The RAM-only threshold is the rule that used to reject it.
    let ram_only = TierPlan {
        reject_threshold_bytes: declared.ram_budget_bytes,
        ..declared
    };
    assert_eq!(
        run.admit(&ram_only).unwrap_err(),
        BudgetError::BudgetExhausted {
            tier: Tier::Gpu,
            requested_bytes: route.total_bytes(),
            live_bytes: 0,
            budget_bytes: declared.ram_budget_bytes,
        }
    );
    assert_eq!(
        admission.reject_threshold_bytes,
        declared.gpu_bytes.unwrap() + declared.ram_budget_bytes + declared.ssd_backing_bytes
    );
}

#[test]
fn a_device_placement_over_the_declared_set_is_refused_naming_the_tier() {
    let route = Route::new(
        "route-device-over",
        4096,
        vec![seg("weights", Tier::Gpu, DEVICE_WEIGHTS_BYTES + 1)],
    )
    .unwrap();
    let run = RouteRun::new(route, CancelToken::new());
    let declared = TierPlan {
        reject_threshold_bytes: DEVICE_WEIGHTS_BYTES,
        ..plan(1 << 20)
    };
    let error = run.admit(&declared).unwrap_err();
    assert_eq!(
        error,
        BudgetError::BudgetExhausted {
            tier: Tier::Gpu,
            requested_bytes: DEVICE_WEIGHTS_BYTES + 1,
            live_bytes: 0,
            budget_bytes: DEVICE_WEIGHTS_BYTES,
        }
    );
    assert!(
        error
            .to_string()
            .contains("budget exhausted on gpu: requested 1543234561 B")
    );
}

#[test]
fn an_undeclared_device_set_admits_no_device_bytes() {
    // An unknown budget is not an unlimited one: with no device set declared,
    // a GPU placement is refused rather than guessed into.
    let unknown = TierPlan {
        gpu_bytes: None,
        gpu_scratch_bytes: None,
        ..plan(1 << 20)
    };
    assert_eq!(TierLedger::from_plan(&unknown).budget(Tier::Gpu), 0);
    let route = Route::new(
        "route-device-unknown",
        4096,
        vec![seg("weights", Tier::Gpu, 1)],
    )
    .unwrap();
    let run = RouteRun::new(route, CancelToken::new());
    assert_eq!(
        run.admit(&unknown).unwrap_err(),
        BudgetError::BudgetExhausted {
            tier: Tier::Gpu,
            requested_bytes: 1,
            live_bytes: 0,
            budget_bytes: 0,
        }
    );
}
