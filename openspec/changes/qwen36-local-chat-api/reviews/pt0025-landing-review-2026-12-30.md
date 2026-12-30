# PT-0025 landing review — context-bounded loopback budgets and responsive control routes

Partition PT-0025, slice SL-0024, change `qwen36-local-chat-api`, requirements
`qwen36-local-chat-api-05` (context-bounded request and response budgets) and
`qwen36-local-chat-api-06` (responsive control routes during inference).
Independent landing review; writer and reviewer are different sessions.

| Field | Value |
| --- | --- |
| Reviewed commit (full SHA) | `bd73d6169877c50bfcbf6d9d8b3f9ff00998b590` |
| Subject | `Record the CPU test-suite consolidation as a tracked debt` |
| Rebased line | `dd6e7226a1da5d105b0a1b6a5db3477abe6a272b..bd73d6169877c50bfcbf6d9d8b3f9ff00998b590`: 11 first-parent commits, `dd6e7226a1da5d105b0a1b6a5db3477abe6a272b` = `origin/main` |
| Base (main side) | `dd6e7226a1da5d105b0a1b6a5db3477abe6a272b` |
| Branch side before the rebase | `a61f7920c48e9014bfdca7889cc0a39bf066768f` |
| Abandoned merge-first tip | superseded by `bd73d6169877c50bfcbf6d9d8b3f9ff00998b590`; the pre-rebase tip 2f63f7adc3a5901cf12d6bef80b3db8423ce89b4 was not replayed |
| Tree hash | the replayed commit's tree `55997bf8933d518876543c46060776e827be9230` (the published row cited the pre-rebase tree 25ca7bc81d6ee2459aa010fcc92fee8f02d743e7) |
| Working tree at review start | clean (`git status --porcelain` empty) |
| Review target dir | session-owned `CARGO_TARGET_DIR=<session temp>/land-0025-review-target` |

**Supersession.** A review record already existed at this path bound to the
abandoned merge commit (pre-rebase tip 2f63f7adc3a5901cf12d6bef80b3db8423ce89b4,
not replayed) with the verdict `REVIEW FAIL` on the transport
pins. That commit is not the landing candidate: it put alpha tags on a second
parent and was replaced by this linear rebase. This record replaces the file so
the note the accept verb reads binds the submitted SHA; the earlier text is not
lost and is readable at `git show 2f63f7adc3a5901cf12d6bef80b3db8423ce89b4:openspec/changes/qwen36-local-chat-api/reviews/pt0025-landing-review-2026-12-30.md`.

Labels below: **measured** (a command ran here, output quoted), **inspected**
(read in source), **inferred** (follows from inspected code, not executed),
**NOT_RUN** (no execution, named reason).

The nvdriver source gate is not applicable to this task: the diff touches no
nvdriver, alternate-driver, device or qualification surface
**inspected** (`git diff --name-only dd6e7226 HEAD`, quoted in §4).
`scripts/check-nvdriver.py` is **NOT_RUN**: this session has no dedicated
full clone and `NVDRIVER_SOURCE` is unset, and the change has no nvdriver path
to check. No device, module, image or runner action was taken.

## 1. The rebase resolution — the highest-risk part

**Measured that the resolved code is the branch side plus main's rename, and
nothing else.** Two exact diffs bracket it:

```
$ git diff a61f792:src/local_chat_api/qwen35.rs HEAD:src/local_chat_api/qwen35.rs
-    PreparedModel, Qwen36Tokenizer, Request, SafeText, StreamAnswer, StreamFailure, Token,
+    PreparedModel, QwenTokenizer, Request, SafeText, StreamAnswer, StreamFailure, Token,
-    qwen36_tokenizer::TEXT_IDS,
+    qwen_vocab::TEXT_IDS,
-    pub tokenizer: &'a Qwen36Tokenizer,
+    pub tokenizer: &'a QwenTokenizer,
-    let tokenizer = Qwen36Tokenizer::load(tokenizer_path).map_err(setup)?;
+    let tokenizer = QwenTokenizer::load(tokenizer_path).map_err(setup)?;
   (4 hunks, rename only)

$ git diff a61f792:src/local_chat_api.rs HEAD:src/local_chat_api.rs
-    qwen36_generate::FileBackedQwen36,
-    qwen36_tokenizer::{Qwen36Tokenizer, TEXT_IDS},
+    qwen_tokenizer::QwenTokenizer,
+    qwen_vocab::TEXT_IDS,
+    qwen36_generate::FileBackedQwen36,
   (plus QwenAnswer::tokenizer, SafeText::new, QwenTokenizer::load — 4 hunks, rename only)

$ git diff --stat 2f63f7a HEAD
 docs/qa/2026-12-30-cpu-suite-consolidation-debt.md            | 59 ++++
 .../contracts/limits-manifest.v1.json                         | 58 +--
 .../reviews/pt0025-landing-review-2026-12-30.md               | 440 ++++++++
 tests/test_transport_contract.py                              |  8 +-
```

So: **the merge resolution carried no code of its own** (the rebased code paths
are byte-identical to that pre-rebase tip,
2f63f7adc3a5901cf12d6bef80b3db8423ce89b4), and **the renaming is the whole main-side
delta on both files** (`git diff dd6e722:src/local_chat_api/qwen35.rs` shows the
worker structure as the only other change; `open_verified_pack`,
`serve_verified_model`'s `1..=1024` context check, the pinned `PACK_SIZE`/
`PACK_SHA`, `Settings`/`bind_qwen35` all appear unchanged against main).

**Readiness signalling — inspected, intact and reachable on both paths.**

- `src/local_chat_api.rs:1222-1258`: `built`/`failed`/`announced` are stack
  `AtomicBool`s, referenced as `built_ref`/`failed_ref`/`announced_ref` so each
  `move` closure copies only the reference. The worker stores
  `failed_ref = true` (Release) on any `build_and_serve` error; the stop closure
  returns `true` on `failed` first, then announces once on
  `built && !announced.swap(true)` (AcqRel).
- `src/local_chat_api.rs:1294`: `built.store(true, Ordering::Release)` sits
  **after** `FileBackedQwen36::prepare` and after the `QwenAnswer` borrow is
  formed, and **before** `inference_loop`, so no readiness line can name a model
  that does not exist.
- `src/local_chat_api/qwen35.rs:190`: the same store, after `Cuda::new` +
  `FileBackedQwen35::prepare` + the context/KV lines, before
  `super::serve::inference_loop`; the wrapper at `:223-254` carries the identical
  failed-then-announce closure.
- The announcement is reachable without traffic: `accept_loop`
  (`serve.rs:81-87`) calls `stop()` at the top of every 50 ms tick, so `built`
  is observed within one `ACCEPT_TICK`. Setup failure reaches the process as
  non-zero: `accept_loop` returns `Ok` on stop, `serve_until` returns
  `accepted.and(worked)`, and `worked` is the worker's `Err`, mapped to
  `Error::Backend` — the documented "never advertised, exit non-zero" contract.
- `serve_one`/`serve_recorded` still drive one request on the calling thread
  (`:555-573`), so the serial tests keep their entry point.

**Main's contributions preserved where main had them — inspected.**
`open_verified_pack` (`:1144-1196`) is byte-identical to main (no diff hunk);
`serve_verified_model` still validates `1..=1024` before binding
(`:1211-1213`); `bind_qwen35` still reads `settings.max_new` and now also
`settings.context` and `Demand::for_context(settings.context)` (`:544-551`);
`Settings`/`MAX_CONTEXT` re-exports unchanged.

**qwen35.rs import list — measured exact.** All 19 names in the `super::{…}`
list are used in the body (`ANSWER 1, Answer 2, ChatBackend 1, ChatMessage 5,
ChatPrompt 2, Error 7, Failure 12, LoopbackChat 2, QwenTokenizer 2, Request 2,
SafeText 1, StreamAnswer 2, StreamFailure 2, Token 1, contains_marker 1,
longest_marker 1, marker_prefix_hold 1, open_verified_pack 1`); `PreparedModel`
is used through the trait method `self.model.spec()` (`src/lib.rs:353`), which
is why it is neither dead nor flagged. No name is missing and none is unused —
independently confirmed by the forced clippy run in §2.

**Verdict §1: PASS.** Nothing from either side was lost; the worker structure is
intact and reachable; the rename is complete and applied at every use.

## 2. Gates, re-run fresh at this SHA

```
$ CARGO_TARGET_DIR=<session temp>/land-0025-review-target \
  cargo clippy --locked --all-targets --all-features -- -D warnings
    Checking rustilio-engine v0.1.0 (<session checkout>)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.39s      exit 0

# forced re-check of the crate after `touch src/lib.rs`, same flags:
    Checking rustilio-engine v0.1.0 (<session checkout>)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.03s      exit 0

$ cargo fmt --all -- --check                                                exit 0

$ cargo test --locked
    suites=90 passed=335 failed=0 ignored=1                                 exit 0

$ cargo test --locked --all-features          (first run, fail-fast)
    test result: FAILED. 2 passed; 1 failed; 2 ignored ...                  exit 101
    --- native_text_rejects_bounds_before_touching_inputs (tests/cli.rs:94)
        assertion failed: stderr.contains(message)
$ cargo test --locked --all-features --no-fail-fast   (second full run)
    suites=90 passed=554 failed=0 ignored=131                               exit 0
$ for i in $(seq 1 30); do cargo test --locked --all-features \
    --test cli native_text_rejects_bounds_before_touching_inputs; done
    30/30 ok (0 failures in 30 isolated runs)

$ python3 -B -m unittest tests.test_openspec_sync tests.test_transport_contract
    Ran 39 tests in 0.117s
    OK                                                                      exit 0
    (the pin suite the previous verdict was failing on — now green)

$ python3 -B scripts/check-release.py
    FAIL: cadence overrun: count=14 since v0.1.0-alpha.57 reached limit=5;
    create v0.1.0-alpha.58 now, without rewriting history                   exit 1
    (ONLY the cadence overrun: the tag-lineage error is gone)

$ python3 -B scripts/check-product-plan.py openspec/changes/qwen36-local-chat-api
    ERROR UNKNOWN_CHANGE openspec/changes/qwen36-local-chat-api:
    not part of the product plan map; 1 error(s), 0 warning(s)              exit 1
$ python3 -B scripts/check-product-plan.py            (tree-wide, documented form)
    59 error(s), 0 warning(s); lines naming qwen36-local-chat-api: 0         exit 1

$ CARGO_TARGET_DIR=… cargo test --locked --test citation_policy
    test result: ok. 4 passed; 0 failed

$ python3 -B scripts/check-openspec-sync.py --repo .
    gate-report: openspec-sync OK — 22 checked; sets, claims, route and
    traceability maps (…)

$ DEVGATE_ROOT="$PWD/.devgate" bash scripts/run-aiggp-gates.sh
    run-aiggp-gates: usage: not a directory: DEVGATE_ROOT=                exit 2
```

Dispositions:

- The `UNKNOWN_CHANGE` line for this change dir is **by design**: `PLAN`
  (`scripts/check-product-plan.py:57-75`) maps exactly the eight product-plan
  packages (`local-inference-2026`, `product-evidence` … `product-release`), and
  the qwen36 change packages were never in it. The tree-wide form is the one
  `CONTRIBUTING.md:276` and the docs use, and its 59 errors are the recorded
  pre-existing baseline (product-loopback reviews quote the same 59); none names
  this change.
- The AIGGP suite is **NOT_RUN** with a named blocker: this checkout carries no
  untracked `.devgate` framework overlay, and the wrapper refuses a non-directory
  root rather than silently reporting 31 green gates.
- The cold/warm wrapper of `CONTRIBUTING.md#before-every-rebuild` was not used:
  the commands above ran directly with an explicit session-owned target dir.
  `scripts/rebuild.py` re-derives the live nvdriver tip and `rustup update
  stable`, neither of which this review may consume (no nvdriver surface, and
  the gates here must not install or update a toolchain). Recorded as a
  deviation, not a waiver of any cargo gate shipped above.

**Verdict §2: PASS** for every Rust and python gate; cadence overrun is the
expected O-REV-5 disposition and not this partition's blocker; the AIGGP suite is
honest NOT_RUN.

## 3. PROC-11 — every measured claim re-read against disk

| Claim in the merge / rework / pin commits | Read back at `bd73d6169877c50bfcbf6d9d8b3f9ff00998b590` | |
| --- | --- | --- |
| 0 stale `Qwen36Tokenizer` in both files | `grep -c` = none in `src/local_chat_api.rs` and `src/local_chat_api/qwen35.rs`; the only surviving occurrences tree-wide are this review record and a historical addendum on `main` | TRUE |
| `input.rs:16` reads `self.authorize_request(req)?;` | `src/local_chat_api/input.rs:16` is exactly that | TRUE |
| `tests/support/loopback.rs:35` `#[allow(dead_code)]` on `roundtrip` | the attribute is on line 35, above `pub fn roundtrip` at 37 | TRUE |
| clippy `-D warnings` clean | forced re-check, exit 0 (§2) | TRUE |
| `cargo test --locked`: 90 suites, 335 passed, 0 failed | measured 90 / 335 / 0 (1 ignored) | TRUE |
| `cargo test --locked --all-features`: 90 suites, 554 passed, 0 failed | measured 90 / 554 / 0 (131 ignored) on the second full run | TRUE |
| every manifest source pin re-derived from the line carrying its rule | 27 pins printed and compared: bind 519 `Ipv4Addr::LOCALHOST`, host 728, origin 729, request_framing input.rs:47 `Transfer-Encoding`, method input.rs:25 `Method::Post`, streaming_version input.rs:165 `HTTP/1.1`, body_bytes 40 `MAX_TOKEN_BYTES = 256`, output_tokens 43 `DEFAULT_CONTEXT = 1024`, context_positions qwen36_generate.rs:45 `1..=1024`, messages input.rs:152 `> 128`, message_text_bytes chat_template.rs:16 `MAX_TEXT_BYTES = 256 * 1024`, routes/anthropic rows 21/22/23/128/155, and all 27 status-class rows — each line carries its rule | TRUE |
| the two corrected test literals | `qwen36_generate.rs:45` carries `1..=1024`; `chat_template.rs:17` carries `MAX_MESSAGES: usize = 128` (the 16 -> 17 literal in the commit text is right; the manifest's own `chat_template.rs:16` row is the *text-bytes* constant, so the two numbers are different rows, not a contradiction) | TRUE |
| 87 test binaries / 14 device-referencing / 73 not | measured `ls tests/*.rs \| wc -l` = 87, `grep -L` = 73, `grep -l` = 14 | TRUE |
| pin suite 39 tests OK | measured, exit 0 | TRUE |

One claim is **time-scoped** rather than false: the merge message's
`cargo test --all-features … 0 failed` reproduces (second run) but the first full
run at the same tree failed one test in a binary this diff does not touch — see
F1.

**Verdict §3: PASS.**

## 4. Scope against SL-0024

The slice owns exactly two rows (`openspec/slices/requirement-map.md:113-114`):
`qwen36-local-chat-api-05` and `-06`. All 24 changed paths serve one of them:

| Path | Serves |
| --- | --- |
| `src/local_chat_api.rs`, `input.rs`, `serve.rs`, `models.rs`, `admission.rs`, `anthropic.rs`, `exposure.rs`, `qwen35.rs` | 05 (context-derived body/output budgets, `context_window` listing) and 06 (worker thread, control route, 429 `capacity_contention`) |
| `tests/local_chat_api.rs`, `local_chat_api_models.rs`, `local_chat_api_responsive.rs`, `support/loopback.rs`, `support/qwen35_chat_budget.rs` | the two requirements' test surface |
| `contracts/limits-manifest.v1.json`, `contracts/transport-corpus.v1.json`, `tests/test_transport_contract.py` | pin/contract rows those two requirements move (retryable row, body/output bounds) |
| `specs/local-chat-api/spec.md`, `orev-ruling-bindings/specs/local-chat-api/spec.md`, `docs/qwen36-local-api.md`, `docs/qwen36-local-anthropic.md` | 05's dated correction and the documented surface |
| `.guardrails/openspec-proof-ledger.json`, `evidence/pt0025-context-budgets-responsive.md`, this review | records for 05/06 |
| `docs/qa/2026-12-30-cpu-suite-consolidation-debt.md` | record only: the test-binary inventory this partition moved, tagged `Slice: SL-0024` |

**No path is outside the requirement scope.** The debt note is the one adjacent
item — a record about the test battery, not about budgets — and it changes no
test, floor or gate. The change spec's closure rows for 05/06 are still
`NOT_RUN` and were not ticked here; the independent post-commit audit owns that.

**Verdict §4: PASS.**

## 5. Privacy sweep vs the topology/infra classes

The configured gate is **NOT_RUN**: `infra-info/` is an ignored private path
(`.gitignore:10-12`) and this clone carries neither the tree nor
`topology-denylist.json`, so `topology-hygiene` has no list to read. The class
sweep was done directly on `git diff dd6e7226..HEAD` for the classes that list
enumerates (hostnames and DNS suffixes, absolute home/temp paths, usernames and
mail addresses, private and tailnet addresses, device serials/UUIDs, PCI/NVML
identifiers, GPU model names, machine topology):

- No hostname, DNS suffix, username, mail address, serial, UUID, bus/PCI/NVML
  identifier, private or tailnet address, or GPU model name in any added line.
- The documentation and smoke recipes name only `127.0.0.1` / `localhost`, a
  loopback port and package constants — no hardware or topology.
- One personal-path class hit, in the **superseded** review record: an absolute
  build-directory path under the operator's home for the review target dir. This
  record names the same directory without the operator path.
- No added path is ignored by git (`git check-ignore` over all 24: no hits), so
  no private path entered the tree.

**Verdict §5: PASS** on the class sweep; the configured gate stays NOT_RUN with
the reason above.

## 6. Findings

- **F1 (observation, not a regression, no fix required to land).** One test in
  an untouched binary is unstable on this host: `tests/cli.rs:94`
  `native_text_rejects_bounds_before_touching_inputs` failed once in the first
  fully parallel `--all-features` run and passed 30/30 in isolation and in the
  second full run. `tests/cli.rs` is not in the diff and the test exercises
  `native-text` CLI argument validation, not this partition's surface. Recorded
  so the flake is not later credited or blamed to PT-0025.
- **F2 (minor doc pin, follow-up).** `docs/qwen36-local-api.md:23` says
  `src/local_chat_api.rs:42 for the served-context default`; `DEFAULT_CONTEXT`
  is on line 43 (the manifest row is correct at 43). Prose only, no gate reads
  it.
- **F3 (note, latent).** A request handed to the worker in the same instant the
  worker returns a setup error is dropped with the queue (`serve.rs:53` closes
  the sender) rather than answered by `answer_inference_failure`; the failure
  answer covers the worker-already-gone case only when the send itself fails.
  Reachable only while the process is already exiting non-zero after a failed
  setup, loopback-only, bounded to one in-flight slot.
- **F4 (pre-existing, not introduced here).** The proof ledger carries 31 source
  shas that no longer match disk — but the set is **identical** to the set at
  `origin/main` (31 at both heads, no additions, no fixes), so the rebuild in
  `271e6412e0fb852661f26c036663793dd417813a` did not introduce or regress it. The `qwen36-local-chat-api-01/02/04`
  rows still cite the pre-branch `src/local_chat_api.rs`; their refresh belongs
  to a ledger-wide regeneration, not this landing.

## 7. Disposition

- §1 rebase resolution: **PASS** — nothing lost from either side, readiness
  intact and reachable on both the CPU and CUDA paths, imports exact, rename
  complete.
- §2 gates: clippy, fmt, both cargo suites, the 39-test pin suite, citation
  policy, openspec-sync: **PASS measured**; `check-release.py` is the expected
  cadence overrun only; the change-dir product-plan `UNKNOWN_CHANGE` is by
  design; the AIGGP suite and the nvdriver gate are **NOT_RUN** with named
  reasons.
- §3 PROC-11: every measured claim reproduced at this SHA; the one time-scoped
  claim is F1.
- §4 scope: **PASS**, 24/24 paths inside SL-0024's two requirements.
- §5 privacy: **PASS** on the class sweep; configured gate NOT_RUN.

No blocking item. F2 and F4 are follow-ups, F1/F3 are observations.

**REVIEW PASS — fit to land**
