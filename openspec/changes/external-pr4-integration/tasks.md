# Tasks

Tick discipline: no row is ticked by the change commits. The independent post-commit audit of the landing owns every tick.

## Merge for credit

- [ ] Merge `ea5d23dbb8a6df9e5ef4e4ad59b1d541fe1c494f` into `main` with a real merge commit (first parent = pre-merge `main` tip, second parent = that exact head SHA), resolving only the two conflicted paths (`src/cuda_soname.rs`, `src/local_chat_api.rs`) to the PR side; the other six PR paths take git's clean auto-merge. Evidence needed: inspected (`git log`, `git diff` of the merge commit).
- [ ] Confirm PR #4 flips to state `MERGED` (GitHub indirect-merge reachability of the head SHA) and that `ea5d23db` is an ancestor of `main`. Evidence needed: measured (`gh pr view 4 --json state,headRefOid`).

## Re-lay (the fix for the superseded hunks)

- [ ] Restore `src/cuda_soname.rs` from pre-merge `main` (AUD-12 bounded stack alias, two-arg `driver_soname_alias`, `#[path="cuda_soname_tests.rs"] mod tests` wiring). Evidence needed: inspected; cargo `NOT_RUN` (builds paused).
- [ ] Restore the `src/local_chat_api.rs` Stamp + `VerifiedPack` verified-read chain from pre-merge `main` (AUD-03), keeping the PR's formatting hunks that survive measurement (json_rejects split, temp_dir/format! chain collapse — the control-marker assert hunk is re-shaped per the fmt-debt addendum because the verbatim three-hunk set lands at 1151 > 1150). The PR's dev/ino tuple check and 20 ms ctime-tick sleep are superseded and must not survive. Final file at exactly its 1150-line hard override. Evidence needed: inspected; cargo `NOT_RUN`.
- [ ] 5.11 ceremony in the same diff: rebuild `.guardrails/openspec-proof-ledger.json` (the kept rustfmt hunks change bound source hashes for `nvrtc-sel-01/-02/-04`), `spec_index.py --check`, refresh `CHECKSUMS.sha256`. Evidence needed: measured.
- [ ] Fix the over-width multi-arg `assert_eq!` fmt-debt class per `addendum-fmt-debt-multiarg-asserts.md`: binding-extract fixpoints at the three `src/local_chat_api.rs` sites (the file lands at exactly 1150/1150) and rustfmt vertical splits at the two `src/verified_pack.rs` sites (360/500). The PR's hunk-6 vertical form cannot land in `local_chat_api.rs` (measured 1151 > 1150). Evidence needed: inspected arithmetic + static width audit; cargo `NOT_RUN` (rustfmt not installed on the paused toolchain).

## Fix the rest (OpenSpec process)

- [ ] Relabel the two unverified layout claims in `product-efficiency/design.md` per `addendum-pr4-design-claims.md`: verified numbers stay, `qwen4exp.ple.layers = [1]` and the hash-heads structure carry an explicit unverified label with issue #3 provenance, and "prime-sized" is not asserted. Evidence needed: inspected.
- [ ] Correct the stale line in `docs/review-2026/external-audit-adjudication-2026-12-26.md` that still calls the `cuda_soname.rs` clippy/transmute issues live at HEAD (fixed in `9423c4b`), dated correction style. Evidence needed: inspected.
- [ ] Regenerate `openspec/SHA-PROVENANCE.md` product-efficiency row (stale after the merge) and add this package's `new-this-wave` row; register the package in `openspec/SPRINTS.md`; regenerate `openspec/INDEX.md`; re-run the Python gate set. Evidence needed: measured.

## Follow-ups (not this package)

- [ ] Q5_0 test fixture hardening (audit q5-test-math, LOW x2): make row-1 read discriminating (the fixture's 8 blocks are identical, so the seek path is not distinguished) and use `d != 1.0` (d=1.0 is the multiplicative identity, so the scale path is untested). NOT_RUN now: `tests/gguf.rs` has 3 lines of headroom to its 2500 cap and builds are paused, so a fixture rewrite cannot land safely until either the cap or builds move. Evidence needed: inspected + cargo when builds resume.
