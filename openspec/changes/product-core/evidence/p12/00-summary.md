# P1.2a graph state — implementation record

**Slice:** P1.2a (task TK-0001/TK-0002/TK-0003, tasks 1.2a.1, 1.2a.2, 1.2a.3),
change `product-core`.
**State:** implemented; compilation, tests, fmt and clippy are `NOT_RUN` at this
head until the lead runs them. No task box is ticked here.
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
| `state: StatePlan` — the admitted capacities and terms | `output: Vec<f32>` — the last step's logits |
| `occupancy: Occupancy` — the accepted closure result | `sampler_steps: u64` — greedy sampler bookkeeping |
| `backend: &dyn Backend` — borrowed immutably, never switched | `last: Option<Token>` — repeat-state cursor |

`PreparedGraph` has private fields, no `&mut self` method and no
`Cell`/`RefCell`/`Mutex`/atomic. `Session<'g, 'b>` holds `&'g PreparedGraph<'b>`
plus its own `RequestState`. After any error the session replaces its state with
a fresh one and every later call returns `GraphError::Session`.

## What is implemented, per task

| Task | Implementation | Test |
| --- | --- | --- |
| 1.2a.1 prepared/request split | `src/graph_state/graph.rs` (`PreparedGraph`), `src/graph_state/session.rs` (`Session`, `RequestState`) | `two_interleaved_sessions_keep_their_own_outputs`, `an_errored_session_is_unusable_and_perturbs_nothing`, `a_request_beyond_the_admitted_state_is_refused_before_execution` |
| 1.2a.2 operator matching | `src/graph_state/capability.rs` (`OperatorCapability`, `TensorRequirement`, `match_tensor`, typed `MatchError`), `src/graph_state/dispatch.rs` | `each_tensor_dispatches_only_to_an_operator_covering_its_dtype`, `an_uncovered_tensor_is_refused_naming_tensor_operators_and_fact`, `a_tensor_with_no_operator_for_the_backend_is_refused` |
| 1.2a.3 admission | `src/graph_state/admission.rs` (`Demand`, `Term`, `Budget`, `close`), `prepare` in `graph.rs` | `an_over_budget_load_is_refused_before_reading_any_tensor_byte`, `an_unknown_demand_term_is_refused_before_reading_any_tensor_byte` |

## Admission terms used

Terms follow `product-measurement/resource-contract.md` Sec. 4: weights as
physical resident bytes (the sum of matched tensor spans), plus `kv`,
`recurrent`, `scratch`, `read_ahead` and `output`. A term not declared is
`Term::Unknown`, never zero (Sec. 7). Closure refuses an unknown term first and
then an over-budget peak, naming the limiting term. Admission runs after the
match and before the first `TensorSource::read_tensor` call, so a refused plan
reads zero tensor bytes.

Evidence labels: the term list and the field/state split are `inspected` (read
from the contract and the design text); the closure arithmetic ordering is
`inspected`; the Q6_K test expectation is `inferred` from the stored
`gguf::matvec_q6k_q8k` layout arithmetic and is not executed here. Any statement
about tests passing is `NOT_RUN`.

`rustfmt --edition 2024 --check` over the changed Rust files is clean (run
before handoff). Compilation, the test suite, `cargo fmt --check` and clippy are
`NOT_RUN` here; the lead runs them.

## Tests added

`tests/graph_state.rs`: `two_interleaved_sessions_keep_their_own_outputs`,
`an_errored_session_is_unusable_and_perturbs_nothing`,
`a_request_beyond_the_admitted_state_is_refused_before_execution`,
`each_tensor_dispatches_only_to_an_operator_covering_its_dtype`,
`an_uncovered_tensor_is_refused_naming_tensor_operators_and_fact`,
`a_tensor_with_no_operator_for_the_backend_is_refused`,
`an_over_budget_load_is_refused_before_reading_any_tensor_byte`,
`an_unknown_demand_term_is_refused_before_reading_any_tensor_byte`.

## Honest gaps

- No Q6_K decoder exists among the existing `quant_codecs` decoders, so the
  Q6_K row is not cross-checked against one. The fixture writes a real 210-byte
  block (unit scales, unit `d`, zero payload = `-32` per element); the positive
  dispatch assertion is only compiled and checked under `--features gguf`.
- The graph is the toy bigram projection reused from `src/fixtures.rs`, not the
  owned Qwen3.8 2B Q6_K artifact. Phase-1 qualification is P1.2b.
- The contract does not define a byte figure for a host read-ahead window; the
  toy plan declares `read_ahead = 0` explicitly rather than inferring it.
