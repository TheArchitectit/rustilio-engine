# PT-0023 adjudication — TK id padding and the models-route closure row

**Submission reviewed:** `e4544285f42d22647b17928dc7c43aaeeae64a31` (Record the PT-0023 independent review acceptance; parent `de0ddd10fecb2ba85bbb63c1a58d7c7d90ed2a9c`, based on `7bc40b0dea4c0d82aac2149ca28f0c111ac8a57f` = origin/main at claim time).
**Verdict:** ACCEPT with two holder repairs, both landed with this adjudication.
**Reviewer independence:** the adjudicator was not the partition holder and made no edits; the two fixes below are for the holder to land alongside this record.

## Finding 1 — unpadded TK ids in the scope inputs (closed by this landing)

`TK-108`…`TK-112` are the only unpadded ids in the tree; every other row is 4-digit
(`TK-0001`…). The slip sits in all three scope inputs:

- `openspec/slices/task-map.jsonl:108-112` — the `"tk"` field of the five qwen36-local-chat-api rows.
- `openspec/slices/partitions.jsonl:23` — the `"tasks"` list of PT-0023.
- `openspec/slices/requirement-tasks.jsonl:56` — the `"tasks"` list of `qwen36-local-chat-api-04`.

Minimal fix (three files, all five ids, together): pad to `TK-0108`…`TK-0112`. Do not
touch `text_sha256`, `spec_sha256`, `task`, `section`, `summary`, or `title` — the
hashes cover task text and the spec, not the id. Landed: all three files padded, five
ids each, no hash or title field touched.

## Finding 2 — stale closure row for `qwen36-local-chat-api-04` (closed by this landing)

`openspec/changes/qwen36-local-chat-api/specs/local-chat-api/spec.md` still carried the
registration-era row `NOT_RUN | NOT_RUN | NOT_RUN - registered for PT-0023; …` although
the route, its guard and the zero-backend test landed at `39780625f58adcbe0c505177cdf4f86060e7ff0d..ccbca642e4351b1f5650e41ad582517ac3f332b2` and the
read-only review ACCEPT is recorded at `de0ddd10fecb2ba85bbb63c1a58d7c7d90ed2a9c` in
`openspec/changes/qwen36-local-chat-api/reviews/pt0023-models-route.md`. Exact
replacement, landed verbatim:

```
| qwen36-local-chat-api-04 | PARTIAL | `src/local_chat_api.rs`, `src/local_chat_api/models.rs` | NOT_RUN - `tests/local_chat_api_models.rs` (`models_route_lists_the_running_model_without_a_backend`: drives list, one bound id, unknown id `model_not_found`, non-GET `405` with `Allow: GET`, Origin `403` and foreign-Host `403` over a real socket, its backend counting and refusing every entry point, with a control chat request proving the counter can move; landed `3978062..ccbca64`, ledger rebound `de0ddd1`, read-only code review ACCEPT at `de0ddd1` per `openspec/changes/qwen36-local-chat-api/reviews/pt0023-models-route.md`; suite NOT executed at a recorded head by that review). Does NOT cover: cargo/test execution at this head; non-loopback peer refusal is asserted via Host/Origin headers, not a real off-host socket; the listing is the bound id only |
```

The row keeps verification `NOT_RUN` because the acceptance was a read-only code review
with cargo NOT_RUN; it is upgraded only when a battery records an executed head. The
holder refreshed `spec_sha256` for this row after the edit (the hash covers the whole
spec file).

## What this adjudication does not claim

No cargo/test execution at this head; the suite state is carried by the row above and
by whatever battery records the landed head. No product-measurement or other
cross-partition scope is adjudicated here.

## VERDICT: ACCEPT / FINDINGS: 2, both closed by holder repairs landed with this record

## Note, 2026-12-29 (audit F-P23a)

The claim ledger's PT-0023 release event (`refs/claims/ledger`,
`partitions/PT-0023.jsonl`, released 2026-12-29T20:36:30Z) lists the rows 15-16
`resource-accounting` `spec_sha256` refresh among the scope inputs "changed by
the main-first merge onto v0.1.0-alpha.51". That refresh actually landed in the
follow-up audit-fix commit `abba1fc9bd6a905b047891771c0cd03d4d8cd9c7`
(its parent `dceb943ce30788e54f6165bd1009833921087f18` still carried
`6a205134dd138fe81e83253ce4b0077d1589f78ed60e1c75c655e59b1a309f37`).
The claim ledger is append-only, so the release reason stands as written and
is corrected only here.
