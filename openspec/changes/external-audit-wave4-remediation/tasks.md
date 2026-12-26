# Tasks

No box is checked. The post-commit independent audit owns every tick.

## Artifact continuity (AUD-03)

- [ ] Retain the verified `File` in `open_verified_pack` and make every reuse check compare `(dev, ino, len, ctime, ctime_nsec)` against the retained handle, with reads served from the handle, never a fresh path lookup. Evidence needed: inspected; cargo `NOT_RUN` (builds paused).
- [ ] Extend the fail-closed test table with a same-size different-inode replacement that must fail immediately, keeping the same-tick in-place rewrite case. Evidence needed: inspected; cargo `NOT_RUN`.

## FFI portability and allocation (AUD-07, AUD-12)

- [ ] Gate `cuda_soname` and `nvrtc_compat` on `target_os = "linux"` inside the `cuda` feature with a named `compile_error!` for the unsupported pairing. Evidence needed: inspected; cargo `NOT_RUN`.
- [ ] Remove heap allocation from `interposed_open` with a bounded stack buffer for the alias rewrite, preserving fail-closed behaviour when the name does not fit. Evidence needed: inspected; cargo `NOT_RUN`.

## Supply chain (AUD-10)

- [ ] Pin `libloading = "=0.9.1"` to the resolved lock entry (Cargo.lock resolves 0.9.1; a `=0.9.0` pin would contradict the lock and invent a version). Evidence needed: inspected (`Cargo.lock`).
- [ ] Containerfile download-hash and base-digest pinning: `NOT_RUN` — needs the real artifacts (network); no digest is invented. Evidence needed: NOT_RUN with this blocker.
- [ ] `rust-version`: recorded as the GAP-DRV-06 architect question; no value is guessed. Evidence needed: inspected.

## Registration and validation

- [ ] Register the package in `openspec/SPRINTS.md`, add its `new-this-wave` row to `openspec/SHA-PROVENANCE.md`, regenerate `openspec/INDEX.md`, and re-run the Python gate set. Evidence needed: measured.

## Notes

PR #4 is not merged or touched; its clippy/fmt/Q5_0 work stays with the PR
decision. No device, driver, model or download action.
