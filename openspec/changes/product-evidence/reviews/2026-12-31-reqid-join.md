# Review — request-id join key (finding F1) at `173c307b`

- **Verdict: PASS** at `173c307b45bb6731679f9eb3595bfab60f0c3323`
  (base `a9763a64c90152da9cdc9ff13cb824048a2ba531` = `origin/main`; one commit).
- Branch `work/2026-12-31-reqid-join`, pushed at the reviewed SHA
  (`git ls-remote origin refs/heads/work/2026-12-31-reqid-join` = `173c307b`).
- Reviewer: independent; did not write this code, did not change the worktree,
  any tag, the ledger or the registry. The only file this review adds is this
  note, left uncommitted.
- Nothing in the diff touches a device, driver or the alternate-driver track, so
  the mandatory nvdriver source gate is not engaged by it; no device action was
  taken here.

Labels: **[measured]** a command and its output in this checkout ·
**[inspected]** quoted source or record at the SHA · **[arithmetic]** computed
from quoted figures.

## Ruling on point 1 — the threading is correct and safe

**CORRECT.** One id per admitted request, entered as a scope around the backend
call, read back at the four seam sites; the guard restores what it replaced.

| Element | Where | Verdict |
| --- | --- | --- |
| thread-local, `None` default | `served.rs:147-153` | OK |
| enter + restore the previous id on drop | `served.rs:159-172` (`Scope(Option<String>)`, `Drop` puts back `self.0.take()`) | OK |
| `-` fallback only for a backend driven with no request | `served.rs:177-179` | OK |
| Chat Completions entry | `local_chat_api.rs:659`, after `try_admit`, before the backend runs | OK |
| Messages entry | `anthropic.rs:316`, before the stream/JSON backend call | OK |
| seams read the scoped id, JSON and stream alike | `local_chat_api.rs:216`, `:247`; `qwen35.rs:125-129` (called from both `complete` and `stream`); `minicpm5.rs:82-86` | OK |
| same id for one request's two rows and its `PROFILE` row | the id entered is the id the wire response prints (`id` / `msg_{stamp}`), and `report_served(&id, …)` prints that same value | OK, [measured] below |

Re-entrancy and reuse:

- The guard restores the previous value on drop, not `None`, so a nested scope
  unwinds correctly; `REQUEST` can never carry a finished request's key on a
  reused worker thread because every path that sets it drops the guard before
  returning (no `mem::forget`, no early return that skips the drop, no panics
  that bypass a `Drop`).
- Concurrency: each request is served on its own worker thread
  (`serve.rs:51-53` spawns the loop; the loop is one request at a time), so two
  requests cannot share a thread-local. The scope is therefore safe here and
  would *not* be safe under a future concurrent-async server — that limit is
  recorded in the evidence note and in the test's own header, not hidden.
- Borrow hazard: every `REQUEST.with` borrow is short and non-overlapping
  (`scope` mutably, `request_id` immutably for a clone), so no `RefCell` panic
  path is reachable from the seams.
- No `unsafe` added (`git grep unsafe` over `served.rs` and `tests/reqid_join.rs`
  finds nothing); `Cargo.toml`/`Cargo.lock` untouched, so no new dependency.

End-to-end join, reproduced by this review rather than taken on trust:
`RUSTILIO_PROFILE=1 cargo test --locked --all-features --test reqid_join
a_requests_rows_carry -- --nocapture` printed one pair plus the served row, all
three carrying the same key [measured]:

```
residency-request: scope=request req=chatcmpl-rustilio-…-0 hits=2 misses=2 hit_bytes=0 miss_bytes=0 bytes_read=8192 … window_bytes=0 read_ahead_bytes=0
residency: scope=cumulative hits=3 misses=6 … read_ahead_bytes=0
PROFILE v=1 req=chatcmpl-rustilio-…-0 cell=- lane=- backend=cuda …
```

The row's key equals the served row's `req` and equals the id the client read
off the wire (asserted in `a_requests_rows_carry_the_id_the_listener_admitted`),
so the join is a join on an independently observed value, not a counter agreeing
with itself.

## Ruling on point 2 — the invariants hold

**PRESERVED.** Each item checked at this SHA:

| Invariant | Evidence |
| --- | --- |
| both row prefixes unchanged (`residency-request: scope=request req=…`, `residency: scope=cumulative`) | `request_cache_rows` (`served.rs:138-145`) is byte-identical apart from going `pub`; prefixes asserted in `served.rs:421-439` and `reqid_join.rs:112-119` [inspected] |
| the request row's counter set did not move | `CacheStats::request_line` (`src/residency/stats.rs:124-149`) is *not in the diff*: 21 counters with `read_ahead_bytes` last; the new test pins the same 21 in the same order. (This review measured 21 counters; a "24-counter" count would be counting the `scope`/`req` prefix and one more key — the set itself is unchanged.) |
| cumulative row byte-identical to before | the cumulative half is still `now.line()`, untouched by the diff, and both suites assert it carries no `req=` key |
| exactly one `report_request_cache` definition | `git grep "fn report_request_cache"` → `served.rs:127` only; asserted twice (`reqid_join.rs:177-186`, plus the per-adapter negative) |
| `ServedFacts` untouched (additive-only rule) | no diff line inside `struct ServedFacts` (`served.rs:36-55`); no field added, removed or reordered |
| exactly two rows per request on all three adapters | each adapter has exactly one reporting seam and it calls the one reporter (`qwen35.rs:125`, `minicpm5.rs:82`, `local_chat_api.rs:213`/`:244`); the pair comes from one function, so a third row cannot appear from these seams [inspected]. Live two-row proof exists in the evidence capture, reproduced above; the device adapters' live rows remain NOT_RUN (below) |
| `-` remains only the no-request unknown | the only literal `"-"` left at a reporting seam is the unit test's own call (`served.rs:485`); the fallback lives in `request_id()` |
| no CPU product backend or fallback added | diff is instrumentation only; no new serving path, no fallback arm, `minicpm5` stays the existing CPU test-phase adapter |
| `ServedFacts`/row plumbing not duplicated | `report_request_cache` is called from `request_facts` only (`served.rs:186`), so the two adapters that use `request_facts` cannot emit a stray third row |

## Ruling on point 3 — tests are real, executed, and mutation-sensitive

Executed by this review at `173c307b`, with the prescribed CARGO/TMP dirs
[measured]:

```
cargo fmt --all -- --check                                   exit 0
cargo test --locked                                          375 passed, 0 failed, 1 ignored
cargo test --locked --all-features                           659 passed, 0 failed, 138 ignored
  └─ tests/reqid_join.rs: 6 tests, 6 passed — every named test in the evidence ran:
     a_requests_rows_carry_the_id_the_listener_admitted, consecutive_requests_get_distinct_ids,
     the_scope_restores_the_id_it_replaced, all_three_adapters_report_the_admitted_id,
     the_messages_lane_reports_the_id_it_serves,
     the_pair_carries_the_delta_and_the_declared_counter_set
cargo clippy --locked --all-targets --all-features -- -D warnings   exit 0
```

`375` and `659` reproduce the author's numbers exactly, and the base
`a9763a6` run measured here reads **653 passed, 0 failed, 138 ignored**, so the
six new tests are the whole delta and nothing else changed count [measured]. The two listener tests drive the **real**
`serve_request` path over a real socket with a fixture backend, and compare two
independently observed values (id off the wire, id inside the scope), so they are
not a counter checking itself.

Mutation probes run by this review in throwaway archive copies under `/var/tmp`
(the worktree was never edited) [measured]:

| Mutation | Result |
| --- | --- |
| `qwen35.rs` seam passes `"-"` again | `all_three_adapters_report_the_admitted_id` FAILED (5 passed, 1 failed) — claim reproduced |
| the Chat Completions scope entry (`local_chat_api.rs:659`) deleted | `a_requests_rows_carry_the_id_the_listener_admitted` and `consecutive_requests_get_distinct_ids` FAILED (4 passed, 2 failed) — claim reproduced |
| the scope fixed at one literal id for every request | the same two tests FAILED (4 passed, 2 failed) — claim reproduced |
| the `qwen35.rs` seam passes `"-"` **plus** a comment mentioning `served::request_id()` | the whole file PASSES — see finding **M2** |

The two device adapters' assertion is structural (`include_str!` plus a string
scan, `reqid_join.rs:170-190`) and the evidence says so: the source is scanned,
a live device row is not. **This limitation is honestly recorded** — the
evidence note labels the row "structural", and its NOT_RUN table gives the
blocker (pinned artifacts plus a device window) and an owner (the lead). On the
new GPU-evidence requirement: it does **not** block acceptance of the *code*,
because the seam's correctness is [inspected] literally (`&served::request_id()`
is the argument at `qwen35.rs:128` and `minicpm5.rs:85`) and the shared reporter
it calls is executed; it does block any claim that a Qwen3.8/MiniCPM5 request on
a live lane joined its row, and no such claim is made here.

## Findings, most severe first

**M1 — the evidence note never names its own SHA.** `reqid-join.md` binds claims
to "this SHA" (lines 73, 90, 95) and to the base `a9763a64`, but the change's own
SHA `173c307b45bb6731679f9eb3595bfab60f0c3323` appears nowhere in it [inspected].
The evidence contract is that a result is evidence for the exact SHA it names;
"this SHA" stops naming anything once the branch lands. **Fix at landing:** put
the full SHA in the note's header and in the "Executed tests" line. Documentation,
not code: does not block the verdict.

**M2 — the device-adapter guard is a text scan a comment can satisfy.**
[measured] A `qwen35.rs` whose seam passes `"-"` passes the whole test file when
a comment in the same file mentions the qualified call. So the structural check
proves the *string* is present, not that it is the argument. Mitigations, in
order of cost: strip `//` and `///` lines before scanning; assert the exact
argument form (the seam's call plus `&served::request_id(),` on the closing
line); or name the weakness in the record so a reader does not over-read it.
Non-blocking: the real seam is correct [inspected] and the live device row is
already a NOT_RUN owned by the lead.

**L1 — the F1 row it closes is still `OPEN` in the record it came from.**
`pt0048-cache-attribution.md:156` keeps `Per-request req join key | OPEN` with no
pointer to the new note, and `specs/residency-policy/spec.md:290` still reads
`product-efficiency-17 | PARTIAL | … NOT_RUN until PT-0048's evidence is
reviewed` [inspected]. The requirement legitimately stays PARTIAL (the read-ahead
scenario is separate), but the closed follow-up should be cross-referenced where
the OPEN row is, so the record does not carry two contradictory states.

**L2 — `mod served` became `pub mod served` and nothing says why.**
`local_chat_api.rs:30` widens the crate's public surface (`ServedRequest`,
`emit`, `Scope`, the row formatter) solely so the integration test can call it;
`publish = false`, so no external breakage, but the change is silent in both the
commit message and the evidence [inspected]. Either record the widening as
deliberate, or keep the module private and put the pair test where it can reach
it (`#[cfg(test)]` in `served.rs` already does this for the format).

**I1 — the six tests are invisible to the default-feature suite.** They are
gated `#![cfg(feature = "local-chat-api")]`, so `cargo test --locked` alone runs
none of them (this review read `running 0 tests` at the base and here)
[measured]. That matches the seven existing files with the same gate, and
`scripts/check-local.sh:62-66` runs both suites, so the gate is covered — but any
future claim of the form "the default suite proves the join" would be false.

**I2 — `Scope` has no `#[must_use]`**, so a bare `served::scope(&id);` statement
silently drops the scope and reports `-`. Every call site binds it to `_request`
today; the attribute would make the mistake a warning rather than a silent
regression.

**I3 — no claim event for this branch.** The ledger's last events are PT-0048's
submit/accept; the F1 follow-up has no claim or check-in of its own [inspected].
The lead should record the closure against PT-0048 (or the partition that owns
`product-efficiency-17`) when landing, so the F1 patch is traceable to a claim.

## What the separate GPU-evidence lane must show at this tip

The device adapters are the half this lane cannot prove. A GPU run at
`173c307b` that is offered as the Qwen3.8 lane's row must show, from the real
served path and not a fixture:

1. `residency-request: scope=request req=<id>` with a non-`-` id, and a
   `PROFILE v=1 req=<id>` row with the **same** id for the same request;
2. exactly two residency rows for that request — the request row then the
   cumulative row — and no third;
3. the cumulative row unchanged in shape, carrying no `req=` key;
4. the request row's 21 counters in the pinned order with `read_ahead_bytes`
   last, the delta reconciling with the cumulative counters;
5. at least two consecutive requests with distinct ids, each pair joining its
   own `PROFILE` row (proves no key leaks across requests on the reused worker
   thread);
6. the same for `shape=stream` as for `shape=json`, since the seam is shared.

Labels for that lane: the run's own SHA, the cell and the window; a missing
artifact or window is `NOT_RUN`, never a pass.

## Hygiene

- No task box ticked by this change (`tasks.md:56-60` are all `[ ]`), no tag
  moved or created (`git tag --points-at 173c307b` is empty), `Slice: SL-0047`
  trailer present.
- Pointee gates read at this SHA: `check-release.py` `PASS count=1 limit=5
  remaining=4 latest=v0.1.0-alpha.80 head=173c307b… next=v0.1.0-alpha.81` [measured];
  `check-openspec-sync.py` `OK — 22 checked` [measured].
- No hostname, username, serial, private IP, UUID or topology string in the
  changed files or the new evidence note [measured: targeted scan].
