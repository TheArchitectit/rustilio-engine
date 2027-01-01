// completion audit wiring (2027-01-01): requirements this file proves.
// spec: product-loopback-03
//   product-loopback-03 - Bounded admission and backpressure

#![cfg(feature = "local-chat-api")]
//! Admission bounds (TK-0025..TK-0029): accept, queue and reject decided before
//! allocation; every bound finite; the reviewed beyond-memory packs refused;
//! and the next request succeeding after overload.

use rustilio_engine::local_chat_api::admission::{
    Admission, AdmissionLimits, DEEPSEEK_FLASH, Demand, FLASH_NEXT, FLASH_NEXT_ALT,
    MAX_STREAM_BUFFER, SERIAL_RAM_BUDGET, Terms,
};
use std::sync::Arc;
use std::sync::mpsc;
use std::time::Duration;

/// One in-flight session, a bounded queue and a declared RAM budget.
fn limits(max_in_flight: usize, max_queue: usize) -> AdmissionLimits {
    AdmissionLimits {
        max_in_flight,
        max_queue,
        max_stream_buffer_bytes: MAX_STREAM_BUFFER,
        budget: [0, SERIAL_RAM_BUDGET, 0],
    }
}

#[test]
fn a_request_inside_bounds_is_accepted_and_released() {
    let gate = Admission::new(limits(1, 0));
    {
        let permit = gate.admit(&Demand::serial()).expect("serial fits");
        assert_eq!(gate.counters().accepted, 1);
        assert_eq!(gate.counters().in_flight, 1);
        assert!(permit.totals()[1] > 0, "the RAM tier holds bytes");
    }
    assert_eq!(gate.counters().in_flight, 0);
    assert_eq!(gate.counters().completed, 1);
}

#[test]
fn overload_is_the_documented_retryable_queue_full_class() {
    let gate = Admission::new(limits(1, 0));
    let _held = gate.admit(&Demand::serial()).expect("first request fits");
    let rejection = gate
        .admit(&Demand::serial())
        .expect_err("no slot and no queue");
    assert_eq!(rejection.status(), 429);
    assert_eq!(rejection.code(), "queue_full");
    assert!(rejection.retryable());
    assert_eq!(gate.counters().rejected_queue_full, 1);
}

#[test]
fn the_next_request_succeeds_after_overload() {
    let gate = Admission::new(limits(1, 0));
    let held = gate.admit(&Demand::serial()).expect("first request fits");
    let rejected = gate.admit(&Demand::serial()).expect_err("overloaded");
    assert_eq!(rejected.code(), "queue_full");
    drop(held);
    let permit = gate
        .admit(&Demand::serial())
        .expect("the identical request succeeds after the slot frees");
    drop(permit);
    let counters = gate.counters();
    assert_eq!(counters.accepted, 2);
    assert_eq!(counters.completed, 2);
    assert_eq!(counters.in_flight, 0);
    assert_eq!(counters.rejected_queue_full, 1);
}

#[test]
fn a_queued_request_is_admitted_when_the_slot_frees() {
    let gate = Arc::new(Admission::new(limits(1, 4)));
    let held = gate.admit(&Demand::serial()).expect("first request fits");
    let (tx, rx) = mpsc::channel();
    let worker = {
        let gate = Arc::clone(&gate);
        std::thread::spawn(move || {
            let permit = gate
                .admit(&Demand::serial())
                .expect("queued request admitted");
            tx.send(permit.totals()).unwrap();
        })
    };
    let mut waited = 0;
    while gate.counters().queued == 0 {
        assert!(waited < 2_000, "the request never entered the queue");
        std::thread::sleep(Duration::from_millis(1));
        waited += 1;
    }
    drop(held);
    let totals = rx
        .recv_timeout(Duration::from_secs(5))
        .expect("the queued request ran");
    assert!(totals[1] > 0);
    worker.join().unwrap();
    let counters = gate.counters();
    assert_eq!(counters.accepted, 2);
    assert_eq!(counters.completed, 2);
}

#[test]
fn the_reviewed_beyond_memory_packs_are_refused_before_allocation() {
    for pack in [FLASH_NEXT, FLASH_NEXT_ALT, DEEPSEEK_FLASH] {
        let gate = Admission::new(limits(1, 0));
        let demand = Demand {
            pack: Some(pack),
            ..Demand::serial()
        };
        let rejection = gate.admit(&demand).expect_err("beyond memory");
        assert_eq!(rejection.status(), 400);
        assert_eq!(rejection.code(), "unsupported_pack");
        assert!(!rejection.retryable());
        assert!(rejection.message.contains(pack.id));
        assert_eq!(gate.counters().accepted, 0);
        assert_eq!(gate.counters().rejected_unsupported_pack, 1);
    }
}

#[test]
fn an_unknown_demand_term_is_refused_not_guessed() {
    let gate = Admission::new(limits(1, 0));
    let demand = Demand {
        ram: Terms {
            weights: None,
            ..Demand::serial().ram
        },
        ..Demand::serial()
    };
    let rejection = gate.admit(&demand).expect_err("unknown term");
    assert_eq!(rejection.status(), 400);
    assert_eq!(rejection.code(), "unknown_demand_term");
    assert!(!rejection.retryable());
    assert_eq!(gate.counters().rejected_unknown_term, 1);
}

#[test]
fn demand_over_budget_names_the_tier_step_and_limiting_term() {
    let gate = Admission::new(limits(1, 0));
    let demand = Demand {
        step: "prefill",
        ram: Terms::uniform(SERIAL_RAM_BUDGET),
        ..Demand::serial()
    };
    let rejection = gate.admit(&demand).expect_err("over budget");
    assert_eq!(rejection.status(), 400);
    assert_eq!(rejection.code(), "over_budget");
    assert!(rejection.message.contains("ram"));
    assert!(rejection.message.contains("prefill"));
    assert!(
        rejection.message.contains("graph_state"),
        "{}",
        rejection.message
    );
    assert_eq!(gate.counters().rejected_over_budget, 1);
}

#[test]
fn every_admission_bound_is_finite() {
    let limits = AdmissionLimits::serial();
    assert!(limits.max_in_flight >= 1);
    assert!(limits.max_stream_buffer_bytes == MAX_STREAM_BUFFER);
    assert_eq!(MAX_STREAM_BUFFER, 64 * 1024);
    assert!(limits.budget.iter().all(|b| *b < u64::MAX));
}
