# PT-0025 landing review — context-bounded loopback budgets and responsive control routes

Partition PT-0025, slice SL-0024, change `qwen36-local-chat-api`, requirements
`qwen36-local-chat-api-05` (context-bounded request and response budgets) and
`qwen36-local-chat-api-06` (responsive control routes during inference).
Independent landing review of the merge commit; writer and reviewer are
different sessions and this record was not produced by the branch author.

| Field | Value |
| --- | --- |
| Reviewed commit (full SHA) | `2f63f7adc3a5901cf12d6bef80b3db8423ce89b4` |
| Subject | `Merge origin/main into work/ before landing (D6) and resolve the tokenizer rename` |
| First parent (`HEAD^1`, branch side) | `a61f7920c48e9014bfdca7889cc0a39bf066768f` |
| Second parent (`HEAD^2`, main side) | `dd6e7226a1da5d105b0a1b6a5db3477abe6a272b` |
| Merge base | `26160708f2ce1e0a58905dd17a5cf1ac50ca6085` |
| Working tree at review start | clean (`git status --short` empty) |
| Review target dir | `CARGO_TARGET_DIR=/mnt/data/[user-01]/tmp/opencode/land-0025-review-target` (fresh, cold) |

**Checkout-state note (recorded after the measurements).** Every gate, read and
hash in this record was taken against the clean tree at `2f63f7a` (the cold clippy
and both suites compiled the resolved sources). While this record was being
written, another actor started a **rebase** in the same checkout at
`10:03:47-10:04:05` (`git reflog`: `rebase (start): checkout origin/main`, now
stopped on the same two conflicted files with the merge message from
`Bound loopback budgets by context… (PT-0025)`); `HEAD` is detached at
`dd6e7226` while the branch ref
`work/2026-12-29-pt-0025-6077258af43f` still resolves to
`2f63f7adc3a5901cf12d6bef80b3db8423ce89b4`. This reviewer did not start, touch or
abort that rebase and changed nothing but this file. Every line number and blob
claim below was re-verified against `git show 2f63f7a:<path>`, so the findings
bind that commit and not the transient worktree. The pre-push identity check for
whatever lands must name its own SHA.

Labels used below: **measured** (a command ran here and its output is quoted),
**inspected** (read in source), **inferred** (follows from inspected code, not
executed), **NOT_RUN** (no execution; named reason).

The nvdriver source gate is not applicable to this task: the diff touches no
nvdriver, alternate-driver, device or qualification surface (inspected:
`git diff --name-only dd6e7226 HEAD`, quoted in §4). No device, module, build
image or runner action was taken.

## 1. Conflict resolution — the highest-risk part of this merge

**Measured that a conflict really existed on exactly the two claimed paths:**

```
$ git merge-tree --write-tree --name-only a61f792 dd6e7226
db6c981ba677e819442753086a2602bf906f7657
src/local_chat_api.rs
src/local_chat_api/qwen35.rs
Auto-merging src/local_chat_api.rs
CONFLICT (content): Merge conflict in src/local_chat_api.rs
Auto-merging src/local_chat_api/qwen35.rs
CONFLICT (content): Merge conflict in src/local_chat_api/qwen35.rs
```

**What each parent contributed.** The decisive evidence is the main-side delta
since the merge base, which for these files is *only* the tokenizer rename:

```
$ git diff 26160708 dd6e7226 -- src/local_chat_api.rs src/local_chat_api/qwen35.rs
  src/local_chat_api.rs      | 9 +-
  src/local_chat_api/qwen35.rs | 8 +-
   4 hunks each: the `use` of qwen_tokenizer/qwen_vocab, `Qwen36Tokenizer` -> `QwenTokenizer`
   on the answer struct, `SafeText::new`, and the loader call
```

Nothing else in either file advanced on main after the branch forked: main's
whole contribution to the two conflicted files is the W-2 rename plus the
`TEXT_IDS` module move. Main's *other* files that advanced after the merge base
(`src/cuda.rs`, `src/packed_*.rs`, `src/lib.rs`, `src/qwen_vocab.rs`,
`src/qwen_tokenizer.rs`, …) are inherited untouched: `git diff HEAD^2 HEAD
--stat` lists only `src/local_chat_api*.rs` (quoted in §4), so the merge did not
rewrite main's tree.

The branch's contribution is the whole PT-0025 restructure (`serve_until`,
`build_and_serve`, the `built`/`failed`/`announced` flags, `serve.rs`,
`input.rs`, the budget functions, the admission `Demand::for_context`).

**What the resolution actually changed relative to the branch parent** — this is
the complete resolution diff, and it is exactly the rename:

```
$ git diff HEAD^1 HEAD -- src/local_chat_api.rs src/local_chat_api/qwen35.rs
src/local_chat_api.rs  (4 hunks): qwen36_tokenizer::{Qwen36Tokenizer, TEXT_IDS}
                                 -> qwen_tokenizer::QwenTokenizer + qwen_vocab::TEXT_IDS;
                                 QwenAnswer::tokenizer, SafeText::new, QwenTokenizer::load
src/local_chat_api/qwen35.rs (4 hunks): the same four sites in its `use super::{…}`,
                                 the answer struct and the loader
```

No hunk adds, removes or reorders logic. Per site:

- **CPU listener (`src/local_chat_api.rs`).** `serve_verified_model`
  (`:1200-1259`) keeps the `1..=1024` `max_context` guard, `open_verified_pack`
  with the pinned size/SHA, `.with_context(max_context)`, and the three flags.
  `build_and_serve` (`:1264-1297`) prepares on the worker, stores
  `built.store(true, Ordering::Release)` **after** the model and backend exist
  (`:1294`, immediately before `serve::inference_loop`), and every setup error
  returns before that store. The worker closure sets
  `failed_ref.store(true, …)` on `Err` and the accept-loop stop closure returns
  `true` on that flag, so a failed bind stops the loop, the join returns the
  worker's `Err`, and `serve_verified_model` returns it (non-zero exit). The
  `announced` flag is `swap(true, AcqRel)`-guarded, so the ready line prints
  once. `open_verified_pack` (`:1144-1196`) is byte-identical to main's.
- **CUDA listener (`src/local_chat_api/qwen35.rs`).** `serve_verified_qwen35`
  (`:196-255`) keeps main's `PACK_SIZE`/`PACK_SHA`, `open_verified_pack`,
  `settings.context` -> `max_context`, `TierPlan` line, `Cuda::new(device)`,
  `FileBackedQwen35::prepare(…, settings.kv, cache)`, the context/ceiling and KV
  prints, and `LoopbackChat::bind_qwen35(port, settings)`. The worker
  (`serve_qwen35_worker`, `:144-193`) raises `built` after the model exists and
  only then enters `inference_loop`; the error path sets `failed` and returns
  the error, same shape as the CPU listener.
- **`super` import list (`qwen35.rs:3-7`)** carries every name the file uses —
  `ANSWER, Answer, ChatBackend, ChatMessage, ChatPrompt, Error, Failure,
  LoopbackChat, PreparedModel (the trait behind `.prepare`/`.spec`),
  QwenTokenizer, Request (the `Receiver<Request>` parameter), SafeText,
  StreamAnswer, StreamFailure, Token, contains_marker, longest_marker,
  marker_prefix_hold, open_verified_pack` — and no name it does not (a
  `--all-targets --all-features -D warnings` clippy build is green, §2).
- **Stale-name count (measured, matching the commit claim):**
  `grep -c Qwen36Tokenizer src/local_chat_api.rs src/local_chat_api/qwen35.rs`
  -> `0` and `0`.

**Reachability of the readiness path (inspected).** `serve_until`
(`serve.rs:44-59`) polls the stop closure at the top of every accept-loop
iteration and `recv_timeout` returns at `ACCEPT_TICK = 50 ms`, so both the
failure stop and the one-shot ready print are reachable within one tick of the
worker changing a flag. A request accepted before the model exists is queued
(one at most: the first sets `busy`, later inferences get the documented 429) and
served once `inference_loop` starts; a request whose channel send fails after the
worker died is answered `503 inference_failed` instead of being dropped.

**Verdict on §1: nothing is lost from either parent.** The branch keeps its
worker structure, the rename is applied at every site, main's guards, pins,
settings and message text survive. The readiness signalling is intact and
reachable. It is **not** exercised by any test (see F3).

## 2. Gates, re-run fresh at `2f63f7a`

All commands ran in the reviewed checkout with
`CARGO_TARGET_DIR=/mnt/data/[user-01]/tmp/opencode/land-0025-review-target`. The
battery is the request's set; the `rebuild.py` wrapper was not used (its nvdriver
and stable-Rust identity refresh is not applicable to a local-chat-api change),
and `check-local.sh` was not re-run as a whole (its cargo half is covered below
line by line; its `.devgate` half is unavailable, §2.7).

### 2.1 Clippy — **measured, PASS**

```
$ cargo clippy --locked --all-targets --all-features -- -D warnings
    Checking rustilio-engine v0.1.0 (/mnt/data/[user-01]/tmp/opencode/land-0025)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 13.54s      RC 0
```

Also **measured**: `cargo fmt --all -- --check` -> exit 0.

### 2.2 Default suite — **measured, PASS**

```
$ cargo test --locked
90 suites: every "test result: ok. N passed; 0 failed" line
=> 335 passed, 0 failed, 0 ignored                                        RC 0
```

### 2.3 All-features suite — **measured, PASS**

```
$ cargo test --locked --all-features
90 suites => 554 passed, 0 failed, 0 ignored                              RC 0
```

Both totals equal the merge commit's claim exactly (90/335 and 90/554, 0 failed).

### 2.4 Citation policy — **measured, PASS**

```
$ cargo test --locked --test citation_policy
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.10s
```

### 2.5 Release cadence — **measured; FAIL on the branch, PASS at its base**

```
$ python3 scripts/check-release.py            # at the reviewed tip 2f63f7a
FAIL: alpha tag v0.1.0-alpha.56 is not on the first-parent line after the base

$ python3 scripts/check-release.py            # at origin/main dd6e7226 (side clone)
PASS count=3 limit=5 remaining=2 latest=v0.1.0-alpha.57 head=dd6e7226a1da5d105b0a1b6a5db3477abe6a272b next=v0.1.0-alpha.58
```

This is a branch-context reading, not a defect: the gate measures the
**first-parent** line, and main's alpha tags are on the second parent here. It is
green at the base the landing will extend, the window has room (`count=3
limit=5`, one landing row left two), and no tag is due. Disposition: PASS for
the landing, with the branch-head FAIL recorded as measured branch context.

### 2.6 Product plan — **measured; the requested target is not in the map**

```
$ python3 scripts/check-product-plan.py openspec/changes/qwen36-local-chat-api
ERROR UNKNOWN_CHANGE         openspec/changes/qwen36-local-chat-api: not part of the product plan map
1 error(s), 0 warning(s)
```

`qwen36-local-chat-api` is a Qwen3.6 local-API change, not a member of the
seven-package `local-inference-2026` plan that `scripts/check-product-plan.py`
validates; the refusal is the tool working as written, not a finding about this
tree. The plan itself was measured at both heads and is byte-for-byte the same
baseline:

```
$ python3 scripts/check-product-plan.py        # reviewed tip:  59 error(s), 0 warning(s)
$ python3 scripts/check-product-plan.py        # origin/main:   59 error(s), 0 warning(s)   (same rows)
```

Disposition: PASS (no plan regression); the change-dir invocation is inapplicable
by design.

### 2.7 Not run

- `python3 .devgate/scripts/openspec_proof_gate.py --check` — **NOT_RUN**: no
  `.devgate` overlay exists in this clone (the evidence record also runs it from
  a sibling checkout). Substituted by an independent ledger-vs-disk hash audit,
  §6.
- `scripts/topology_hygiene.py --range` — **NOT_RUN, exit 2**: "UNUSABLE: no
  deny-list found"; the deny-list is external by design and is not configured in
  this session. Substituted by the class sweep in §5.

### 2.8 Does `tests/local_chat_api_responsive.rs` exercise the readiness path?

**No.** It has one test, and it is the one requirement -06 needs, but it drives
`serve_until` with a hand-built fake backend, so it never enters
`serve_verified_model`/`serve_verified_qwen35` and never reads `built`, `failed`
or `announced`:

```
test control_answers_during_generation_and_concurrent_inference_is_retryable ... ok
```

That test does prove, over real loopback sockets: `GET /v1/models` answers
`200` while the first completion is held, the listing carries
`context_window == 1024`, the second inference is `429` with code
`capacity_contention`, the held request then completes `200`, and the next
request succeeds `200`. The other PT-0025 tests also pass in this battery:

```
test a_body_above_the_old_cap_within_the_context_is_accepted ... ok
test the_token_budget_closes_against_the_served_context ... ok
test models_route_lists_the_running_model_without_a_backend ... ok
```

**No test anywhere exercises the readiness signalling** (see F3).

## 3. PROC-11 — every measured claim in the merge message, re-read from disk

| Claim | Disk/measurement at `2f63f7a` | Verdict |
| --- | --- | --- |
| the merge conflicted in `src/local_chat_api.rs` and `src/local_chat_api/qwen35.rs` | `git merge-tree --write-tree --name-only a61f792 dd6e7226` names exactly those two, both `CONFLICT (content)` | TRUE |
| main renamed `Qwen36Tokenizer` -> `QwenTokenizer` (W-2) while the branch restructured into a worker thread with readiness signalling | `git diff 26160708 dd6e7226` on the two files is only that rename; `HEAD^1..HEAD` is only that rename; the worker structure is present at `local_chat_api.rs:1200-1297`, `qwen35.rs:144-255` | TRUE |
| resolution keeps the worker structure (`serve_until`, `build_and_serve`, `built`/`failed`/`announced`) | all present; `serve_until` called at `local_chat_api.rs:1232` and `qwen35.rs:223` | TRUE |
| `grep -c Qwen36Tokenizer` returns 0 and 0 | measured `0`, `0` | TRUE |
| the `super` import list carries `QwenTokenizer` plus `Request` | `qwen35.rs:5` has both; clippy green | TRUE |
| `src/local_chat_api/input.rs:16` reads `self.authorize_request(req)?;` | line 16 is exactly that (semantics identical to `a61f792`'s `if let Err(refusal) = … { return Err(refusal); }`) | TRUE |
| `tests/support/loopback.rs:35` carries `#[allow(dead_code)]` on `roundtrip` | the attribute is at **line 37** (`:35-36` are the two comment lines); `roundtrip` at `:38` | **line number off by two; substance TRUE** |
| three other test binaries call `roundtrip` and `local_chat_api_responsive` includes without calling | callers: `tests/gguf.rs`, `tests/local_chat_api.rs`, `tests/local_chat_api_models.rs` (plus the `qwen35_chat_budget` support module compiled into `local_chat_api.rs`); `local_chat_api_responsive.rs:8-9` includes the module and never calls it | TRUE |
| clippy `--all-targets --all-features -D warnings` clean | §2.1, RC 0 | TRUE |
| `cargo test --locked` 90 suites 335 passed 0 failed | §2.2 | TRUE |
| `cargo test --locked --all-features` 90 suites 554 passed 0 failed | §2.3 | TRUE |

The commit message names no unrun suite, so its *negative* space is honest — but
that negative space is exactly where the finding in §4/F1 lives: the python
transport-contract suite was neither claimed nor run, and it is red at this tip.

## 4. Scope

Requirements bound to SL-0024 (`openspec/slices/requirement-map.md:113-114`):
`qwen36-local-chat-api-05` and `-06`, "executed by PT-0025". The whole delta
against `origin/main` is 22 paths, every one inside those two requirements:

```
$ git diff --name-only dd6e7226 HEAD
.guardrails/openspec-proof-ledger.json                                   records (ledger rebuild at a61f792)
docs/qwen36-local-anthropic.md                                           -05: context-bounded max_tokens
docs/qwen36-local-api.md                                                 -05: budgets, body bound, context_window
openspec/changes/orev-ruling-bindings/specs/local-chat-api/spec.md        -05: the superseded 96 ceiling
openspec/changes/product-loopback/contracts/limits-manifest.v1.json      -05: body/output bounds, 429 row
openspec/changes/product-loopback/contracts/transport-corpus.v1.json     -05/-06: TC-07/TC-08
openspec/changes/qwen36-local-chat-api/{specs,evidence}/…                 -05 correction + PT-0025 evidence
src/local_chat_api.rs, src/local_chat_api/{serve,input,admission,
  anthropic,models,exposure,qwen35}.rs                                   -05/-06 implementation
tests/local_chat_api.rs, tests/local_chat_api_models.rs,
  tests/local_chat_api_responsive.rs, tests/support/loopback.rs,
  tests/support/qwen35_chat_budget.rs, tests/test_transport_contract.py   -05/-06 tests and pins
```

No path outside the scope: no `scripts/`, no `.guardrails/scope.json`, no
`Cargo.toml`, no device/driver/CI surface. The only non-code record entries are
the proof ledger (a generated board, rebuilt at the branch head per the normal
rebase step) and the partition's own spec/evidence documents. The merge itself
adds no path — `git diff HEAD^1 HEAD --name-only` is the two conflicted sources.

Tasks 3.1-3.6 (`tasks.md:12-17`) are all still unticked, which is correct: the
independent post-commit auditor owns every tick.

Two corroborating confirmations: the ledger rows -05/-06 bind the current
content (`src/local_chat_api/serve.rs` `ee127c2f…`, `src/local_chat_api/models.rs`
`90e8e104…` both hash-match disk), and the requirement text at
`specs/local-chat-api/spec.md` matches the implementation (`context_length_exceeded`
names the served context; the listing carries `context_window`).

## 5. Privacy sweep against the deny-list classes

`infra-info/topology/topology-denylist.json` does not exist in this clone (the
deny-list is external by design) and `TOPOLOGY_DENYLIST` is unset, so the gate
itself reports **NOT_RUN** (§2.7) — an unconfigured gate is never a pass. I ran
the class sweep by hand over every added line and every commit message in
`dd6e7226..HEAD`: host labels, runner names, private IPv4/IPv6 and CIDR, internal
DNS suffixes, device serials/UUIDs, bus/PCI/NVML identifiers, GPU model names,
absolute host paths, usernames and mail addresses.

Result: **no hits in any class.** The only addresses added are `127.0.0.1`
loopback forms and a documented example port; the only paths are repo-relative
or `/tmp/…` examples in the smoke recipe; no hardware, topology, serial or
machine identity appears in the diff or in the commit messages of the range.

## 6. Findings

### F1 — BLOCKING: the transport-contract source pins are stale at the reviewed tip, and this merge is what re-broke three of them

**Measured.** The pin suite is red at the tip and was much greener before the
merge:

```
$ python3 -B -m unittest tests.test_openspec_sync tests.test_transport_contract
    at 2f63f7a : Ran 39 tests ... FAILED (failures=5)
    at a61f792 : Ran 39 tests ... FAILED (failures=2)
    at dd6e7226: Ran 39 tests ... FAILED (failures=5)

failures at the tip:
  LimitsManifestTest.test_http_rows_point_at_the_lines_that_carry_the_rule
  LimitsManifestTest.test_model_ids_match_the_source_constant
  LimitsManifestTest.test_named_constants_match_source
  LimitsManifestTest.test_routes_match_the_cited_source_lines
  LimitsManifestTest.test_status_classes_are_named_at_the_cited_source_lines
```

`tests.test_openspec_sync` alone is `OK` (11 tests). Cause: the resolved import
block replaced one line
(`qwen36_tokenizer::{Qwen36Tokenizer, TEXT_IDS},`) with two
(`qwen_tokenizer::QwenTokenizer,` + `qwen_vocab::TEXT_IDS,`), so **every pinned
line in `src/local_chat_api.rs` below the imports moved by +1** and no pin was
repointed. This is exactly the failure this partition already repaired once for
the `input.rs` split (see its own evidence correction of 2026-12-30), re-created
by the merge.

Rows and offsets, read off disk: `model_ids[0].source.line 33` ->
`MODEL_ID` at 34; `routes[*].source.line 34` -> `CHAT_PATH` at 35;
`bounds.body_bytes.source.line 39` -> `MAX_TOKEN_BYTES` at 40;
`bounds.output_tokens.source.line 42` -> `DEFAULT_CONTEXT` at 43; the
`status_classes` rows at 233+ all shift by one. `bounds.output_tokens` is also
asserted as the literal `42` inside the python test, so the fix is not JSON-only.
Two rows were already wrong before the merge and stay wrong: `bounds.messages`
pins `src/local_chat_api/input.rs:167` (the 128-message check is at `:152`) and
`status_classes[not_found]` pins `src/local_chat_api/input.rs:36` (the 404 block
is at `:16-23`). The same +1 also left the new doc citation in
`docs/qwen36-local-api.md:23` pointing one line short of the served-context
default (`src/local_chat_api.rs:42`; `DEFAULT_CONTEXT` is at `:43`).

**Why blocking.** The partition's own evidence record states this suite green at
its head, and the corpus files are part of this partition's delivered scope. The
tip ships a claim its tree no longer supports, and the merge commit's
verification set (cargo only) could not have seen it. It is not a code defect and
does not regress the repo against main (main carries the same five failures), but
a partition-owned record that measures false at the landing SHA is not fit to
land under this repository's evidence discipline.

**Smallest honest fix.** Repoint the pins at the landing head and re-measure:
(1) add +1 to every `line` under a `file: "src/local_chat_api.rs"` pin below the
import block in `openspec/changes/product-loopback/contracts/limits-manifest.v1.json`;
(2) update the two literals in `tests/test_transport_contract.py:290-291`
(`39 -> 40`, `42 -> 43`); (3) fix the two pre-existing `input.rs` pins
(`bounds.messages` 167 -> 152, `not_found` 36 -> 21) and the `http.method` /
`method_not_allowed` rows, which now live in `input.rs` (`Method::Post` at
`:25`); (4) correct `docs/qwen36-local-api.md:23` to `:43`; (5) re-run
`python3 -B -m unittest tests.test_openspec_sync tests.test_transport_contract`
and quote the green. Re-review of the fix is a pin-diff check; the code path is
already accepted.

### F2 — MINOR: the merge message's line citation is off by two

`tests/support/loopback.rs:35` is a comment line; `#[allow(dead_code)]` is at
`:37`. The substantive claim holds (the attribute is on `roundtrip`, at `:38`).
Fix: correct the citation in any later record; no code change.

### F3 — MINOR: the readiness signalling has no test

`built`/`failed`/`announced` in `serve_verified_model` and
`serve_verified_qwen35` are proven by inspection and by the compiler only; the
responsive test drives `inference_loop` with a fake backend, so it never touches
them. Both real entry points need the pinned whole-file artifact (CPU) or a CUDA
device (qwen35), so this is honestly gated — but it should be recorded as
**inspected, not measured**, in the partition's evidence and left as a named
open gap for the whole-file smoke that the evidence already lists.

### F4 — OBSERVATION: the listener now accepts before the model exists

Main bound the socket only after preparing the model, so a client got
connection-refused until readiness. The resolution binds first and announces
second; during startup `GET /v1/models` therefore answers `200` before the ready
line, and one chat request can be queued and held (the busy slot keeps it to
one, so there is no unbounded queue). This is deliberate for the worker design
and is bounded and loopback-only; noting it so no one reads the early listing as
proof of readiness.

## 7. Disposition

Fit to land as code, not fit to land as a record yet.

- §1 conflict resolution: **PASS** — nothing lost from either parent, readiness
  intact and reachable, imports exact, rename complete.
- §2 gates: clippy, fmt, both cargo suites, citation policy, release cadence at
  base, product plan: **PASS**; proof gate and topology gate **NOT_RUN** with
  named reasons.
- §3 PROC-11: every measured claim re-verified true except the line number in
  F2.
- §4 scope: **PASS**, 22/22 paths inside SL-0024's two requirements.
- §5 privacy: **PASS** on the class sweep; the configured gate is NOT_RUN here.

The single blocking item is F1: a partition-owned pin suite that is red at the
landing SHA while the partition's record says green. The fix is mechanical and
touches only pins, one python literal map and one doc citation.

**REVIEW FAIL** — repoint the transport-contract pins (F1: `src/local_chat_api.rs`
pins +1, the two `tests/test_transport_contract.py` literals, the four stale
`input.rs` rows, `docs/qwen36-local-api.md:23`), re-run
`python3 -B -m unittest tests.test_openspec_sync tests.test_transport_contract`
to green at the new head, and re-submit for the pin-diff check. The resolved
merge itself needs no change.
