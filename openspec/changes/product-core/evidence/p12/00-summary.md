# P1.2a graph state — implementation record

**Slice:** PT-0001 (tasks TK-0001, TK-0002, TK-0003; tasks 1.2a.1, 1.2a.2,
1.2a.3), change `product-core`.
**State:** implemented and exercised by tests at the head recorded below.
Four rounds of independent review are recorded in
`../../reviews/p12a-graph-state.md`; each returned PASS WITH FINDINGS, and
every finding is closed at or before `a6bdee1`. The partition is
accepted on the claim ledger at that commit; the post-commit audit is
pending. No task box is ticked by the writer; the post-commit audit owns
the ticks.
**Safety:** CPU only. No GPU, CUDA module, device, driver or model file is
touched. Every fixture is synthetic and built by the test process; no owned
weight body is fetched, read, loaded or run. No performance, device, fit,
quality or support claim is made.

## State map

| Prepared-graph field (immutable) | Request-owned field (mutable) |
| --- | --- |
| `weights: Vec<PreparedWeight>` — each matched tensor's name, dtype, shape, operator name, kernel and stored bytes | `kv: Vec<Token>` — accepts tokens up to the admitted capacity |
| `operator: &'static str`, `kernel: Kernel` per weight — the match decision | `odd_ones: bool` — repeat/parity state carried across steps |
| `spec: ModelSpec` (vocab, EOS, max context) | `scratch: Vec<f32>` — per-step activation input; its size is checked against the admitted scratch term when the graph is prepared |
| `state: StatePlan` — the admitted capacities and terms | `output: Vec<f32>` — the last completed step's logits; with the value returned to the caller, one of two logit buffers, and both count against the admitted output term when the graph is prepared |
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
| 1.2a.1 prepared/request split | `src/graph_state/graph.rs` (`PreparedGraph`), `src/graph_state/session.rs` (`Session`, `RequestState`) | `two_interleaved_sessions_keep_their_own_outputs`, `an_errored_session_is_unusable_and_perturbs_nothing`, `a_request_beyond_the_admitted_state_is_refused_before_execution`, `generation_stops_once_the_last_token_is_known`, `a_token_with_no_column_in_the_primary_tensor_is_refused`, `a_session_buffer_past_an_admitted_term_is_refused` |
| 1.2a.2 operator matching | `src/graph_state/capability.rs` (`OperatorCapability`, `TensorRequirement`, `match_tensor`, typed `MatchError`), `src/graph_state/dispatch.rs` (`kernel_available`), `Backend::kind` and the CPU override in `src/lib.rs`, `GraphPlan::backend` in `src/graph_state/graph.rs` | `each_tensor_dispatches_only_to_an_operator_covering_its_dtype`, `an_uncovered_tensor_is_refused_naming_tensor_operators_and_fact`, `a_tensor_with_no_operator_for_the_backend_is_refused`, `a_backend_of_another_kind_than_the_plan_is_refused`, `a_tensor_outside_every_operator_shape_is_refused`, `an_operator_bound_to_a_kernel_for_another_dtype_covers_nothing` |
| 1.2a.3 admission | `src/graph_state/admission.rs` (`Demand`, `Term`, `Budget`, `close`), `prepare` in `graph.rs` | `an_over_budget_load_is_refused_before_reading_any_tensor_byte`, `an_unknown_demand_term_is_refused_before_reading_any_tensor_byte`, `an_unknown_term_is_refused_even_when_the_load_is_also_over_budget`, `a_plan_that_leaves_a_model_term_undeclared_is_refused`, `a_demand_equal_to_the_budget_is_accepted_and_one_byte_more_is_refused` |

## Admission terms used

Terms follow `product-measurement/resource-contract.md` Sec. 4: weights as
physical resident bytes (the sum of matched tensor spans), plus `kv`,
`recurrent`, `sliding_window`, `engram`, `nextn`, `scratch`, `read_ahead`,
`output` and `safety`. A term not declared is `Term::Unknown`, never zero
(Sec. 7). `StatePlan::declared` states the request-owned terms and leaves the
sliding-window, engram, nextn and safety terms `Unknown`; `with_model_terms`
states those four. Closure closes the full admitted state of one tier under
one budget: the KV term is the whole admitted token capacity, the most any
request can hold, so one closure covers every step a request can reach. The
contract defines the peak as the maximum over every declared step; a caller
that declares several steps closes each of them. `Budget.step_tokens` only
labels the result. Closure refuses an unknown term first and then an
over-budget peak. After closure and before the first read it checks that the
admitted output and scratch terms can hold the step's buffers. It names the largest term as the limiting term, because no
per-term budget is declared here. Admission runs after the match and before
the first `TensorSource::read_tensor` call, so a refused plan reads zero
tensor bytes.

Admission numbers in the tests (`measured`):

| Case | Demand | Budget | Result |
| --- | --- | --- | --- |
| accepted toy plan | 64 + 64 + 4 + 16 + 0 + 32 = 180 B (weights, kv, recurrent, scratch, read-ahead, output) | large enough | prepared; tensor bytes read |
| demand equal to the budget | the same 180 B | 180 B | accepted: total 180 B, limiting term `weights`; a budget of 179 B is refused |
| over budget | the same 180 B | 100 B | refused, limiting term `weights`, 0 tensor bytes read |
| unknown term | `read_ahead` not declared | large enough | refused as unknown, 0 tensor bytes read |
| unknown term under a tight budget | `engram` not declared, the declared demand of 180 B alone exceeds the budget | 100 B | refused as unknown, not as over budget, 0 tensor bytes read |
| undeclared model term | a plan from `StatePlan::declared` alone | large enough | refused as unknown, term `sliding_window`, 0 tensor bytes read |

## Refusal output

Each line below is the message format `inspected` in the source, with the parts
each test asserts (`measured` as passing assertions):

| Refusal | Message |
| --- | --- |
| tensor with no covering operator | `tensor half: no declared operator accepts dtype F16 (operators tried: dense-f32)` |
| operator on the wrong backend | `tensor <name>: no declared operator accepts backend <label> (operators tried: <names>)` |
| backend of another kind than the plan | `tensor bigram: the plan declares backend kind device but the backend is of kind cpu (operators tried: dense-f32)`, typed `MatchError::PlanKind`; raised before any operator is matched and before any tensor byte is read |
| operator bound to a kernel the backend does not provide | `tensor block: operator q6k-q8k is bound to kernel q6k-q8k-matvec, which a backend of kind cpu does not provide`, typed `MatchError::Kernel`; raised by `prepare` before any tensor byte is read |
| logit buffers past the admitted output term | `admission refused: a step needs 32 B under the output term, which admits 16 B`, typed `AdmissionError::SessionTerm`; raised by `prepare` before any tensor byte is read |
| step input past the admitted scratch term | `admission refused: a step needs 16 B under the scratch term, which admits 8 B`, typed `AdmissionError::SessionTerm`; raised by `prepare` before any tensor byte is read |
| token with no column in the primary tensor | `graph plan: token 2 has no column in the primary tensor of 2 columns` |
| operator bound to a kernel for another dtype | the dtype refusal, naming the operator: a declaration whose kernel does not consume the dtype it names covers nothing |
| tensor shape not accepted | `tensor <name>: no declared operator accepts shape [<dims>] (operators tried: <names>)`; the test asserts `shape [4x4]` and the operator name `tall-f32` |
| unknown demand term | `admission refused on ram at 16 tokens: term read_ahead is unknown (<reason>)` |
| over budget | `admission refused on ram at 16 tokens: demand 180 B exceeds budget 100 B, limiting term weights` |
| request past the admitted KV | `request would hold more than the 2 admitted kv tokens` |
| token outside the vocabulary | `token 99 is outside the graph vocabulary` |
| use of a failed session | `session is unusable after an earlier error` |

## Verification at `aeed26eec49d06a6b6eb960138da5a7f6d3ff67f`

`01-gates.txt` holds the captured lines. That commit is the slice's code with
`main` at `79c1e2d1bb51b57a06695c0cf0f0f71374770a34` (`v0.1.0-alpha.37`)
merged in. The code commits from `1e4a538` to this head close the
findings of the third independent review and the step-buffer check its second
look proposed; the commits between `e432713` and `1e4a538` change documents
only, and so does every commit after this head.
Everything in this section is `measured` at that head on one
laptop-class development machine, under one guarded run whose wrapper
verified its toolchain identities at both ends. No GPU, device or model was
involved.

- `cargo fmt --all -- --check`: clean.
- `cargo test --locked`: all 72 result lines ok; the 17 graph-state tests
  pass. In this build the CPU backend provides no Q6_K kernel, so the test of
  the quantized block holds its refusal by `prepare`.
- `cargo test --locked --all-features`: all 72 result lines ok; the 17
  graph-state tests pass again, including the Q6_K dispatch case.
- `cargo clippy --locked --all-targets --all-features -- -D warnings`: clean.
- `cargo build --locked --release --all-features`: clean.
- Python-side: `openspec-sync OK — 22 checked`, 17 test-floor suites ok,
  `work-branches OK — 1 checked; 1 open with a live claim`,
  `claim-ledger OK — 49 checked; 0 finding(s)`.

The 17 graph-state tests:

| Test | What it holds |
| --- | --- |
| `two_interleaved_sessions_keep_their_own_outputs` | two sessions on one prepared graph never share request state |
| `an_errored_session_is_unusable_and_perturbs_nothing` | a failed session drops its state, returns `GraphError::Session` afterwards and leaves the other session's output unchanged |
| `a_request_beyond_the_admitted_state_is_refused_before_execution` | a request past the admitted KV capacity is refused before any step runs |
| `each_tensor_dispatches_only_to_an_operator_covering_its_dtype` | every tensor goes to an operator that accepts its dtype |
| `an_uncovered_tensor_is_refused_naming_tensor_operators_and_fact` | the error names the tensor, the operators tried and the fact that none fits |
| `a_tensor_with_no_operator_for_the_backend_is_refused` | the error names the backend; no tensor byte is read |
| `a_backend_of_another_kind_than_the_plan_is_refused` | a CPU backend under a device plan, and a host backend under a device plan, are refused before matching with a typed error that names both kinds; no tensor byte is read |
| `a_tensor_outside_every_operator_shape_is_refused` | a tensor whose shape no operator accepts is refused, naming tensor, shape and operators; no tensor byte is read |
| `an_operator_bound_to_a_kernel_for_another_dtype_covers_nothing` | a declaration that names Q6_K and binds the F32 kernel matches nothing and is refused as an uncovered dtype |
| `an_over_budget_load_is_refused_before_reading_any_tensor_byte` | a load past the budget is refused, naming the limiting term; no tensor byte is read |
| `an_unknown_demand_term_is_refused_before_reading_any_tensor_byte` | an undeclared demand term is refused as unknown; no tensor byte is read |
| `an_unknown_term_is_refused_even_when_the_load_is_also_over_budget` | with an unknown term and a demand over budget, the refusal is the unknown term |
| `a_plan_that_leaves_a_model_term_undeclared_is_refused` | a plan that states no sliding-window, engram, nextn or safety term is refused, naming the first |
| `generation_stops_once_the_last_token_is_known` | with two admitted places in the state, one prompt token and two new tokens are produced; a third new token is refused as past the admitted state |
| `a_token_with_no_column_in_the_primary_tensor_is_refused` | a token past the primary tensor's column count is refused as a plan error; a token with a column is scored |
| `a_session_buffer_past_an_admitted_term_is_refused` | a plan that cannot hold the two logit buffers under its output term, or the step input under its scratch term, is refused by `prepare` with a typed error and no tensor byte read; an unknown scratch term is still refused as unknown |
| `a_demand_equal_to_the_budget_is_accepted_and_one_byte_more_is_refused` | a demand equal to the budget is accepted; one byte less in the budget is refused |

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

Changes made after the third independent review, at `cb014b4` (all `measured`
by the battery at the head above):

| Finding | Change |
| --- | --- |
| A step kept two logit buffers against an output term that admitted one | both buffers count against the admitted output term; a plan that cannot hold them is refused |
| The step's activation input was never checked against the admitted scratch term | the input counts against the admitted scratch term; a plan that cannot hold it is refused |
| Generation always ran one step more than the tokens it returned | generation stops once the last requested token is known |
| A token past the primary tensor's column count was scored as an all-zero input | it is refused as a plan error |
| A quantized tensor was admitted and read before the kernel refused it at execution | `prepare` refuses a tensor whose matched operator needs a kernel the backend does not provide, before any byte is read |
| The step label derived no term, which the record did not say | the code and this record say that `Budget.step_tokens` only labels the result |
| The limiting term is the largest term, not the contract's term nearest its budget | the code and this record say which term is reported and why; see the gaps below |
| No test held the inclusive budget boundary | a new test holds it |
| The refusal of a backend of another kind said no operator accepts the backend | the refusal has its own typed error naming both kinds |
| Adjacent fields of the weights digest could run together | every field is hashed with its byte length first |
| The gate capture said later commits change one design sentence only | the capture header states that later commits change documents only |
| The record placed two declarations in a module that only re-exports them | the record names the defining files |
| The design text listed a `dtypes` field that the operator declaration does not have | the design text lists the fields as declared |

Changes made after the second look at the third review, at `e8e2621` (all
`measured` by the battery at the head above):

| Finding | Change |
| --- | --- |
| The reviewer note wrote the second look's result before there was one | the note records the second look and its findings |
| The record named four code commits where there were five | the count is no longer stated: the code commits are named by their first and last |
| The reviewer note said the record lists four further limits | the note gives the right count |
| The record said two reviews where the note records more | the record gives the count from the note |
| The traceability map still called the independent review pending | the map states that the reviews are recorded and acceptance is pending |

The second look also made one observation and did not count it as a finding: a
plan whose output or scratch term is too small for its primary tensor passed
`prepare` and its weight bytes were read, and every session then failed at
its first step. Both checks now run in `prepare`, after closure and before the
first read, with a typed refusal.

Battery runs before the passing one failed, and all are kept here:

| Head under test | Result | Cause |
| --- | --- | --- |
| `9e63759c766888cd085a831cada3134b0f10a9db` | refused at `cargo fmt --all -- --check` | three layout differences in the new test code; corrected in the next commit |
| `4e77a7c1110417bf410b61fed48ccbde8de92b28` | `cargo test --locked` failed: 11 passed, 2 failed in `tests/graph_state.rs` | two tests the lead wrote for the findings were wrong: one did not state the four model terms, the other named a primary tensor the fixture file does not hold; both corrected in the next commit |
| `1e4a53866c76518abd17ceff2ae38bd7bfd561ab` | refused at `cargo fmt --all -- --check` | three layout differences in the new code; corrected in the next commit |
| `2d413be4a9a461299b9ba899f5dbf7bf182d4eff` | `cargo test --locked` failed: 15 passed, 2 failed in `tests/graph_state.rs`; the build also reported one unused variable | two new tests the lead wrote expected more tokens than the toy stream produces and the peak of the wrong column; the variable was removed; all three corrected in the next commit |
| `9f6cc0e73ca0cdc644b575bf473ed44b069e8a55` | `cargo test --locked` failed: 16 passed, 1 failed in `tests/graph_state.rs` | the same test's column held two equal peaks, and the greedy rule keeps the lowest token id on a tie |
| `7b47a97ac237fea70bb392af60fa9238f1fcfc09` | `cargo test --locked` failed: 16 passed, 1 failed in `tests/graph_state.rs` | the second attempt held two equal peaks as well; the column now has one |
| `4145656e60428b1c4d5618234b37db40aa8308e5` | refused at `cargo fmt --all -- --check` | two layout differences in the new test code; corrected in the next commit |
| `72a0032e349ac52583bb01d1ab9911f3ff344733` | the crate did not compile | the new call in `prepare` named the check through a module that was not in scope |
| `0a8b5479bd590c6406e08591db713fd513c6fd33` | the crate did not compile | the import was added and the call still named the module; the call now uses the imported name |
| `e5c5b4dc49f58bdcd14044d4663849f4bef5aaf8` | the test crate did not compile | the new assertion for an unknown term built the plan with a constructor that takes a byte count; it now states the term on the plan |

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
- A primary tensor with fewer than two dimensions is refused when the graph
  is prepared. One with more than two passes that check, and its weights are
  read, before execution refuses it with a string error.
- `Budget.step_tokens` labels the closure result and derives no term. The
  KV term is the whole admitted token capacity, not the demand at that step.
- The limiting term reported is the largest term. The contract names the term
  nearest its own budget or over it; no per-term budget is declared here.
- The F32 kernel copies a tensor's stored bytes into an `f32` vector on every
  call. That transient copy is as large as the tensor body and no term admits
  it.
- The toy request state stores 4 bytes per held token while its plan admits
  8 bytes per token, and it reserves room for at most 4096 tokens when it is
  created. No plan has declared more.
- A kernel that refuses at execution still reports a string, not a typed
  error. After the check in `prepare` the tests no longer reach that path.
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
`../../reviews/p12a-graph-state.md`; the partition is accepted on the claim
ledger at `a6bdee1ee5d16a5cb1274481e6ba28ba5e91a8cf`. The post-commit audit
is recorded in `docs/review-2026/audit/p12a-2026-12-28.md`.
