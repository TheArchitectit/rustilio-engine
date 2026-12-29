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

## Later finding of 2026-12-28 (PT-0002): the code has changed since the acceptance

This section is added by the records pass of partition PT-0002 (slice
SL-0006, phase P1.2b). It is written after the acceptance named under
"Verdict". It changes no text above it and no verdict. Every statement here
is `inspected` in the file named beside it, on branch
`work/2026-12-28-pt-0002-1ccddf80bf71` at
`082adceb03b4bda35da4e68cdef5a27cab600001`, unless it carries another label.
Nothing was run to write this section. A statement about what a test holds is
read from the test's source and carries no run. The `measured` values above
were measured at the head named there and are not measured again here.

### Rows of the state map that no longer exist

| Row above | What the code holds on this branch |
| --- | --- |
| `odd_ones: bool`, repeat/parity state carried across steps | The field is gone and its state was not moved. At `3fac44f`, the commit this branch starts from, `RequestState` held `odd_ones`, `accept` toggled it and `Session::repeat_odd` returned it (`src/graph_state/session.rs` at that commit, lines 54, 113 to 114 and 220). On this branch no file under `src/graph_state/` names `odd_ones` or `repeat_odd`. The commit that removed them, `fe2de69ad03569cc6f40b387d99c232b82cd7e3d`, says in its message that the session drops the repeat state. The bigram executor holds no state of a request: its only fields are the two lengths of the primary tensor (`Bigram`, `src/graph_state/executors/bigram.rs`), and it declares no recurrent bytes (`recurrent_bytes: 0`, line 82). `src/fixtures.rs` keeps a field of that name for the fixture model, outside the graph-state runtime. |
| `scratch: Vec<f32>`, per-step activation input | `RequestState` has no step buffer (`src/graph_state/session.rs`, lines 82 to 92). The bigram executor builds the one-hot input of a step as a local vector, as long as the activation length it declares (`evaluate`, `src/graph_state/executors/bigram.rs`, line 89 onward). The check this row describes is still made before any weight byte is read: `check_step_buffers` (`src/graph_state/session.rs`, lines 21 to 34) runs in `prepare` at `src/graph_state/graph.rs` line 337. |
| `last: Option<Token>`, repeat-state cursor | The field exists (`src/graph_state/session.rs`, line 91). It is set by `accept` for every accepted token (line 239) and read in one place, to refuse a step that runs before a prefill (line 199). It is not given to the executor. The token the bigram family scores is the last token of the session's token list, which `score` passes to `evaluate`. The words "repeat-state cursor" in the row above no longer hold. The field marks that a prefill has run. |

### What replaced the rows: the family seam

The lengths of a step and the request-state needs are stated by a family
executor, and the plan names the family:

- `GraphPlan` carries `family: FamilyId` (`src/graph_state/graph.rs`, line
  111). `FamilyId` has one value, `Bigram` (`src/graph_state/family.rs`, lines
  22 to 25).
- `FamilyFactory` checks the primary tensor's facts and returns a
  `FamilyExecutor` (`src/graph_state/family.rs`, lines 47 to 55).
  `open_family` calls the factory of the plan's family (lines 161 to 166).
- `FamilyExecutor` states `step_lengths` (the count of logits and the length of
  the activation input of one step), `state_terms` (the bytes of one held token
  and the recurrent, sliding-window, engram and nextn bytes) and scores a token
  list in `evaluate` (lines 58 to 72).
- `prepare` runs `open_family`, then `check_step_buffers`, then
  `check_state_terms`, and reads the first tensor byte only after all three
  return (`src/graph_state/graph.rs`, lines 336 to 338 and the read loop after
  them).

### Limits stated above, read against the code as it is now

- **Step buffers.** The paragraph after the table of record corrections and the
  verdict sentence still hold, with one addition: the two checks now run at the
  lengths the family declares, not at lengths taken from the primary tensor.
- **Rank of the primary tensor.** The bullet that says a tensor of more than two
  dimensions passes the check and is read before execution refuses it no longer
  holds. The bigram factory refuses a primary tensor of any other rank than two
  with a typed `GraphError::Family` before any tensor byte is read. The test
  `a_graph_no_family_takes_is_refused_by_prepare_naming_the_reason`
  (`tests/graph_state_family.rs`, line 134) gives shapes of one, three and two
  dimensions and checks that no byte was read.
- **The F32 copy.** The bullet on the transient copy still holds. `f32_values`
  (`src/graph_state/dispatch.rs`, lines 70 to 81) allocates one `f32` for each
  four stored bytes on every call of the F32 kernel, and no term admits it.
- **The Q6_K decoder.** The first sentence of that bullet is true as written and
  its consequence is not. `src/quant_codecs` still has no Q6_K decoder. The CPU
  oracle now has one: `decode_block` in `src/oracle/q6k.rs`, line 20. The test
  `three_blocks_from_ggml_decode_to_their_recorded_values` (same file, line 322)
  reads `tests/fixtures/q6k_ggml_oracle.txt` and checks that the decoder's 256
  values for each of three blocks have the bit patterns GGML produced. This
  checks the decoder of the oracle. It does not check the runtime's
  `Q6KQ8KMatvec` kernel, which is still covered only under `--features gguf`.

### Finding against the accepted work: a projection's two dimensions are read the other way round

**Where.** `matrix_shape`, in `src/graph_state/dispatch.rs`, lines 94 to 116. It
is called at line 29. Its two numbers go to `Matrix::new(rows, cols, &values)`
at line 32 and to `backend.matvec_q6k_q8k(rows, cols, packed, input)` at line
39. It reads the declared shape at line 95:

```rust
    let [rows, cols] = shape else {
```

and returns the two names at line 115:

```rust
    Ok((rows, cols))
```

**The order the container declares.** A tensor's declared shape is "in
container order, fastest dimension first" (`src/graph_state/graph.rs`, line
156). Two readers in this repository show which dimension is which:

- `matrix_of` in `src/oracle/qwen35_model.rs` is documented "A
  two-dimensional tensor whose fastest dimension is its columns" and compares
  its column count with the first declared dimension.
- The engine's Qwen3.8 2B head takes the embedding, whose shape it requires to
  be `[HIDDEN_WIDTH, QWEN35_VOCAB]` (`src/qwen35_head.rs`, lines 12, 43 and
  57), that is `[2048, 248320]`. The head reads 2048 values of hidden state
  into it.

So the first declared dimension is the count of inputs a row takes, and the
second is the count of rows. `matrix_shape` names the first `rows` and the
second `cols`.

**Effect on a non-square matrix.** `inferred` from reading `src/lib.rs`; not
run. `Matrix::new` checks only that the stored count is the product of the two
numbers (line 116), so it accepts either order. For a tensor stored with 2048
inputs in each of 248320 rows, the runtime builds a matrix of 2048 rows with
248320 columns. `check_input` then demands an input of 248320 values (line 129),
where the matrix takes 2048. The CPU `matvec` cuts the stored values into rows
of 248320 values (line 235), so it returns 2048 sums, where the matrix has
248320 rows, and each sum adds together values that belong to different rows.
For a square matrix both orders cut the stored values into the same rows and
the result is the same.

**Why the tests did not catch it.** `inferred` from reading; not run.

- The toy graph has one tensor of shape `[4, 4]`
  (`tests/support/graph_fixtures.rs`, line 116), which is square, and every
  test that reaches a projection on it gets the same result under either
  order.
- The two tests that give a projection another shape are written to the order
  the runtime uses. `a_token_with_no_column_in_the_primary_tensor_is_refused`
  (`tests/graph_state.rs`, lines 450 to 467) declares `[4, 2]` and its comment
  calls this four tokens in the vocabulary and two columns in the projection.
  Under `--features gguf`,
  `each_tensor_dispatches_only_to_an_operator_covering_its_dtype` (same file,
  line 110) projects a Q6_K block declared `[1, 256]` as one row of 256
  values.
- No test compares the runtime's product for a non-square tensor with a
  product worked out from the container's order.

**What a correction meets.** The bigram family reads the shape in the same
order as `matrix_shape`: it takes the first dimension as the count of
vocabulary rows and the second as the count of columns
(`src/graph_state/executors/bigram.rs`, lines 37 to 45), and its stated
requirement is "an F32 matrix with one row per vocabulary entry". The two tests
named above hold that order as well. The correction is therefore not a change
to `matrix_shape` alone. It touches the runtime's reading, the bigram family's
reading and the tests written to the present order, and it needs a test that
compares a non-square product with the container's order.

**Status.** The reading is the same in the accepted commit: `matrix_shape` is
in `src/graph_state/dispatch.rs` at `a6bdee1` with the same two lines. The
partition was accepted with this code, and no review round names it. The code
is not changed on this branch at `082adce`. The correction belongs to partition
PT-0002 and lands on a second branch. This note names that commit when it
lands.

Resolved, 2026-12-29: the correction landed in partition PT-0002 at
`6ad2c53`, in `src/graph_state/dispatch.rs` and
`src/graph_state/executors/bigram.rs`, with the non-square projection test
in `tests/graph_state.rs`.
