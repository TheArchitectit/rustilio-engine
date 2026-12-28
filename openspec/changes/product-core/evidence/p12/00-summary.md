# P1.2a graph state — implementation record

**Slice:** PT-0001 (tasks TK-0001, TK-0002, TK-0003; tasks 1.2a.1, 1.2a.2,
1.2a.3), change `product-core`.
**State:** implemented and exercised by tests at the head recorded below.
Two rounds of independent review are recorded in
`../../reviews/p12a-graph-state.md`; both returned PASS WITH FINDINGS, and
every finding is closed by a later commit. Acceptance on the claim ledger and
the post-commit audit are pending. No task box is ticked here.
**Safety:** CPU only. No GPU, CUDA module, device, driver or model file is
touched. Every fixture is synthetic and built by the test process; no owned
weight body is fetched, read, loaded or run. No performance, device, fit,
quality or support claim is made.

## State map

| Prepared-graph field (immutable) | Request-owned field (mutable) |
| --- | --- |
| `weights: Vec<PreparedWeight>` — each matched tensor's name, dtype, shape, operator name, kernel and stored bytes | `kv: Vec<Token>` — accepts tokens up to the admitted capacity |
| `operator: &'static str`, `kernel: Kernel` per weight — the match decision | `odd_ones: bool` — repeat/parity state carried across steps |
| `spec: ModelSpec` (vocab, EOS, max context) | `scratch: Vec<f32>` — per-step activation input |
| `state: StatePlan` — the admitted capacities and terms | `output: Vec<f32>` — the last completed step's logits |
| `occupancy: Occupancy` — the accepted closure result | `sampler_steps: u64` — greedy sampler bookkeeping |
| `backend: &dyn Backend` — borrowed immutably, never switched | `last: Option<Token>` — repeat-state cursor |

`PreparedGraph` has private fields, no `&mut self` method and no
`Cell`/`RefCell`/`Mutex`/atomic. `Session<'g, 'b>` holds `&'g PreparedGraph<'b>`
plus its own `RequestState`. After any error the session replaces its state with
a fresh one and every later call returns `GraphError::Session`. The output
buffer is empty until a step completes and empty again after an error, so a
refused request never exposes logits.

## What is implemented, per task

| Task | Implementation | Test |
| --- | --- | --- |
| 1.2a.1 prepared/request split | `src/graph_state/graph.rs` (`PreparedGraph`), `src/graph_state/session.rs` (`Session`, `RequestState`) | `two_interleaved_sessions_keep_their_own_outputs`, `an_errored_session_is_unusable_and_perturbs_nothing`, `a_request_beyond_the_admitted_state_is_refused_before_execution` |
| 1.2a.2 operator matching | `src/graph_state/capability.rs` (`OperatorCapability`, `TensorRequirement`, `match_tensor`, typed `MatchError`), `src/graph_state/dispatch.rs`, `Backend::kind` and `GraphPlan::backend` in `src/graph_state/mod.rs` | `each_tensor_dispatches_only_to_an_operator_covering_its_dtype`, `an_uncovered_tensor_is_refused_naming_tensor_operators_and_fact`, `a_tensor_with_no_operator_for_the_backend_is_refused`, `a_backend_of_another_kind_than_the_plan_is_refused`, `a_tensor_outside_every_operator_shape_is_refused` |
| 1.2a.3 admission | `src/graph_state/admission.rs` (`Demand`, `Term`, `Budget`, `close`), `prepare` in `graph.rs` | `an_over_budget_load_is_refused_before_reading_any_tensor_byte`, `an_unknown_demand_term_is_refused_before_reading_any_tensor_byte`, `an_unknown_term_is_refused_even_when_the_load_is_also_over_budget`, `a_plan_that_leaves_a_model_term_undeclared_is_refused` |

## Admission terms used

Terms follow `product-measurement/resource-contract.md` Sec. 4: weights as
physical resident bytes (the sum of matched tensor spans), plus `kv`,
`recurrent`, `sliding_window`, `engram`, `nextn`, `scratch`, `read_ahead`,
`output` and `safety`. A term not declared is `Term::Unknown`, never zero
(Sec. 7). `StatePlan::declared` states the request-owned terms and leaves the
sliding-window, engram, nextn and safety terms `Unknown`; `with_model_terms`
states those four. Closure closes one declared step, `Budget.step_tokens`.
The contract defines the peak as the maximum over every declared step; taking
that maximum over several steps is left to the caller that declares them. Closure refuses an unknown term first and
then an over-budget peak, naming the largest term. Admission runs after the
match and before the first `TensorSource::read_tensor` call, so a refused plan
reads zero tensor bytes.

Admission numbers in the tests (`measured`):

| Case | Demand | Budget | Result |
| --- | --- | --- | --- |
| accepted toy plan | 64 + 64 + 4 + 16 + 0 + 16 = 164 B (weights, kv, recurrent, scratch, read-ahead, output) | large enough | prepared; tensor bytes read |
| over budget | the same 164 B | 100 B | refused, limiting term `weights`, 0 tensor bytes read |
| unknown term | `read_ahead` not declared | large enough | refused as unknown, 0 tensor bytes read |
| unknown term under a tight budget | `engram` not declared, the declared demand of 164 B alone exceeds the budget | 100 B | refused as unknown, not as over budget, 0 tensor bytes read |
| undeclared model term | a plan from `StatePlan::declared` alone | large enough | refused as unknown, term `sliding_window`, 0 tensor bytes read |

## Refusal output

Each line below is the message format `inspected` in the source, with the parts
each test asserts (`measured` as passing assertions):

| Refusal | Message |
| --- | --- |
| tensor with no covering operator | `tensor half: no declared operator accepts dtype F16 (operators tried: dense-f32)` |
| operator on the wrong backend | `tensor <name>: no declared operator accepts backend <label> (operators tried: <names>)` |
| backend of another kind than the plan | the same message shape, typed `MatchError::Backend`, with the backend's own kind (`cpu` or `host` in the two tests); raised before any operator is matched and before any tensor byte is read |
| operator bound to a kernel for another dtype | the dtype refusal, naming the operator: a declaration whose kernel does not consume the dtype it names covers nothing |
| tensor shape not accepted | `tensor <name>: no declared operator accepts shape [<dims>] (operators tried: <names>)`; the test asserts `shape [4x4]` and the operator name `tall-f32` |
| unknown demand term | `admission refused on ram at 16 tokens: term read_ahead is unknown (<reason>)` |
| over budget | `admission refused on ram at 16 tokens: demand 164 B exceeds budget 100 B, limiting term weights` |
| request past the admitted KV | `request would hold more than the 2 admitted kv tokens` |
| token outside the vocabulary | `token 99 is outside the graph vocabulary` |
| use of a failed session | `session is unusable after an earlier error` |

## Verification at `3dfd110c859374e2f5bd9039beac39677266d065`

`01-gates.txt` holds the captured lines. That commit is the slice's code with
`main` at `79c1e2d1bb51b57a06695c0cf0f0f71374770a34` (`v0.1.0-alpha.37`)
merged in. The commit after it, `e432713`, changes this record, the gate
capture in `01-gates.txt`, one sentence of the design text and one row of the
traceability map; no source or test file. Every commit after it changes this
record, the reviewer note and the files that link to it. Everything in this section is `measured` at that head on one
laptop-class development machine, under one guarded run whose wrapper
verified its toolchain identities at both ends. No GPU, device or model was
involved.

- `cargo fmt --all -- --check`: clean.
- `cargo test --locked`: all 72 result lines ok; the 13 graph-state tests pass.
- `cargo test --locked --all-features`: all 72 result lines ok; the 13
  graph-state tests pass again, including the Q6_K dispatch case.
- `cargo clippy --locked --all-targets --all-features -- -D warnings`: clean.
- `cargo build --locked --release --all-features`: clean.
- Python-side: `openspec-sync OK — 22 checked`, 17 test-floor suites ok,
  `work-branches OK — 1 checked; 1 open with a live claim`,
  `claim-ledger OK — 49 checked; 0 finding(s)`.

The 13 graph-state tests:

| Test | What it holds |
| --- | --- |
| `two_interleaved_sessions_keep_their_own_outputs` | two sessions on one prepared graph never share request state |
| `an_errored_session_is_unusable_and_perturbs_nothing` | a failed session drops its state, returns `GraphError::Session` afterwards and leaves the other session's output unchanged |
| `a_request_beyond_the_admitted_state_is_refused_before_execution` | a request past the admitted KV capacity is refused before any step runs |
| `each_tensor_dispatches_only_to_an_operator_covering_its_dtype` | every tensor goes to an operator that accepts its dtype |
| `an_uncovered_tensor_is_refused_naming_tensor_operators_and_fact` | the error names the tensor, the operators tried and the fact that none fits |
| `a_tensor_with_no_operator_for_the_backend_is_refused` | the error names the backend; no tensor byte is read |
| `a_backend_of_another_kind_than_the_plan_is_refused` | a CPU backend under a device plan, and a host backend under a device plan, are refused before matching; no tensor byte is read |
| `a_tensor_outside_every_operator_shape_is_refused` | a tensor whose shape no operator accepts is refused, naming tensor, shape and operators; no tensor byte is read |
| `an_operator_bound_to_a_kernel_for_another_dtype_covers_nothing` | a declaration that names Q6_K and binds the F32 kernel matches nothing and is refused as an uncovered dtype |
| `an_over_budget_load_is_refused_before_reading_any_tensor_byte` | a load past the budget is refused, naming the limiting term; no tensor byte is read |
| `an_unknown_demand_term_is_refused_before_reading_any_tensor_byte` | an undeclared demand term is refused as unknown; no tensor byte is read |
| `an_unknown_term_is_refused_even_when_the_load_is_also_over_budget` | with an unknown term and a demand over budget, the refusal is the unknown term |
| `a_plan_that_leaves_a_model_term_undeclared_is_refused` | a plan that states no sliding-window, engram, nextn or safety term is refused, naming the first |

Changes the lead made while bringing the module up (all `measured` by the
battery above): a test helper that reads a refused `prepare` without formatting
the prepared graph; `Debug` on `ModelSpec`; the session output buffer now
starts empty (a poisoned session used to rebuild it with zero-filled logits,
which the test rightly refused); two clippy corrections in dispatch and
matching; named demand terms and formatting in the test.

Changes made after the first independent review of the module:

- A backend whose kind differs from the plan's declared backend kind is
  refused before any operator is matched.
- `StatePlan::declared` takes an explicit `read_ahead` term.
- Tests were added for the backend-kind and shape refusals.
- The P1.2 task and design texts were aligned with the phased record and the
  interface as implemented.

Changes made after the second independent review, at `4124b8d` (all
`measured` by the battery above):

| Finding | Change |
| --- | --- |
| A declaration could name a quantized dtype and bind the kernel that consumes F32, and nothing refused it | an operator covers a dtype only when it names the dtype and its kernel consumes that storage form; a new test holds it |
| The state plan had no field for the contract's sliding-window, engram, nextn and safety terms, so they were admitted as if zero | the four terms are carried; a plan that leaves one undeclared is refused as an unknown term; two new tests hold it |
| The record said the backend-kind test covered a host backend under a host plan; that case is refused at operator matching instead | the test's second case now uses a device plan, and the record is corrected |
| No test had an unknown term and an over-budget load together | a new test holds that the unknown term is the refusal |
| Closure was not described as a per-step primitive | the code and this record say that closure closes one declared step |

Two battery runs before the passing one failed, and both are kept here:

| Head under test | Result | Cause |
| --- | --- | --- |
| `9e63759c766888cd085a831cada3134b0f10a9db` | refused at `cargo fmt --all -- --check` | three layout differences in the new test code; corrected in the next commit |
| `4e77a7c1110417bf410b61fed48ccbde8de92b28` | `cargo test --locked` failed: 11 passed, 2 failed in `tests/graph_state.rs` | two tests the lead wrote for the findings were wrong: one did not state the four model terms, the other named a primary tensor the fixture file does not hold; both corrected in the next commit |

## Gates that do not pass, and why

The AIGGP suite reports 27 OK, 5 FAIL and 2 NOT_RUN. A clean checkout of `main`
`79c1e2d1bb51b57a06695c0cf0f0f71374770a34` fails the same five gates with the
same finding lines, so none of them is introduced here:

| Gate | State | Cause |
| --- | --- | --- |
| `exec-bits` | FAIL | two shebang'd files committed without the exec bit; not files of this slice |
| `openspec-proof` | FAIL | the proof ledger is stale on `main`. This branch adds three stale bindings: `qwen36-packed-text-chat-03` is bound to `src/lib.rs`, which this slice edits, and `graph-state/product-core-06` and `-07` follow the spec text this branch edits. Rebuilding the ledger is the post-land audit's step. |
| `spec-index` | FAIL | `openspec/SHA-PROVENANCE.md` has no section for 62 packages, `product-core` among them |
| `completion-audit` | FAIL | same findings as `main` |
| `openspec-validate` | FAIL | `change/product-loopback`, same as `main` |
| `topology-hygiene`, `spec-state` | NOT_RUN | no deny-list configured; zero inputs |

`check-release.py` is not run on this branch: it would read the release record
of the latest tag against a branch head. The release-cadence check runs on
`main` at landing.

One all-features run at an earlier head stopped in the linker while building
the `inkling2_text_output` test. That run was voided anyway: the driver
upstream moved while it ran and the wrapper refused it. Later runs at that
head and at the head above passed. The cause of that one linker stop is
`unverified`.

## Honest gaps

- Closure closes one declared step. No caller yet declares several steps and
  takes the maximum the contract defines.
- The toy plan declares the sliding-window, engram and nextn terms and the
  safety margin as zero bytes. Each is an explicit declaration for a graph
  that has none of them; real byte figures for those terms are `unverified`
  here.
- A kernel's storage form is one dtype. The check added after the second
  review refuses a declaration whose kernel does not consume the dtype it
  names; it does not inspect the bytes a backend receives.
- No Q6_K decoder exists among the existing `quant_codecs` decoders, so the
  Q6_K row is not cross-checked against one. The fixture writes a real 210-byte
  block (unit scales, unit `d`, zero payload = `-32` per element); the positive
  dispatch assertion is only compiled and checked under `--features gguf`.
- The graph is the toy bigram projection reused from `src/fixtures.rs`, not the
  owned Qwen3.8 2B Q6_K artifact. Phase-1 qualification is P1.2b.
- The contract does not define a byte figure for a host read-ahead window; the
  toy plan declares `read_ahead = 0` explicitly rather than inferring it.
- `Backend::kind()` defaults to `Host` for every existing implementor, and only
  `Cpu` overrides it. No device backend declares a kind yet.
- This branch also carries the plan re-scope that precedes the claim: the
  phased-model wording in `docs/MODEL-CANDIDATES.md` and the `product-core`
  texts, including requirement text for `product-core-01` and
  `product-core-08`. Those are `inspected` against the phased D-LI-02 record,
  not measured by anything here.

## Verdict

The four classes the sprint names pass at the head above, plus the backend-kind refusal and the refusals added after the second review: two interleaved
sessions keep their own outputs, an errored session drops its state and
perturbs nothing, an unsupported dtype or backend returns a typed error naming
tensor and operators, and an over-budget or unknown-term load is refused
before any allocation. The independent reviews are recorded in
`../../reviews/p12a-graph-state.md`; acceptance on the claim ledger and the
post-commit audit are still pending.
