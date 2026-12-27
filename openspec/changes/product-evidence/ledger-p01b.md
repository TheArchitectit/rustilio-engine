# P0.1b ledger entry - pin restatement, history and inspection record

**Status:** P0.1b working record; documentation only. This is the P0.1b extension
to the accepted P0.1a ledger (SL-0001, integration
`1c138bc84bfbcafa3a6ccc56f1bfb440c55cd2ee`). It restates the pin; it does not
move it.
**Recorded:** 2026-12-27.
**Authoring tip:** `1820a6faa7e6a807beddfc1f2e8f2354fb57dbc2`
(2026-12-27T18:10:41Z, subject "CLAUDE.md: close the process gaps the compliance
review found"). This tip is drift evidence, not the baseline.
**Scope:** the corpus freeze only; the first execution is recorded in decisions.md section 7, no download, no hardware, driver, device or CI
action. Every fact names a path and a revision. A document is not a measurement.

## 1. Baseline revision

| Item | Public identity | Role |
| --- | --- | --- |
| Evidence tree | `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5`; tree `fadc8872b0e10858efb96555345068954fee97d8`; 2026-12-25T02:15:35Z; subject "Wire the AIGGP gate overlay and register the size policy" | The immutable baseline; pre-scrub label `188dfde` |
| Docs-only successor | `258b785db9ba3a2cedd95996c3157655021e5675`; tree `2ffc8446403a1d22cc9d2a7122e740ae07e8c273`; 2026-12-25T03:03:07Z; subject "Add precommit review snapshots with verified HEAD distinctions" | Snapshot evidence only; **not** the baseline; pre-scrub label `582794f` |
| Audit-only successor | `6a8ef2c7143326d79bc1732b2d65b370d5ff9371`; tree `383927b4c12b3bc09a2cea0501d9c0d0f8c18031`; 2026-12-25T03:25:32Z; subject "Audit the 293 baseline documents and distinguish gaps from execution evidence" | Review evidence only; **not** the baseline; pre-scrub label `80db0c9` |

The pre-scrub ids `188dfde`, `582794f` and `80db0c9` no longer resolve in this
repository: `git cat-file -t 188dfde` returns "fatal: Not a valid object name".
The public ids above are the only accepted translation. Rebaselining is a new
dated entry; this entry and the pin are never overwritten, and no snapshot,
docs-only tree, branch tip or working tree becomes the baseline by implication.

## 2. Post-pin provenance correction

The P0.1b manifest cites `docs/review-2026/local-models.md`,
`docs/review-2026/gaps.md`, `docs/review-2026/platform-charter.md` and
`openspec/changes/local-inference-2026/design.md`. Measured 2026-12-27:

| Path | `git cat-file -e 1ad0c7c:<path>` | Added at | Read here at blob |
| --- | --- | --- | --- |
| `docs/review-2026/local-models.md` | exit 128 (absent) | `4402c5433cb73d35ea24bac423b7fd91a114c02b`, 2026-12-25T03:32:57Z | `9af7285f07c47c76d19f56409bd15683e6c9ef7b` |
| `docs/review-2026/platform-charter.md` | exit 128 (absent) | `4402c54`, 2026-12-25T03:32:57Z | `d294ebbc8d5e252b604a51d05d60132492d8176d` |
| `docs/review-2026/gaps.md` | exit 128 (absent) | `0a71ba5bac476d79a6733d6819b5b47e3079bfba`, 2026-12-25T03:52:25Z | `c60d54507345ee33f3cfeec5b720d2f775ec5632` |
| `openspec/changes/local-inference-2026/design.md` | exit 128 (absent) | `0a71ba5`, 2026-12-25T03:52:25Z | `3ae67e9a4f331576fbbf5fdec6e6428e5bb18381` |

Consequence: the review and planning documents are **post-pin evidence**, not
baseline facts. `local-models.md` still carries the header "Repo-relative
citations are read at baseline `188dfde`", which is wrong about its own
provenance; the correction is recorded here and in
[portfolio-manifest.md](portfolio-manifest.md) Sec. 1, and the source file is left
unchanged in this slice so the owning review line can apply it. The pin is
unchanged and no review fact is relabelled as baseline.

Pinned architecture context comes from `docs/architecture.md`, which exists at
the baseline. The portfolio facts are `inspected` at the post-pin blobs above.

## 3. Historical refs - history, not merge candidates

| Ref | Tip and date | Role and why it is history |
| --- | --- | --- |
| `origin/work/queue-wave2` (historical label `gh/queue-wave2`, earlier tip `37d35e86c7cc61e5f2b6fb68b9ecd8dab94c5fe6`) | `c82c1361f1205b29e785e840039473653795b25f`, 2026-12-25T00:45:22-06:00 | Off-baseline queue-wave2 automated-run branch: runs, queue logs and 196 changed paths. It is a run record, not a source of the baseline. |
| `origin/work/openspec-automated-run` (historical label `gh/openspec-automated-run`) | `2f48f3c70173b3ce40216c83735c348e43f1dfe4`, 2026-12-24T10:29:23-06:00 | Off-baseline requirement-ID tagging branch with 131 changed paths. An ID pass would have to be re-authored, not merged. |
| `origin/work/openspec-overnight` (historical label `gh/openspec-overnight`) | `ef99e8ec645046f6ed764c3ae829712014e2f67b`, 2026-12-24T08:29:37-06:00 | Off-baseline queue/overnight documentation branch with 58 changed paths. History only. |
| Docs-only successor | `258b785`, 2026-12-25T03:03:07Z | Adds the nine review snapshots; no baseline tree fact. |
| Audit-only successor | `6a8ef2c`, 2026-12-25T03:25:32Z | Adds the seven audit notes; no baseline tree fact. |
| Working tree | clean at authoring before this entry | Local metadata is not evidence; never the baseline. |

## 4. Overlapping-file set and per-file disposition

Definition: the shared overlap is every path changed in **at least two** of the
three historical branches relative to the baseline `1ad0c7c`. It is 48 files.
The full per-branch change lists are 196 (queue-wave2), 131 (automated-run) and
58 (overnight); a path changed in only one branch is that branch's history and
is also not a merge input.

**No automatic merge is safe.** A cherry-pick, three-way merge or branch-tip
fast-forward would carry unrelated queue, ID-tagging, configuration and engine
edits across a gate boundary. The current main-line file is authoritative for
every path below; a still-needed change is re-authored on the current tip and
gated separately. No hunk is taken by merge.

Disposition codes: **H** = history only; current main-line file stays
authoritative; no hunk taken. **X** = history only and explicitly excluded for
the stated reason.

| Path | Disposition | Note |
| --- | --- | --- |
| `.gitignore` | H | Branch configuration is history; current policy governs. |
| `.guardrails/failure-registry.jsonl` | H | Branch registry state is history; the current registry is authoritative. |
| `.guardrails/prevention-rules/pattern-rules.json` | H | Branch rule set is history; current rules govern. |
| `.guardrails/scope.json` | H | Branch scope is history; current scope governs. |
| `Cargo.lock` | H | Branch lock state is history; never merge a lock. |
| `Cargo.toml` | H | Branch manifest state is history; re-author on the current tip. |
| `docs/DIGEST-FOLLOWUPS.md` | H | Historical queue document. |
| `docs/inkling2-native-index.md` | X | Branch copy is stale relative to the current file; do not merge (P0.1a finding). |
| `docs/qa/2026-12-24-cuda-device-parity-build-host.md` | H | Historical QA record; not baseline and not a cell. |
| `docs/qa/2026-12-24-nvrtc-generation-selection-build-host.md` | H | Historical QA record; not baseline and not a cell. |
| `docs/research/alternate-driver-support/01-nvdriver-platform.md` | H | Historical research note. |
| `docs/research/alternate-driver-support/05-spec-guardrails-aiggp.md` | H | Historical research note. |
| `openspec/AUTOMATED-RUN-QUEUE.md` | H | Off-HEAD run queue. |
| `openspec/changes/alternate-driver-support/sprint-plan.md` | X | Branch has forward-looking pointers; re-author, do not merge (P0.1a finding). |
| `openspec/changes/nvrtc-generation-selection/design.md` | H | Historical design state; current package is authoritative. |
| `openspec/changes/nvrtc-generation-selection/proposal.md` | H | Historical proposal state. |
| `openspec/changes/nvrtc-generation-selection/specs/nvrtc-generation-selection/spec.md` | H | Historical spec state; current spec is authoritative. |
| `openspec/changes/nvrtc-generation-selection/tasks.md` | H | Historical task state; no box moves by merge. |
| `openspec/proposals/tree-inventory/README.md` | H | Historical inventory proposal. |
| `openspec/proposals/tree-inventory/dispositions.md` | H | Historical disposition proposal; not a gate record. |
| `openspec/proposals/tree-inventory/id-map.md` | H | Historical ID map; not the current registry. |
| `openspec/proposals/tree-inventory/inkling2.md` | H | Historical inventory note. |
| `openspec/proposals/tree-inventory/misc.md` | H | Historical inventory note. |
| `openspec/proposals/tree-inventory/qwen36.md` | H | Historical inventory note. |
| `openspec/sprints/capabilities/alternate-driver-support.md` | H | Historical capability note. |
| `ops/ci/nvdriver-lane/evidence-template.md` | H | Historical lane template; no dispatch follows. |
| `scripts/check-openspec-branch.sh` | H | Historical branch check; current script governs. |
| `scripts/nvdriver/sprint02-baseline.sh` | H | Historical lane script; not a dispatch instruction. |
| `scripts/nvdriver/sprint03-evidence.sh` | H | Historical lane script; not a dispatch instruction. |
| `scripts/qwen36-answer-oracle.py` | H | Historical oracle; not re-run or merged. |
| `scripts/qwen36-chat-continuation-oracle.py` | H | Historical oracle; not re-run or merged. |
| `src/cuda.rs` | H | Branch engine edit is history; re-author and gate on the current tip. |
| `src/cuda_soname.rs` | H | Branch engine edit is history; re-author and gate. |
| `src/gguf.rs` | H | Branch engine edit is history; re-author and gate. |
| `src/inkling2.rs` | H | Branch engine edit is history; re-author and gate. |
| `src/inkling2/swa.rs` | H | Branch engine edit is history; re-author and gate. |
| `src/inkling2_tokenizer.rs` | H | Branch engine edit is history; re-author and gate. |
| `src/lib.rs` | H | Branch engine edit is history; re-author and gate. |
| `src/local_chat_api.rs` | H | Branch engine edit is history; re-author and gate. |
| `src/main.rs` | H | Branch engine edit is history; re-author and gate. |
| `src/nvrtc_compat/discovery.rs` | H | Branch engine edit is history; re-author and gate. |
| `src/nvrtc_compat/mod.rs` | H | Branch engine edit is history; re-author and gate. |
| `src/qwen36_chat.rs` | H | Branch engine edit is history; re-author and gate. |
| `src/qwen36_tokenizer.rs` | H | Branch engine edit is history; re-author and gate. |
| `src/strata_native_index.rs` | H | Branch engine edit is history; re-author and gate. |
| `src/strata_native_index/first_local_visit.rs` | H | Branch engine edit is history; re-author and gate. |
| `src/strata_native_index/text_runtime.rs` | H | Branch engine edit is history; re-author and gate. |
| `tests/cli.rs` | H | Branch test edit is history; re-author and gate. |

Per-file dispositions are policy decisions about the historical merge, not
claims about the content of each branch hunk. The two **X** rows are the only
explicit content exclusions; every other path is governed by the current
main-line file and a fresh re-author if a change is still needed.

## 5. Snapshot index - why each snapshot is history

All nine snapshot documents were added by the docs-only successor `258b785` and
were read at the audit-only tree `6a8ef2c` (2026-12-25T03:25:32Z), where their
blobs are the reviewed copies. None is baseline: each describes work that
happened off the baseline line, each was committed after the pin, and none is a
merge candidate. The historical ref labels they retain no longer identify a
current branch.

| Snapshot | Scope | Why it is history | Treatment |
| --- | --- | --- | --- |
| `logs0.md` | queue-wave2 automated runs, indices 0-13 | Run logs from an off-baseline branch, added post-pin | Off-HEAD evidence; not baseline |
| `logs1.md` | queue-wave2 automated runs, indices 14-27 | Same off-baseline run record | Off-HEAD evidence; not baseline |
| `logs2.md` | queue-wave2 automated runs, indices 28-41 | Same off-baseline run record; the llama.cpp pin here is a review observation | Off-HEAD evidence; not baseline |
| `logs3.md` | queue-wave2 Wave 4/5 logs, items 33d-39 | Same off-baseline run record | Off-HEAD evidence; not baseline |
| `logs4.md` | queue-wave2 item 39 tail | Same off-baseline run record | Off-HEAD evidence; not baseline |
| `queues.md` | openspec run/overnight queue docs | Queue documents for off-baseline branches, added post-pin | Off-HEAD evidence; not baseline |
| `research.md` | research documents | Research notes from off-baseline branches | Off-HEAD evidence; not baseline |
| `spec-diffs.md` | off-branch spec/document deltas | Deltas produced off the baseline line; not a reviewed spec state | Review evidence; not baseline |
| `wave.md` | queue-wave2 wave documents | Wave documents for an off-baseline branch | Off-HEAD evidence; not baseline |

The snapshot counts are the review's reported counts. The files retain
historical ref labels that no longer resolve; those are evidence labels, not
pins.

## 6. Exact inspection commands and revisions

All commands are read-only. They were run in a clean worktree at
`1820a6faa7e6a807beddfc1f2e8f2354fb57dbc2` unless a command names another
revision. Host, user and private paths are omitted by design.

### 6.1 Pin and provenance

- `git show -s --format='%H %T %cI %s' 1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5`
  -> `1ad0c7c... fadc8872... 2026-12-25T02:15:35Z Wire the AIGGP gate overlay and register the size policy`
- `git show -s --format='%H %T %cI %s' 258b785db9ba3a2cedd95996c3157655021e5675`
  -> `258b785... 2ffc8446... 2026-12-25T03:03:07Z Add precommit review snapshots with verified HEAD distinctions`
- `git show -s --format='%H %T %cI %s' 6a8ef2c7143326d79bc1732b2d65b370d5ff9371`
  -> `6a8ef2c... 383927b4... 2026-12-25T03:25:32Z Audit the 293 baseline documents and distinguish gaps from execution evidence`
- `git cat-file -t 188dfde` -> fatal: not a valid object name (pre-scrub id is retired)
- `git cat-file -e 1ad0c7c:<path>` for the four post-pin paths in Sec. 2 -> exit 128
  for each
- `git rev-parse 1ad0c7c:<path>` / `HEAD:<path>` -> blob ids recorded in Sec. 2
- `git log --diff-filter=A --format='%H %cI %s' -- <path>` -> the addition
  commits in Sec. 2
- `git show --stat --oneline 258b785...` -> nine snapshot files, 809 insertions
- `git show --stat --oneline 6a8ef2c...` -> seven audit files, 1,208 insertions

### 6.2 Overlap

- `git diff --name-only 1ad0c7c origin/work/queue-wave2 | LC_ALL=C sort`
- `git diff --name-only 1ad0c7c origin/work/openspec-automated-run | LC_ALL=C sort`
- `git diff --name-only 1ad0c7c origin/work/openspec-overnight | LC_ALL=C sort`
- `comm -12` pairwise, then `sort -u` -> 48 shared paths in Sec. 4
- `git log -1 --format='%H %cI %s' origin/work/<branch>` for the three tips in Sec. 3
- `git log -1 --format='%H %cI %s' 37d35e86` -> earlier queue-wave2 tip named in
  the P0.1a ledger

### 6.3 Inventory reads

- `git show 1820a6f:docs/review-2026/local-models.md` (blob `9af7285...`), sections
  2, 2.1, 3, 4 and 7
- `git show 1820a6f:docs/review-2026/gaps.md` (blob `c60d545...`), the portfolio
  table and GAP-001/GAP-002
- `git show 1820a6f:docs/review-2026/platform-charter.md` (blob `d294ebb...`),
  workload rows
- `git show 1820a6f:openspec/changes/local-inference-2026/design.md` (blob
  `3ae67e9...`), the owned-portfolio table and `design.md:225-262`
- `git show 1820a6f:openspec/SPRINTS.md`, owner ruling O-REV-9 and D-REV-3
- `git show 1820a6f:openspec/changes/product-evidence/specs/baseline-ledger/spec.md`
  and the two child briefs, for the contract shape

### 6.4 Validation (after the P0.1b files were added)

Run at the P0.1b evidence head `682f582` (the ASCII/index follow-up to
the declaration commit `674000e`); the final slice head adds only this
validation note.

- `openspec --version` (the pinned 1.14.3 installation, not the PATH
  installation) -> `1.14.3`
- `openspec validate --all --strict` (pinned 1.14.3) ->
  `63 passed, 0 failed (63 items)`
- `DEVGATE_ROOT=<AIGGP framework checkout>/.devgate bash scripts/run-aiggp-gates.sh`
  -> 24 OK, 2 FAIL (`proof-gate`, `completion-audit`), 6 NOT_RUN in the writer's
  environment; the independent audit measured 28 OK / 2 FAIL / 2 NOT_RUN with
  `typescript` and `pytest` present. The NOT_RUN difference is attributed to
  the gate environment (the audit's NOT_RUNs were `topology-hygiene` and
  `spec-state`, F6/N4); the cause is recorded as attributed, not proven. The two FAILs are the tracked reds in both, with no new FAIL
- `python3 <topology-hygiene helper> --tree --repo . --denylist <denylist>`
  -> clean (0 findings) on the P0.1b drafts; matched values are never printed

## 7. What this ledger entry does not establish

- It does not move the pin or promote a review document, snapshot or branch tip
  to baseline.
- It does not run, read or verify any model, and it records no digest.
- It does not admit a manifest row to a workload contract; every row stops at
  header-coverage.
- It does not tick a task box; the independent audit owns that, and its verdict
  is recorded separately.
