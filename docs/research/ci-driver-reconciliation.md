# Reconciling the CI/gates line with the driver line

- **Item:** Wave 5 / 38, "Reconcile CI/gates branch with driver branch". Output:
  a merge/rebase note. Gate: all four CI checks.
- **Lines:** `work/native-gates-and-bench` (the CI/gates line) and
  `work/queue-wave2` (the driver line, branched off
  `research/alternate-driver-support`).
- **Status:** the reconciliation is **measured** — merge base, conflict set,
  per-file resolution and the two probe runs below are all real results from this
  tree. The merge itself was **not** performed and no branch was rewritten; the
  four-CI-checks gate is **NOT_RUN** on the driver line with the exact blockers in
  the last section.
- **Scope:** `git` inspection, `git merge-tree` into a throwaway object (no refs
  touched), one `git archive` extract under
  `/mnt/data/build-host/tmp/opencode/gates-probe`, one OpenSpec probe under
  `/mnt/data/build-host/tmp/opencode/merge-probe`, and the local workflow lint. No
  device, driver, module, service, GPU or download. No CI run was triggered.

## The two lines, measured

| | CI/gates line | Driver line |
| --- | --- | --- |
| Branch | `work/native-gates-and-bench` | `work/queue-wave2` |
| Head at this run | `3614cc4` | `f46f0bb` |
| Head at the refresh (see "Refresh" below) | `3614cc4` | `1f389e6` |
| Commits since the merge base | 10 | 48 at the first pass; **75** at the refresh |
| Layered on | `main` | `main` → `research/alternate-driver-support` (19 commits) → queue commits |
| Adds | `.devgate` gitlink + `.gitmodules`, `.guardrails/` overlay, `ops/ci/runner/Containerfile`, `drift-scan.yml`, the five CI workflows, `openspec/changes/speculative-cpu-verifier/`, dense-FFN research and bench docs | `cuda-nvdriver.yml` + `ops/ci/nvdriver-lane/` (driver lane), `docs/ci.md`, `scripts/lint-workflows.py`, five adapted workflows, and the dense/quant/NVRTC work of items 15–37 |

Merge base for both: `fed1fd5` — which is also `origin/main`'s head. Neither line
has integrated the other, and `main` has not advanced since both forked.

## Merge simulation

```
git merge-tree --write-tree --name-only origin/work/native-gates-and-bench HEAD
```

Exit 1, result tree `dc66004` at `f46f0bb`, and `c143f42` at the refresh. In both
cases the merge touches the same six paths with conflicts and auto-merges the
rest:

| Path | Conflict kind |
| --- | --- |
| `.github/workflows/ci.yml` | add/add |
| `.github/workflows/guardrails-compliance.yml` | add/add |
| `.github/workflows/secret-validation.yml` | add/add |
| `.github/workflows/specs.yml` | add/add |
| `docs/ci.md` | add/add |
| `.gitignore` | content |

**Why every CI file conflicts.** `origin/main` carries a `.github` tree that is
*empty of files* (`git ls-tree origin/main .github` → tree `38270b5`;
`git ls-tree -r` → no entries). Both lines therefore *created*
`.github/workflows/*` independently, so git sees two unrelated additions at the
same paths and cannot choose. This is not textual drift that a three-way merge can
absorb; each of these files needs a decision.

Auto-merged but not conflict-free in meaning: `README.md` (+2, a link to
`docs/ci.md` and the benchmark doc), `docs/inkling2-native-index.md` (+20), and
two one-line `# guardrails-allow PREVENT-003` markers in
`scripts/qwen36-answer-oracle.py` and `scripts/qwen36-chat-continuation-oracle.py`.
Those markers are DevGate pattern-scan suppressions: inert on this line because
there is no `.devgate/` scan, and worth keeping because they are exactly what the
scan will need once the submodule lands.

## Resolution rule per conflicted path

The deciding rule is not "ours" or "theirs" per file. It is: **the driver line's
file wins wherever the two policy sets overlap, and the gates line's cell is
imported only when the asset that cell depends on is also imported.** Both
workflows' authors documented the same four divergences; the driver version is a
strict superset of policy, and the gates version is a superset of *assets*.

| Path | Resolution | Why |
| --- | --- | --- |
| `.github/workflows/ci.yml` | Keep the driver version. Do **not** import the exact `rustc 1.100.1` grep until `ops/ci/runner/Containerfile` lands on the merged line; do **not** swap the explicit steps for `bash scripts/check-local.sh` until `src/strata_native_index/gqa.rs:148` is rewritten. Both actions are conditional, and both conditions are recorded in `docs/ci.md`. | The gates version calls `check-local.sh`, which is red on the driver line for one pre-existing lint, and pins a toolchain no image on this line provides. |
| `.github/workflows/specs.yml` | Keep the driver version (`@fission-ai/openspec@1.13.0`, three `.devgate` steps printing `NOT_RUN` with the exact missing path). Adopt 1.14.3 only as a reviewed bump **with** the strict-validation negative control re-run in the same change. | The pin and the negative control are a pair; bumping the CLI without the control would trade a known gate for an unproven one. Measured below: this tree validates under 1.13.0. |
| `.github/workflows/guardrails-compliance.yml` | Keep the driver version: it carries `timeout-minutes` on all five jobs, `submodules: false`, and a `workflow_dispatch` trigger. | The gates version has no timeouts and no dispatch; on a self-hosted lane both are what the driver line's own lint requires (see the lint probe). |
| `.github/workflows/secret-validation.yml` | Keep the driver version (pinned gitleaks over the pushed range when `.devgate` exists, plus the blocking committed-`.env` check that always runs). | Same reason: it keeps the always-on blocking check and records the scanner as `NOT_RUN` instead of silently green. |
| `docs/ci.md` | Keep the driver version (136 lines) as the base and rewrite its divergence table to post-merge truth. Do not paste the 61-line gates version over it. | The gates doc describes the pre-adaptation state; the driver doc is a superset in coverage but its "divergences from `work/native-gates-and-bench`" table becomes wrong the moment the merge lands. |
| `.gitignore` | Keep the driver version, **minus the `.devgate/` line added at `1f389e6`** once the incoming `.devgate` gitlink lands. | Re-measured at the refresh: the driver file is still a superset of every gates entry (`/target/`, `*.ptx`, `.env`, `.env.*`, `!.env.example`, `*.pem`, `*.key`) — the gates-only set is empty — plus `/node_modules/`. The new `.devgate/` line is not a union member: it exists to keep a local untracked scanner checkout out of commits, and it contradicts the submodule pointer the gates line delivers. Ignoring a path that will carry a gitlink hides the submodule working tree from contributors while leaving the pointer in history. |

### Incoming assets that are not conflicts

| Incoming path | Disposition on merge |
| --- | --- |
| `.devgate` gitlink, `.gitmodules` | Lands as a submodule pointer, not a checkout. Merging does not clone it; nothing in this repository may clone it unattended. Until it is populated, every `.devgate` step must keep its `NOT_RUN` branch and the lint keeps enforcing that. |
| `.guardrails/{scope.json,secret-allowlist.json,failure-registry.jsonl,openspec/gate-config.json}` | Lands. The registry needs one explicit check: the gates file is **0 bytes** and the driver file now carries `FAIL-b6334b72` (930 bytes, `c342eaf`). `git merge-tree` resolves this to the driver content (`c143f42:.guardrails/failure-registry.jsonl` → 930 bytes), so the merge is safe **as measured** — but a "take theirs" for the whole overlay directory would silently delete the build-host failure record. The merged overlay is the union of seven paths: the four incoming plus the driver's own `prevention-rules/pattern-rules.json` and `spec-dispositions.json`. Overlay content is inert without the scanners, but it is the configuration the scanners will read, and `tests/driver_lane_policy.rs` already enforces the overlay's rules on this line. |
| `ops/ci/runner/Containerfile` | Lands. This is the asset that makes the exact `rustc` pin legitimate; `docs/ci.md` "Runner image requirements" already lists it as a follow-up. |
| `.github/workflows/drift-scan.yml` | Lands **with** `.devgate`, otherwise it is a nightly timer with no scanners. The driver lint allows `schedule` only in this file, so it passes lint either way; the question is whether it can *do* anything. Keep it out until the submodule is populated, as `docs/ci.md` already says. |
| `openspec/changes/speculative-cpu-verifier/` (4 files) | Lands. Probed valid against this line's tree — see below. |
| `docs/research/dense-ffn-{splitting,efficiency-levers}.md`, `docs/benchmark.md`, `docs/qa/2026-12-24-smollm2-*` | Land. Same subject matter as items 18/22/24 on this line, different files, no textual conflict. Review for duplicate conclusions, do not delete either side blind. |
| `scripts/{bench-smollm2-cpu.sh,poc-ffn-bank-ceiling.py,check-inkling2-first-repeat.sh,inkling2-first-repeat-captures.tsv}` | Land. They are the gates line's versions of the SmolLM2/repeat-gate work; this line has `scripts/bench-smollm2.sh`, `scripts/check-bank-ceiling.sh`, `scripts/check-repeat-l6-capture.sh`. Two script families for one job — a follow-up, not a merge blocker. |

## Probe 1 — the driver lint against the gates tree

```
git archive origin/work/native-gates-and-bench | tar -x -C /mnt/data/build-host/tmp/opencode/gates-probe
python3 scripts/lint-workflows.py --root /mnt/data/build-host/tmp/opencode/gates-probe
```

Result: **14 findings across 5 workflows, exit 1** — every one of them real:

- 8 × missing `timeout-minutes` (all five `guardrails-compliance.yml` jobs, both
  `secret-validation.yml` jobs, `drift-scan.yml`'s job — `specs.yml`'s job has
  one);
- 6 × a `.devgate/` step with no `NOT_RUN` note in the same step
  (`drift-scan.yml` step 3, `secret-validation.yml` steps 2 and 5, `specs.yml`
  steps 5–7).

This is the single most useful result in this note: **a "take theirs" merge of the
workflow files would be red on this line's own item-26 gate**, and the four
conflicts cannot be resolved file-by-file by picking a side. The driver versions
are the only ones that pass the driver lint, and the gates cells they replaced
have named conditions for coming back.

## Probe 2 — OpenSpec, both trees and the union

| Tree | Command | Result |
| --- | --- | --- |
| Driver line (41 items) | `openspec validate --all --strict` | 41 passed, 0 failed |
| Gates line, extracted | same | 40 passed, 0 failed |
| Union probe: this line's `openspec/` + the gates `speculative-cpu-verifier` change | same | **42 passed, 0 failed** |

The incoming change validates against the driver tree under the driver's pinned
CLI (1.13.0), so the OpenSpec half of the merge is a clean add. The counts are not
arithmetic guesses — the change directories were compared directly:

- driver only: `alternate-driver-support`, `nvrtc-generation-selection`;
- gates only: `speculative-cpu-verifier`;
- shared: 39, union 42. The gates line's 40 is 39 shared + 1 new; this line's 41
  is 39 shared + 2 it took from the driver research.

## Direction: merge the gates line into the driver line

Merge, not rebase, and in that direction:

- **Rebase is out** because it would rewrite 48 published commits on a branch
  another PR (`#2`) is open against, and because `work/native-gates-and-bench` is
  a shared line too. Rewriting either is a contract violation.
- **Direction** is gates → driver because the driver line is the long-lived line
  (it carries the queue, the driver lane and the merged research), and because the
  gates line's 10 commits are an asset drop whose integration is exactly the
  per-file rewrite above. The reverse direction would ask the gates line to absorb
  the driver lane and 48 commits of work it has no context for.
- **Not now, and not unattended.** The merge needs the six conflict resolutions
  above plus a post-merge run of the local gate block *and* the four lane checks.
  Doing it inside a queue item and then discovering a red lane check would violate
  the one-item rule.

Exact commands, for the owner or a dedicated item — none were run here:

```sh
git switch work/queue-wave2
git merge --no-ff --no-commit origin/work/native-gates-and-bench
# resolve the six paths per the table above, then:
git checkout HEAD -- .github/workflows/ci.yml \
  .github/workflows/specs.yml \
  .github/workflows/guardrails-compliance.yml \
  .github/workflows/secret-validation.yml \
  .gitignore docs/ci.md
# .gitignore conflict resolution, minus the ignore line that contradicts the
# incoming .devgate gitlink (added at 1f389e6, see the resolution table):
sed -i '/^\.devgate\/$/d' .gitignore && git add .gitignore
# keep the incoming .devgate/.gitmodules/.guardrails/ops/ci/runner/openspec/docs/scripts,
# excluding .github/workflows/drift-scan.yml until .devgate is populated:
git rm --cached .github/workflows/drift-scan.yml
bash scripts/check-local.sh            # expected red at gqa.rs:148; that is the known cell
cargo fmt --all -- --check && cargo test --locked && cargo test --locked --all-features
cargo clippy --locked --all-targets --all-features -- -D warnings -A clippy::needless_range_loop
cargo build --locked --release --all-features
openspec validate --all --strict       # expect 42 items
python3 scripts/lint-workflows.py      # expect 0 findings
git commit -m "merge: reconcile the CI/gates line with the driver line"
```

Rollback before the commit is `git merge --abort`; after it, `git reset --hard
HEAD^` on the queue branch only. Neither touches `main` or the driver-support
branch.

## Item gate — all four CI checks: NOT_RUN on the driver line

The four checks are `CI`, `Specs`, `Guardrails Compliance Check` and
`Secret Validation`. On the **gates** line they are green, measured:

| Run | Workflow | Head | Conclusion |
| --- | --- | --- | --- |
| 51658639744 | CI | `3614cc4` | success |
| 51658639727 | Specs | `3614cc4` | success |
| 51658639730 | Guardrails Compliance Check | `3614cc4` | success |
| 51658639728 | Secret Validation | `3614cc4` | success |

(all created 2026-12-24T20:07:40Z; the previous set at `285381d` is green too).
That green set is evidence for the *incoming* files, not for the reconciled line.
At the refresh the driver line has executed exactly one of the four — `CI`,
`workflow_dispatch`, run `51683259435`, head `46a2fa9`, **failure** — and
`gh pr checks 2` still reports "no checks reported on the 'work/queue-wave2'
branch".

Two blockers remain, both re-verified at the refresh:

1. **Every workflow triggers only on `main`.** Re-read at `1f389e6`: `ci.yml`,
   `specs.yml` and `secret-validation.yml` carry `branches: [main]` on both `push`
   and `pull_request`; `guardrails-compliance.yml` on `pull_request`. PR #2 ("Queue
   Wave 2 and hardware-gated work") targets `research/alternate-driver-support`, so
   no `pull_request` event matches any of them. The PR is `MERGEABLE` and simply has
   no checks.
2. **The only remaining route is a dispatch, and the dispatchable job that matters
   is already a recorded red.** See the correction below: dispatch works, and the
   one workflow dispatched here fails at Clippy.

An unattended run may still not manufacture the gate: dispatching `CI` again would
be the retry the queue rules forbid ("a red gate is recorded, not retried into
green"), and dispatching only the other three would leave a conjunctive gate
incomplete while spending build-host lanes on a row whose lane execution belongs to item
39.

### Correction: `workflow_dispatch` *is* available on this branch

The first pass recorded dispatch as unavailable because `origin/main` carries no
`.github` files. That inference is wrong, and the branch's own history disproves it:
run `51683259435` is a `workflow_dispatch` run of `CI` on `work/queue-wave2`
(2026-12-24T23:04:58Z) and it executed the job — toolchain probe, formatting and both
test suites green, Clippy the only failure. Re-measured at the refresh:
`git ls-tree -r origin/main .github` still returns no entries, and all four workflows
are still `active` with dispatch IDs (`gh workflow list`: CI `466330961`, Guardrails
`466330958`, Secret Validation `466330959`, Specs `466330960`). The registered
workflow path works, so the gate is reachable from this branch without re-targeting
PR #2.

So the row's gate column cannot be satisfied by this run. The four checks are
reachable from here, but one carries a recorded red and the other three sit in item
39's lane budget. `openspec/AUTOMATED-RUN-QUEUE.md` keeps item 38 **unticked** for
that reason: the note exists, the verification it is conditioned on does not.

### What would turn the gate green

Cheapest first, revised by the correction above:

1. **Settle item 39's Clippy decision**, because `CI` is the one workflow whose
   dispatch is already recorded red. The other three have no recorded red on this
   line at all.
2. **Dispatch all four on this branch.** Proven available: `ci.yml` was dispatched
   here once (`51683259435`), and the other three are registered and `active` with
   dispatch IDs. Four checks then appear on `work/queue-wave2` with no branch
   content change and no PR action.
3. **Alternative, no longer required for dispatchability: re-target PR #2 to
   `main`** (or open a parallel PR with base `main`). The gates line used this route
   four times successfully; it changes no branch content either.
4. **Broaden the trigger lists** to include `research/alternate-driver-support` or
   the queue branch — unnecessary now that dispatch works, and it enlarges every PR
   gate in the repository plus the lint's trigger policy.

Only after the merge described above does the gate answer the right question
("do the reconciled checks pass on the driver line") rather than "do the incoming
files pass on their own line".

## Drift found in `docs/ci.md` (not edited by this run)

1. "`main` carries no `.github/` tree" — `main` carries an empty `.github` tree
   (`38270b5`). The operational conclusion (no dispatch, no workflows on `main`)
   is correct; the sentence is not.
2. "No workflow on this line has executed yet, and none can start from here" —
   still true at this run, now with the exact cause recorded above (PR base), not
   only the `main`-trigger cause.
3. The four divergence cells the doc lists (toolchain probe, Clippy step, OpenSpec
   pin, DevGate steps) are the *complete* set: the workflow diffs contain nothing
   beyond them, apart from the driver line's added workflow-lint dependency and
   the gates line's missing timeouts. That is worth stating, because it is the
   claim that makes the file-level resolution above safe.

## Refresh — second measurement pass, driver head `1f389e6`

The note said it should be refreshed only if either line moved, not rewritten. The
driver line moved: `f46f0bb` → `1f389e6` (48 → 75 commits since the base), including
`.guardrails/failure-registry.jsonl` gaining `FAIL-b6334b72` (`c342eaf`) and
`.gitignore` gaining `.devgate/` (`1f389e6`). The gates line (`3614cc4`) and
`origin/main` (`fed1fd5`) are unchanged, so the merge base did not move.

Everything below was re-measured on this tree; nothing was carried over by assertion.

| Measurement | First pass (`f46f0bb`) | Refresh (`1f389e6`) |
| --- | --- | --- |
| Merge base | `fed1fd5` | `fed1fd5` (unchanged) |
| `git merge-tree --write-tree` result | `dc66004`, exit 1 | `c143f42`, exit 1 |
| Conflicted paths | 6 | **the same 6** — the four workflows, `docs/ci.md`, `.gitignore` |
| `.gitignore` gates-only entries (union test) | none | none — the driver file is still a superset, now plus `.devgate/` |
| `.guardrails/failure-registry.jsonl` | not examined | gates 0 bytes, driver 930 bytes, merged keeps the driver entry |
| Workflow lint on the gates tree | 14 findings / 5 workflows, exit 1 | **14 findings / 5 workflows, exit 1** (identical list) |
| OpenSpec, gates tree | 40 passed | 40 passed |
| OpenSpec, union probe | 42 passed | **42 passed, 0 failed** |
| Runs on `work/queue-wave2` | none | one: `51683259435`, CI, dispatch, failure at Clippy |
| Workflow triggers | `main` only | `main` only (re-read per file) |
| `workflow_dispatch` reachability | recorded unavailable | **available — the first pass was wrong** (correction above) |

Unchanged conclusions: the direction and the per-file rule; the six conflicts need
decisions, not side-picking; a "take theirs" workflow merge is red on this line's own
lint; and the merge itself stays out of an unattended item. Changed conclusions: the
`.gitignore` resolution now has a `.devgate/` carve-out, the `.guardrails` overlay
needs the registry checked rather than assumed, and the gate is dispatch-reachable.

## Not claimed

- No merge, rebase, cherry-pick or branch rewrite was performed. No conflict was
  resolved in a working tree.
- No CI run was triggered, dispatched or claimed. The four green runs above are
  the gates line's, at `3614cc4`, quoted with IDs so they can be re-read.
- At the refresh: no workflow was dispatched, no branch or PR was touched, and run
  `51683259435` predates the refresh and is quoted, not produced. `Specs`,
  `Guardrails Compliance Check` and `Secret Validation` remain never-dispatched on
  this branch; that they are dispatchable is read from `gh workflow list`, not shown
  by a run.
- No post-merge gate result: the union tree was never built, so the 42-item
  OpenSpec number is a probe of `openspec/` only, and no Rust gate has been run
  against merged code.
- No device, driver, module load, service restart, device reset, GPU work or
  weight download.
