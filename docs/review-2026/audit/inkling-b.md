# Inkling-2 (inkling-b) semantic audit

Pinned HEAD `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5`. Read-only audit of 88 paths:
14 `docs/inkling2-*.md` and 74 files across 16 `openspec/changes/inkling2-*` packages.
Method: full text read via `git show HEAD:<path>`; sampled source/tests/TSV/scripts;
no command executed, no citation fetched, no proof re-run. States used: consistent /
gap / blocked / unverified. Checked boxes were never treated as proof.

## Summary

- Documents are numerically consistent with each other and with test assertions. Every
  count/digest/tolerance traced agrees (19/71/312/84/288/74/320/58/13 ranges;
  49-row full head = 489,741,984 bytes; 1,402/167,827 tokenizer IDs; 159/23,766 and
  277/11,850 text cases).
- Main deficiency is programme structure: no sprint plans, missing traceability on
  11/16 packages, one large orphan document with no OpenSpec package, and 9 packages
  whose `tasks.md` state contradicts their completed documentation.
- All model evidence is opt-in (`#[ignore]` + external artifacts), so completion is
  unverified from the repo alone, by design.

## Ranked gaps

- **G1 (high) — sprint programme absent.** Paths: all 16
  `openspec/changes/inkling2-*`; `openspec/SPRINTS.md` active table. Correction: add a
  `sprint-plan.md` plus numbered `sprints/NN-*.md` (entry criteria, dependencies, exit
  evidence, stop conditions) per package, and register each state in `openspec/SPRINTS.md`.
- **G2 (high) — task/state contradiction.** `openspec/changes/inkling2-raw-tokenizer/tasks.md:4,8-11`;
  `.../inkling2-text-chat-prompt/tasks.md:5,11,12`;
  `.../inkling2-text-output-dialect/tasks.md:5,11,12`;
  `.../inkling2-first-core-global/tasks.md:6`;
  `.../inkling2-first-core-static/tasks.md:6`;
  `.../inkling2-first-pass-completion/tasks.md:5,6`;
  `.../inkling2-second-core-block-boundary/tasks.md:6`;
  `.../inkling2-full-output-head/tasks.md:5`;
  `.../inkling2-sampled-output-head/tasks.md:5`. Correction: reconcile each box with a
  command/evidence label; either check with the gate result or downgrade the doc claim.
- **G3 (high) — native-index package missing.** `docs/inkling2-native-index.md:1`;
  source `src/strata_native_index.rs` + 16 modules; tests `tests/strata_native_index.rs`
  (2,952 lines, 32 tests, 18 ignored) and 28 ignored inline tests in
  `src/strata_native_index/first_local_visit.rs`. Correction: create
  `openspec/changes/inkling2-native-index/{proposal,design,tasks,traceability,sprint-plan}.md`
  and `specs/strata-native-index/spec.md`; link the doc from the Inkling index.
- **G4 (medium) — uncommitted evidence / opt-in gates.**
  `tests/inkling2_layer_zero.rs:39`, `tests/inkling2_swa.rs:60`,
  `tests/inkling2_tokenizer.rs:57`, `tests/inkling2_full_output_head.rs:59`,
  `tests/inkling2_prelude.rs:77`. Correction: add an evidence manifest (env var,
  artifact digest, expected range/byte counts, producing script) and an auditor command;
  label each claim inspected/measured/reproducible.
- **G5 (medium) — traceability absent.** Missing in `first-core-global`,
  `first-core-static`, `first-core-visit`, `first-pass-completion`, `first-swa`,
  `global-prelude`, `layer-zero`, `packed-moe`, `repeat-entry-controller`,
  `second-core-block-boundary`, `static-prelude`. Correction: copy the INF-01/02/03/05
  table pattern used by `inkling2-full-output-head/traceability.md`.
- **G6 (medium) — accepted deviation under-specified.**
  `docs/inkling2-global-prelude.md:9` and
  `openspec/changes/inkling2-global-prelude/specs/.../spec.md` (compound AND scenario).
  Correction: split "hidden/output parity" from "raw intermediate exception"; record the
  two element IDs, both magnitudes, and the BF16-midpoint explanation as an explicit
  accepted-deviation row.
- **G7 (low) — proposal/design template drift.** Early packages use one-paragraph
  design/proposal (e.g. `inkling2-layer-zero/design.md`, `inkling2-first-swa/design.md`,
  `inkling2-packed-moe/design.md`, `inkling2-static-prelude/design.md`,
  `inkling2-global-prelude/design.md`, `inkling2-first-core-*/design.md`) with no
  Context/Decisions/Goals/Non-Goals/Risks, unlike the five later packages. Correction:
  normalise to the later template.
- **G8 (low) — effort enum not fully specified.**
  `openspec/changes/inkling2-text-chat-prompt/specs/.../spec.md` lists values
  0/0.1/0.2/0.7/0.9/0.99 but not the `XHigh`/`Max` alias to 0.99
  (`src/inkling2_text_chat.rs:69`). Correction: add the variant→value table.
- **G9 (low) — FP16 parity wording.** `docs/inkling2-first-swa.md` disclaims bitwise
  parity with Strata's FP16 conversion for the GGUF path, while
  `docs/inkling2-native-index.md` claims the tagged native FP16 conversion for the
  `.strata` path. Both are correct but not cross-referenced. Correction: add a one-line
  path-scope note in both.
- **G10 (low) — native-index opening framing.** `docs/inkling2-native-index.md:3` says
  "The index itself does not run inference", yet the same document later specifies a
  full scalar generation runtime and `native-text` CLI. Correction: add a four-row scope
  map (NativeIndex / NativeTensorReader / scalar runtime / CLI).
- **G11 (low) — stale drop labels.** `docs/inkling2-packed-moe.md` title says "(Drop 19)";
  `openspec/changes/inkling2-text-chat-prompt/sprints/01-text-prompt.md` says
  "Drop 26-based". Neither drop ID is defined in-scope. Correction: define or remove.
- **G12 (low) — doc↔package mapping missing.** Several packages prove layers whose user
  doc lives in an inkling-a file (`inkling2-core-global.md`, `inkling2-core-static.md`,
  `inkling2-final-core-global.md`). Correction: add an explicit "Evidence doc" link to
  each proposal.
- **Note (not a gap):** cross-doc numeric chain verified consistent —
  SWA 19, layer 71, static 312, global 84 (sum 486); core-static 288; core-global 74;
  second 320; final 58; repeat 13; full-head 49 rows / 200,058 × 2,448 =
  489,741,984 bytes; tokenizer 1,402 / 167,827; text-chat 159 / 23,766; text-output
  277 / 11,850.

## Contradictions and drift

1. `openspec/changes/inkling2-raw-tokenizer/tasks.md:4,8-11` unchecked vs
   `docs/inkling2-raw-tokenizer.md:11` and `tests/inkling2_tokenizer.rs:104,121`.
2. `.../inkling2-text-chat-prompt/tasks.md:5,11,12` unchecked vs the complete fixture
   claim in `docs/inkling2-text-chat.md`.
3. `.../inkling2-text-output-dialect/tasks.md:5,11,12` unchecked vs
   `docs/inkling2-text-output.md`.
4. Cumulative-import tasks unchecked in first-core-global:6, first-core-static:6,
   first-pass-completion:5-6, second-core-block-boundary:6, while docs assert the
   cumulative chain.
5. Output-head task 1.3 unchecked in both packages while docs assert hashes/gates.
6. `docs/inkling2-native-index.md` has no proposal/design/spec/tasks/traceability and no
   inbound link.
7. Accepted K-convolution deviation only in prose + compound spec scenario
   (`docs/inkling2-global-prelude.md:9`).

## Omissions / missing documents

- `sprint-plan.md` for every assigned change.
- `sprints/NN-*.md` for: first-core-global, first-core-static, first-core-visit,
  first-pass-completion, first-swa, global-prelude, layer-zero, packed-moe,
  repeat-entry-controller, second-core-block-boundary, static-prelude.
- `traceability.md` for the same 11 packages.
- OpenSpec package for `strata-native-index` / `docs/inkling2-native-index.md`.
- Evidence manifest for the ignored provider gates (env var, digest, expected counts).

## Missing evidence / invalid commands

- No invalid command found: every `scripts/check-inkling2-*.sh` cited exists, and its
  usage/env contract matches the doc (`check-inkling2-full-output-head.sh:5`,
  `check-inkling2-output-head.sh:5`, `check-inkling2-tokenizer.sh:6`, etc.).
- Evidence limitation: all provider proofs require network-acquired external bytes and
  are `#[ignore]`d; no oracle output is committed. `docs/inkling2-native-index.md:34`
  correctly states the default test command needs no model/network.

## Per-package verdicts

Format: package — requirements/scenarios vs design vs tasks vs traceability vs sampled
implementation/tests → state.

1. `inkling2-layer-zero` — 2 req / 2 scen match design (bank, query mix, MLP, conv,
   residual). 4/4 tasks. No traceability/sprint. `src/inkling2/layer_zero.rs` (674 L);
   `tests/inkling2_layer_zero.rs` (116 L, 1 ignored) asserts 19+71 ranges, 5 IDs,
   cutoff > 1e-3, atomic retry. → **consistent; missing traceability/sprint; tolerance
   not in spec.**
2. `inkling2-first-swa` — 2 req / 2 scen match. 4/4 tasks. No traceability/sprint.
   `src/inkling2/swa.rs` (715 L); `tests/inkling2_swa.rs` (132 L, 1 ignored) asserts 19
   pins, 5 IDs, 1,024 synthetic boundary, rollback. → **consistent; gaps as above;
   FP16 parity boundary doc-only.**
3. `inkling2-packed-moe` — 2 req / 4 scen match. 5/5 tasks. No traceability/sprint.
   `src/inkling2.rs` (250 L); `tests/inkling2.rs` (136 L, 1 ignored) asserts descriptor
   parity, 20 ranges, rejected layer-24 bind. → **consistent; missing traceability/sprint.**
4. `inkling2-static-prelude` — 2 req / 2 scen match. 4/4 tasks. No traceability/sprint.
   `tests/inkling2_static.rs` (157 L, 1 ignored) asserts 5 prior paths, 4 later layers,
   rollback. → **consistent; missing traceability/sprint.**
5. `inkling2-global-prelude` — 1 req / 2 scen; scenario 1 contains the raw-K exception
   clause. 4/4 tasks. No traceability/sprint. `tests/inkling2_prelude.rs` (265 L, 1
   ignored) asserts range tuple (19,71,312,84), 6 layers, non-zero measured correction,
   synthetic overflow. → **consistent; exception under-modelled (G6).**
6. `inkling2-first-core-global` — 1 req / 2 scen match design (3 global queries,
   separate history, 3-entry MLP). 3/4 tasks, line 6 unchecked. No traceability/sprint.
   `tests/inkling2_core_global.rs` (288 L) asserts 74 ranges, 12 layers, raw_errors
   `[(2,426),(4,9),(4,74),(4,404)]`, rollback. → **gap (task state), else consistent.**
7. `inkling2-first-core-static` — 1 req / 2 scen match. 3/4 tasks, line 6 unchecked. No
   traceability/sprint. `tests/inkling2_core_static.rs` (228 L) asserts 288 ranges, 11
   layers, rollback. → **gap (task state).**
8. `inkling2-first-core-visit` — 1 req / 2 scen match. 4/4 tasks. No traceability/sprint.
   `tests/inkling2_first_core.rs` (157 L) asserts 64 ranges, 7 layers, rollback. →
   **consistent; missing traceability/sprint.**
9. `inkling2-first-pass-completion` — 1 req / 2 scen match. 2/4 tasks, lines 5–6
   unchecked. No traceability/sprint. `tests/inkling2_final_core_global.rs` (259 L)
   asserts 58 ranges, 18 layers, cutoff ≥ 0.0004. → **gap (task state).**
10. `inkling2-second-core-block-boundary` — 1 req / 3 scen match. 3/4 tasks, line 6
    unchecked. No traceability/sprint. `tests/inkling2_second_core_static.rs` (228 L)
    asserts 320 ranges, 17 layers, boundary bank flags. → **gap (task state).**
11. `inkling2-repeat-entry-controller` — 1 req / 1 scen; design is richer than the
    single scenario. 4/4 tasks. No traceability/sprint. `src/inkling2/repeat_entry.rs`
    (161 L); `tests/inkling2_repeat_entry.rs` (241 L) asserts 13 ranges, 18 predecessor
    values, isolated MLP input. → **consistent; missing traceability/sprint; thin spec.**
12. `inkling2-full-output-head` — 1 req / 2 scen match. 2/3 tasks (1.3 open).
    Traceability + one sprint note. `src/inkling2/output_head.rs` (241 L);
    `tests/inkling2_full_output_head.rs` (133 L) asserts COUNT 200,058, 49-row TSV,
    region SHA, greedy `[11,149880]`, peak ≤ 1e-4, denied last tile. → **consistent;
    task 1.3 + thin sprint.**
13. `inkling2-sampled-output-head` — 1 req / 2 scen match. 2/3 tasks. Traceability +
    one sprint note. `tests/inkling2_output_head.rs` (219 L) asserts 17 ranges, 13
    scored IDs, tile 455, padded-ID rejection. → **consistent; task 1.3 + thin sprint.**
14. `inkling2-raw-tokenizer` — 3 req / 3 scen match design. **1/6 tasks checked** while
    `docs/inkling2-raw-tokenizer.md:11` claims 1,402/167,827 and
    `tests/inkling2_tokenizer.rs` asserts exactly that. Traceability + sprint present. →
    **gap (state contradiction) — highest-severity task drift.**
15. `inkling2-text-chat-prompt` — 3 req / 4 scen match design. 4/7 tasks (review and
    clean-tree gates open). Traceability + sprint. `tests/inkling2_text_chat.rs` (141 L)
    asserts 159 cases / 61 literal / 23,766 IDs / 2 marker cases. → **gap (unchecked
    review/gate), else consistent; effort alias gap.**
16. `inkling2-text-output-dialect` — 2 req / 5 scen match design. 4/6 tasks (review and
    clean-tree gates open). Traceability + sprint. `src/inkling2_text_output.rs` (353 L,
    64 KiB cap at line 21); `tests/inkling2_text_output.rs` (246 L, 2 ignored) asserts
    277 streams / 11,850 IDs. → **gap (unchecked review/gate).**

## Coverage table

| `path` | status | evidence / issue |
| --- | --- | --- |
| `docs/inkling2-first-core.md` | reviewed | 64 ranges / 124,087,296 B matches `tests/inkling2_first_core.rs:72`; all 40 expert IDs claimed |
| `docs/inkling2-first-swa.md` | reviewed | 19 ranges / 28,802,112 B matches `tests/inkling2_swa.rs:82`; FP16 parity boundary stated |
| `docs/inkling2-full-output-head.md` | reviewed | 49 spans; 200,058×2,448=489,741,984 matches `tests/inkling2_full_output_head.rs:12-18,77-93` |
| `docs/inkling2-global-prelude.md` | reviewed | range tuple (19,71,312,84) matches `tests/inkling2_prelude.rs:94-101`; K exception at line 9 |
| `docs/inkling2-layer-zero.md` | reviewed | 19+71 ranges, 5 IDs, max err table matches `tests/inkling2_layer_zero.rs:51-52` |
| `docs/inkling2-native-index.md` | reviewed | API symbols all exist; **orphan: no OpenSpec package, no inbound link (G3)** |
| `docs/inkling2-packed-moe.md` | reviewed | 20 ranges / 37,012,992 B matches `tests/inkling2.rs:84`; stale "Drop 19" label |
| `docs/inkling2-raw-tokenizer.md` | reviewed | 1,402/167,827 matches `tests/inkling2_tokenizer.rs:104,121`; tasks contradict (G2) |
| `docs/inkling2-repeat-entry.md` | reviewed | 13 ranges / 9,474,048 B matches `tests/inkling2_repeat_entry.rs:92`; six-miss cross-ref correct |
| `docs/inkling2-sampled-output-head.md` | reviewed | 17 ranges, 13 scored IDs, tile 455 match `tests/inkling2_output_head.rs:90,152` |
| `docs/inkling2-second-core-static.md` | reviewed | 320 ranges / 620,436,480 B matches `tests/inkling2_second_core_static.rs:86` |
| `docs/inkling2-static-prelude.md` | reviewed | 402 spans = 19+71+312; max-err table consistent with prelude test |
| `docs/inkling2-text-chat.md` | reviewed | 159 / 61 / 23,766 matches `tests/inkling2_text_chat.rs:57-64`; tasks contradict (G2) |
| `docs/inkling2-text-output.md` | reviewed | 277 / 11,850 matches `tests/inkling2_text_output.rs:82-88`; 64 KiB cap at `src/inkling2_text_output.rs:21` |
| `openspec/changes/inkling2-first-core-global/proposal.md` | reviewed | one paragraph; no evidence-doc link (G12) |
| `openspec/changes/inkling2-first-core-global/design.md` | reviewed | matches 3-query/3-entry design; no risks section (G7) |
| `openspec/changes/inkling2-first-core-global/specs/inkling2-first-core-global/spec.md` | reviewed | 1 req / 2 scen; matches test and docs |
| `openspec/changes/inkling2-first-core-global/tasks.md` | gap | line 6 unchecked (G2) |
| `openspec/changes/inkling2-first-core-static/proposal.md` | reviewed | one paragraph; no evidence-doc link |
| `openspec/changes/inkling2-first-core-static/design.md` | reviewed | 7–10 + atomic 11-layer statement consistent |
| `openspec/changes/inkling2-first-core-static/specs/inkling2-first-core-static/spec.md` | reviewed | 1 req / 2 scen; matches 288-range test |
| `openspec/changes/inkling2-first-core-static/tasks.md` | gap | line 6 unchecked |
| `openspec/changes/inkling2-first-core-visit/proposal.md` | reviewed | one paragraph |
| `openspec/changes/inkling2-first-core-visit/design.md` | reviewed | matches bank/current rules and 7-layer transaction |
| `openspec/changes/inkling2-first-core-visit/specs/inkling2-first-core-visit/spec.md` | reviewed | 1 req / 2 scen; matches 64-range test |
| `openspec/changes/inkling2-first-core-visit/tasks.md` | reviewed | 4/4 checked; no sprint/traceability |
| `openspec/changes/inkling2-first-pass-completion/proposal.md` | reviewed | one paragraph |
| `openspec/changes/inkling2-first-pass-completion/design.md` | reviewed | four-entry queries + 18-layer commit consistent |
| `openspec/changes/inkling2-first-pass-completion/specs/inkling2-first-pass-completion/spec.md` | reviewed | 1 req / 2 scen; matches 58-range test |
| `openspec/changes/inkling2-first-pass-completion/tasks.md` | gap | lines 5–6 unchecked |
| `openspec/changes/inkling2-first-swa/proposal.md` | reviewed | bounded scope stated |
| `openspec/changes/inkling2-first-swa/design.md` | reviewed | folded static attention; no risks section |
| `openspec/changes/inkling2-first-swa/specs/inkling2-first-swa/spec.md` | reviewed | 2 req / 2 scen; matches test |
| `openspec/changes/inkling2-first-swa/tasks.md` | reviewed | 4/4 checked; no sprint/traceability |
| `openspec/changes/inkling2-full-output-head/design.md` | reviewed | tiling + greedy-after-all-rows consistent |
| `openspec/changes/inkling2-full-output-head/proposal.md` | reviewed | Why/Changes/Capabilities/Impact template |
| `openspec/changes/inkling2-full-output-head/specs/inkling2-full-output-head/spec.md` | reviewed | 1 req / 2 scen; 200,058 scores matches test |
| `openspec/changes/inkling2-full-output-head/sprints/01-full-vocabulary.md` | reviewed-partial | 3-line note; no entry/exit criteria (G1) |
| `openspec/changes/inkling2-full-output-head/tasks.md` | gap | task 1.3 unchecked |
| `openspec/changes/inkling2-full-output-head/traceability.md` | reviewed | INF-01/03 rows resolve to parity doc |
| `openspec/changes/inkling2-global-prelude/proposal.md` | reviewed | one paragraph |
| `openspec/changes/inkling2-global-prelude/design.md` | reviewed | global cap/scaling/taps consistent |
| `openspec/changes/inkling2-global-prelude/specs/inkling2-global-prelude/spec.md` | reviewed | exception folded into scenario (G6) |
| `openspec/changes/inkling2-global-prelude/tasks.md` | reviewed | 4/4 checked; no sprint/traceability |
| `openspec/changes/inkling2-layer-zero/proposal.md` | reviewed | one paragraph |
| `openspec/changes/inkling2-layer-zero/design.md` | reviewed | order/state staging consistent |
| `openspec/changes/inkling2-layer-zero/specs/inkling2-layer-zero/spec.md` | reviewed | 2 req / 2 scen; matches test |
| `openspec/changes/inkling2-layer-zero/tasks.md` | reviewed | 4/4 checked; no sprint/traceability |
| `openspec/changes/inkling2-packed-moe/proposal.md` | reviewed | bounded scope stated |
| `openspec/changes/inkling2-packed-moe/design.md` | reviewed | NVFP4 tag 40 / top-k order consistent |
| `openspec/changes/inkling2-packed-moe/specs/inkling2-packed-moe/spec.md` | reviewed | 2 req / 4 scen; matches 20-range test |
| `openspec/changes/inkling2-packed-moe/tasks.md` | reviewed | 5/5 checked; no sprint/traceability |
| `openspec/changes/inkling2-raw-tokenizer/design.md` | reviewed | pinning / o200k warning / no auto IDs consistent |
| `openspec/changes/inkling2-raw-tokenizer/proposal.md` | reviewed | scope + non-goals stated |
| `openspec/changes/inkling2-raw-tokenizer/specs/inkling2-raw-tokenizer/spec.md` | reviewed | 3 req / 3 scen; matches 1,402-case test |
| `openspec/changes/inkling2-raw-tokenizer/sprints/01-raw-proof.md` | reviewed-partial | 4-step note; no entry/exit (G1) |
| `openspec/changes/inkling2-raw-tokenizer/tasks.md` | gap | 1/6 checked vs completed docs (G2) |
| `openspec/changes/inkling2-raw-tokenizer/traceability.md` | reviewed | INF-02 rows + risks present |
| `openspec/changes/inkling2-repeat-entry-controller/design.md` | reviewed | message/controller order consistent |
| `openspec/changes/inkling2-repeat-entry-controller/proposal.md` | reviewed | operator-only boundary stated |
| `openspec/changes/inkling2-repeat-entry-controller/specs/inkling2-repeat-entry-controller/spec.md` | reviewed | 1 req / 1 scen; thin vs design (G7) |
| `openspec/changes/inkling2-repeat-entry-controller/tasks.md` | reviewed | 4/4 checked; no sprint/traceability |
| `openspec/changes/inkling2-sampled-output-head/design.md` | reviewed | BF16 expansion + one tile consistent |
| `openspec/changes/inkling2-sampled-output-head/proposal.md` | reviewed | Why/Changes template |
| `openspec/changes/inkling2-sampled-output-head/specs/inkling2-sampled-output-head/spec.md` | reviewed | 1 req / 2 scen; matches 17-range/13-ID test |
| `openspec/changes/inkling2-sampled-output-head/sprints/01-sampled-logits.md` | reviewed-partial | 4-line note; no entry/exit (G1) |
| `openspec/changes/inkling2-sampled-output-head/tasks.md` | gap | task 1.3 unchecked |
| `openspec/changes/inkling2-sampled-output-head/traceability.md` | reviewed | INF-01/03 rows resolve |
| `openspec/changes/inkling2-second-core-block-boundary/design.md` | reviewed | L12 boundary + 13–16 bank consistent |
| `openspec/changes/inkling2-second-core-block-boundary/proposal.md` | reviewed | one paragraph |
| `openspec/changes/inkling2-second-core-block-boundary/specs/inkling2-second-core-block-boundary/spec.md` | reviewed | 1 req / 3 scen; matches 320-range test |
| `openspec/changes/inkling2-second-core-block-boundary/tasks.md` | gap | line 6 unchecked |
| `openspec/changes/inkling2-static-prelude/design.md` | reviewed | per-layer state + atomic staging consistent |
| `openspec/changes/inkling2-static-prelude/proposal.md` | reviewed | one paragraph |
| `openspec/changes/inkling2-static-prelude/specs/inkling2-static-prelude/spec.md` | reviewed | 2 req / 2 scen; matches test |
| `openspec/changes/inkling2-static-prelude/tasks.md` | reviewed | 4/4 checked; no sprint/traceability |
| `openspec/changes/inkling2-text-chat-prompt/design.md` | reviewed | effort/opener/literal rules consistent |
| `openspec/changes/inkling2-text-chat-prompt/proposal.md` | reviewed | Why/Changes template |
| `openspec/changes/inkling2-text-chat-prompt/specs/inkling2-text-chat-prompt/spec.md` | reviewed | 3 req / 4 scen; effort alias gap (G8) |
| `openspec/changes/inkling2-text-chat-prompt/sprints/01-text-prompt.md` | reviewed-partial | 4-step note; "Drop 26" undefined (G11) |
| `openspec/changes/inkling2-text-chat-prompt/tasks.md` | gap | lines 5,11,12 unchecked |
| `openspec/changes/inkling2-text-chat-prompt/traceability.md` | reviewed | INF-02 rows + non-goals present |
| `openspec/changes/inkling2-text-output-dialect/design.md` | reviewed | lanes/UTF-8/64KiB/stop rules consistent |
| `openspec/changes/inkling2-text-output-dialect/proposal.md` | reviewed | Why/Changes template |
| `openspec/changes/inkling2-text-output-dialect/specs/inkling2-text-output-dialect/spec.md` | reviewed | 2 req / 5 scen; matches 277-stream test |
| `openspec/changes/inkling2-text-output-dialect/sprints/01-token-output.md` | reviewed-partial | 4-step note; no entry/exit (G1) |
| `openspec/changes/inkling2-text-output-dialect/tasks.md` | gap | lines 5,11,12 unchecked |
| `openspec/changes/inkling2-text-output-dialect/traceability.md` | reviewed | INF-02 + boundary rows present |

Coverage: 88/88 paths opened and read; 74/88 "reviewed/consistent", 14/88 flagged
(9 task-state gaps + 5 thin sprints), 0 unreviewed.

## Limitations

- No network: all external URLs (Hugging Face, Strata raw GitHub) are unverified
  citations, by design.
- No test execution: proof claims are checked against assertions/digests but not re-run.
- Ignored/opt-in tests mean "consistent" means spec/doc/test text agree, not that the
  proof currently passes on this machine.
- Out-of-scope inkling-a docs (`core-global`, `core-static`, `final-core-global`, coda)
  were used only for cross-references; they are audited elsewhere.
