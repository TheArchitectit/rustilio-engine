// spec: drv-pf-01
//! Ordering proof for the dispatch-free preflight (drv-pf-01).
//!
//! `Cuda::new` announces its preflight and its first device-context open
//! through the `new_with_trace` seam. This test records those events and
//! asserts the preflight is announced first, and that a preflight refusal is
//! never followed by a context open. The recorder is a probe rather than a
//! double: it observes the real preflight and the real `CudaContext::new`, so
//! no fake stands in for a success (td-01, drv-pf-10).
//!
//! Coverage limits, named rather than implied:
//! - only the first context open is traced; stream creation, module load,
//!   launch and transfer ordering after it is not observable here;
//! - the device-index and library-presence gates run before the seam and are
//!   not traced;
//! - on a host whose real preflight refuses (no NVRTC toolkit), the pass
//!   branch is not exercised; the refusal branch is, and asserts no context
//!   open. The pass branch runs only where the real preflight succeeds.

#![cfg(feature = "cuda")]

use rustilio_engine::cuda::Cuda;

#[test]
fn preflight_is_announced_before_the_first_context_open() {
    let mut events: Vec<&'static str> = Vec::new();
    let result = Cuda::new_with_trace(0, &mut |event| events.push(event));

    // The traced Cuda::new path starts with the preflight. A reordered path
    // announces "context" first and fails here.
    assert_eq!(events.first(), Some(&"preflight"), "events: {events:?}");

    match events.iter().position(|event| *event == "context") {
        Some(context) => {
            // Any context open follows the preflight, immediately.
            assert_eq!(
                context, 1,
                "a context open was recorded before the preflight: {events:?}"
            );
        }
        None => {
            // No context was attempted only because the preflight refused. A
            // refusal must name its stage, so this branch cannot hide an
            // ordering failure behind an early unrelated error.
            let err = match result {
                Ok(_) => panic!("no context opened, yet the path returned a backend"),
                Err(err) => err,
            };
            assert!(
                err.to_string().contains("preflight/"),
                "an early failure without a preflight stage: {err}"
            );
            assert_eq!(
                events,
                vec!["preflight"],
                "a preflight refusal opened a context: {events:?}"
            );
        }
    }
}
