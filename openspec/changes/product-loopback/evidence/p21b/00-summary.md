# P2.1b evidence - transport contract and declared limits

**Task set:** PT-0004 / SL-0007 (`text-contract`, P2.1). Tasks 2.1b.1-2.1b.5.
**Requirements:** `product-loopback-06`, `product-loopback-07`.
**State:** contract and oracle work only. No model, socket, SDK, cargo or device ran in this partition. Transport claims are about the declared frame shape and the inspected source lines, never about a delivered response.

## Task mapping

| Task | Deliverable |
| --- | --- |
| 2.1b.1 | [`contracts/event-model.v1.json`](../contracts/event-model.v1.json): the canonical event sequence, terminals, usage layouts and invariants. |
| 2.1b.2 | [`contracts/transport-corpus.v1.json`](../contracts/transport-corpus.v1.json) plus the oracle and normalizer in [`tests/test_transport_contract.py`](../../../../tests/test_transport_contract.py). |
| 2.1b.3 | [`contracts/limits-manifest.v1.json`](../contracts/limits-manifest.v1.json): every value cites the source or doc line it was read from. |
| 2.1b.4 | [`contracts/client-matrix.v1.json`](../contracts/client-matrix.v1.json): exactly three pinned clients, all NOT_RUN here. |
| 2.1b.5 | Corpus cases TC-10, TC-11, TC-12 and TA-04: pre-stream failure, post-partial failure and disconnect on both transports. |

## What the oracle proves

- One accepted corpus normalizes equal across JSON and SSE for content, usage, finish reason and request identity (TC-01..TC-05, TA-01..TA-03).
- OpenAI SSE has exactly one terminal marker on success and after a partial failure, none on a pre-stream failure or a disconnect.
- Anthropic SSE has one `message_stop` on success, an error event and no `message_stop` after a partial failure, and never an OpenAI `[DONE]`.
- No success finish or success usage follows an error; a disconnect synthesizes neither a finish nor a marker.
- A pre-stream failure is the same non-success HTTP JSON on both transports.
- The stop cause survives on the JSON header only; the stream carries the collapsed reason.

## Limits

Every bound, route and class in the manifest was checked against its cited line by the test suite: 64 KiB body and the 1 to 96 budget at `src/local_chat_api.rs:26-27`, the 1 to 1024 context at `src/qwen36_generate.rs:44`, the 1 to 128 messages at `src/local_chat_api.rs:587` (the range literal the bound is read from; the shared `MAX_MESSAGES: usize = 128` constant is pinned separately at `src/qwen36_chat.rs:17`), the loopback bind, Host and Origin rules at `src/local_chat_api.rs:348,435,436`, all four byte routes and the two routing forms, the two accepted `anthropic-version` values at `src/local_chat_api/anthropic.rs:150`, and each status code in its cited error block. Classes already named in `rejection-rules.v1.json` agree with it; the transport-only classes are listed in the manifest and declare no retryable rejection on this serial surface.

No documented value disagreed with the source record at the first push. During this partition's window the completion ceiling rose from 32 to 96 at `ec04189` (src `MAX_NEW`, the anthropic message and the boundary test moved to 97). The manifest and corpus were moved to 96 and 97 and the source binding was refreshed; six records were not updated by that commit and still said 32, and a seventh, the `orev-ruling-bindings` id home for the same requirement, was found in review: `docs/qwen36-local-api.md:21`, `docs/qwen36-local-anthropic.md:14`, and `openspec/changes/qwen36-local-chat-api/specs/local-chat-api/spec.md:30,37`. That contradiction was recorded under `conflicts` in the manifest as a stop-and-report rather than silently rewritten; the records were then corrected at the records themselves with the dated record `docs/review-2026/corrections-2026-12-29.md`, the api doc's budget citation was corrected to the ceiling line and the range lines it means, and the `conflicts` entry was cleared. The contract test keeps the property that made the contradiction visible: a recorded conflict whose stale value is gone fails. The docs cite `src/local_chat_api.rs:27` for the ceiling, `:555-558` for the range check and `:569-576` for the pair check.

## Measurement

| Claim | Result | Where |
| --- | --- | --- |
| P2.1b tests, standard library | PASS (28 tests) | `02-suite.txt`, `tests/test_transport_contract.py` |
| Whole Python suite at this tree | PASS (346 tests) | `02-suite.txt` |
| Product plan gate | 59 pre-existing errors, 0 in product-loopback | `01-gates.txt` |
| OpenSpec sync, claim ledger, partitions | PASS, 0 findings | `01-gates.txt` |
| OpenAI Python 3.74.1 matrix execution | NOT_RUN: cargo test plus wheel install outside this partition; owner request-contract writer; expiry 2027-01-31 | `client-matrix.v1.json` |
| OpenAI JavaScript 7.80.0 matrix execution | NOT_RUN: cargo test plus npm install outside this partition; owner request-contract writer; expiry 2027-01-31 | `client-matrix.v1.json` |
| Anthropic Python 2.25.0 matrix execution | NOT_RUN: cargo test plus wheel install outside this partition; owner request-contract writer; expiry 2027-01-31 | `client-matrix.v1.json` |
| Real HTTP corpus over a live server | NOT_RUN: no socket or model run in this partition; owner request-contract writer; expiry 2027-01-31 | this note |
| Real-pack render/token/stop oracle | NOT_RUN: carried from P2.1a with the same blocker, owner and expiry | [`p21a/00-summary.md`](../p21a/00-summary.md) |

No model, SDK, wheel, lock or credential bytes are stored here.
