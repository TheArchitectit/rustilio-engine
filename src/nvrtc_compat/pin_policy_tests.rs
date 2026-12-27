//! Runtime NVRTC pin-policy tests (GAP-DRV-07, nvrtc-sel-02).
//!
//! No real NVRTC library and no device: the compile seam injects failures and
//! records every attempted path, so the first-only and ordering invariants are
//! proven on every run. td-01: these doubles inject failures only -- no
//! always-run test asserts a compiled PTX or an accepted candidate. The
//! accepted-PTX half of nvrtc-sel-01 needs a real compiler and a real driver
//! and is `NOT_RUN`.

use super::*;

// spec: nvrtc-sel-02
#[test]
fn pinned_select_attempts_only_the_pin() {
    let pin = PathBuf::from("/fake/pin/libnvrtc.so");
    let discovered = PathBuf::from("/disc/a/libnvrtc.so.13");
    // Deliberately discovered-first: the pin comes from the policy argument, so
    // no caller ordering of the slice can bypass it or be attempted instead.
    let candidates = vec![discovered, pin.clone()];
    let mut attempts: Vec<PathBuf> = Vec::new();
    let err = {
        let mut compile = |path: &Path, _source: &str, _arch: &str| {
            attempts.push(path.to_owned());
            Err(Error::Backend(format!(
                "dlopen at {}: pin blocker",
                path.display()
            )))
        };
        // The pin fails to compile, so no PTX reaches the device seam.
        let mut try_ptx = |candidate: &Compiled| -> std::result::Result<(), String> {
            panic!(
                "try_ptx must not run after a pinned compile failure: {}",
                candidate.path.display()
            )
        };
        select_from(
            &candidates,
            "void k() {}",
            "compute_89",
            &mut compile,
            &mut try_ptx,
            Some(&pin),
        )
        .expect_err("a failing pin must refuse")
    };
    assert_eq!(attempts, vec![pin.clone()], "only the pin is attempted");
    let Error::Backend(text) = err else {
        panic!("pin refusal must be a backend error");
    };
    assert!(
        text.contains(pin.to_str().unwrap()),
        "names the pin: {text}"
    );
    assert!(
        text.contains("discovered candidates were not tried"),
        "states discovery was not tried: {text}"
    );
    assert!(
        text.contains("first-only pin policy"),
        "names the first-only policy: {text}"
    );
}

/// nvrtc-sel-01: the newest candidate is compiled first, and the next one only
/// after the previous one failed. Both candidates fail here, so this proves the
/// ordered fallback without a double returning a compiled PTX; the
/// driver-rejection-then-acceptance half is device-gated and `NOT_RUN`.
// spec: nvrtc-sel-01
#[test]
fn unpinned_select_tries_the_next_candidate_after_a_failure() {
    let newest = PathBuf::from("/disc/a/libnvrtc.so.13");
    let older = PathBuf::from("/disc/b/libnvrtc.so.12");
    let candidates = vec![newest.clone(), older.clone()];
    let mut compiled: Vec<PathBuf> = Vec::new();
    let err = {
        let mut compile = |path: &Path, _source: &str, _arch: &str| {
            compiled.push(path.to_owned());
            Err::<Compiled, Error>(Error::Backend(format!(
                "compile blocker at {}",
                path.display()
            )))
        };
        // No compiled PTX exists on this path, so the device try must not run.
        // It panics rather than returning a success a double could stand in for.
        let mut try_ptx = |candidate: &Compiled| -> std::result::Result<(), String> {
            panic!(
                "try_ptx must not run when every compile fails: {}",
                candidate.path.display()
            )
        };
        select_from(
            &candidates,
            "void k() {}",
            "compute_89",
            &mut compile,
            &mut try_ptx,
            None,
        )
        .expect_err("every candidate fails to compile")
    };
    assert_eq!(
        compiled,
        vec![newest.clone(), older.clone()],
        "compiles newest first, then the next after the failure"
    );
    let Error::Backend(text) = err else {
        panic!("the all-failed refusal must be a backend error");
    };
    for path in [&newest, &older] {
        assert!(
            text.contains(path.to_str().unwrap()),
            "the refusal retains {}: {text}",
            path.display()
        );
    }
}
