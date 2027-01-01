// spec: product-efficiency-17

# F1 closed: the per-request cache rows carry the request's own id

Branch `work/2026-12-31-reqid-join`. The change commit is
`173c307b45bb6731679f9eb3595bfab60f0c3323` (base `a9763a64`, reviewed PASS at
that SHA in `openspec/changes/product-evidence/reviews/2026-12-31-reqid-join.md`)
and the merged tip is `c3e32637badc0ad08a476adfced32b7442cbeef1` (merge of
`origin/main` `2e688aa4de9fe7f7536c6e47de0f451cf96dd24c`). Every claim below is
for the exact SHA its section names.

Follow-up to PT-0048 (`4ff41ba`, reviewed at `03524ae`), whose row
`Per-request req join key` was OPEN: the request row printed `req=-` because a
`ChatBackend` never saw the id the listener admitted, while the served
`PROFILE` row printed the real one. This note records the threading that closes
it and the executed tests behind the claim. Nothing here is a device, model,
driver or P5 row.

## What changed

One id per admitted request, entered as a scope around the backend call that
prints the request's two cache rows. `src/local_chat_api/served.rs:147` holds a
thread-local `REQUEST`; `scope(req)` (`:159`) enters it and its guard restores
the previous id on drop; `request_id()` (`:177`) returns that id, or `-` when a
backend is driven without a request [inspected]. The id itself is the served id
the listener already minted per request — `chatcmpl-rustilio-<pid>-<clock>-<seq>`
from the monotonic `next: AtomicU64` in `LoopbackChat::identity`, `msg_<stamp>`
on the Messages lane — so no second counter was added and two requests cannot
share a key [inspected]. Before this change, while the id was already in the wire
response, the placeholder was written by three literal call sites.

| Site | Id it enters | Rows that carry it |
| --- | --- | --- |
| `src/local_chat_api.rs:659` | the admitted `chatcmpl-…` id | the two rows of every Chat Completions request, all shapes |
| `src/local_chat_api/anthropic.rs:316` | the served `msg_…` id | the two rows of every Messages request |
| `src/local_chat_api.rs:216`, `:247` | `served::request_id()` (local chat path adapter, JSON and stream) | its two rows |
| `src/local_chat_api/qwen35.rs:128` | `served::request_id()` (Qwen3.8 adapter, JSON and stream) | its two rows |
| `src/local_chat_api/minicpm5.rs:85` | `super::served::request_id()` (MiniCPM5 adapter) | its two rows |

The reporter is untouched below the id: one definition
(`served::report_request_cache`, `served.rs:127`), gated by `served_recording()`,
emitting `request_cache_rows` (`served.rs:138`, now `pub` so the pair is
testable without the process environment) as request row then cumulative row
[inspected]. The thread-local is per worker thread, and the inference loop runs
one request at a time, so the rows and their `PROFILE` row stay adjacent.

`ServedFacts` is byte-identical: no field was added, removed or reordered.

## Rows, measured

The pair below was printed by the executed test with `RUSTILIO_PROFILE=1`, one
Chat Completions request through the real `serve_request` path, read back from
that run [measured]:

```
residency-request: scope=request req=chatcmpl-rustilio-2280787-1798751868-0 hits=2 misses=2 hit_bytes=0 miss_bytes=0 bytes_read=8192 fills=0 evictions=0 ssd_hits=0 ssd_hit_bytes=0 demoted_ranges=0 demoted_bytes=0 promoted_ranges=0 promoted_bytes=0 discarded_ranges=0 discarded_bytes=0 ssd_spilled_bytes=0 ssd_reread_bytes=0 ssd_spill_events=0 ssd_reread_events=0 window_bytes=0 read_ahead_bytes=0
residency: scope=cumulative hits=3 misses=6 hit_bytes=0 miss_bytes=0 bytes_read=40960 fills=0 evictions=0 used_bytes=0 budget_bytes=0 window_bytes=0 ssd_hits=0 ssd_hit_bytes=0 demoted_ranges=0 demoted_bytes=0 promoted_ranges=0 promoted_bytes=0 ssd_used_bytes=0 discarded_ranges=0 discarded_bytes=0 ssd_spilled_bytes=0 ssd_reread_bytes=0 ssd_spill_events=0 ssd_reread_events=0 read_ahead_bytes=0
PROFILE v=1 req=chatcmpl-rustilio-2280787-1798751868-0 cell=- lane=- backend=cuda path=- prompt_tokens=2 cache=- build_rev=- counter_build=on launches=- launch_failures=- syncs=- h2d_copies=- h2d_bytes=- dtoh_copies=- dtoh_bytes=- alloc_calls=- alloc_bytes=- scratch_bytes=- reduction_scratch_bytes=- file_bytes=8192 verify_bytes=- cache_hits=2 cache_misses=2 head_resident=- head_calls=- head_bytes=- session_alloc_bytes=0 session_init_ms=0.000 prepare_ms=0.009 queue_ms=0.009 prompt_ms=- first_token_ms=- total_ms=0 shape=json stop=eos generated_tokens=1 n=1
```

Before, at `a9763a64` the same row was asserted as
`residency-request: scope=request req=- hits=2` (base
`src/local_chat_api/served.rs` test `the_rows_print_only_when_recording_is_on`)
[measured at that SHA]. Two consecutive requests, same run, two ids and two
`PROFILE` rows, each request row carrying its own [measured]:

```
residency-request: req=chatcmpl-rustilio-2280838-1798751869-0   PROFILE req=chatcmpl-rustilio-2280838-1798751869-0
residency-request: req=chatcmpl-rustilio-2280838-1798751869-1   PROFILE req=chatcmpl-rustilio-2280838-1798751869-1
```

The cumulative row carries no `req=` key by contract (its shape is the
unchanged `CacheStats::line()`), so the pair agrees on the request row's key and
on being one request's rows; the join a consumer needs — cache delta to served
row — is exact.

## Executed tests

`tests/reqid_join.rs` (284 lines, under the 600 test cap), all six executed at
`173c307b45bb6731679f9eb3595bfab60f0c3323` with
`cargo test --locked --all-features --test reqid_join`:

| Test | What it proves |
| --- | --- |
| `a_requests_rows_carry_the_id_the_listener_admitted` | the fixture backend sees the scoped id, the client reads the served id, the two are equal, the pair prints under it and never `req=-`, and the facts are the request's own delta |
| `consecutive_requests_get_distinct_ids` | two requests through one server get two ids, and the second pair names the second id |
| `the_scope_restores_the_id_it_replaced` | the guard restores the outer id, a nested request's key never leaks, and a backend outside a request prints `-` |
| `all_three_adapters_report_the_admitted_id` | the local chat path, Qwen3.8 and MiniCPM5 adapters each report through the shared reporter with `request_id()`, none passes the placeholder, and exactly one `report_request_cache` is defined |
| `the_messages_lane_reports_the_id_it_serves` | the Messages lane enters the same scope with its own `msg_…` id |
| `the_pair_carries_the_delta_and_the_declared_counter_set` | the request row keeps the declared counter set in the cumulative row's order, `read_ahead_bytes` last, and the cumulative row stays the totals |

Suite totals, executed: `cargo test --locked` **375 passed, 0 failed** (default
features); `cargo test --locked --all-features` **659 passed, 0 failed** (653 at
the base plus these six) [measured].

## Mutation controls

Each mutation was applied to the work tree, the suite re-run, and the file
restored before the next one [measured]:

| Mutation | Result |
| --- | --- |
| Qwen3.8 adapter passes `"-"` again | `all_three_adapters_report_the_admitted_id` FAILED |
| the Chat Completions scope entry removed | `a_requests_rows_carry_the_id_the_listener_admitted`, `consecutive_requests_get_distinct_ids` FAILED |
| the scope fixed at one literal id for every request | `a_requests_rows_carry_the_id_the_listener_admitted`, `consecutive_requests_get_distinct_ids` FAILED |

## The battery at the merged tip

The supervised fixture-parity battery ran once at
`e30e16dbe8249955b8d7c3ebec4eaca15b2474d5` (cell `pascal-control`, public device
label `gpu-0`, run class supervised fixture-parity device-lane check — no
qualification, model-workload or unattended row, no performance claim), as one
wrapped rebuild with the run-start identity
`PASS nvdriver master a1362dd3b1d1441e18067e888fc29bdef2c2ba1a up to date` and
the closed bracket
`PASS rebuild verified nvdriver a1362dd3b1d1441e18067e888fc29bdef2c2ba1a rust 1.101.0 4fe83d837d4fb63f0c49e9bf5c74ea07cb8ced25` [measured].

```
GPU tests executed:
  fixtures.cuda.bigram      PASS
  fixtures.cuda.residual    PASS
  fixtures.cuda.contextual  PASS
  device.identity           PASS   CUDA gpu-0 cell=pascal-control sm_61, driver=proprietary (proc_version), nvrtc=12.9
  check-cuda                PASS   exact parity line, exit 0
  live-lane.LQ-009          PASS
  live-lane.LQ-010          PASS
  rows.residency-format     PASS
  rows.request-id-join      PASS   a served request row carries the admitted id, never the placeholder
  live-lane.LQ-016          NOT_RUN  needs the pinned Qwen3.8 Q6_K artifact
  live-lane.LQ-018          NOT_RUN  needs the pinned Qwen3.8 Q6_K artifact
  served.device-request     NOT_RUN  a served device request is a model-workload run
  model-workload.gpu        NOT_RUN  no pinned open GGUF artifact on this host
```

`rows.request-id-join` is PASS at a tip where `173c307` is an ancestor, and the
run measured the joined row on the Messages surface:
`residency-request: scope=request req=msg_rustilio-<pid>-<clock>-<seq> …`
[measured; id redacted to its shape]. The full row table, the readiness record and
the device-identity redaction live in
`openspec/changes/product-evidence/evidence/gpu-battery-2026-12-31.md`, whose
`e30e16d` column this note references rather than duplicates.

This closes the NOT_RUN the earlier section of this note recorded for the shared
reporter on a device-capable build. It does not become a claim that a served
Qwen3.8 or MiniCPM5 request on a live lane joined its row: `served.device-request`
and the two LQ model rows stay NOT_RUN with their pinned-artifact blocker.

## Two deliberate widenings, and what the structural guard cannot prove

- `src/local_chat_api.rs:30` is `pub mod served` where it was `mod served`. It is
  deliberate: the pair, the scope and the accessor are the product's reporting
  contract, and the integration test that executes the real `serve_request` path
  reaches them through the crate. The crate is `publish = false`, so no external
  surface is claimed; the module's own docs already state the row contract
  [inspected].
- The three-adapter assertion is a source scan (`include_str!` plus a string
  check), so it proves the qualified call is present and that no seam passes the
  placeholder — not that the call is the argument at a seam a comment could
  shadow (review finding M2, non-blocking). The executed half is the shared
  reporter and the listener path; the device adapters' live rows stay `NOT_RUN`
  below, and no claim is made that a Qwen3.8 or MiniCPM5 request joined its row
  on a live lane.

## Gaps and NOT_RUN

| Row | State | Blocker | Owner |
| --- | --- | --- | --- |
| The Qwen3.8 and MiniCPM5 adapters' rows on a live lane | NOT_RUN | both adapters need the pinned artifacts and a device window; the adapter assertion here is structural (`include_str!` of the three sources) plus the shared reporter's executed pair | lead schedules the window |

- The structural adapter row is a source assertion, not a measurement of a
  served device request; it is labeled as such above and in the test.
- The thread-local scope is sound here because the inference loop serves one
  request at a time. A future concurrent server would need the id passed as a
  parameter instead; that is recorded, not changed [inspected].
