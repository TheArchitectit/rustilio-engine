# PT-0025 — Context-bounded budgets and responsive control routes

Partition PT-0025, slice SL-0024, change `qwen36-local-chat-api`, requirements
`qwen36-local-chat-api-05` (context-bounded request and response budgets) and
`qwen36-local-chat-api-06` (responsive control routes during inference). Tasks
3.1–3.6.

Evidence labels used: **measured** (a command ran and produced the output
quoted), **inspected** (read in source), **inferred** (follows from inspected
code but was not executed here), **unverified** (no execution at this head).
This partition could not run the Rust suite (no cargo/rustc/builds in this
environment); every Rust test below is written but **NOT_RUN at a recorded
head**, which is a gate disposition, not a pass.

## What changed

### Removed fixed body cap (3.1)
`src/local_chat_api.rs`: the `MAX_BODY = 64 * 1024` bound and the fixed
`request_too_large` message are gone. The accepted body bound is now derived
from the served context: `body_limit() = context * MAX_TOKEN_BYTES`
(`MAX_TOKEN_BYTES = 256`, declared per-token source-byte ceiling;
`DEFAULT_CONTEXT = 1024` for the CPU surface). On the default CPU surface the
bound is 262144 bytes; the CUDA listener uses its own `settings.context` (at
most 32768 positions, 8 MiB). The bound stays finite, so a bounded buffer is
allocated before the body is read — the security surface is unchanged
(loopback bind, `Host` allowlist, `Origin` refusal, single-use credential rules
untouched).

### Context-bounded token budget (3.2)
`parse_openai` accepts any **positive** `max_tokens`/`max_completion_tokens`
and no longer enforces a fixed 96-token ceiling or requires a budget. The
effective budget is resolved after the prompt is counted (`ChatBackend::count_prompt`):

- count known — `remaining = context - prompt`;
  an explicit budget `> remaining` is refused with `400 context_length_exceeded`
  naming the served context; an absent budget runs `min(default, remaining)`;
- count unknown (a backend without counting) — an explicit budget `> context`
  is refused with the same named refusal; otherwise the explicit budget runs,
  or the default when absent.

`src/local_chat_api/serve.rs` holds `body_limit`, `budget` and
`context_refusal` so `src/local_chat_api.rs` does not grow past its cap.

Anthropic `src/local_chat_api/anthropic.rs` accepts any positive `max_tokens`
(0 still refused `invalid_token_budget`) and closes the same context budget.

`GET /v1/models` (`src/local_chat_api/models.rs`) advertises the served context
as `context_window`.

### Worker-thread serving (3.3, 3.4)
New `src/local_chat_api/serve.rs`:

- `serve_responsive` / `serve_until` run one accept loop and one inference
  worker thread under `std::thread::scope`. `LoopbackChat::next` is now an
  `AtomicU64`, so the listener is `Sync` and can be borrowed by both threads.
- The accept loop answers `GET /v1/models` (`serve_control`) directly, so a
  listing is answered while an inference is in flight. Inference requests are
  forwarded to the worker; unknown paths get the documented `404`.
- Exactly one inference runs at a time, guarded by `busy: AtomicBool`. While
  the worker serves, a second inference request is answered with the admission
  contract's retryable class `capacity_contention` (429); when the worker
  finishes it releases the slot and the next request is accepted.
- The prepared model owns `Rc`/`RefCell` state and is not `Send`; it is built
  and held entirely inside the worker closure. Only the `Send` pack opener
  crosses the thread boundary. `serve_verified_model`
  (`src/local_chat_api.rs`) and `serve_verified_qwen35`
  (`src/local_chat_api/qwen35.rs`) both build the model in the worker.
- The per-request inference path is the same `serve_request` the serial
  surface used: one terminal outcome, lifecycle, exposure/Host guard and
  admission are preserved. `serve_one`/`serve_recorded` still drive one
  request on the calling thread for the serial tests.

### Admission contract and limits manifest
`src/local_chat_api/admission.rs`: the serial demand's `scratch` and `outputs`
terms are now `DEFAULT_CONTEXT * MAX_TOKEN_BYTES` (the context-derived body and
output bounds) instead of the old 64 KiB figures; `MAX_STREAM_BUFFER` remains a
declared 64 KiB generated-text bound. `contracts/limits-manifest.v1.json`
(body bound, output bound, Anthropic `max_tokens` constraint, and the new
`capacity_contention` retryable row) and
`contracts/transport-corpus.v1.json` (TC-07/TC-08) were updated and their
source-line pins recomputed.

## Tests

New or extended (all Rust tests **NOT_RUN at a recorded head** here):

- `tests/local_chat_api_responsive.rs::control_answers_during_generation_and_concurrent_inference_is_retryable`
  — a slow fake backend is built inside the worker; `GET /v1/models` answers
  during the held inference, a second inference gets `429 capacity_contention`,
  the first completes, and the next request succeeds. Uses `serve_until`.
- `tests/local_chat_api.rs::a_body_above_the_old_cap_within_the_context_is_accepted`
  — a 70000-byte body (above the old 64 KiB cap, inside the context bound) is
  answered.
- `tests/local_chat_api.rs::the_token_budget_closes_against_the_served_context`
  — an absent budget runs the remaining context; a budget beyond it is a
  `400 context_length_exceeded` naming 1024.
- `tests/local_chat_api_models.rs::models_route_lists_the_running_model_without_a_backend`
  — now also asserts `context_window == 1024` in the listing and the one-model
  answer.
- `tests/support/qwen35_chat_budget.rs::listener_budgets_are_isolated_and_invalid_input_never_reaches_the_backend`
  — updated for the context-bounded semantics (1024 ceiling, positive budgets
  that fit).
- `tests/local_chat_api.rs::anthropic_text_json_and_pure_count_use_the_same_typed_input`
  and `anthropic_rejects_unsupported_input_with_its_error_envelope` — the
  Anthropic surface counts the prompt once to close its budget and accepts a
  positive `max_tokens` (97 is no longer refused).

Python stdlib gates actually run here:

- `python3 -B -m unittest tests.test_transport_contract tests.test_openspec_sync`
  — **measured**: 39 tests, OK at this head, after 16 source pins were
  repointed. Correction, 2026-12-30: an earlier note in this file reported the
  same green at the pre-split head; moving `read_body`/`parse_openai` into
  `input.rs` shifted every pinned line by four, the suite was red at the split
  head with two reported failures (the first miss aborts the run), and the pins
  now carry the shifted lines. The green above is the run after that repair.
- `python3 .devgate/scripts/openspec_proof_gate.py --root . --build` then
  `--check` (run from a sibling checkout's `.devgate`) — build **measured**
  OK, binding `qwen36-local-chat-api-05` and `-06` (proven 146 -> 148);
  `--check` is the pre-existing unproven-backlog red baseline (117 failures
  here vs 119 in the sibling tree), **not** introduced by this partition.
- `python3 .devgate/scripts/spec_index.py --repo . --check` — INDEX **measured**
  OK; the PROVENANCE section failures are the pre-existing baseline.
- `python3 -B .devgate/scripts/check_version_truth.py --repo .` —
  **measured** OK.
- `gen-checksums.py verify` — **NOT_RUN**: the checksummed set is
  `scripts/*.sh` only and no script changed; the script itself is absent from
  this worktree.

## Runnable smoke (lead, real server)

These are the exact commands the lead can run against a built, digest-verified
listener. Each row states its pass criterion; none was executed in this
partition (no cargo/rustc here), so every row is **NOT_RUN at this head** — a
gate disposition, not a pass.

1. Control route answers while a chat is open. Start one long request, then list
   the model with the loopback Host header:

   ```sh
   curl --noproxy '*' -sS -H 'Host: 127.0.0.1:8080' \
     http://127.0.0.1:8080/v1/chat/completions \
     -H 'Content-Type: application/json' \
     -d '{"model":"qwen3.6-35b-a3b","messages":[{"role":"user","content":"count slowly"}],"max_completion_tokens":1024,"stream":false}' &
   sleep 1
   curl --noproxy '*' -sS -H 'Host: 127.0.0.1:8080' http://127.0.0.1:8080/v1/models
   wait
   ```

   Pass: the `/v1/models` reply returns `object: "list"` with the bound id and
   a `context_window` equal to the served context, **before** the first curl
   finishes.

2. A second concurrent inference is the retryable overload. With the first chat
   still held open (above), send a second chat POST immediately:

   ```sh
   curl --noproxy '*' -sS -o /tmp/second.json -w '%{http_code}\n' \
     -H 'Host: 127.0.0.1:8080' -H 'Content-Type: application/json' \
     http://127.0.0.1:8080/v1/chat/completions \
     -d '{"model":"qwen3.6-35b-a3b","messages":[{"role":"user","content":"Hi"}],"max_completion_tokens":1,"stream":false}'
   ```

   Pass: prints `429` and `/tmp/second.json` carries code `capacity_contention`
   (the error envelope has no `retryable` field; the class is retryable per the
   limits manifest); the identical request after the first completes returns
   success.

3. A body above the old 64 KiB cap is accepted. Build a ~70 KiB chat body whose
   prompt fits the served context and post it:

   ```sh
   python3 -c "import json,sys; print(json.dumps({'model':'qwen3.6-35b-a3b','messages':[{'role':'user','content':'x'*70000}],'max_completion_tokens':1,'stream':false}))" > /tmp/big.json
   curl --noproxy '*' -sS -o /tmp/big.out -w '%{http_code}\n' \
     -H 'Host: 127.0.0.1:8080' -H 'Content-Type: application/json' \
     --data-binary @/tmp/big.json http://127.0.0.1:8080/v1/chat/completions
   ```

   Pass: the status is not `413`; a body that fits the served context is
   answered (or a `400 context_length_exceeded` naming the context if the
   prompt itself does not fit), never `request_too_large` at the old 64 KiB
   boundary.

## Open gaps (only the lead's real-server smoke can close)

- **Unverified**: a real >64 KiB prompt accepted end to end over the wire
  (the unit test uses a fake backend; the real packed model must be built and
  its prompt tokenized under the context bound).
- **Unverified**: `GET /v1/models` answering during a real generation on the
  CUDA listener, and `429 capacity_contention` on the wire for a real second
  inference; the Rust suite was not executed at this head.
- **Unverified**: `cargo fmt --check` and the full battery at this head; this
  environment may not build.
- The JSON (non-stream) answer text is buffered in a `String` without a hard
  byte cap; only the stream path enforces `MAX_STREAM_BUFFER`. Unchanged from
  before this partition and out of its scope.
