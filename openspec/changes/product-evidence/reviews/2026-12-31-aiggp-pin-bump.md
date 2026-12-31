# Independent review: AIGGP tooling pin bump to `6616fd90`

Reviewer session: independent; did not write this change. Subject:
`bffbb1e72854ea627b56b892aa039ffddd0503be` on
`work/2026-12-31-aiggp-pin-b`, one commit over base
`cd8ac6948aebc2d19f3f584b4cf98a6cab258d7a` (`origin/main` at review time).
Diff reviewed: `git diff cd8ac69..bffbb1e`, `git show bffbb1e`.

## Verdict

**FAIL** at `bffbb1e72854ea627b56b892aa039ffddd0503be`, on record accuracy
only. The pin is sound, the gate verdicts and every headline number in the
record reproduce, and the change is hygienic. The record's explanation of its
one content change is measurably wrong in two places and assigns an owner to
work that does not exist; that paragraph is the record's whole point. Remedy
is two sentences in `docs/qa/2026-12-31-aiggp-pin-bump.md` plus one owner;
no pin, gate number, tool or code change. Re-review after that is a check of
the edited paragraph.

## Rulings on the three named points

1. **The pin choice is sound — PASS.** Independently reproduced. All gate tools
   invoked by `scripts/run-aiggp-gates.sh` are byte-identical between the tag
   and the tip: per-tool `git diff --stat
   66a8fb413e8e63c9a30c0546dbbfaf4b5939da54..6616fd9045cf7603915d11befe3c22e72a1ee14b
   -- scripts/<tool>` is empty for `allowlist_health.py`,
   `artifact_hygiene.py`, `baseline_ownership_check.py`, `check_boundary.py`,
   `check_charset.py`, `check_corruption.py`, `check_encoding.py`,
   `check_exec_bits.py`, `check_manifest_join.py`, `check_version_truth.py`,
   `evidence_claim_check.py`, `failure_registry_check.py`, `gen-checksums.py`,
   `guardrails-scan.mjs`, `implementation_audit.py`, `negative_controls.py`,
   `not_run_monitor.py`, `openspec_proof_gate.py`,
   `openspec-proof-negative-control.sh`, `regression_check.py`,
   `rules_check.py`, `secret-scan.sh`, `semantic-scan.mjs`,
   `silent-success-scan.sh`, `spec_gap_scan.py`, `spec_id_inventory.py`,
   `spec_index.py`, `spec_state_gate.py`, `spec_traceability.py`,
   `topology_hygiene.py`, and for `gate_report.py` (the `$REPORTER` the suite
   drives). The suite definition `.guardrails/openspec-gate-suite.json` is also
   unchanged across the tag and still declares 31 gates.
   `git ls-remote https://github.com/TheArchitectit/AIGGP-Agentic-Framework.git`
   returns `6616fd9045cf7603915d11befe3c22e72a1ee14b` for both `HEAD` and
   `refs/heads/main` at review time, so "upstream main tip at sync time" is
   true and the local overlay matches it. `CONTRIBUTING.md:386` carries the
   full 40-hex pin; no abbreviated pin is offered anywhere in the diff, and
   `cargo test --locked --test citation_policy` is 4 passed in this worktree.
   `VERSION` at the tip is `1.11.2`, matching the record and
   `docs/claude-code.md`.
   Structural corroboration the record did not claim: across the whole
   54-commit range `3990af58..6616fd90` exactly two gate tools changed
   (`scripts/spec_index.py`, `scripts/topology_hygiene.py`), and the six tools
   behind the other six red rows (`secret-scan.sh`, `semantic-scan.mjs`,
   `check_charset.py`, `check_manifest_join.py`, `openspec_proof_gate.py`,
   `implementation_audit.py`) are the same blob at the old pin and the new pin.
   The other six red rows therefore cannot change with the pin; only
   `spec-index` carries pin-attributable content. That makes the record's
   "same seven red rows before and after" a consequence, not a coincidence.
   Caveat worth recording: 37 commits separate the tag from the tip and they do
   change framework-side gate data (`.guardrails/failure-registry.jsonl`,
   `.guardrails/openspec-proof-ledger.json`, `openspec/INDEX.md`,
   `openspec/SHA-PROVENANCE.md`, `tests/expected-counts.json`), so "not
   gate-affecting" is true of the tools and of the measured rows, not of every
   file under the overlay. The record says exactly this, and the author
   re-measured instead of inferring.

2. **The record is accurate — FAIL.** Every number reproduces; two sentences of
   derivation are false. I re-ran the battery at this tip, wrapped, with my own
   full `nvdriver` clone and my own rustup/cargo/target trees:
   `totals: 23 OK, 7 FAIL, 2 NOT_RUN`, the same seven red rows
   (`semantic-scan`, `secret-scan`, `charset`, `manifest-join`, `proof-gate`,
   `spec-index`, `completion-audit`), matching detail row for row:
   `proof-gate` 159/287 proven with hash-drift 93, no-acceptance 1,
   not-in-ledger 22, unproven 113 = 229 hard failures; `completion-audit`
   289 requirements / 585 scenarios with IMPL-MISSING 1, TEST-MISSING 242,
   UNCITED-BINDING 4, SCENARIO-UNBOUND 6, EVIDENCE-ONLY 98; `secret-scan`'s one
   finding `openspec/changes/product-loopback/contracts/pack-M-13.json:22`;
   `charset`'s two doubled-ellipsis rows; `manifest-join`'s two unwired names;
   both NOT_RUN rows with reasons; `openspec-validate` 64 passed;
   `rust-warnings` 385 checked. `1263` vs my `1264` checked is the record's own
   `+1` tracked file (`docs/qa/2026-12-31-aiggp-pin-bump.md`, tree 1482 ->
   1483 files) and `regression` 9 vs 11 is the window's commit delta; the
   record names its revision, so those are honest, not drift.
   The provenance delta is real and pin-attributable: at the new pin
   `python3 -B <overlay>/scripts/spec_index.py --repo . --check` prints
   `DRIFT` for `openspec/INDEX.md` plus 61 `PROVENANCE - ... no '## <package>'
   section` findings; the old pin's copy of the same tool prints `DRIFT` only.
   The `61` is right. The sentences explaining it are not (finding 1 below).

3. **Scope and hygiene — PASS.** `git show --stat bffbb1e` touches four files
   and no `.devgate` path; the overlay is untracked in this worktree and clean
   at `6616fd90`. The `README.md` change is one dated line
   (`README.md:224`) inside the status section `## Where it is today`; the
   `## Latest alpha: v0.1.0-alpha.80` block at line 450 is untouched.
   `docs/claude-code.md:100` now says framework `VERSION` 1.11.2 plus
   unreleased changes, which is what the tip carries. `docs/RELEASING.md` is
   not in the diff, and the failure-registry discipline that depends on the
   tool's interface is safe to leave alone: `scripts/log_failure.py` is the
   same blob `cb52dec847c9c31223f041373d2fd3353806f42e` at the old pin, at the
   tag and at the tip, no commit in `3990af58..6616fd90` touches it, and its
   flags still contain no `--evidence`, `--spec-path` or `--regression-test`.
   No tag moved: all 81 local tags equal the remote refs. No task box is ticked
   (no added `[x]` line in the diff).

4. **Findings are honest — FAIL on ownership, PASS on substance.** The four
   findings are recorded as reported and none is fixed silently: the 61
   provenance findings are measured and owned, the `openspec/INDEX.md` drift is
   carried, the retirement-script lag is owned by the collaborative-slices
   partition, and the nvdriver fail-closed story is stated as a refused
   identity rather than a retry into green. Two of the four are imprecise; see
   findings 1 and 3. The window arithmetic holds:
   `python3 -B scripts/check-release.py` reads
   `PASS count=4 limit=5 remaining=1 latest=v0.1.0-alpha.80
   head=bffbb1e72854ea627b56b892aa039ffddd0503be next=v0.1.0-alpha.81`, so one
   further commit would reach `limit=5` and force the cut, as the author says.
   The abandoned lane is retired, not dangling:
   `git ls-remote origin 'refs/heads/work/2026-12-31-aiggp-pin'` returns
   nothing, and the reviewed branch is pushed at exactly
   `bffbb1e72854ea627b56b892aa039ffddd0503be`.

## Findings, by severity

1. **The provenance finding's derivation is false, and it invents a
   sub-finding with an owner.** The record says
   "64 active change packages against 7 sections in `openspec/SHA-PROVENANCE.md`,
   so 61 packages have no ... section", and then "The file also carries 4
   sections for packages that are no longer active", with the file's maintainer
   as their owner. Measured: `openspec/SHA-PROVENANCE.md` has seven `##`
   headings, of which three are package sections (`product-efficiency`,
   `alpha-release-discipline`, `minicpm5-packed-moe`) and all three are active
   packages, and four are non-package headings (`How to read the table`,
   `Summary`, `Manifest`, `What this does not do`). `64 - 3 = 61`, so the
   count is right and the arithmetic as written (`64 - 7`) is wrong. There are
   **zero** stale package sections, and the gate has no stale-section check at
   all: `check_provenance` only iterates active packages and reports a missing
   section, a missing `Authored-at`, a missing full-hex `Authored-against` and a
   missing `### Citations` block. So the four "sections for packages that are
   no longer active" are the four non-package headings, and the owner
   assignment is for work that does not exist. Remedy: state 3 package sections
   against 64 active packages -> 61 missing, and drop the stale-section clause
   and its owner, or replace it with a check the gate actually performs. The
   sentence carries a `[measured]` label; no command produces the `7` or the
   `4`.

2. **The carried `openspec/INDEX.md` drift has no owner.** The record calls it
   pre-existing and unchanged, and it is both, but a finding carried forward in
   a new record still needs an owner under the four-findings requirement. It has
   none here, and the baseline note it points to
   (`docs/qa/2026-12-30-aiggp-gates-debt.md`) does not document `spec-index` at
   all: its red-gate list is semantic-scan, secret-scan, charset, manifest-join,
   proof-gate and completion-audit, so the seventh red row's debt lives nowhere
   with a name against it. Remedy: one clause naming the owner and the remedy
   location (`python3 scripts/spec_index.py --write`, re-derived from the tree,
   not run from this record).

3. **"One upstream revision behind" understates the retirement-script lag, and
   the shipped copies pin an older commit than the record implies.** The record
   and `docs/claude-code.md` both say the three branch-retirement scripts are
   "one upstream revision behind". Measured: `scripts/retire-work.sh`,
   `scripts/finish-work.sh` and `scripts/check-work-branches.py` in this
   repository are byte-identical to the framework's copies at
   `0dc093d4565f02f584d2a5a3b114cf9775c82026` and differ from the tag and the
   tip by 93, 16 and 54 diff lines. Three commits touch them in the pin range
   (`0dc093d4`, `b7814f05` the v1.11.0 release, `0176689c`, `30faf2fc`), so the
   copy sits three commits behind the tip, not one. The substantive delta is
   one revision of the retirement protocol, so the phrasing is defensible, but
   the record should name `0dc093d4` as the revision the local copies match so a
   reader can tell which behavior the shipped scripts have. Severity: low; the
   owner is already named.

4. **Commit-message row count is off by one.** The message calls
   `docs/qa/2026-12-31-aiggp-pin-bump.md` "the 31-row before/after table"; the
   table has 32 data rows (23 OK + 7 FAIL + 2 NOT_RUN). The file itself is
   correct; only the message misstates it. Severity: cosmetic, but the message
   is provenance text.

5. **Observation, not a defect: the repository's vendored
   `scripts/topology_hygiene.py` is not the overlay's.** The suite drives the
   overlay copy, which is why the row is unaffected, but the repo's own copy
   (used by `docs/TOPOLOGY-HYGIENE.md` and by hand runs) differs from both pins
   and predates the tip's exit-3 blocker change described in the record. No
   action required by this change; noted so the next lane does not assume the
   two copies agree.

## Identity and reproduction notes

- Battery: `DEVGATE_ROOT="$PWD/.devgate" NVDRIVER_SOURCE=<own fresh full clone>
  python3 -B scripts/rebuild.py -- bash scripts/run-aiggp-gates.sh` at
  `bffbb1e72854ea627b56b892aa039ffddd0503be`; run-start and post-run nvdriver
  identity both `5a4be19dc062c9cf974b09ce052a1e357562ca4f` (no drift during the
  run), rust `1.101.0` `4fe83d837d4fb63f0c49e9bf5c74ea07cb8ced25`. The wrapper
  returned the child's status (1) after both identities and the engine
  HEAD/branch/cleanliness checks passed; a red row set is a result, not a
  wrapper failure.
- The record's nvdriver story (`2ba8066d` run start, upstream advanced to
  `db950189` mid-run, refused identity, re-run from the advanced source) is
  fail-closed and cannot be re-measured now; upstream is `5a4be19` today. Its
  claim is consistent with the wrapper's behavior, which reports drift as FAIL
  and never as green.
- `python3 -B .devgate/scripts/gen-checksums.py verify --repo .`:
  `VERIFY OK — 124 checksums match`, gate-report `1264 checked`.
  `openspec validate --all --strict`: `64 passed, 0 failed (64 items)`.
  `cargo test --locked --test citation_policy`: 4 passed.
- Overlay states seen at review time, matching the record's refresh list: this
  worktree and the integration lane at `6616fd90`; the finished request-id lane
  at `6616fd90`; the tested-before-done and GPU-battery lanes left at
  `3990af58` as recorded.
- Review-side temporary clones and trees (throwaway clones, target and temp
  roots under the system temp directory, including the old-pin worktree) were
  removed after the measurements. This note is the only file this review added,
  and it is left uncommitted. The path is not named here for the same reason the
  redaction below exists.

## Follow-up confirmation, `acb656a5cfb9e0459db976619b9b5e092071f926`

Verdict on the remediated tip: **CONFIRMED PASS**.

Commit `acb656a5cfb9e0459db976619b9b5e092071f926` on
`work/2026-12-31-aiggp-pin-b`, three commits over the reviewed
`bffbb1e72854ea627b56b892aa039ffddd0503be`: `032b545` (the record's provenance
derivation and the findings' owners), `0e8eb4b` (the redaction), `acb656a` (the
lag clause in `docs/claude-code.md`). Every finding above is closed on the
record, and the pin, the gate table and the scope are untouched.

### The major finding is fixed

`docs/qa/2026-12-31-aiggp-pin-bump.md` now states the derivation I measured:
"64 active change packages against 3 package-section citations in
`openspec/SHA-PROVENANCE.md` (`product-efficiency`,
`alpha-release-discipline`, `minicpm5-packed-moe`), so 64 − 3 = 61 packages have
no `Authored-at` date, full-hex `Authored-against` and `### Citations` block".
Re-verified at this tip: `ls -d openspec/changes/*/` is 64, the three named
headings are exactly the package sections in the file, and
`python3 -B .devgate/scripts/spec_index.py --repo . --check` still prints 61
`no '## <package>' section` findings. The note now also states the gate's rules
as the code implements them — a `## <package>` section, an `Authored-at` ISO
date, a full-hex `Authored-against` and a full-SHA citation under
`### Citations` per active package, plus the whole-file full-40-hex rule — and
it says explicitly that the file's other four `##` headings are not package
sections and that no check reads them. The stale-section claim and its invented
owner are gone: no form of it survives in the record, `docs/claude-code.md` or
the README.

### Owners and the lag statement now match the blobs

The carried `openspec/INDEX.md` drift has an owner (lead, the index file's
owning surface) and a remedy location, regenerated with the gate's own `--write`
and reviewed as a diff rather than run from the record. The record also states
correctly why the 2026-12-30 note could not have supplied one: that note's
red-gate list does not name `spec-index`. The retirement lag is now the measured
fact — byte-identical to the framework copies at
`0dc093d4565f02f584d2a5a3b114cf9775c82026`, three upstream commits behind the
tip (`b7814f0513c10d28292bb8d83ab0c7838a68f579`, `0176689c…`, `30faf2fc…`) —
in both the record and `docs/claude-code.md`, and the row count is corrected
in-note to 32 data rows with the message's 31 recorded as history that is not
rewritten.

### Redaction and scope

A path-pattern grep for temp, mount and home prefixes (absolute-path tokens,
including the tilde and drive-letter forms) over
`openspec/changes/product-evidence/reviews/*.md` is clean after this update, and
the placeholder ("a temporary directory at the system temp root") keeps the
sentence's meaning: the probes ran outside the checkout. I redacted the same
kind of path from this note's own reproduction section, which the author could
not see while the note was untracked.
`git diff bffbb1e..acb656a --stat` shows exactly three files —
`docs/qa/2026-12-31-aiggp-pin-bump.md`, `docs/claude-code.md` and
`openspec/changes/product-evidence/reviews/2026-12-31-n1-merge.md` — so
`CONTRIBUTING.md:386` still carries the full pin, the `README.md` status line is
unchanged, no gate table number moved (the record's revision is still
`cd8ac69`, 32 rows, `23 OK, 7 FAIL, 2 NOT_RUN`) and the tracked tree is 1483
files at both tips.

### Gates at the new tip

- `python3 -B scripts/check-release.py`, exact line:
  `FAIL: cadence overrun: count=7 since v0.1.0-alpha.80 reached limit=5; create v0.1.0-alpha.81 now, without rewriting history`
  (exit 1). The window is past the limit, so the lead cuts `v0.1.0-alpha.81` in
  the same landing; this is the release step, not a defect in the change.
- `python3 -B .devgate/scripts/gen-checksums.py verify --repo .`:
  `VERIFY OK — 124 checksums match`; gate-report `1265 checked`, the extra file
  over the record's 1263 being the record itself plus this untracked note.
- `cargo test --locked --test citation_policy`: 4 passed.
