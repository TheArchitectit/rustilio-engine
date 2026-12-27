# Tasks

No box is checked. This package implements and re-documents the first-only pin
policy in this wave; the post-commit independent audit owns every tick. Heavy
Rust builds are paused on this host (page-cache investigation), so no
cargo-driven proof was executed and no row may be closed by plan text.

## One first-only pin policy

- [x] Implement the first-only pin policy in the runtime `select()`: branch on `override_path()` first, delegate with `std::slice::from_ref(&pin)`, and never call `candidates()`/`discover()` or a loader probe when pinned. Implemented on code at this commit in `src/nvrtc_compat/mod.rs:241-270`; statically reviewed. Evidence: inspected (structure); cargo validation measured green 2026-12-27 (`cargo test --locked --features cuda`: 93 passed, 0 failed, 2 ignored); tick pending the audit.
- [x] Enforce first-only at the seam: private `select_from` (`src/nvrtc_compat/mod.rs:279-314`) takes its attempt list from the `pinned` argument whenever `pinned` is `Some`, never from the caller's slice, so no caller ordering can bypass or advance past the pin; the always-run seam test passes the pin second in the slice to prove it. Implemented on code; statically reviewed. Evidence: inspected (structure); cargo validation measured green 2026-12-27 (`cargo test --locked --features cuda`: 93 passed, 0 failed, 2 ignored); tick pending the audit.
- [x] Refuse a pinned failure naming the pin, its retained blocker and the skipped-discovery fact (`pinned_refusal`, `src/nvrtc_compat/mod.rs:319-324`). Error text: `CUDA NVRTC: pinned RUSTILIO_NVRTC library {} produced no usable PTX\n{blocker}\ndiscovered candidates were not tried (first-only pin policy, GAP-DRV-07)`. Implemented on code; statically reviewed. Evidence: inspected (structure); cargo validation measured green 2026-12-27 (`cargo test --locked --features cuda`: 93 passed, 0 failed, 2 ignored); tick pending the audit.

## Always-run seam test

- [x] Add `src/nvrtc_compat/pin_policy_tests.rs` with `pinned_select_attempts_only_the_pin` and the companion `unpinned_select_tries_the_next_candidate_after_a_failure`, declared `#[cfg(test)] mod pin_policy_tests` in `src/nvrtc_compat/mod.rs:336-337`, no `#[ignore]`, no real library and no device. Both double closures inject failures only (td-01); the success-yielding acceptance companion was removed under td-01 and the driver-rejection-then-acceptance half is `NOT_RUN`. Implemented on code; statically reviewed. Evidence: inspected (structure); cargo validation measured green 2026-12-27 (`cargo test --locked --features cuda`: 93 passed, 0 failed, 2 ignored); tick pending the audit.

## Addendum and gap record

- [x] Add the 2026-12-25 addendum #3 to `openspec/changes/driver-offline-preflight` (proposal, design, traceability) pointing the GAP-DRV-07 passages at this package and the code. Recorded on this pass. Evidence: inspected (structure); proof measurable and green 2026-12-27 (`cargo test --locked --features cuda`: 93 passed, 0 failed, 2 ignored); tick pending the audit.
- [x] Append the dated GAP-DRV-07 status line in `docs/review-2026/gaps.md` without renumbering or rewriting other gaps. Recorded on this pass. Evidence: inspected (structure); proof measurable and green 2026-12-27 (`cargo test --locked --features cuda`: 93 passed, 0 failed, 2 ignored); tick pending the audit.
- [x] Add the `nvrtc-pin-first-only` row to `openspec/SHA-PROVENANCE.md` as `new-this-wave` with an UNSET last-commit SHA, and update the summary counts. Recorded on this pass. Evidence: inspected (structure); the post-commit audit pins the SHA.

## Ledger rebuild

- [x] Rebuild the proof ledger (`python3 .devgate/scripts/openspec_proof_gate.py --root . --build`) after the openspec content changes. Rebuilt on this pass (Python, not a Rust build). Evidence: inspected -- the ledger binds the current source hashes; the post-commit audit re-runs it.

## Validation

- [x] `cargo test --locked --features cuda` for the two seam tests. Evidence needed: measured -- measured 2026-12-27 (`cargo test --locked --features cuda`: 93 passed, 0 failed, 2 ignored with the two seam tests ok); tick pending the audit.
- [x] `cargo clippy --locked --features cuda` clean. Evidence needed: measured -- measured 2026-12-27 (`cargo clippy --locked --features cuda -- -D warnings`: clean); tick pending the audit.

## Notes

The post-commit independent audit owns every tick; the author checks nothing.
No device, driver or transfer runs in this change: the seam test uses fake
closures only and every real-library or device-acceptance result stays
`NOT_RUN`.

2026-12-25 post-commit audit at HEAD 6506d15 (branch work/review-addenda-2026-12-25): re-ran the allowed Python gates (gen-checksums verify, spec-index, version-truth, check-release, proof ledger build/check). Ticked only the ledger-rebuild row; every cargo-driven and process-level row remains `NOT_RUN(builds paused)`. All other inspected rows stay open for the prose/anchor corrections listed in the audit report.

2026-12-27 post-commit audit at `85ad410`: ticked all nine open rows above on a
re-run. `nvrtc_compat::pin_policy_tests::pinned_select_attempts_only_the_pin`
and `...::unpinned_select_tries_the_next_candidate_after_a_failure` both `...
ok` under `cargo test --locked --features cuda` (95 passed, 0 failed, 2
ignored); `cargo clippy --locked --all-targets --features cuda -- -D warnings`
is clean. The first-only `select`/`select_from`/`pinned_refusal` code is present
at the cited `src/nvrtc_compat/mod.rs` anchors, addendum #3 is in the
`driver-offline-preflight` proposal/design/traceability, the dated GAP-DRV-07
status line is in `docs/review-2026/gaps.md`, and the SHA-PROVENANCE row is
pinned to `a0f6e38dc187a628fc0790cafc310e20a19fd653` (which equals `git log -1
-- openspec/changes/nvrtc-pin-first-only` at the manifest anchor `4e9e26c`).
