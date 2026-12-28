# P1.2a graph state — implementation record

**Slice:** PT-0001 (tasks TK-0001, TK-0002, TK-0003; tasks 1.2a.1, 1.2a.2,
1.2a.3), change `product-core`.
**State:** implemented and exercised by tests at the head recorded below;
independent review and audit pending. No task box is ticked here.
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
| 1.2a.2 operator matching | `src/graph_state/capability.rs` (`OperatorCapability`, `TensorRequirement`, `match_tensor`, typed `MatchError`), `src/graph_state/dispatch.rs` | `each_tensor_dispatches_only_to_an_operator_covering_its_dtype`, `an_uncovered_tensor_is_refused_naming_tensor_operators_and_fact`, `a_tensor_with_no_operator_for_the_backend_is_refused` |
| 1.2a.3 admission | `src/graph_state/admission.rs` (`Demand`, `Term`, `Budget`, `close`), `prepare` in `graph.rs` | `an_over_budget_load_is_refused_before_reading_any_tensor_byte`, `an_unknown_demand_term_is_refused_before_reading_any_tensor_byte` |

## Admission terms used

Terms follow `product-measurement/resource-contract.md` Sec. 4: weights as
physical resident bytes (the sum of matched tensor spans), plus `kv`,
`recurrent`, `scratch`, `read_ahead` and `output`. A term not declared is
`Term::Unknown`, never zero (Sec. 7). Closure refuses an unknown term first and
then an over-budget peak, naming the largest term. Admission runs after the
match and before the first `TensorSource::read_tensor` call, so a refused plan
reads zero tensor bytes.

Admission numbers in the tests (`measured`):

| Case | Demand | Budget | Result |
| --- | --- | --- | --- |
| accepted toy plan | 64 + 64 + 4 + 16 + 0 + 16 = 164 B (weights, kv, recurrent, scratch, read-ahead, output) | large enough | prepared; tensor bytes read |
| over budget | the same 164 B | 100 B | refused, limiting term `weights`, 0 tensor bytes read |
| unknown term | `read_ahead` not declared | any | refused before the over-budget test, 0 tensor bytes read |

## Refusal output

Each line below is the message format `inspected` in the source, with the parts
each test asserts (`measured` as passing assertions):

| Refusal | Message |
| --- | --- |
| tensor with no covering operator | `tensor half: no declared operator accepts dtype F16 (operators tried: dense-f32)` |
| operator on the wrong backend | `tensor <name>: no declared operator accepts backend <label> (operators tried: <names>)` |
| tensor shape not accepted | `tensor <name>: no declared operator accepts shape [<dims>] (operators tried: <names>)` |
| unknown demand term | `admission refused on ram at 16 tokens: term read_ahead is unknown (<reason>)` |
| over budget | `admission refused on ram at 16 tokens: demand 164 B exceeds budget 100 B, limiting term weights` |
| request past the admitted KV | `request would hold more than the 2 admitted kv tokens` |
| token outside the vocabulary | `token 99 is outside the graph vocabulary` |
| use of a failed session | `session is unusable after an earlier error` |

## Verification at `68fddc753542c601f89b9612ec015b07eaf71435`

`01-gates.txt` holds the captured lines. Later commits on the branch change
this record and `CHECKSUMS.sha256` only. Everything in this section is
`measured` at that head, under one guarded run whose wrapper verified its
identities at both ends.

- `cargo fmt --all -- --check`: clean.
- `cargo test --locked`: all result lines ok; the eight graph-state tests pass.
- `cargo test --locked --all-features`: all result lines ok; the eight
  graph-state tests pass, including the Q6_K dispatch case.
- `cargo clippy --locked --all-targets --all-features -- -D warnings`: clean.
- `cargo build --locked --release --all-features`: clean.
- Python-side: `openspec-sync OK — 22 checked`, 17 test-floor suites ok,
  `work-branches OK`.

Changes the lead made while bringing the module up (all `measured` by the
battery above): a test helper that reads a refused `prepare` without formatting
the prepared graph; `Debug` on `ModelSpec`; the session output buffer now starts
empty (a poisoned session used to rebuild it with zero-filled logits, which the
test rightly refused); two clippy corrections in dispatch and matching; named
demand terms and formatting in the test.

## Gates that do not pass, and why

The AIGGP suite reports 25 OK, 5 FAIL and 2 NOT_RUN. A clean checkout of main
`112c96b91bea60a49db51e2e181bf520755f6742` fails the same five gates with
identical finding lines, so none of them is introduced here:

| Gate | State | Cause |
| --- | --- | --- |
| `exec-bits` | FAIL | two shebang'd files committed without the exec bit; not files of this slice |
| `openspec-proof` | FAIL | the proof ledger is stale on main (nine bindings). This slice adds one: `qwen36-packed-text-chat-03` is bound to `src/lib.rs`, which gains the backend `kind` method. Rebuilding the ledger is the post-land audit's step. |
| `spec-index` | FAIL | `openspec/SHA-PROVENANCE.md` has no section for 62 packages, `product-core` among them |
| `completion-audit` | FAIL | same findings as main |
| `openspec-validate` | FAIL | `change/product-loopback`, same as main |
| `topology-hygiene`, `spec-state` | NOT_RUN | no deny-list configured; zero inputs |

`check-release.py` fails on this branch because the branch merged main after the
latest tag; the release-cadence check is run on main at landing.

One all-features run stopped in the linker while building the
`inkling2_text_output` test. The same run was voided anyway: the driver
upstream moved while it ran and the wrapper refused it. The rerun and the full
battery at the head above passed. The cause of that one linker stop is
`unverified`.

## Honest gaps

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

The four classes the sprint names pass at the head above: two interleaved
sessions keep their own outputs, an errored session drops its state and
perturbs nothing, an unsupported dtype or backend returns a typed error naming
tensor and operators, and an over-budget or unknown-term load is refused
before any allocation. Independent review, acceptance and audit are still
pending.
