# Baseline ledger — product evidence (P0.1a)

**Authored:** 2026-12-26, inside the `product-evidence` package (tasks 1.1–1.2,
Sprint 01 P0.1a). **Scope:** pin, reference provenance, snapshot index and
drift record. This file is a document deliverable, not a gate record: every P0
gate stays `NOT_RUN` under its own schema, and no task box is ticked by its
author — the independent reviewer adjudicates it.
**Safety:** documentation only. No model, weight or device read, no driver
action, no download and no execution beyond read-only `git` inspection. Every
git-derived statement below is `measured` (the command's own output at the
recorded date); statements about what a document says are `inspected`.
**Sanitation (D-REV-1):** repo-relative paths only. Hostnames, account names,
absolute private paths, serials and machine topology are held in the
gitignored `infra-info/` drop and never appear here or in this filename.

## 1. Pin record

| Field | Value |
| --- | --- |
| Baseline commit (the immutable evidence tree) | `188dfdea0f5a984d3d601fccac968eb017c4ef3e` (`188dfde`) |
| Commit date and title | 2026-12-25T02:15:35Z — "Wire the AIGGP gate overlay and register the size policy" (measured: `git log -1` at authoring) |
| Branch naming the pin at pin time | `research/alternate-driver-support` (inspected: `docs/review-2026/snapshots/logs2.md`, `:research.md`, `:wave.md` headers) |
| Full identity check at authoring | `git rev-parse 188dfde` resolves to the full 40-hex identity above, measured 2026-12-26 at authoring HEAD `658e70fd89a6b612c436a762aa76b449239089d7` |
| Rule | `188dfde` is the one baseline. Every downstream "at baseline" citation means a read of this tree. Rebaselining is a NEW dated entry in this ledger and never overwrites this one. |

### `582794f` is the docs-only successor, not a baseline

| Field | Value |
| --- | --- |
| Successor commit | `582794fc72b19f0fb77e66dae95a6e46bb49c48a`, 2026-12-25T03:03:07Z — "Add precommit review snapshots with verified HEAD distinctions" |
| Docs-only verification | Measured 2026-12-26: `git diff --name-only 188dfde..582794f` lists 9 files, all under `docs/review-2026/snapshots/`; `--stat` totals 809 insertions, 0 deletions. No source, spec or gate file is touched. |
| Consequence | `582794f` adds review-snapshot evidence only. A request that cites `582794f`, any snapshot, any branch tip or the working tree as baseline is recorded here as evidence or drift; the pin in section 1 stands, and any dependent gate stays `NOT_RUN` until a new dated ledger entry is approved. |

## 2. Evidence-class and coverage contract (binding this ledger)

- Exactly one evidence class per row, from `measured`, `inspected`,
  `inferred`, `unverified`. There is no fifth class. `NOT_RUN` is a gate
  disposition and is never used as an evidence class.
- Coverage state is a separate field (see the portfolio manifest);
  "complete", "partial", "absent" or "rejected" never changes a row's class.
- Every fact names its path and revision. Publisher and vendor claims are
  leads, not reproduced facts; they enter as `inspected` citations of what
  the source says, never as measured behavior.

## 3. Reference provenance

One evidence class per reference row; all retrieval was documentation
reading over HTTPS or pinned repo files already in this tree — no reference
engine was built or run for this ledger (P0 safety bounds).

| Reference | Role | Source and revision | Retrieval method | Evidence class | Tree citation |
| --- | --- | --- | --- | --- | --- |
| Strata | **Product parity target** — a parity workload definition, not an engine to run (Strata stays disabled and out of execution scope) | `https://github.com/Niko1221/Strata/releases/tag/v0.2.38`; tag date 2026-12-22 08:24:13 UTC; tag peels to `91eb3c22e7e3986030e2304a5d6c77d7672c3494` | Tagged README and `docs/RELEASE_GRID.md` read over HTTPS at the peeled commit, recorded in the engine-comparison review; parity rows transcribed into `docs/parity/strata-v0.2.38.md` | inspected | `docs/review-2026/engine-comparison.md:41`, `docs/parity/strata-v0.2.38.md` |
| Basalt | Secondary reference | `https://github.com/jesdga95/basalt/releases/tag/v0.11.0` — revision label `v0.11.0` as cited; no commit SHA is recorded in this tree (unknown field, deliberately not invented) | Release-tag URL cited by the architecture document; the linked content was not re-read for this ledger, so nothing beyond the citation itself is asserted | inspected | `docs/architecture.md:110` |
| llama.cpp | Secondary reference (operator/runtime comparison) | `https://github.com/ggml-org/llama.cpp/releases/tag/b13708`; rolling prerelease tag `b13708`, dated 2026-12-25T00:45:32Z (no semver) | Release tag/date recorded in the engine-comparison review; server/quantize/build docs read over HTTPS from linked moving `master` paths, not from `b13708` (no functional-doc commit identity is recorded) | inspected | `docs/review-2026/engine-comparison.md:33,297-301` |
| Ollama | Secondary reference (distribution/API layer; its version never pins the wrapped engine build) | `https://github.com/ollama/ollama/releases/tag/v0.40.26`, dated 2026-12-24 | Release tag/date recorded in the engine-comparison review; API docs read from `main` and compatibility/GPU docs from the live docs site, not from `v0.40.26` (no functional-doc commit identity is recorded) | inspected | `docs/review-2026/engine-comparison.md:33-34,55-62,297-301` |

Unknown fields the tree does not establish and this ledger does not supply:
Basalt's underlying commit identity, every reference's behavior on this host,
and any claim newer than the recorded tag dates ("latest" is not a fact this
ledger asserts).

## 4. Snapshot index — all `docs/review-2026/snapshots/*` are non-baseline evidence

Every file below was ADDED by the docs-only successor `582794f` (measured,
section 1) and audits off-branch or off-HEAD material. None of their content
exists at baseline `188dfde` (each file's own header states this
distinction); snapshots are supersession-labelled history, never baseline
inputs. One evidence class for the set: `inspected` (they are review records
read as documents; the commands their authors ran are not re-run here).

| Snapshot (repo-relative path) | Partition content (inspected from the file header) | Source ref and distinguished HEAD |
| --- | --- | --- |
| `docs/review-2026/snapshots/logs0.md` | Wave-2 queue automated-run logs, sorted indices 0–13 (14 docs) | `gh/queue-wave2`; HEAD `188dfde` contains none of these paths |
| `docs/review-2026/snapshots/logs1.md` | Wave-2 queue run logs, records 14–27 (14 docs) | `gh/queue-wave2`; off-HEAD docs |
| `docs/review-2026/snapshots/logs2.md` | Wave-2 queue run logs, items 22–33c (14 docs) | `gh/queue-wave2`; baseline branch `research/alternate-driver-support`; HEAD carries 0 `docs/qa/automated-runs/` files |
| `docs/review-2026/snapshots/logs3.md` | Wave 4/5 run logs, items 33d–39 (14 docs, some sampled as marked) | `gh/queue-wave2` tip `b0d89fc` |
| `docs/review-2026/snapshots/logs4.md` | Wave-2 queue run logs, item 39 tail | `gh/queue-wave2` tip `b0d89fc` ("twelfth pass") |
| `docs/review-2026/snapshots/queues.md` | OpenSpec run/overnight queue documents | `gh/openspec-automated-run` (`959492a2`), `gh/openspec-overnight` (`6ca4a8e9`) |
| `docs/review-2026/snapshots/research.md` | Research partition: 6 unique docs (2 differing from HEAD only by gate annotations, 4 branch-new) | `gh/queue-wave2`; HEAD `188dfde` verified 2026-12-25 02:15:35 +0000 |
| `docs/review-2026/snapshots/spec-diffs.md` | 41 unique off-branch docs (39 `openspec/changes/**/spec.md` plus two named docs), all resolving to `gh/openspec-automated-run`; blob identity checked by git only | `HEAD`, `gh/queue-wave2`, `gh/openspec-automated-run`, `gh/openspec-overnight` compared; worktree edits ignored per its Limitations |
| `docs/review-2026/snapshots/wave.md` | `wave` partition review of the `gh/queue-wave2` branch | tip `b0d89fc` (2026-12-25 02:15 UTC); HEAD `188dfde` verified |

**Supersession rule (applies to the whole index):** where a snapshot's
account of an off-branch branch tip disagrees with a later tracked package,
the later tracked package governs and the snapshot is retained as the
historical record of what that branch then contained. No snapshot row may be
cited as a current-state fact without re-reading the tracked package.

## 5. Drift record — branch tips and the working tree

| Observation | Class | Record |
| --- | --- | --- |
| Active first-parent line at authoring | measured | `work/pr4-landing` at `658e70fd89a6b612c436a762aa76b449239089d7` (2026-12-26). This tip — and the alpha.1…alpha.15 release tags it carries — is LATER evidence over the baseline, not a baseline. Facts cited "at HEAD" name this or a later explicit revision and never silently stand in for `188dfde`. |
| Working tree at authoring | measured | Clean at that HEAD (`git status --short` empty), so this ledger's `measured` git rows describe committed objects only. Untracked local content (`.devgate/` checkout, `infra-info/`, `__pycache__/`, build outputs under `target/`) is excluded operational material and is never baseline evidence. |
| Content classes received after the pin | inspected | Post-pin review documents (`docs/review-2026/**`, including the section-4 snapshots), the `local-inference-2026` planning packages and the release/QA chain are labelled later evidence with their own dates; none of it rewrites the section-1 pin. |

## 6. Acceptance conditions for the independent reviewer

The reviewer (a different session) should be able to, without asking the
writer:
1. Resolve `188dfde` to the full identity above and reproduce the
   `582794f` docs-only measurement with two `git` commands.
2. Tell apart baseline, secondary reference, snapshot and branch-tip/working-tree
   evidence for every row, with exactly one controlled evidence class per
   row and no `NOT_RUN` class anywhere.
3. Confirm no row or filename carries host, account, absolute-private-path,
   serial or topology detail (D-REV-1).
4. Find the supersession rule and the drift record before using any snapshot
   or "at HEAD" fact.

Deliverable state at authoring: sections 1–5 complete as written; the
independent reviewer's attestation is outstanding, so this ledger is a
candidate record, not an accepted gate input, and no P0 gate changes state.
