# Text contract register — P2.1a

**Task set:** PT-0003 / SL-0007 (`text-contract`, P2.1). Tasks 2.1a.1–2.1a.7.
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
| [`../../../tests/test_text_contract.py`](../../../../tests/test_text_contract.py) | 2.1a.5–2.1a.7 | The independent render/token/stop oracle and the contract, corpus and tool parsers. |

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
