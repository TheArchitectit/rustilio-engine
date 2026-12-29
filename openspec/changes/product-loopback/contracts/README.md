# Text contract register - P2.1a

**Task set:** PT-0003 / SL-0007 (`text-contract`, P2.1). Tasks 2.1a.1-2.1a.7.
**State:** P2.1a runs no model. Every fact here is a pin or a synthetic fixture; none is a token, stop, fit or quality claim about a real pack.

## Files

| File | Task | Purpose |
| --- | --- | --- |
| [`text-contract.schema.v1.json`](text-contract.schema.v1.json) | 2.1a.1 | The versioned pack-scoped contract schema and the rules that refuse a null measurement presented as measured. |
| [`rejection-rules.v1.json`](rejection-rules.v1.json) | 2.1a.1 | One status class per rejection code; a class is never interchanged with another. |
| [`pack-M-01.json`](pack-M-01.json) | 2.1a.2 | Primary Qwen4 35B-A3B contract. |
| [`pack-M-06.json`](pack-M-06.json) | 2.1a.3 | Second graph, Muse Glimmer 30B dense variant. |
| [`pack-M-13.json`](pack-M-13.json) | 2.1a.4 | Calibration, Qwen3.8 2B Q6_K. |
| [`malformed-corpus.v1.json`](malformed-corpus.v1.json) | 2.1a.5 | The shared malformed-input corpus with one expected rejection code per case. |
| [`tool-dialect.v1.json`](tool-dialect.v1.json) | 2.1a.7 | Complete and malformed typed tool events, and one result round-trip. |
| [`oracle-vectors.v1.json`](oracle-vectors.v1.json) | 2.1a.6 | Synthetic render, special-token and stop vectors. |
| [`../../../tests/test_text_contract.py`](../../../../tests/test_text_contract.py) | 2.1a.5-2.1a.7 | The independent render/token/stop oracle and the contract, corpus and tool parsers. |

## Versioning

A contract says `"schema": "rustilio.text-contract/v1"`. A change to a required field, an enum or a rejection class is a new schema version; an additive fixture is not. `rejection_policy_ref` names the exact rules file a contract resolves through.

## Pin rule

A field is a pin only when it is measured. A null field is unmeasured and is listed in `unmeasured`; it is never an inferred default and never a family-name guess. The packs resolve as follows:

| Pack | Role | Measured here | Unmeasured (NOT_RUN) |
| --- | --- | --- | --- |
| M-01 | primary | identity length and whole-file SHA-256, declared geometry, context bound | template revision/SHA/dialect, EOS, end-of-turn, output bound, tool dialect |
| M-06 | second graph | identity length and whole-file SHA-256, declared geometry, context bound | template revision/SHA/dialect, EOS, end-of-turn, output bound, tool dialect |
| M-13 | calibration | identity, declared geometry, template SHA-256 and dialect, stop set the single token 248046 (EOS and end-of-turn), tokenizer SHA-256 | template source bytes, output bound, tool dialect |

A request against a pack with an unmeasured template is `unsupported_pack` (400) or `header_only_pack` (400); there is no fallback pack and no silent mode change.

## Rejection classes

`rejection-rules.v1.json` is the single source: 400 malformed/unsupported, 404 unknown model, 413 body bound, 429 retryable overload, 503 inference failure. `rejected` and `failed` never emit a success finish.

## Oracle scope

The oracle is standard-library and shares no code with the engine. It renders the declared ChatML dialect, maps special literals to their exact ids, and scans decoded text for a stop with a held-back prefix. Its synthetic vectors pass today. The real-pack rows are:

| Pack | Row | Result | Blocker |
| --- | --- | --- | --- |
| M-13 | render/token/stop over the pinned pack | NOT_RUN | template source and tokenizer bytes are not present at this revision; owner request-contract writer; expiry 2027-01-31 |
| M-01 | render/token/stop over the primary pack | NOT_RUN | template, specials and tokenizer are unmeasured; owner request-contract writer; expiry 2027-01-31 |
| M-06 | render/token/stop over the second graph | NOT_RUN | template, specials and tokenizer are unmeasured; owner request-contract writer; expiry 2027-01-31 |

No model, template or tokenizer bytes are stored in this directory.

# Transport and limits register - P2.1b

**Task set:** PT-0004 / SL-0007 (`text-contract`, P2.1). Tasks 2.1b.1-2.1b.5.
**State:** no model, socket or SDK runs here. The transports are rendered and normalized by the standard-library oracle; every limit is a source constant or a documented bound with its file and line.

| File | Task | Purpose |
| --- | --- | --- |
| [`event-model.v1.json`](event-model.v1.json) | 2.1b.1 | The canonical event sequence both transports collapse from, its terminals and its invariants. |
| [`transport-corpus.v1.json`](transport-corpus.v1.json) | 2.1b.2, 2.1b.5 | One corpus rendered as JSON and SSE, including empty success, both limits, pre-stream and post-partial failure, disconnect and the Anthropic variants. |
| [`limits-manifest.v1.json`](limits-manifest.v1.json) | 2.1b.3 | Routes, routing forms, HTTP version and framing, body/model/budget bounds, supported fields and every status class, each with its source or doc line. |
| [`client-matrix.v1.json`](client-matrix.v1.json) | 2.1b.4 | Exactly three qualified clients; every row is NOT_RUN at this revision with blocker, owner and expiry. |
| [`../../../tests/test_transport_contract.py`](../../../../tests/test_transport_contract.py) | 2.1b.1-2.1b.5 | The transport oracle, normalizer and the manifest, corpus and matrix checks. |

## Canonical events

One request has one event sequence. JSON is the collapsed view; SSE emits the role, delta, finish and usage frames before a single terminal. Only `stopped` yields a success finish (`stop`/`length` on OpenAI, `end_turn`/`max_tokens` on Anthropic); `rejected`, `failed`, `cancelled` and `disconnected` never do. A pre-stream failure is non-success HTTP JSON on both transports because no frame has opened; a post-partial failure is one error frame and the family's terminal, never a finish or success usage.

## Limits

The manifest reuses [`rejection-rules.v1.json`](rejection-rules.v1.json) for the classes it already names and adds the transport-only classes (403 `local_only`, 404 `not_found`, 405, 411, 415, the transfer-encoding and stream-version 400s, 501 and 502). The serial answer-only surface declares no retryable rejection: 429 queue and capacity classes belong to P2.2b admission and are not claimed. A value in this manifest is never inferred from a family name; a change to a bound, route or class is a new manifest version.

## Client matrix

Only OpenAI Python 3.74.1, OpenAI JavaScript 7.80.0 and Anthropic Python 2.25.0 are qualified, each pinned to the line in the docs that names it. Any other version is unqualified and gets the documented rejection. The matrix rows are NOT_RUN here because the SDK gates are cargo tests with wheel or npm installs; owner request-contract writer, expiry 2027-01-31.

## Oracle scope

The transport oracle shares no code with the engine. It renders the declared frames, normalizes both transports back to content, usage, finish and identity, and checks one terminal, no success after error and no terminal on disconnect. It proves the contract's shape, not a real HTTP delivery, flush or model output.

