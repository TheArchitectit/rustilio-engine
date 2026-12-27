//! Runtime NVRTC pin-policy tests (GAP-DRV-07, nvrtc-sel-02).
//!
//! No real NVRTC library and no device: the compile seam is a fake that records
//! every attempted path, so the first-only invariant is proven on every run.

use super::*;

fn fake_compiled(path: &Path) -> Compiled {
    Compiled {
        ptx: format!("// fake PTX from {}", path.display()),
        version: (13, 0),
        path: path.to_owned(),
    }
}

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
        let mut try_ptx = |_: &Compiled| Ok::<(), String>(());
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

/// nvrtc-sel-01: the newest candidate is tried first; when its PTX is rejected
/// the next candidate is compiled and its accepted PTX is the one used. The
/// rejection is injected through `try_ptx` (the device-load seam), so no GPU is
/// needed to prove the ordering; a real driver rejection is device-gated.
// spec: nvrtc-sel-01
#[test]
fn unpinned_select_tries_the_next_candidate_after_a_rejection() {
    let newest = PathBuf::from("/disc/a/libnvrtc.so.13");
    let older = PathBuf::from("/disc/b/libnvrtc.so.12");
    let candidates = vec![newest.clone(), older.clone()];
    let mut compiled: Vec<PathBuf> = Vec::new();
    let mut tried: Vec<PathBuf> = Vec::new();
    let (winner, used) = {
        let mut compile = |path: &Path, _source: &str, _arch: &str| {
            compiled.push(path.to_owned());
            Ok::<_, Error>(fake_compiled(path))
        };
        let mut try_ptx = |candidate: &Compiled| {
            tried.push(candidate.path.clone());
            if candidate.path == newest {
                // The newest toolkit emits a PTX ISA this driver rejects.
                Err("driver rejected PTX: unsupported PTX version".to_owned())
            } else {
                Ok(candidate.ptx.clone())
            }
        };
        select_from(
            &candidates,
            "void k() {}",
            "compute_89",
            &mut compile,
            &mut try_ptx,
            None,
        )
        .expect("the older candidate is accepted after the newest is rejected")
    };
    assert_eq!(
        compiled,
        vec![newest.clone(), older.clone()],
        "compiles newest first, then the next generation"
    );
    assert_eq!(
        tried,
        vec![newest.clone(), older.clone()],
        "tries the next candidate only after the newest is rejected"
    );
    assert_eq!(winner.path, older, "the accepted candidate is the one used");
    assert_eq!(
        used,
        fake_compiled(&older).ptx,
        "the accepted PTX, not the rejected one, is returned"
    );
}

#[test]
fn unpinned_select_starts_at_first_and_stops_on_accept() {
    let first = PathBuf::from("/disc/a/libnvrtc.so.13");
    let second = PathBuf::from("/disc/b/libnvrtc.so.12");
    let candidates = vec![first.clone(), second];
    let mut attempts: Vec<PathBuf> = Vec::new();
    let (winner, ()) = {
        let mut compile = |path: &Path, _source: &str, _arch: &str| {
            attempts.push(path.to_owned());
            Ok::<_, Error>(fake_compiled(path))
        };
        let mut try_ptx = |_: &Compiled| Ok::<(), String>(());
        select_from(
            &candidates,
            "void k() {}",
            "compute_89",
            &mut compile,
            &mut try_ptx,
            None,
        )
        .expect("the first candidate compiles and is accepted")
    };
    assert_eq!(
        attempts,
        vec![first.clone()],
        "stops at the first acceptance"
    );
    assert_eq!(winner.path, first);
}
