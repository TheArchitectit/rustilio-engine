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

---

# PT-0013 review — round 2 (repair verification)

Verdict: CHANGES REQUESTED — 2 findings (1 blocking: the integration test target does not import `SpillSink` and therefore cannot compile; 1 medium: the evidence note self-contradicts on "measured" vs NOT_RUN). The five round-1 findings are otherwise fixed.

Reviewed commit: 25c1af568294d9fb861f4506e14354707a1256ee ("Repair the PT-0013 round-1 review findings"), parent 2b3926868fbc4fdb02b8748d30b513301d84f1fb. Rust still not compiled by the battery; compile-correctness reasoned, not run.

## Round-1 findings re-checked at the new tip

1. Fixed. evidence/pt0013-cancellation-spill.md no longer reports the nonexistent `tests.test_citation_policy` as measured; it now names the Rust test `tests/citation_policy.rs` as NOT_RUN and drops the fake gate from the measured list.
2. Fixed. `RouteRun::reread` now reads `sink.spilled_len(&item.id)` and rejects a disagreement with `item.bytes` (route.rs:835-846) before the consuming `sink.reread`; the doc (route.rs:799-802) and the evidence fail-closed sentence match the code. Reconcile-before-consume is correct.
3. Fixed as a branch. The dead re-spill is gone; reserve is now `ledger.reserve(item.tier, item.bytes)?` at route.rs:853 behind the unchanged `can_reserve` guard at route.rs:825. `reserve` re-checks `can_reserve`, so it cannot fail after the guard — the `?` is unreachable dead code, but no longer data-losing. See the low note below.
4. Fixed. `SpillSink::spill` takes `declared: u64` (spill.rs:85); `SpillStore::spill` constructs `SpillError::LengthMismatch { expected: declared, actual }` before any write (spill.rs:126-140); `spill_store_refuses_a_declared_length_mismatch` asserts the refusal, the empty store and the zero counters (tests/residency_route.rs:539-556). Both `spill` call sites are updated: route.rs:1027 passes `item.bytes`; the test passes a literal (u64). Only impl of `SpillSink` is `SpillStore`. u64 comparison (`spilled_len` vs `item.bytes`) and the `reserve(...)?` error type both check out.
5. Fixed. The evidence records the frozen `spec_sha256` `fbfd470814ff66a893ffc2b9d247a6cc283591b6c1aa50e990094e8aa641f750` against the current `9cd0d748d85afa967fb6287f4b5591003428084e9e058929133f65ebc2eef3d0` as a note only; `git diff HEAD^ HEAD -- openspec/slices/` is empty (index untouched). The current spec hashes exactly `9cd0d748d85afa967fb6287f4b5591003428084e9e058929133f65ebc2eef3d0`, matching the note.

declare_fallback still refuses all four reductions (Precision, Layout, Context, tensor-set) and cancellation still releases and names the next segment; those paths are unchanged by this commit and their tests are intact.

## New findings

1. BLOCKING (compile) — the integration test target never brings `SpillSink` into scope. tests/residency_route.rs:12 imports only `{SpillError, SpillStore}`, but `spill`, `contains`, `spilled_len` and `stats` are trait methods on `SpillSink` (trait decl spill.rs:84-96, impls spill.rs:184-192), and the file calls them on a `SpillStore` at lines 159, 160, 186, 254, 256, 328, 343, 360, 543, 552, 553, 554, 555. Rust requires the trait in scope to call a trait method, so every one of these is E0599 ("no method named … found for struct SpillStore") and the whole test binary fails to build. This predates the repair (the parent commit's test file has the same missing import) and the new test at :543-555 adds more of the same; the round-1 reasoning missed it because nothing compiled. Smallest honest fix: import the trait — `use rustilio_engine::residency::spill::{SpillError, SpillSink, SpillStore};` at tests/residency_route.rs:12 — and let the battery prove the target builds.

2. MEDIUM (honesty, self-contradiction introduced in this commit) — the evidence table header at evidence/pt0013-cancellation-spill.md line 57 reads "## Tests (`tests/residency_route.rs`, `measured`)" while the gate note added in this same commit (lines 106-108) states that all eleven integration tests, including the new store guard, are NOT_RUN until the battery compiles. `measured` is false for a suite that has never been built. Smallest honest fix: relabel the table header to `inspected`/`unverified` (or move it under the NOT_RUN note) so it agrees with lines 106-108.

### Low note (not blocking)

route.rs:853 `ledger.reserve(item.tier, item.bytes)?` runs after the consuming `sink.reread` and after the route.rs:825 `can_reserve` guard, so it is unreachable. The documented guarantee that "a failed home-tier reservation … leaves the entry in place" currently holds only because the reachable failure is the 825 guard, which precedes the consume; if that reserve ever fired it would lose the already-consumed entry. Smallest honest fix: reserve before the consuming reread (with the data still in the sink), or drop the redundant `?` since the 825 guard covers it.

## What here is not production quality

The residency seam is coherent, but the integration test binary does not compile (finding 1) — that alone means none of the eleven tests are real until the import is fixed and the battery runs. Secondary: the evidence still stamps the test table `measured` while its own note admits they are NOT_RUN (finding 2).

## Read-only gates run (round 2)

- python3 -B scripts/check-openspec-sync.py: PASS — 22 checked; sets, claims, route and traceability maps (subject sha256:16e39e18c2e7, standard sha256:b9760d6e1790) (measured).
- Rust integration test target: NOT_RUN (forbidden to compile); compile-correctness reasoned from source — finding 1 is a definite E0599.
- Wiring snippet NOT_RUN (unchanged by this commit).

---

# PT-0013 review — round 3 (round-2 repair verification)

Verdict: PASS — both round-2 findings are fixed at 926a4c4d84fb0974630fb2ac1dedeed2217c5ee4 (parent 25c1af568294d9fb861f4506e14354707a1256ee). No new defects; the commit's only changes are the two-line import and the header relabel (plus the round-2 review section it carried forward).

1. BLOCKING finding fixed (compile). tests/residency_route.rs:12 now reads `use rustilio_engine::residency::spill::{SpillError, SpillSink, SpillStore};`, bringing the trait into scope. Every trait-method call on `SpillStore` (`spill` at 543; `contains` at 159, 254, 328, 343, 360, 552; `spilled_len` at 160, 553; `stats` at 186, 256, 554, 555) now resolves, so the E0599 errors are gone and the integration test target builds. Reasoned, not compiled (the battery is NOT_RUN).

2. MEDIUM finding fixed (honesty). The evidence table header now reads `## Tests (tests/residency_route.rs, NOT_RUN — the lead's cargo battery runs this target)` instead of `measured`, agreeing with the NOT_RUN gate note. (Located at evidence/pt0013-cancellation-spill.md:59 at this tip; the line shifted one row because the import-less prior note had a blank line.)

No new call sites, signatures or claims were introduced by the repair commit beyond these two lines. The earlier low note (route.rs:853 `ledger.reserve(item.tier, item.bytes)?` unreachable behind the route.rs:825 `can_reserve` guard) still stands as a tidy-up and is not a gate.

Requirement product-efficiency:product-efficiency-06 / slice SL-0014 / TK-0055..TK-0058 clear this partition review; serving-loop wiring, real I/O and the Rust battery remain NOT_RUN. No task checkbox ticked.

## Read-only gates run (round 3)

- python3 -B scripts/check-openspec-sync.py: PASS — 22 checked (subject sha256:16e39e18c2e7, standard sha256:b9760d6e1790) (measured).
- Rust integration test target: NOT_RUN (forbidden to compile); the missing-trait import that was the round-2 blocker is resolved by inspection.

## Lead test repair, 2026-12-29 (post-merge smoke)

The pre-battery smoke compile/run found one test defect the writer could not
see (cargo is forbidden for writers): `every_reduction_is_refused_as_a_fallback_and_identity_is_kept`
asserted `report.stop == Some(Complete)` after executing both segments, but
`RouteRun::advance` sets `Complete` on the call after the last segment. The
test now observes that completion boundary explicitly (`Boundary::Stopped
{ reason: Complete, next: None }`) before asserting the report; the file is
also rustfmt-clean. Smoke at the merged head: lib 149, residency_route 11,
resource_occupancy 6, clippy -D warnings clean, fmt clean.
