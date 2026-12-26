# Tasks

Ticked by the post-commit independent audit of 9423c4b; the Containerfile row stays open with its NOT_RUN blocker.

## Artifact continuity (AUD-03)

- [x] Retain the verified `File` in `open_verified_pack` and make every reuse check compare `(dev, ino, len, ctime, ctime_nsec)` against the retained handle, with reads reopened from the verified inode via `/proc/self/fd` of the retained handle, never a fresh path lookup. Evidence needed: inspected; cargo `NOT_RUN` (builds paused).
- [x] Extend the fail-closed test table with a same-size different-inode replacement that must fail immediately, keeping the in-place rewrite case. Evidence needed: inspected; cargo `NOT_RUN`.

## FFI portability and allocation (AUD-07, AUD-12)

- [x] Gate `cuda_soname` and `nvrtc_compat` on `target_os = "linux"` inside the `cuda` feature with a named `compile_error!` for the unsupported pairing. Evidence needed: inspected; cargo `NOT_RUN`.
- [x] Remove heap allocation from `interposed_open` with a bounded stack buffer for the alias rewrite, preserving fail-closed behaviour when the name does not fit. Evidence needed: inspected; cargo `NOT_RUN`.

## Supply chain (AUD-10)

- [x] Pin `libloading = "=0.9.1"` to the resolved lock entry (Cargo.lock resolves 0.9.1; a `=0.9.0` pin would contradict the lock and invent a version). Evidence needed: inspected (`Cargo.lock`).
- [ ] Containerfile download-hash and base-digest pinning: `NOT_RUN` — needs the real artifacts (network); no digest is invented. Evidence needed: NOT_RUN with this blocker.
- [x] `rust-version`: recorded as the GAP-DRV-06 architect question; no value is guessed. Evidence needed: inspected.

## Registration and validation

- [x] Register the package in `openspec/SPRINTS.md`, add its `new-this-wave` row to `openspec/SHA-PROVENANCE.md`, regenerate `openspec/INDEX.md`, and re-run the Python gate set. Evidence needed: measured.

## Notes

PR #4 is not merged or touched; its clippy/fmt/Q5_0 work stays with the PR
decision. No device, driver, model or download action.

## Follow-ups opened by the audit (not this wave)

- [x] `same-tick-inplace-rewrite-not-caught` — decide and implement the
  correct read binding (verified-read wrapper or per-open content
  verification) for a rewrite with mtime restored inside one coarse-timestamp
  tick; the honest options change the factory's `File` contract or its cost
  profile, so the choice is recorded as an open question. Evidence needed:
  design decision, then inspected + cargo when builds resume. **Addendum
  `addendum-verified-read.md` now records the decision: a per-chunk digest
  table computed at startup, with the factory returning a `VerifiedPack`
  reader that re-hashes the covering chunks of every served range.** Evidence:
  inspected; cargo `NOT_RUN` (builds paused).
- [x] Implement the chunk-verified reader per the addendum: digest table in
  the startup pass, `VerifiedPack` (`Read + Seek`, `pread`-based) as the
  factory type, read-time `InvalidData` refusal, and direct read-time tests.
  Evidence needed: inspected; cargo `NOT_RUN` (builds paused).
- [ ] Document the `/proc/self/fd` procfs requirement wherever the pack
  factory is described for operators. Evidence needed: inspected.
- [x] Parse the GGUF header/index prefix through the verified reader (AUD-03
  residual from the 84e7e6a audit). Evidence needed: inspected; cargo
  `NOT_RUN` (builds paused).

## Post-commit audit — 9423c4b (2026-12-26)

Independent audit of 9423c4bc6a372b5aaaf5265a70184567881ba149 (parent 489347b5649ef88b686f322e96fae8de2f4b3448). Gates: gen-checksums verify PASS (77 checksums match); spec_index `--check` PASS; check_version_truth PASS (VERSION 0.1.0 == newest tag v0.1.0); openspec_proof_gate `--check` FAIL — 34 failures (29/62 proven = 33 pre-existing unproven requirements + 1 `__gap-manifest__` no-acceptance-claim), identical on the parent, so pre-existing paused-build baseline, not drift from this commit; regression_check `--range 489347b..9423c4b` PASS (14 files, 0 hard-limit). Python test lanes green: test_prevention.py, test_prevention_gate.py (15), test_product_plan.py (30), test_release.py (34), test_nvdriver_sync.py (60), test_nvdriver_redaction.py (7). No cargo/rustc/check-local.sh, no device/driver/model action.

Verdicts: AUD-03 CONFIRMED; AUD-07 CONFIRMED; AUD-12 CONFIRMED; AUD-10 CONFIRMED; BOOKKEEPING CONFIRMED. Ticked: AUD-03 (handle retain + test table), AUD-07 (linux gating + compile_error!), AUD-12 (allocation-free interposed_open), AUD-10 libloading pin, rust-version-recorded, registration/validation. Left unticked: Containerfile download-hash/base-digest pinning (evidence NOT_RUN, network blocker, no digest invented).

Defects: MEDIUM — the commit message's "same-tick in-place rewrite fails closed" overstates the check: the open-time tuple does not catch a rewrite with mtime restored inside one coarse-timestamp tick (only ctime-advancing rewrites), exactly the residual the adjudication recorded; the message is not rewritten, this note records the correction, and the residual is opened as a follow-up. LOW — the design's "keeps its tick advance" wording was false and is corrected in package prose; traceability finding ids were crossed (allocation-free = AUD-12, linux cfg = AUD-07) and corrected; unattributed behavior-neutral SAFETY-comment/typed-transmute hunk in cuda_soname.rs `real_dlopen`; /proc/self/fd reopen is Linux-only and now documented as a named gap (fails closed elsewhere); src/local_chat_api.rs at 1150 lines = its scope.json hard cap (0 headroom); design.md "ows" typo corrected. Prose corrections made in proposal.md, design.md and traceability.md only; no new claims.

## Post-commit audit — 84e7e6a (2026-12-26)

Independent audit of 84e7e6a6025f806738a262efa94eddcc01252930 (parent f85dd3d; addendum commit, 8 files, +441/-42). Gates: gen-checksums verify PASS (77 checksums match, 740 checked); spec_index `--check` PASS (INDEX.md matches the generator); check_version_truth PASS (VERSION 0.1.0 == newest tag v0.1.0, 1 tag documented); openspec_proof_gate `--check` FAIL — 34 failures (29/62 proven = 33 pre-existing unproven requirements + 1 `__gap-manifest__` no-acceptance-claim), identical on the parent; the diff touches no proof ledger or manifest and no changed source is bound in the ledger, so this is the inherited paused-build baseline, not drift from this commit; regression_check `--range HEAD^..HEAD` PASS (8 files, 0 hard-limit; src/verified_pack.rs 318 lines is a soft-limit warning only); scripts/check-release.py FAIL `cadence overrun count=6 since v0.1.0-alpha.7 (limit 5)` — branch-level cadence, not a defect in this change and not one of the standard gates. Python test lanes green: test_prevention.py PASS (rows=1 named_tests=1 registry=AIGGP append_only=clean), test_prevention_gate.py (15), test_product_plan.py (30), test_release.py (34), test_nvdriver_sync.py (60), test_nvdriver_redaction.py (7). D-REV-1 sweep over 441 added lines clean. No cargo/rustc/check-local.sh, no device/driver/model action.

Verdicts: VERIFIED-READ CONFIRMED; FEATURE-GATE CONFIRMED; SIZE-AND-LIMITS CONFIRMED; ADDENDUM-DOC CONFIRMED; TESTS CONFIRMED. Ticked: AUD-03 addendum decision recorded (`same-tick-inplace-rewrite-not-caught`), and the chunk-verified reader implemented (digest table at startup, `VerifiedPack` `Read + Seek` pread-based as the factory type, read-time `InvalidData` refusal, direct read-time tests — all inspected). Left unticked: the operator `/proc/self/fd` procfs doc row (no operator doc yet) and the Containerfile download-hash/base-digest row (network blocker, no invented digest).

Defects: MEDIUM — the verified-read guarantee has a hole on the real consumer path: `VerifiedPack::file` (src/verified_pack.rs:122-124) hands out the raw `File`, and `serve_verified_model` passes it to `Index::inspect_open(open()?.file())` (src/local_chat_api.rs:925), which reads up to `MAX_HEADER_BYTES` (32 MiB, gguf.rs:12) via `try_clone().take().read_to_end()` with no chunk re-hash (gguf.rs:468-480). Header/metadata/tensor offsets parsed there steer every later `VerifiedPack` read, so tampered header bytes can point at authentic hash-matching chunks and change output without `InvalidData` — contradicting what the addendum's "binds everything that matters" line used to claim (now corrected). LOW — the "verification is O(bytes served)"/"one extra pass" cost line was false at the 1 MiB granule (each read re-hashes whole chunks) and is corrected; the commit message's "Tests (always-run)" overstates reach (module is behind `local-chat-api`, so `cargo test --locked` at default features compiles neither it nor the tests; they run under `--all-features`); proposal.md:42 "carries its own task rows" and traceability.md "its task rows carry the implementation" were false (the addendum has no task rows) and are corrected; unattributed hunks (proposal.md, tasks.md new row, traceability.md status change, the `.file()` accessor and call sites); `DigestTable::scan` guard uses `len / chunk > usize::MAX` where `>=` is meant (unreachable in serving, fails the whole-file compare first); openspec/SHA-PROVENANCE.md package row still records `new-this-wave`/`none` (deferred by its own regeneration discipline). Prose corrections made in proposal.md, traceability.md and addendum-verified-read.md only; no new claims.

## Post-commit audit — 49e8740 (2026-12-26)

Independent audit of 49e8740016b65bb93f36e2b62721f0b626a6209a (parent 46e1a493388d4b575e42c99e29f85b82e61024e5; 5 files, +59/−24). Gates: gen-checksums verify PASS (77 checksums match, 740 checked); spec_index `--check` PASS (INDEX.md matches the generator); check_version_truth PASS (VERSION 0.1.0 == newest tag v0.1.0); openspec_proof_gate `--check` FAIL — 34 failures (29/62 proven = 33 pre-existing unproven requirements + 1 `__gap-manifest__` no-acceptance-claim), identical on a read-only export of the parent 46e1a49, so the inherited paused-build baseline, not drift; regression_check `--range 46e1a49..49e8740` PASS (0 over hard limit, 0 scope gaps; src/verified_pack.rs 352 lines is a soft-limit warning only); Python test lanes green: test_nvdriver_sync.py (60), test_prevention.py (rows=1 named_tests=1 registry=AIGGP append_only=clean), test_prevention_gate.py (15), test_product_plan.py (30), test_release.py (34), test_nvdriver_redaction.py (7). D-REV-1 sweep over 59 added lines clean. No cargo/rustc/check-local.sh, no device/driver/model action.

Verdicts: HEADER-THROUGH-READER CONFIRMED; REOPEN-IDENTITY CONFIRMED; SCAN-GUARD CONFIRMED; SIZE-AND-SCOPE CONFIRMED; BOOKKEEPING CONFIRMED. Ticked: the GGUF header/index prefix row. Left open: the `/proc/self/fd` operator-doc row (no operator doc yet) and the Containerfile download-hash/base-digest row (network blocker, no digest invented).

Defects: none in the code or in package prose — the header prefix is read through the verified reader (`(&mut pack).take(MAX_HEADER_BYTES).read_to_end`, re-hashing each covering 1 MiB chunk with `InvalidData` on mismatch), reopen compares against the startup-recorded `(dev, ino)`, and `DigestTable::scan` now uses `>=`. LOW (code lifecycle, correct but sloppy: the header read's `pack` cursor and `prefix` Vec are function-scope and live for the process lifetime next to the server loop; `Vec::new()` re-hashes chunk 0 repeatedly while doubling); LOW (`DigestTable::scan` bounds the usize width but not allocatability, unreachable because the pinned `PACK_SIZE` confines serving); LOW (the commit message's "reopen is no longer tautological" overstates — the recorded tuple equals the old retained-handle metadata on the production path, so this is a signature move and the negative test pins the parameter only); LOW (`tasks.md` preamble still enumerates only the Containerfile row while three rows are open); residual (openspec/SHA-PROVENANCE.md package row still `new-this-wave`/`none`, left for its own regeneration pass). No false statements found in proposal/design/traceability/addendum at this commit, so no prose correction was needed.
