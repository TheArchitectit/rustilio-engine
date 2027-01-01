// completion audit wiring (2027-01-01): requirements this file proves.
// spec: drv-pf-11
//   drv-pf-11 - drv-pf-11

//! Process-boundary and real-toolkit observations for the G0 preflight.
//!
//! The `drv-pf-07` parity observation needs the built binary, because the
//! `CUDA parity PASS` line is a `println!` on stdout (`src/main.rs:176`). The
//! two compile-success scenarios need a real toolkit and stay `#[ignore]`d:
//! they take it from `RUSTILIO_NVRTC_FIXTURE` through the real
//! `SystemNvrtcSources` (doubles may not stand in for success, D-REV-2).
//!
//! The `check-cuda` arm observes a process-boundary refusal with no parity
//! line; it is NOT proof that `RUSTILIO_CUDA_DRIVER` was parsed, because
//! `Cuda::new` runs the library-presence gate (`src/cuda.rs:87`) before the
//! preflight (`src/cuda.rs:94-99`) and this suite runs on hosts without libcuda.
//! The `compile-ptx` arm is the one that forces the parse: `compile_ada_ptx`
//! runs the preflight after only the soname anchor, so its refusal names
//! `preflight/driver-identity` on any host.

#![cfg(feature = "cuda")]

use rustilio_engine::driver::SystemSources;
use rustilio_engine::driver::preflight::{
    NvrtcSelection, NvrtcSources, STAGE_DRIVER_IDENTITY, SystemNvrtcSources, preflight,
};
use std::path::PathBuf;
use std::process::Command;

fn auto() -> std::result::Result<String, std::env::VarError> {
    Err(std::env::VarError::NotPresent)
}

// spec: drv-pf-07
#[test]
fn parity_line_absent_from_stdout_on_refusal() {
    // drv-pf-07 (process half): the parity line is a `println!` on stdout
    // (`src/main.rs:176`), so only the built binary can observe its absence.
    // Both a command that can print it and the explicit compile-ptx request
    // must exit non-zero with no parity line on either stream. Only the
    // compile-ptx arm asserts the refusal stage, because it is the arm whose
    // preflight runs before any library gate (see the module docs).
    for args in [["check-cuda"], ["compile-ptx"]] {
        let output = Command::new(env!("CARGO_BIN_EXE_rustilio-engine"))
            .args(args)
            .env("RUSTILIO_CUDA_DRIVER", "bogus")
            .output()
            .expect("the built binary must run");
        assert!(
            !output.status.success(),
            "{args:?} exited zero with RUSTILIO_CUDA_DRIVER=bogus"
        );
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(!stdout.contains("CUDA parity PASS"), "{args:?}: {stdout}");
        assert!(!stderr.contains("CUDA parity PASS"), "{args:?}: {stderr}");
        if args == ["compile-ptx"] {
            // The refusal must be the environment parse, named at its stage.
            let all = format!("{stdout}{stderr}");
            assert!(all.contains(STAGE_DRIVER_IDENTITY), "{args:?}: {all}");
        }
    }
}

// spec: drv-pf-03, drv-pf-04
#[test]
#[ignore = "requires a real NVRTC toolkit (libnvrtc) at RUSTILIO_NVRTC_FIXTURE for the compile-success path; doubles may not stand in for success (D-REV-2)"]
fn real_pin_compiles_to_pinned_selection() {
    // drv-pf-03 s2 + drv-pf-04 pin-compiles: the REAL SystemNvrtcSources compiles
    // the kernel source with the pinned library. raw_driver is NotPresent, so the
    // policy is Auto and identity can never refuse on any host.
    let pin = std::env::var_os("RUSTILIO_NVRTC_FIXTURE")
        .map(PathBuf::from)
        .expect("RUSTILIO_NVRTC_FIXTURE must point at a real libnvrtc");
    let pf = preflight(
        &SystemSources,
        &SystemNvrtcSources,
        auto(),
        Some(pin.clone()),
    )
    .expect("the real pinned toolkit must compile the kernel source");
    assert_eq!(pf.nvrtc(), &NvrtcSelection::Pinned(pin));
    // No device-acceptance claim: this selection is dispatch-free (drv-pf-03 s2).
}

// spec: drv-pf-03
#[test]
#[ignore = "requires a real NVRTC toolkit (libnvrtc) at RUSTILIO_NVRTC_FIXTURE for the compile-success path; doubles may not stand in for success (D-REV-2)"]
fn real_discovery_compiles_to_discovered_selection() {
    // drv-pf-03 s2: real discovery compiles the kernel source with no pin. The
    // fixture must be VISIBLE to discovery, and the selection must be the
    // newest discovered candidate (nvrtc-sel-01 orders discovery newest-first).
    // On a host with several toolkits the newest may be a different one than
    // the fixture — that is the ordering requirement, not a test escape: the
    // per-version compile proof is `real_pin_compiles_to_pinned_selection`,
    // which pins the fixture and cannot be satisfied by another toolkit.
    let fixture = std::env::var_os("RUSTILIO_NVRTC_FIXTURE")
        .map(PathBuf::from)
        .expect("RUSTILIO_NVRTC_FIXTURE must point at a real libnvrtc");
    let key = std::fs::canonicalize(&fixture).unwrap_or(fixture);
    let discovered = SystemNvrtcSources.discovered();
    assert!(
        discovered
            .iter()
            .any(|p| std::fs::canonicalize(p).unwrap_or_else(|_| p.clone()) == key),
        "RUSTILIO_NVRTC_FIXTURE must be visible to NVRTC discovery for this test"
    );
    let pf = preflight(&SystemSources, &SystemNvrtcSources, auto(), None)
        .expect("a real discovered toolkit must compile the kernel source");
    let NvrtcSelection::Discovered(selected) = pf.nvrtc() else {
        panic!("discovery without a pin must select a discovered candidate: {pf:?}");
    };
    // The selection must be one of the real discovered candidates. Which one is
    // the ordering requirement (nvrtc-sel-01: newest first), unit-tested in
    // src/nvrtc_compat; the per-version compile proof is
    // `real_pin_compiles_to_pinned_selection`, which pins the fixture and
    // cannot be satisfied by another toolkit.
    assert!(
        discovered
            .iter()
            .any(|p| std::fs::canonicalize(p).unwrap_or_else(|_| p.clone())
                == std::fs::canonicalize(selected.as_path()).unwrap_or_else(|_| selected.clone())),
        "discovery without a pin must select a real discovered toolkit, got {selected:?}"
    );
    // No device-acceptance claim: the runtime select after CudaContext::new owns
    // acceptance; this observable is dispatch-free (GAP device-acceptance-not-in-G0).
}
