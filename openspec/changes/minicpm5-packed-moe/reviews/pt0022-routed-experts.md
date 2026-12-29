# Independent review — PT-0022 MiniCPM5 routed experts

- **Reviewer:** independent session, no writer context.
- **Reviewed revisions:** `52742ec` (round 1), `97d4c6a` (round 2), then
  `3f35959` (accepted head).
- **Verdict:** ACCEPT at `3f35959`.
- **Scope:** `src/minicpm5.rs`, `tests/minicpm5.rs`, the `src/lib.rs` module
  declaration, `scripts/minicpm5-layer-oracle.py`, the requirement spec and its
  closure rows, the real-range evidence record, the two `requirement-tasks`
  rows, the provenance section and the checksum manifest.
- **Rounds:** round 1 ACCEPT at `52742ec` with one medium evidence-envelope
  finding (the oracle lived only on the authoring host) plus two low
  traceability findings and one nit; round 2 ACCEPT at `97d4c6a` with one low
  finding (the reproduction command lacked its redirection) and one nit (the
  oracle holds the pack resident); ACCEPT at `3f35959`.

## What the reviewer verified

- The gating matches `design.md`: selection score `sigmoid(logit) + bias`,
  top-16 descending with ties toward the lower id, mixture weights from the raw
  sigmoids normalized over the selection, the routed sum scaled by
  `expert_weights_scale` and the shared expert added after the scale,
  activation `silu(gate) * up`.
- The per-expert row spans are right for expert-major GGUF rows: `id * inner`
  rows of `hidden` for gate/up and `id * hidden` rows of `inner` for down, both
  confirmed against an independently parsed header of the pinned pack.
- The metadata and tensor expectations in `bind` hold for the pack (arch
  `minicpm5_moe`, hidden 2048, inner 512, 160 experts, top-16, scale 3.66, one
  dense block, gating function 2), and the eight touched layer-1 tensors cover
  exactly the recorded byte range `437,327,392..767,056,032`.
- The test tolerances match the evidence (max error 8.23e-7 against 1e-3 atol /
  1e-4 rtol; weights 2e-4/2e-4), the cover refuses reads outside the pinned
  ranges, and the largest-magnitude guard is present.
- Both `requirement-tasks` rows carry the `sha256` of the committed spec; the
  provenance section cites the upstream commit and every backticked hex token is
  40 characters.
- The in-tree oracle is stdlib only and its JSON matches the contract the test
  consumes; the writer re-ran it from its committed path and reproduced the
  pinned `be14512b03f17dff6cac79c87fb118a8df35a18074951df1e63ad652de5fe7ac`.
  The reviewer recorded that re-run as the writer's evidence rather than
  repeating it beside an active battery on the 15 GB host.
- Size limits: `src/minicpm5.rs` 281 (soft 300), `tests/minicpm5.rs` 84, the
  touched `src/lib.rs` inside its existing override, the oracle 276 lines.

`check-openspec-sync.py` and the checksum manifest verify PASS at the accepted
head; `spec_index.py --check` fails at the repo-wide baseline of packages that
lack provenance sections, and `minicpm5-packed-moe` is not among the findings.
The compile and suite disposition is the writer's battery record at the code
under review; the reviewer ran no cargo or rustc. This note is a review record,
not a measurement or a release claim.

## Round 3 — merge of main and tracker-floor repairs

- **Reviewer:** independent session, no writer context.
- **Reviewed head:** `1c0955d46791eb9bd0c57e551c6283fa50b7c879` on `work/2026-12-29-pt-0022-bfd49422a1e1` (fetched from origin; delta `0c81cb3` + `1c0955d` over the round-2 head `8fb7ceb`).
- **Scope of this round:** the merge of `7bc40b0` into the branch, the `requirement-tasks.jsonl` conflict resolution, and the requirement-map / slices-tracker / floor-test / CHECKSUMS repairs. The MiniCPM5 transform code is out of scope and is untouched (see below). No cargo or rustc was run by the reviewer.

### Merge shape

- `git log --first-parent --oneline origin/main..1c0955d` lists exactly two commits, `1c0955d` and `0c81cb3`, and `git merge-base --is-ancestor 7bc40b0 1c0955d` returns true with `origin/main` == `7bc40b0dea4c0d82aac2149ca28f0c111ac8a57f`. The alpha line is first-parent clean.
- `0c81cb3` has parents `7bc40b0 8fb7ceb` in that order, so main is the first parent as intended.
- `git diff 7bc40b0..1c0955d -- openspec/slices/registry.jsonl` is empty: the registry at the head is byte-identical to main's, which already carries `SL-0021` and `SL-0022`. No main-side slice row was dropped.
- No file is deleted on either side of the delta.
- `git diff 7bc40b0..1c0955d -- openspec/slices/requirement-tasks.jsonl` shows only the two substituted MiniCPM5 rows; the only removed lines are main's stale `370fa451…` copies of `minicpm5-packed-moe-01/-02`, replaced in place. Nothing of main's `qwen36-local-chat-api-04` row is removed.
- Code delta is empty: `git diff 8fb7ceb..1c0955d --stat -- src tests/minicpm5.rs scripts/minicpm5-layer-oracle.py` prints nothing, so every claim of the in-tree record `openspec/changes/minicpm5-packed-moe/reviews/pt0022-routed-experts.md` (present at the tip) still holds at `1c0955d`. That record is not modified by either commit. No tag points at `1c0955d`, and no config or unit file appears anywhere in the delta.

### Slice records at the head

- `openspec/slices/requirement-tasks.jsonl` at `1c0955d` parses to 56 rows with no duplicate `(change, reqid)`; the MiniCPM5 rows carry `spec_sha256` `439aaeb8ff2c811a345e6c7e92241ce517998c5b450cca3ea6774c019f824019`, which equals the sha256 of the committed spec at the head, and the qwen36 row carries `d16b4df981973b439bba28bbbfdb4c3ef170908fd1cc73f8bf38953896bfdff6`, likewise the committed spec's sha.
- `openspec/slices/partitions.jsonl` PT-0022 claims only `minicpm5-packed-moe-01/-02` (slice SL-0021) and PT-0023 claims only `qwen36-local-chat-api-04` (slice SL-0022); the map rows agree, and the ids are the `<!-- id: -->` markers in the two specs.
- No task row is ticked by the delta: the qwen36 task rows are all `- [ ]` and all five new `task-map.jsonl` rows are `"checked": false`.

### Map, regex and floors

- Table counts, made by matching the head's `REQ_ROW`: 83 rows, 83 unique ids; per package product-evidence 15, product-core 8, product-loopback 8, product-measurement 13, product-efficiency 12, product-accelerator 17, product-release 7 (= 80), plus minicpm5-packed-moe 2 and qwen36-local-chat-api 1 (= 83). That matches the coverage prose and the test's expectations at `tests/test_slices_tracker.py:60-65`.
- Over-match check: the only table line the widened `REQ_ROW` (`scripts/slices-tracker.py:48`) does not match is the header; board rows cannot match because `BOARD_ROW` requires an uppercase `SL-\d{4}` in the first column and `REQ_ROW` requires a lowercase id there; `requirement-map.md` is the only file this regex is applied to.
- The floor tests pass on the head's own tree, run from a `git archive` snapshot of `1c0955d` in a scratch directory: `python3 -B -I -m unittest discover -s tests -p test_slices_tracker.py` runs 5 tests, OK. `openspec/slices/registry.jsonl` at the head has 22 entries (SL-0001…SL-0022), matching `tests/test_slices_tracker.py:31`; the rendered view prints `SL-0021 … 2/2` and `SL-0022 … 1/1`.
- CHECKSUMS: the canonical verifier reports `VERIFY OK — 115 checksums match` against the head snapshot, and `scripts/slices-tracker.py` is the post-edit hash. The only rows changed by `1c0955d` are the timestamp header and that one script line.

### Findings

1. **Medium — coverage prose overstates the qwen36 requirements' state.** `openspec/slices/requirement-map.md` said `qwen36-local-chat-api-01..-03 were delivered … and stay closed in their change spec`, but the change spec's own closure rows mark all three `PARTIAL` with `NOT_RUN` verification. "Delivered … closed" is not what the spec records. Smallest honest fix: say those ids are assigned outside the per-requirement ledger rows and that their gate state stays PARTIAL/NOT_RUN in the change spec.
2. **Low — the `bound/total` definition does not describe what the generator prints for change packages.** The definition said `total` is the number of requirement ids in the change package, but `package_total` counts only map rows, so `SL-0022` renders `1/1` although its package has four ids. Smallest fix: qualify the definition to "ids this table tracks for the package" for change-package ids.
3. **Low — the tracking view reports 0/0 tasks for both new slices.** `openspec/slices/slice-scope.md` had no `SL-0021`/`SL-0022` section, so the render shows `SL-0021 … 0/0` and `SL-0022 … 0/0` while `partitions.jsonl` gives PT-0022 five tasks (TK-0103…0107) and PT-0023 five (TK-108…112). This predates the delta; smallest fix: add the two scope sections with their owned task ids.
4. **Low, carried in from main rather than authored here — stale closure notes and unpadded task ids.** The qwen36 spec's closure rows still say "no spec marker cites this id" although the markers exist; `TK-108…TK-112` in `task-map.jsonl`/`partitions.jsonl` break the `TK-0NNN` padding of `TK-0103…0107`. Both are visible at the head and should be fixed through a PT-0023 record rather than a repair commit on this branch.

`check-openspec-sync.py`, `spec_index.py --check`, cargo and the Rust suite were not run in this round; the compile and suite disposition remains the writer's battery at the code under review. This note is a review record, not a measurement or a release claim.

VERDICT: ACCEPT

FINDINGS: medium: requirement-map.md coverage prose called qwen36-local-chat-api-01..-03 delivered/closed while their closure rows are PARTIAL/NOT_RUN; low: bound/total definition does not describe the row-count total printed for change packages (SL-0022 renders 1/1 of a 4-id package); low: slice-scope.md has no SL-0021/SL-0022 sections so the tracking view prints 0/0 tasks for slices owning five each; low(carried from main): stale "no spec marker cites this id" closure notes and TK-108..112 padding in task-map.jsonl/partitions.jsonl

### Disposition (owner, 2026-12-29)

Applied in `bc1a455c542e50be6f6c981179e046a258e44f1b`:

- Finding 1 (medium): the coverage check no longer calls qwen36-local-chat-api-01..-03 delivered or closed; it states they are assigned outside the per-requirement ledger rows and their closure rows stay PARTIAL/NOT_RUN, exactly as that spec records.
- Finding 2 (low): the bound/total definition now says a change package's total counts only the ids this table tracks, and names the SL-0022 `1/1` case.
- Finding 3 (low): `slice-scope.md` gains SL-0021 and SL-0022 sections with their owned requirement and task ids, so the tracking view counts PT-0022's five tasks and PT-0023's five instead of 0/0.

Finding 4 (low, carried in from main) is deferred to the PT-0023 record as the review directs (stale closure notes and TK-108..112 padding).

Re-verified at `bc1a455c542e50be6f6c981179e046a258e44f1b`: `python3 -B -m unittest tests.test_slices_tracker` — 5 tests OK; `gen-checksums.py --repo . verify` — OK. The MiniCPM5 code is untouched since `8fb7ceb`, so the rounds 1-2 acceptance still describes every line of implementation this partition submits. The battery at the submitted head is the measurement of record for the suite and the AIGGP gates.
