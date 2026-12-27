# Qwen3.6 slice — semantic audit (2026-12-25, HEAD 1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5)

## Summary

The Qwen3.6 documentation set is unusually rigorous on numerical honesty: every proof doc explicitly bounds what it does *not* prove (no whole-file install, no GPU, no throughput, no product parity), and the headline numbers in the narrative docs agree with the dated QA notes. I sampled the implementation and tests and found the load-bearing claims real: `QWEN36_VOCAB=248320`, tokenizer SHA `5f9e…`, template SHA `55d4…`, EOS `248046`/`248044`, the `1..=1024` CPU cap, whole-file `PACK_SHA 55983c…`, and the opt-in oracle tests in `tests/gguf.rs` (≈2473 lines) exist and exercise those paths. So the docs are not fabricated.

The gaps are **lifecycle/governance and one behavioral contradiction**, not numerical fiction:
- one real doc-vs-code contradiction (token-budget precedence),
- stale "all four local changes" OpenSpec claim vs 14 packages,
- one package missing its sprint brief and 8 of 14 missing traceability,
- program `SPRINTS.md` omits every qwen change while being the "active changes" guide,
- no machine requirement→evidence binding (no `id:` markers, empty `gate-config.json`),
- systemic unproven exit: clean-clone import receipt + central DevGate/RedEye are open everywhere, and 4 packages *omit* the central-gate task (all boxes checked) and can read as "done".
- no performance / "2026 vs top engines" evidence of any kind in the qwen set.

## Model role — Qwen3.6 35B is an oracle, not a product prerequisite

Qwen3.6 35B functions as a *reference/oracle* for independent token/logit parity checks against the
bounded CPU path audited below. It is **not** a product prerequisite and must not be wired to any
release gate. The owned Qwen3.6 workload is not the 35B prototype object (see
`docs/review-2026/local-models.md`); the prototype is not an owned asset, so no exit gate can depend
on it without a separate, explicitly authorized acquisition. Designing the engine around a Qwen3.6
35B checkpoint would gate the product on an unowned model.

## Ranked gaps (path:line → concrete correction)

1. **CONTRADICTION (behavioral)** `docs/qwen36-local-api.md:21` says token budgets "if both are valid the newer spelling wins". Implementation `src/local_chat_api.rs:552-562` **rejects** conflicting budgets: when both `max_completion_tokens` and `max_tokens` are present and differ it returns `400 invalid_token_budget` ("must match when both are set"); only equal values are accepted. Correction: rewrite the sentence to "when both spellings are present they must be equal; a conflicting pair is a 400; otherwise the single supplied value is used."

2. **DRIFT (stale scope claim)** `docs/qa/2026-12-22-qwen36-gguf.md:7` states "OpenSpec 2.4.2 strict across all four local changes passed." There are now **14** qwen change packages (and `openspec/OVERNIGHT-QUEUE.md` references ~40 packages). Correction: re-run `openspec validate --all --strict` at the pinned tip and restate the real count, or date the line as a historical Drop-03/05 snapshot.

3. **OMISSION (structural)** `openspec/changes/qwen36-attention-recurrence/` has **no `sprints/` brief** (the other 13 packages all have one) and no `traceability.md`. Correction: add `sprints/01-*.md` with entry/dependencies/exit and a traceability table.

4. **OMISSION (traceability)** 8 of 14 packages lack `traceability.md`: anthropic-local-messages, attention-recurrence, chat-continuation, greedy-generation, local-chat-api, local-chat-stream, standard-sdk-interop, packed-text-chat. Correction: add traceability head modelled on `qwen36-vocabulary-head/traceability.md` (requirement → script/oracle/test → gate).

5. **LIFECYCLE CONTRADICTION** `openspec/SPRINTS.md:8-12` "Active changes" lists **only** `alternate-driver-support`; the 14 qwen changes are neither listed, archived, nor marked complete, yet they carry `sprints/`. Also `SPRINTS.md:5-6` says "the route lives in its `sprint-plan.md`" but qwen packages use `sprints/NN-*.md` (no `sprint-plan.md` exists). Correction: add a qwen state row (active/complete/archived) and reconcile `sprint-plan.md` vs `sprints/` naming.

6. **UNVERIFIED (systemic exit)** Every generative package's remaining exit is "verify cumulative import from a clean clone" + "central DevGate/RedEye" — all `[ ]` open. Worse, 4 packages **omit the central-gate task entirely** (all boxes checked): chat-continuation, greedy-generation, local-chat-api, packed-text-chat. Under `SPRINTS.md`'s own rule "a sprint with no independent audit is not done", **no qwen change is done**; the all-checked tasks must not be read as acceptance. Correction: add explicit unchecked disposition rows to those 4 and do not treat checked boxes as proof.

7. **NO MACHINE TRACEABILITY** No `id:`/disposition markers on any qwen requirement (`git grep` in `…/specs` finds none); `.guardrails/spec-dispositions.json` has 0 qwen entries; `openspec/gate-config.json` is `{"default_mode":"advisory","specs":{}}`. Reliability rests on prose. Correction: add disposition markers or declare advisory-only explicitly in each package.

8. **AMBIGUITY** `docs/qwen36-memory.md:24` "the current public file-backed stack is limited to four blocks on CPU" collides in a reader's mind with `docs/qwen36-base.md` (40-layer file-backed base decoder). They are different APIs (`PreparedDecoderStack`, `src/qwen36_block.rs:219` — 4-block; `PreparedBaseDecoder`, `src/qwen36_block.rs:361` — 40-layer). Correction: name both APIs in the memory doc.

9. **EXTERNAL PINS UNVERIFIED (offline)** All `raw.githubusercontent.com` / HF-revision citations (llama.cpp `972b5fcc`, transformers `v5.27.1`, Strata `91eb3c22`, HF `5bc3e238`, `345d467b`) were not fetched. Docs correctly say "inspected, not run" / "inferred". `docs/qwen36-local-anthropic.md` additionally asserts "`2026-10-21` … is the default of the pinned Anthropic Python SDK" — an unverifiable-offline external claim. Correction: re-pin and confirm each URL/sha before distribution; mark the SDK-default claim inferred until confirmed.

10. **NO PERFORMANCE / NO 2026 COMPARISON** The qwen set deliberately carries zero throughput/t-s, prefill, or competitor data (only numeric tolerances, byte counts, RSS). Any cross-engine ("2026 vs top engines") comparison **cannot source a Qwen3.6 performance figure** from this slice. Correction: either add a measured decode/prefill gate or state "no performance evidence" explicitly so the comparison does not imply one.

11. **UNRUN COMMANDS** The `## Reproduce` blocks are valid-looking but not executable under local-only/offline/audit constraints (need network 206 ranges, `gguf==0.19.0`, `numpy==2.2.6`, `tokenizers==0.22.2`, Jinja2 3.1.6, and 2.85–22.85 GB sparse scratch). They must not be cited as executed. The `cargo run … -- plan-qwen36/inspect-gguf/serve-qwen36` forms match `src/main.rs:304,334,353`. (Note `docs/qwen36-head.md` Python `tokenizers==0.22.2` vs Rust crate `tokenizers = "=0.23.2"` in `Cargo.toml` — different ecosystems, not a conflict, but easy to misread.)

## Contradictions
- Token-budget precedence (gap 1) — the only true doc↔code contradiction found.
- Package lifecycles vs `SPRINTS.md` active-list (gap 5); "all four local changes" vs 14 (gap 2).
- "limited to four blocks" vs 40-layer file-backed (gap 8) — terminological, not factual.

## Missing documents
- `openspec/changes/qwen36-attention-recurrence/sprints/01-*.md`.
- `traceability.md` in the 8 packages listed in gap 4.
- A qwen change index / `openspec/proposals/tree-inventory/qwen36.md` (OVERNIGHT-QUEUE item 2 output) — absent at HEAD.
- No benchmark/performance doc and no 2026 competitor-comparison doc for Qwen3.6.

## Research-report consistency & planning consequences
The `docs/qwen36-*.md` narrative chain is internally consistent end-to-end (gguf → operators → block → stack → memory → base → head → greedy → chat → chat-continuation → local-api → local-stream → local-sdk → local-anthropic); each doc's "not proven" list is the next doc's subject, and error/tolerance figures match their QA notes. Planning hazards are well-documented (sparse-carrier logical-size quotas, non-sparse copies, provider range/digest flakiness, "do not validate release evidence with `--derive`", "run range gates sequentially"). Remaining consequences: the whole chain is CPU-only, 1–3 CPU token cases, no installed-file run, no sustained generation, no real Qwen EOS — so downstream "product parity" must stay open.

## Coverage table

Legend: **verified** = claim matches sampled code/tests and QA; **consistent** = internally consistent, no code conflict found; **gap** = missing/incorrect element; **contradiction** = doc conflicts with code/doc; **unverified** = checked box not backed by independent/central audit or offline pin; **historical** = stale dated claim.

| `path` | status | evidence / issue (reference) |
| --- | --- | --- |
| `docs/qwen36-base.md` | verified (partial scope) | 40-layer CPU base; 167,936 hidden / 640 experts match QA; only 2/1024 positions verified (doc:23) |
| `docs/qwen36-block.md` | verified | 73,005 scalars / 40 experts / 1.85e-6 match QA; `PreparedDecoderBlock` src/qwen36_block.rs |
| `docs/qwen36-chat-continuation.md` | verified | 744,960 logits, `Here's a`, Token/ContextLimit match QA; generate_chat src/qwen36_generate.rs:96 |
| `docs/qwen36-chat.md` | verified | template SHA 55d4 src/qwen36_chat.rs:9,49; EOS 248046/248044 :14,50; 128 msg/256 KiB :12-13 |
| `docs/qwen36-gguf.md` | verified | PACK_SHA 55983c… matches src/local_chat_api.rs; 753 tensors; test tests/gguf.rs:252 |
| `docs/qwen36-greedy.md` | verified | matches QA greedy; EOS 248046; generate_text src/qwen36_generate.rs:83 |
| `docs/qwen36-head.md` | consistent (pin note) | QWEN36_VOCAB 248320 src/qwen36_head.rs:12; tokenizer SHA 5f9e src/qwen36_tokenizer.rs:7-8; py 0.22.2 vs rust 0.23.2 ecosystems differ |
| `docs/qwen36-local-anthropic.md` | consistent (external pin unverified) | routes/versions src/local_chat_api/anthropic.rs:21-149; end_turn/max_tokens :330-331; "2026-10-21 SDK default" unverifiable offline |
| `docs/qwen36-local-api.md` | contradiction | :21 "newer spelling wins" vs src/local_chat_api.rs:552-562 rejects conflicting budgets 400 |
| `docs/qwen36-local-sdk.md` | verified | pins match tests/sdk/requirements-*.txt (openai 3.74.1, anthropic 2.25.0, httpx2 2.14.0), openai_chat.cjs 7.80.0 |
| `docs/qwen36-local-stream.md` | verified | stop header absent on SSE; SafeText marker guard src/local_chat_api.rs; live TCP test tests/gguf.rs |
| `docs/qwen36-memory.md` | gap (ambiguity) | :24 "limited to four blocks" vs 40-layer base; name PreparedDecoderStack (:219) vs PreparedBaseDecoder (:361) |
| `docs/qwen36-operators.md` | verified | 43,128 comps / 7.15e-7 match QA; PreparedGatedDelta/PreparedAttention tests/gguf.rs:391 |
| `docs/qwen36-stack.md` | verified | 132,225 scalars / 160 experts match QA; PreparedDecoderStack |
| `docs/qa/2026-12-22-qwen36-base.md` | consistent | matches base doc; local-only, central gate not run (stated) |
| `docs/qa/2026-12-22-qwen36-block.md` | consistent | matches block doc |
| `docs/qa/2026-12-22-qwen36-chat-continuation.md` | consistent | matches chat-continuation doc |
| `docs/qa/2026-12-22-qwen36-chat.md` | consistent | matches chat doc (183 IDs, 7 cases) |
| `docs/qa/2026-12-22-qwen36-gguf.md` | historical | :7 "all four local changes" stale (14 pkgs); "Drop 03/05" numbering undocumented |
| `docs/qa/2026-12-22-qwen36-greedy.md` | consistent | matches greedy doc (3,430 spans, 3,914,681,344 bytes) |
| `docs/qa/2026-12-22-qwen36-head.md` | consistent | 496,640 logits / top-5 match head doc |
| `docs/qa/2026-12-22-qwen36-local-api.md` | consistent | 9419 / 248,320 / gap 2.64 match; matches tests |
| `docs/qa/2026-12-22-qwen36-memory.md` | consistent | RSS 540748 vs 39976 match memory doc |
| `docs/qa/2026-12-22-qwen36-operators.md` | consistent | matches operators doc |
| `docs/qa/2026-12-22-qwen36-stack.md` | consistent | matches stack doc |
| `openspec/changes/qwen36-anthropic-local-messages/proposal.md` | consistent | bounded Anthropic subset; matches design |
| `openspec/changes/qwen36-anthropic-local-messages/design.md` | consistent | matches code routes/versions |
| `openspec/changes/qwen36-anthropic-local-messages/tasks.md` | gap | :4 unchecked (distribution); package lacks traceability.md |
| `openspec/changes/qwen36-anthropic-local-messages/specs/anthropic-local-messages/spec.md` | consistent | 1 req/3 scenarios vs code (messages+count, end_turn/max_tokens) |
| `openspec/changes/qwen36-anthropic-local-messages/sprints/01-local-plain-text.md` | consistent | brief matches spec |
| `openspec/changes/qwen36-attention-recurrence/proposal.md` | consistent | component-scoped, no-gen claim |
| `openspec/changes/qwen36-attention-recurrence/design.md` | consistent | matches src/qwen36_operators.rs |
| `openspec/changes/qwen36-attention-recurrence/tasks.md` | gap | :7-8 unchecked; MISSING sprints/ brief and traceability.md |
| `openspec/changes/qwen36-attention-recurrence/specs/qwen36-operators/spec.md` | consistent | 3 scenarios (recurrent/attention/invalid) vs design |
| `openspec/changes/qwen36-chat-continuation/proposal.md` | consistent | matches design |
| `openspec/changes/qwen36-chat-continuation/design.md` | consistent | matches generate_chat/generate_prepared_with_stops |
| `openspec/changes/qwen36-chat-continuation/tasks.md` | unverified | all boxes checked; NO central-gate task; no traceability.md (gap 6) |
| `openspec/changes/qwen36-chat-continuation/specs/qwen36-chat-generation/spec.md` | consistent | 2 scenarios vs real multi-token + context stop |
| `openspec/changes/qwen36-chat-continuation/sprints/01-real-chat-feedback.md` | consistent | brief matches QA |
| `openspec/changes/qwen36-decoder-block/proposal.md` | consistent | first-block scope |
| `openspec/changes/qwen36-decoder-block/design.md` | consistent | atomic mixer+MoE, matches src/qwen36_block.rs |
| `openspec/changes/qwen36-decoder-block/tasks.md` | unverified | :6-7 unchecked (clean-clone + central gate) |
| `openspec/changes/qwen36-decoder-block/specs/qwen36-block/spec.md` | consistent | 2 req/2 scenarios vs tests/gguf.rs:584 |
| `openspec/changes/qwen36-decoder-block/sprints/01-first-layer.md` | consistent | brief matches |
| `openspec/changes/qwen36-decoder-block/traceability.md` | consistent | maps block → check-qwen36-block.sh + tests/gguf.rs |
| `openspec/changes/qwen36-file-backed/proposal.md` | consistent | planner+file-backed scope |
| `openspec/changes/qwen36-file-backed/design.md` | consistent | 256-row tile, resident default |
| `openspec/changes/qwen36-file-backed/tasks.md` | unverified | :4-5 unchecked (fresh-clone + DevGate/RedEye) |
| `openspec/changes/qwen36-file-backed/specs/qwen36-memory/spec.md` | consistent | 2 req/2 scenarios vs qwen36_memory::inspect |
| `openspec/changes/qwen36-file-backed/sprints/01-index-and-file-backed-prefix.md` | consistent | brief matches |
| `openspec/changes/qwen36-file-backed/traceability.md` | consistent | maps plan/prefix → check-qwen36-stack.sh |
| `openspec/changes/qwen36-four-block-stack/proposal.md` | consistent | recurrent→attention boundary |
| `openspec/changes/qwen36-four-block-stack/design.md` | consistent | transactional four-block commit |
| `openspec/changes/qwen36-four-block-stack/tasks.md` | unverified | :7-8 unchecked |
| `openspec/changes/qwen36-four-block-stack/specs/qwen36-prefix/spec.md` | consistent | 2 req/2 scenarios vs tests/gguf.rs:736 |
| `openspec/changes/qwen36-four-block-stack/sprints/01-four-block-prefix.md` | consistent | brief matches |
| `openspec/changes/qwen36-four-block-stack/traceability.md` | consistent | maps prefix → check-qwen36-stack.sh |
| `openspec/changes/qwen36-gguf-foundation/proposal.md` | consistent | bounded index+op scope |
| `openspec/changes/qwen36-gguf-foundation/design.md` | consistent | Backend::prepare_matvec, Candle 0.11.1 |
| `openspec/changes/qwen36-gguf-foundation/tasks.md` | unverified | :7-8 unchecked |
| `openspec/changes/qwen36-gguf-foundation/specs/qwen36-gguf-probe/spec.md` | consistent | 3 req vs tests/gguf.rs:252, inspects 753 descriptors |
| `openspec/changes/qwen36-gguf-foundation/sprints/01-real-range-to-operator.md` | consistent | brief matches |
| `openspec/changes/qwen36-gguf-foundation/traceability.md` | consistent | requirement→src/gguf.rs, qwen36.rs, scripts |
| `openspec/changes/qwen36-greedy-generation/proposal.md` | consistent | shared-loop scope |
| `openspec/changes/qwen36-greedy-generation/design.md` | consistent | matches src/qwen36_generate.rs, EOS 248046 |
| `openspec/changes/qwen36-greedy-generation/tasks.md` | unverified | all boxes checked; NO central-gate task; no traceability.md (gap 6) |
| `openspec/changes/qwen36-greedy-generation/specs/qwen36-generation/spec.md` | consistent | 2 scenarios vs real greedy + rollback (tests/gguf.rs:1415-1427) |
| `openspec/changes/qwen36-greedy-generation/sprints/01-real-greedy-continuation.md` | consistent | brief matches |
| `openspec/changes/qwen36-local-chat-api/proposal.md` | consistent | answer-only non-stream scope |
| `openspec/changes/qwen36-local-chat-api/design.md` | consistent | matches src/local_chat_api.rs envelope/errors |
| `openspec/changes/qwen36-local-chat-api/tasks.md` | unverified | all boxes checked; NO central-gate task; no traceability.md (gap 6) |
| `openspec/changes/qwen36-local-chat-api/specs/local-chat-api/spec.md` | consistent | 3 scenarios vs loopback test tests/local_chat_api.rs |
| `openspec/changes/qwen36-local-chat-api/sprints/01-local-answer-only-chat.md` | consistent | brief matches |
| `openspec/changes/qwen36-local-chat-stream/proposal.md` | consistent | live SSE scope |
| `openspec/changes/qwen36-local-chat-stream/design.md` | consistent | observer-before-decode, matches code |
| `openspec/changes/qwen36-local-chat-stream/tasks.md` | gap | :4 unchecked (cumulative import); no traceability.md |
| `openspec/changes/qwen36-local-chat-stream/specs/local-chat-stream/spec.md` | consistent | 3 scenarios vs TCP/error/reset tests |
| `openspec/changes/qwen36-local-chat-stream/sprints/01-answer-only-sse.md` | consistent | brief matches |
| `openspec/changes/qwen36-packed-text-chat/proposal.md` | consistent | typed chat + termination |
| `openspec/changes/qwen36-packed-text-chat/design.md` | consistent | template digest bind src/qwen36_chat.rs:9 |
| `openspec/changes/qwen36-packed-text-chat/tasks.md` | unverified | all boxes checked; NO central-gate task; no traceability.md (gap 6) |
| `openspec/changes/qwen36-packed-text-chat/specs/qwen36-chat/spec.md` | consistent | 2 req/2 scenarios vs template+lifecycle tests |
| `openspec/changes/qwen36-packed-text-chat/sprints/01-text-chat-contract.md` | consistent | brief matches |
| `openspec/changes/qwen36-standard-sdk-interop/proposal.md` | consistent | official-client scope |
| `openspec/changes/qwen36-standard-sdk-interop/design.md` | consistent | matches tests/sdk harness |
| `openspec/changes/qwen36-standard-sdk-interop/tasks.md` | gap | :4 unchecked (real-model SDK+import); no traceability.md |
| `openspec/changes/qwen36-standard-sdk-interop/specs/standard-sdk-interop/spec.md` | consistent | 2 scenarios vs openai_chat.py/.cjs |
| `openspec/changes/qwen36-standard-sdk-interop/sprints/01-official-clients.md` | consistent | brief matches |
| `openspec/changes/qwen36-streamed-base/proposal.md` | consistent | 40-layer base scope |
| `openspec/changes/qwen36-streamed-base/design.md` | consistent | matches PreparedBaseDecoder src/qwen36_block.rs:361 |
| `openspec/changes/qwen36-streamed-base/tasks.md` | unverified | :5 unchecked (clean clone + resources) |
| `openspec/changes/qwen36-streamed-base/specs/qwen36-streamed-base/spec.md` | consistent | 2 scenarios vs tests/gguf.rs:1056 |
| `openspec/changes/qwen36-streamed-base/sprints/01-streamed-real-base.md` | consistent | brief matches |
| `openspec/changes/qwen36-streamed-base/traceability.md` | consistent | maps base → src/qwen36_block.rs + check-qwen36-base.sh |
| `openspec/changes/qwen36-vocabulary-head/proposal.md` | consistent | head+first-greedy scope |
| `openspec/changes/qwen36-vocabulary-head/design.md` | consistent | matches src/qwen36_head.rs greedy_id |
| `openspec/changes/qwen36-vocabulary-head/tasks.md` | unverified | :5 unchecked (prior regressions + clean import) |
| `openspec/changes/qwen36-vocabulary-head/specs/qwen36-vocab/spec.md` | consistent | 2 scenarios vs 496,640 logits test |
| `openspec/changes/qwen36-vocabulary-head/sprints/01-real-vocabulary.md` | consistent | brief matches |
| `openspec/changes/qwen36-vocabulary-head/traceability.md` | consistent | maps head → src/qwen36_head.rs/qwen36_tokenizer.rs |

Coverage: 100/100 qwen-scope paths read in full at pinned HEAD; 0 invented passes; ~60 verified/consistent, 1 contradiction, ~14 gap, ~11 unverified (checked boxes w/o independent/central audit), 1 historical.

## Limitations of this audit
- Read-only, offline: external URLs, HF digests, `httpx2`/SDK existence, and upstream source citations were not fetched; they are recorded as unverified pins, not passes.
- No binaries, tests, or gates were executed; "verified" means claim↔sampled-source agreement, not a re-run.
- Numerical tolerance tables were cross-checked doc↔QA but not recomputed.
- Cross-scope evidence (`src/`, `tests/`, `SPRINTS.md`, `gate-config.json`) was read for anchoring only and is out of this slice's scope.
