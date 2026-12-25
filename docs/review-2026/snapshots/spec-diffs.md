# Spec diffs snapshot — off-branch openspec/docs deltas (`spec-diffs` partition)

**Verified base:** `HEAD` = `188dfdea0f5a984d3d601fccac968eb017c4ef3e` (local branch `research/alternate-driver-support`).
**Refs compared:** `HEAD`, `gh/queue-wave2`, `gh/openspec-automated-run`, `gh/openspec-overnight`.
**Scope:** the `spec-diffs` key = 41 unique off-branch docs — 39 `openspec/changes/**/spec.md`, plus `docs/inkling2-native-index.md` and `openspec/changes/alternate-driver-support/sprint-plan.md`. All 41 resolve to `gh/openspec-automated-run` and differ from `HEAD`. Blob identity was checked directly; worktree edits were ignored (see Limitations).
**Method:** `git ls-tree/diff/show` only. Not run: any `.devgate` gate, cargo, tests, CI.

## What the branch actually changes

The dominant change on `gh/openspec-automated-run` is **requirement-ID tagging**: it adds a `<!-- id: <change>-NN -->` comment immediately under each `### Requirement:` heading. Across the 41 docs that is **55 new ID markers** (22 inkling2 files, 14 qwen36 files, 3 other changes). Only two files carry a non-ID change (see findings 1–2). No requirement prose, scenario, or title is altered by the ID pass — diffs are pure additions, 0 deletions, for all 39 `spec.md`.

## Critical divergences & product implications

1. **`docs/inkling2-native-index.md` on the branch is STALE relative to `HEAD`, not a deliberate edit.** The branch copy is missing the whole "Bounded native text requests on the shared runtime" section and the "Local native CPU command" (`native-text …`) section (~20 lines). This tracks the code, not just docs: `HEAD:src/main.rs` declares `native-text` in `USAGE` (line 12) and handles it (line 294), and `HEAD` has `generate_native_scalar_text`; the branch's `src/main.rs` has **neither** `native-text` nor `generate_native_scalar_text`. So the branch predates the native-text feature that `HEAD`, `gh/queue-wave2`, and `gh/openspec-overnight` all carry. **Do not overwrite `HEAD`'s `docs/inkling2-native-index.md` with the branch copy** — that would silently drop live CLI documentation. The ID commit belongs on a rebase onto `HEAD`, not a merge that takes the branch doc wholesale.

2. **`sprint-plan.md` adds 4 forward-looking lines** pointing at `openspec/proposals/tree-inventory/` (8 files) and `scripts/nvdriver/` (`sprint02-baseline.sh`, `sprint03-evidence.sh`), explicitly stating *"Neither changes this plan's blocked state."* Consistent and honest about the blocked state. Those pointers are only backed on `gh/openspec-automated-run` and `gh/openspec-overnight` (both trees present there); **absent on `HEAD` and `gh/queue-wave2`**, so the referenced paths are dangling from `HEAD`'s perspective.

3. **The ID-tagging is applied on ONE branch only.** `gh/openspec-automated-run` has all **67** requirement IDs in `spec.md` and a **67-row** `id-map.md` — internally consistent. `gh/openspec-overnight` carries the same 67-row `id-map.md` and the disposition ledger but its `spec.md` files hold only the **12** pre-existing alt-driver IDs; the other **55 markers do not exist on `overnight`**. Treat `overnight` as the *plan/index* line and `automated-run` as the *execution* line; do not assume the ID work is present just because the id-map is. `HEAD` itself carries only those **12** alt-driver IDs (`drv-sel-01..06`, `drv-lane-01..06`).

4. **Two ID naming conventions coexist.** The 55 new IDs use the **change-folder** name as prefix (e.g. `qwen36-decoder-block-01` in `.../qwen36-block/spec.md`, `inkling2-raw-tokenizer-01`). The 12 pre-existing alt-driver IDs use a **capability** prefix (`drv-sel-`, `drv-lane-`) instead of the change folder (`alternate-driver-support`). Both validate structurally, but a future tooling rule ("prefix == change dir") would flag the 12 originals. Pick one rule before automating the check.

5. **Independent validation of the ID pass (passed):** 67 IDs, 67 unique, no duplicates; per-change numbering is contiguous `01..N` with no gaps; every `### Requirement:` heading has exactly one ID (41/41 spec files fully tagged). This is my own static check, not the DevGate gate.

6. **Traceability gate claim is unverifiable here.** `openspec/proposals/tree-inventory/dispositions.md` reports `62/67 covered, 5 dispositioned, 0 unhandled, exit 0` from `python3 .devgate/scripts/spec_traceability.py --require-dispositions`, and itself admits *"a clean clone of this main-based branch cannot run it."* The ledger `.guardrails/spec-dispositions.json` on the branch has exactly **5** entries (`drv-lane-01/03/05`, `strata-parity-baseline-01/02`, all `NOT_RUN`, expiry 2027-03-31) — matching `dispositions.md` 1:1 (62 bound + 5 dispositioned = 67). **I did not run the gate** (`.devgate` is out of scope). Treat "62/67" as a self-reported, non-reproducible claim; the arithmetic is consistent but behavior is unproven (dispositions.md's own non-claim).

## Compact manifest (one row per unique doc)

| Ref:path | Status | Note |
| --- | --- | --- |
| `gh/openspec-automated-run:docs/inkling2-native-index.md` | STALE vs HEAD | Branch lacks native-text request + `native-text` CLI sections; HEAD/queue/overnight retain them and HEAD code implements it. Do not overwrite HEAD. |
| `gh/openspec-automated-run:openspec/changes/alternate-driver-support/sprint-plan.md` | +4 lines | Adds pointers to `openspec/proposals/tree-inventory/` and `scripts/nvdriver/`; keeps blocked state. Paths absent on HEAD/queue. |
| `gh/openspec-automated-run:openspec/changes/inkling2-coda-continuation/specs/inkling2-coda-continuation/spec.md` | ID +1 | `inkling2-coda-continuation-01`. |
| `gh/openspec-automated-run:openspec/changes/inkling2-coda-entry/specs/inkling2-coda-entry/spec.md` | ID +1 | `inkling2-coda-entry-01`. |
| `gh/openspec-automated-run:openspec/changes/inkling2-coda-exit/specs/inkling2-coda-exit/spec.md` | ID +1 | `inkling2-coda-exit-01`. |
| `gh/openspec-automated-run:openspec/changes/inkling2-coda-head-link/specs/inkling2-coda-head-link/spec.md` | ID +1 | `inkling2-coda-head-link-01`. |
| `gh/openspec-automated-run:openspec/changes/inkling2-coda-q8/specs/inkling2-coda-q8/spec.md` | ID +1 | `inkling2-coda-q8-01`. |
| `gh/openspec-automated-run:openspec/changes/inkling2-coda-tail-static/specs/inkling2-coda-tail-static/spec.md` | ID +1 | `inkling2-coda-tail-static-01`. |
| `gh/openspec-automated-run:openspec/changes/inkling2-first-core-global/specs/inkling2-first-core-global/spec.md` | ID +1 | `inkling2-first-core-global-01`. |
| `gh/openspec-automated-run:openspec/changes/inkling2-first-core-static/specs/inkling2-first-core-static/spec.md` | ID +1 | `inkling2-first-core-static-01`. |
| `gh/openspec-automated-run:openspec/changes/inkling2-first-core-visit/specs/inkling2-first-core-visit/spec.md` | ID +1 | `inkling2-first-core-visit-01`. |
| `gh/openspec-automated-run:openspec/changes/inkling2-first-pass-completion/specs/inkling2-first-pass-completion/spec.md` | ID +1 | `inkling2-first-pass-completion-01`. |
| `gh/openspec-automated-run:openspec/changes/inkling2-first-swa/specs/inkling2-first-swa/spec.md` | ID +2 | `-01`, `-02`. |
| `gh/openspec-automated-run:openspec/changes/inkling2-full-output-head/specs/inkling2-full-output-head/spec.md` | ID +1 | `inkling2-full-output-head-01`. |
| `gh/openspec-automated-run:openspec/changes/inkling2-global-prelude/specs/inkling2-global-prelude/spec.md` | ID +1 | `inkling2-global-prelude-01`. |
| `gh/openspec-automated-run:openspec/changes/inkling2-layer-zero/specs/inkling2-layer-zero/spec.md` | ID +2 | `-01`, `-02`. |
| `gh/openspec-automated-run:openspec/changes/inkling2-packed-moe/specs/inkling2-packed-moe/spec.md` | ID +2 | `-01`, `-02`. |
| `gh/openspec-automated-run:openspec/changes/inkling2-raw-tokenizer/specs/inkling2-raw-tokenizer/spec.md` | ID +3 | `-01` exact tokenizer artifact, `-02` raw control parsing, `-03` lossless decode. |
| `gh/openspec-automated-run:openspec/changes/inkling2-repeat-entry-controller/specs/inkling2-repeat-entry-controller/spec.md` | ID +1 | `inkling2-repeat-entry-controller-01`. |
| `gh/openspec-automated-run:openspec/changes/inkling2-sampled-output-head/specs/inkling2-sampled-output-head/spec.md` | ID +1 | `inkling2-sampled-output-head-01`. |
| `gh/openspec-automated-run:openspec/changes/inkling2-second-core-block-boundary/specs/inkling2-second-core-block-boundary/spec.md` | ID +1 | `inkling2-second-core-block-boundary-01`. |
| `gh/openspec-automated-run:openspec/changes/inkling2-static-prelude/specs/inkling2-static-prelude/spec.md` | ID +2 | `-01`, `-02`. |
| `gh/openspec-automated-run:openspec/changes/inkling2-text-chat-prompt/specs/inkling2-text-chat-prompt/spec.md` | ID +3 | `-01..03`. |
| `gh/openspec-automated-run:openspec/changes/inkling2-text-output-dialect/specs/inkling2-text-output-dialect/spec.md` | ID +2 | `-01`, `-02`. |
| `gh/openspec-automated-run:openspec/changes/qwen36-anthropic-local-messages/specs/anthropic-local-messages/spec.md` | ID +1 | `qwen36-anthropic-local-messages-01`. |
| `gh/openspec-automated-run:openspec/changes/qwen36-attention-recurrence/specs/qwen36-operators/spec.md` | ID +1 | `qwen36-attention-recurrence-01`. |
| `gh/openspec-automated-run:openspec/changes/qwen36-chat-continuation/specs/qwen36-chat-generation/spec.md` | ID +1 | `qwen36-chat-continuation-01`. |
| `gh/openspec-automated-run:openspec/changes/qwen36-decoder-block/specs/qwen36-block/spec.md` | ID +1 | `qwen36-decoder-block-01`. |
| `gh/openspec-automated-run:openspec/changes/qwen36-file-backed/specs/qwen36-memory/spec.md` | ID +1 | `qwen36-file-backed-01`. |
| `gh/openspec-automated-run:openspec/changes/qwen36-four-block-stack/specs/qwen36-prefix/spec.md` | ID +1 | `qwen36-four-block-stack-01`. |
| `gh/openspec-automated-run:openspec/changes/qwen36-gguf-foundation/specs/qwen36-gguf-probe/spec.md` | ID +3 | `-01..03`. |
| `gh/openspec-automated-run:openspec/changes/qwen36-greedy-generation/specs/qwen36-generation/spec.md` | ID +1 | `qwen36-greedy-generation-01`. |
| `gh/openspec-automated-run:openspec/changes/qwen36-local-chat-api/specs/local-chat-api/spec.md` | ID +1 | `qwen36-local-chat-api-01`. |
| `gh/openspec-automated-run:openspec/changes/qwen36-local-chat-stream/specs/local-chat-stream/spec.md` | ID +1 | `qwen36-local-chat-stream-01`. |
| `gh/openspec-automated-run:openspec/changes/qwen36-packed-text-chat/specs/qwen36-chat/spec.md` | ID +2 | `-01`, `-02`. |
| `gh/openspec-automated-run:openspec/changes/qwen36-standard-sdk-interop/specs/standard-sdk-interop/spec.md` | ID +1 | `qwen36-standard-sdk-interop-01`. |
| `gh/openspec-automated-run:openspec/changes/qwen36-streamed-base/specs/qwen36-streamed-base/spec.md` | ID +1 | `qwen36-streamed-base-01`. |
| `gh/openspec-automated-run:openspec/changes/qwen36-vocabulary-head/specs/qwen36-vocab/spec.md` | ID +1 | `qwen36-vocabulary-head-01`. |
| `gh/openspec-automated-run:openspec/changes/session-resident-activations/specs/resident-fp32-pipeline/spec.md` | ID +3 | `-01..03`. |
| `gh/openspec-automated-run:openspec/changes/smollm2-cpu/specs/smollm2-cpu/spec.md` | ID +2 | `-01`, `-02`. |
| `gh/openspec-automated-run:openspec/changes/strata-parity-baseline/specs/parity-evidence/spec.md` | ID +2 | `-01`, `-02`; both `NOT_RUN` in dispositions (ledger/record, no executable test). |

Counts: 41 unique docs; 55 new ID markers; 12 pre-existing alt-driver IDs (unchanged) → 67 total on `gh/openspec-automated-run`. 39 files are ID-only; 1 stale-doc; 1 sprint-plan add.

## Out-of-partition observations to hand to the owning keys

- The whole change `openspec/changes/nvrtc-generation-selection/` (incl. a 40-line `specs/nvrtc-generation-selection/spec.md`) is **present on `HEAD` and `gh/queue-wave2`, ABSENT on `gh/openspec-automated-run` and `gh/openspec-overnight`.** So the branch is missing an entire change that exists on `HEAD` — the same staleness pattern as finding 1, and a real merge hazard for anyone treating `automated-run`/`overnight` as current. Not in my doc partition, flagged for the `queues`/`research` owner.
- `gh/openspec-overnight` has a 67-row `id-map.md` but only 12 ID markers in its specs (see finding 3) — inventory/spec mismatch on that branch.

## Limitations

- Snapshot is against the **HEAD commit blob**, not the working tree. The worktree is dirty at time of audit: uncommitted edits to `.guardrails/spec-dispositions.json`, `docs/research/alternate-driver-support/{README,04-ci-runner-infra}.md`, `openspec/changes/alternate-driver-support/tasks.md`, `tests/driver_lane_policy.rs`, plus untracked `scripts/nvdriver/`. Those are outside the `spec-diffs` set; their branch-vs-HEAD state was read from git objects only.
- The `62/67 covered … exit 0` gate result is a quoted claim from `dispositions.md`; I did **not** execute `.devgate`, so it is unverified and the doc itself says it is not reproducible on a clean clone.
- I read the diffs in full (they are small), so no sampling was applied to the 41 docs; but I did **not** re-audit requirement prose quality against the code beyond the `native-text` cross-check. Behavioral correctness of the requirements is out of scope for a doc-diff.
- No approvals, sign-offs, or gate greens are assumed; everything above is a static read of committed git objects.
