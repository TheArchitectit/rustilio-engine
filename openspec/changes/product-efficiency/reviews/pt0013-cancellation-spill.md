# PT-0013 review — P4.2 cancellation, spill and fallback (SL-0014)

Verdict: CHANGES REQUESTED — 5 findings (1 blocking: a fabricated "measured" gate claim; 1 off-contract fail-closed claim; 3 low).

Reviewed commit: 2b3926868fbc4fdb02b8748d30b513301d84f1fb ("Implement P4.2 cancellation, spill and fallback (PT-0013)"). Requirement product-efficiency:product-efficiency-06, slice SL-0014, tasks TK-0055 through TK-0058.

Scope: src/residency/route.rs, src/residency/spill.rs, src/residency/mod.rs, tests/residency_route.rs, evidence/pt0013-cancellation-spill.md, the product-efficiency-06 closure row in specs/residency-policy/spec.md, cross-checked against tasks.md 4.2b.1 through 4.2b.4 and design.md P4.2. Rust is not compiled by the battery; compile-correctness reasoned, not run.

## Findings

1. BLOCKING — the evidence note reports a "measured" gate that cannot run. evidence/pt0013-cancellation-spill.md line 110 claims `python3 -B -m unittest tests.test_citation_policy`: OK. There is no such Python module: the only citation check is the Rust integration test tests/citation_policy.rs; `find` shows only tests/test_prevention.py, tests/test_prevention_gate.py and tests/test_topology_hygiene.py, and unittest reports ModuleNotFoundError for tests.test_citation_policy. A measured/OK disposition on a command that does not exist is a false record. Smallest honest fix: replace that line with the truth — the citation policy is the Rust test tests/citation_policy.rs and is NOT_RUN until the battery runs — and keep the three gates that actually run.

2. Medium — reread consumes the spill entry before the length check, contradicting the documented fail-closed guarantee. In route.rs:833-843 the sink.reread call removes the entry, then a length disagreement returns SpillIo with state.spilled still true; the bytes count nothing and are gone, but the entry is not left in place. This contradicts route.rs:799-801 ("A failed restore leaves the entry in place") and evidence lines 43-47 ("a re-read length that disagrees with the declaration ... leaves the spill entry in place"). Latent with SpillStore (it returns exactly the stored length), but the claim is load-bearing. Smallest honest fix: compare sink.spilled_len(&item.id) to item.bytes and reject before calling reread, or re-spill the bytes on mismatch as the reserve-failure branch does; then make the doc and the evidence line match the code.

3. Low — the fail-closed reserve-failure branch at route.rs:849-853 cannot run. can_reserve is already checked at route.rs:825 and nothing mutates the ledger between that guard and the reserve, so the re-spill is dead; the reread test's fail-closed result comes from the 825 guard, not this branch. Not a correctness bug, but the entry-restoring code is unexercised. Smallest honest fix: drop the branch (the 825 guard covers it) or restructure so this path is reachable and tested.

4. Low — SpillStore performs no declared-length check and SpillError::LengthMismatch is never constructed anywhere in spill.rs, so the evidence claim "duplicate-entry refusal, length checks and fail-closed errors" (evidence lines 54-56) overstates the store. Length reconciliation lives in route.rs. Smallest honest fix: add the length guard to SpillStore::spill, or drop "length checks" from the note.

5. Low — openspec/slices/requirement-tasks.jsonl records spec_sha256 fbfd470814ff66a893ffc2b9d247a6cc283591b6c1aa50e990094e8aa641f750 for product-efficiency-06 while the spec now hashes 9cd0d748d85afa967fb6287f4b5591003428084e9e058929133f65ebc2eef3d0. This commit edits that hashed spec without regenerating the slices index. The staleness predates the commit (the parent spec hashed 0fac9a7762a08500afb65916e035ed5398d1c65eb4d7f87a470211d725b42c1e) and no gate enforces it, so it is not a regression here, but the recorded source hash is dishonest. Smallest honest fix: regenerate the slices index so spec_sha256 matches, or note intentional freeze.

## What holds

- declare_fallback refuses every listed reduction: ReducePrecision, ChangeLayout, ShrinkContext and SkipTensors each return IllegalFallback with the matching IllegalReduction and leave the policy undeclared (route.rs:664-683); FallbackAction carries only Spill, so a substitution cannot be recorded as a fallback. every_reduction_is_refused_as_a_fallback_and_identity_is_kept asserts all four plus an unchanged policy and identity.
- Cancellation is observed only at a declared boundary, checks first in advance, releases every held allocation via release_all and names the next unstarted segment (route.rs:761-767). Mid-route and early cancel are both tested with ledger drop-to-zero and NotStarted remainder; a repeated boundary stays terminal.
- ensure_capacity implements post-admission overrun: spill the oldest resident on the tier through the policy until the request fits, otherwise reject. Reject classes (no policy, ceiling, same tier, empty spill headroom) are each exercised and each names the tier.
- Spill and re-read bytes are counted at the transfer on both sides; the spill test reconciles store and run counters. The reread test proves fail-closed on no home-tier room (entry kept) and a clean restore after an interleaved session releases its share, without crossing sessions (TK-0057).
- Identity preservation is checked byte for byte against the declaration (route.rs:439-453) and every test asserts it. The closure row is honestly PARTIAL with serving-loop wiring, real I/O, live cancellation and pinned-cell runs named NOT_RUN; no task checkbox is ticked by this commit.
- Tests are substantive (10: cancel/release, spill and reject classes, re-read fail-closed and restore, reduction refusal, interleaved sessions, length mismatch), not happy paths only.

## What here is not production quality

The library seam itself is production quality: cancellation, spill, re-read accounting, fallback refusal and identity preservation are coherent and tested. Not production quality: the evidence note reports a gate as measured that cannot run (finding 1, the reason for the verdict) and two claims about the fail-closed re-read and the store's length checks are stronger than the code enforces (findings 2 and 4). Serving-loop wiring, real I/O and live cancellation remain correctly NOT_RUN.

## Read-only gates run

- python3 -B scripts/check-openspec-sync.py: PASS — 22 checked; sets, claims, route and traceability maps (subject sha256:16e39e18c2e7, standard sha256:b9760d6e1790) (measured).
- python3 -B -m unittest tests.test_prevention: 24 tests OK (measured).
- python3 -B -m unittest tests.test_topology_hygiene: 11 tests OK (measured).
- python3 -B -m unittest tests.test_citation_policy: NOT_RUN — no such Python module (ModuleNotFoundError); the citation policy is the Rust test tests/citation_policy.rs.
- Full Rust battery (fmt, test --locked, clippy -D warnings, release build): NOT_RUN — writer and reviewer are forbidden to compile; compile-correctness reasoned from source, not proven.
