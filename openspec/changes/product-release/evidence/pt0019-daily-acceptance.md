# PT-0019 evidence: daily-use acceptance gates (SL-0018 / P6.1b, TK-0083 through TK-0086)

Implementation revision: the commit on branch `work/2027-01-01-pt-0019-9d785ef32970`
carrying this record. This record supports requirements `product-release:product-release-04`,
`product-release:product-release-05`, and `product-release:product-release-06`
(tasks `TK-0083`..`TK-0086`).

This is synthetic CPU library and integration-test evidence for the P6.1b
daily-use acceptance gate engine. It is **not** a release signoff, a live Qwen4
35B-A3B run, a P5/P5.2 GPU qualification, a sustained performance claim, or an
independent acceptance review. Every live model and GPU cell remains explicitly
`NOT_RUN` below.

## Scope and implementation (`inspected`)

- `src/daily_acceptance.rs` (`// spec: product-release-04, product-release-05, product-release-06`):
  - Exports `GateState` (`PASS | FAIL | NOT_RUN`, mapping workflow `BLOCKED` ->
    `NOT_RUN`), `NotRunRecord` (validated non-empty `cell`, `blocker`, `owner`,
    `expiry`), `GateOutcome`, `AcceptanceError`, and `evaluate_daily_acceptance`
    (emits `PASS` only when every gate passes; any missing/unobserved cell holds
    the verdict at `NOT_RUN`). Exported from `src/lib.rs` under `#[cfg(unix)]`.
- `src/daily_acceptance/candidate.rs` (`product-release-04`, `TK-0086`):
  - `evaluate_candidate_gate` requires complete owned identity (`dev`, `ino`,
    `len`, `DigestState::WholeFile(_)`, `Coverage::WholeFile`,
    `complete_header_coverage`), measured fit and measured usable context
    distinct from declared header context, proven sidecar pairing, measured
    P0-P4 evidence, and a same-cell measured GPU P5.2 primary open-GGUF result
    (rejecting CPU product fallback per `D-LI-06`). Missing fields return
    `GateOutcome::NotRun` with cell, blocker, owner, and expiry.
- `src/daily_acceptance/quality.rs` (`product-release-05`, `TK-0083`, `TK-0084`):
  - `evaluate_quality_tool_error` checks fixed-prompt, fixed-seed quality cases
    at both declared `ContextBand::Floor` and `ContextBand::Ceiling` against an
    independent oracle via `crate::check_parity` within predeclared `(atol, rtol)`
    requiring real `Stop::Eos` (rejecting `Stop::TokenLimit`), requires an
    observed structured tool call with argument fidelity and stop token
    (rejecting `template_or_header_only` claims), and requires all four error
    categories (`malformed_input`, `context_overflow`, `missing_sidecar`,
    `backend_failure`) observed and failing closed with zero CPU substitution.
- `src/daily_acceptance/performance.rs` (`product-release-06`, `TK-0085`, `TK-0086`):
  - `evaluate_sustained_performance` requires predeclared baselines, methodology,
    thermal state (`Cold`/`Warm`), and percentiles (`declared_before_run == true`),
    rejects non-comparative sources (`ProjectedFromHeader`, `SparseCarrier`,
    `DifferentConfiguration`, `SingleWarmSample`), rejects using requested
    `max_tokens` as decode count (`RequestedMaxUsedAsDecodeCount`), and computes
    prefill, TTFT, and actual-decoded-token rate percentiles strictly from
    `actual_predicted_tokens`.
  - `check_envelope_before_allocation` builds a P3.2a `Demand` from measured
    per-tier counters (`weights`, `kv`, `recurrent`, `scratch`, `read_ahead`,
    `output`, `safety`) and runs `graph_state::admission::close` before any
    allocation (`allocations_performed == 0`), returning `NOT_RUN` on unmeasured
    counters and `EnvelopeRejectedBeforeAllocation` on over-budget configurations.
  - Per `D-REV-2`, synthetic CPU inputs prove gate logic, refusal, and
    fail-closed error boundaries only and stand in for no real GPU or model pass.

## Integration tests (`tests/daily_acceptance.rs`, `measured`)

| Test | Requirements / tasks | Observed result (`measured`) |
| --- | --- | --- |
| `candidate_completeness_and_gpu_p5_2_gate_enforces_not_run_and_d_li_06` | `product-release-04` (`TK-0086`) | `BLOCKED` maps to `NOT_RUN`; complete candidate + P0-P4 + GPU P5.2 primary passes; header-only digest/coverage, unmeasured usable context, missing P4, and absent GPU P5.2 all record `NOT_RUN` with owner/blocker/expiry; CPU product fallback fails closed. |
| `quality_tool_and_error_gates_require_observed_oracle_eos_and_fail_closed` | `product-release-05` (`TK-0083`, `TK-0084`) | Observed Floor/Ceiling oracle parity + real EOS + structured tool call + 4 fail-closed error cases pass; `Stop::TokenLimit`, logit drift outside tolerance, `template_or_header_only` tool claim, missing tool stop token, and CPU substitution on backend failure all fail; unobserved error case stays `NOT_RUN`. |
| `sustained_performance_uses_actual_decoded_tokens_and_rejects_non_comparative` | `product-release-06` (`TK-0085`) | Sustained run computes p50/p95/p99 strictly from `actual_predicted_tokens` (`330` tokens, `27.5 tok/s` p50 vs `512` requested max); `used_requested_max_as_decode_count`, `ProjectedFromHeader`, `SparseCarrier`, `DifferentConfiguration`, `SingleWarmSample`, and undeclared baselines all fail closed. |
| `measured_counter_envelope_and_daily_verdict_fail_before_allocation_or_stay_not_run` | `product-release-06` (`TK-0086`) | Measured-counter admission passes with `allocations_performed == 0`; over-budget fails before allocation naming `weights`; unmeasured KV counter records `NOT_RUN`; conjunction emits `PASS` only when all gates pass and holds `NOT_RUN` on any gap. |

## NOT_RUN live acceptance cells (no signoff)

| Cell | Status | Owner | Blocker | Expiry |
| --- | --- | --- | --- | --- |
| Live Qwen4 35B-A3B quality oracle comparison at context floor & ceiling (`TK-0083`) | `NOT_RUN` | qa-engineer | Owned model and qualified GPU P5.2 primary cell are outside this CPU partition window | Next authorized P6.1b GPU window |
| Live structured tool-call and fail-closed error suite on GPU product path (`TK-0084`) | `NOT_RUN` | qa-engineer | Requires live GPU serving path and owned Qwen4 candidate | Next authorized P6.1b GPU window |
| Live sustained prefill/TTFT/decode run against predeclared GPU baselines (`TK-0085`) | `NOT_RUN` | qa-engineer | Requires authorized bare-metal GPU sustained-run window and P5/P5.2 primary baseline (`D-LI-06`, `D-REV-4`) | Next authorized P6.1b GPU window |
| Live measured-counter per-tier envelope closure and daily-use release verdict (`TK-0086`) | `NOT_RUN` | qa-engineer | Depends on live GPU counters and independent release auditor review (no signoff; writer never ticks `tasks.md`) | Prior to any P6.1 release claim |

## Gate results (exact commands, `measured` / `inspected`)

All commands below were executed in the clean worktree on branch
`work/2027-01-01-pt-0019-9d785ef32970`:

- `cargo fmt --all -- --check`: `PASS` (`measured`).
- `cargo test --locked --test daily_acceptance`: `PASS` (`4 passed; 0 failed`, `measured`).
- `cargo test --locked -q`: `PASS` (`0 failed`, `measured`).
- `cargo test --locked --all-features -q`: `PASS` (`0 failed`, `measured`).
- `cargo clippy --locked --all-targets --all-features -- -D warnings`: `PASS` (`0 warnings`, `measured`).
- `cargo build --locked --release --all-features`: `PASS` (`measured`).
- `for f in bigram residual contextual; do cargo run --locked -- run cpu "$f"; done`: `PASS` (`bigram tokens=[1, 2]`, `residual tokens=[2, 1]`, `contextual tokens=[1]`, all `stop=Eos`, `measured`).
- `python3.11 -B scripts/check-openspec-sync.py --repo .`: `PASS` (`openspec-sync OK — 22 checked`, `measured`).
- `python3.11 -B scripts/slice_partitions.py --registry-ref HEAD check`: `1` pre-existing unrelated finding on `PT-0049` (`claimed scope changed during a live claim`), `0` findings on `PT-0019` (`measured` / `inspected`).
- `python3.11 -B tests/test_prevention.py`: `PASS` (`rows=10 named_tests=10 registry=AIGGP append_only=clean`, `measured`).
- `python3.11 -B tests/test_topology_hygiene.py`: `PASS` (`11 tests OK`, `measured`).
- `python3.11 -B tests/test_product_plan.py`: `PASS` (`31 tests OK`, `measured`).
- `/tmp/py-clean-test/bin/python -B tests/gen_floors.py < /dev/null`: `PASS` (`20/20` suites OK, including `test_slice_ledger` 38 tests and `test_slices_tracker` 12 tests after refreshing derived `spec_sha256` via `scripts/partition-scopes.py --write`, `measured`).
- `NVDRIVER_SOURCE=<clean-nvdriver-clone> python3.11 -B scripts/check-nvdriver.py`: `PASS` (`master e1cf6c7b68e9100fc3f675b34fad463657ad522b up to date`, `measured`).
- Line-count check (`wc -l`, all new/modified `.rs` files strictly `< 500`, `src/lib.rs` cap `600`, `inspected`): `src/lib.rs` (179), `src/daily_acceptance.rs` (186), `src/daily_acceptance/candidate.rs` (159), `src/daily_acceptance/quality.rs` (208), `src/daily_acceptance/performance.rs` (261), `tests/daily_acceptance.rs` (373).
- `product-release-07` Closure row untouched; no checkbox in `openspec/changes/product-release/tasks.md` was ticked; no file under `scripts/` was modified; no git tag was created (`inspected`).

