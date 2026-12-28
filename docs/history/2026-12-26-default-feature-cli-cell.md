> Historical only: `fbc1e53bf6ae5bd12bcb63977f6bfd99446b9784` (`docs/qa/2026-12-26-default-feature-cli-cell.md`). Not current evidence, instructions or authorization.

# Default-feature cli cell — the CPU-only negative test outside the cuda matrix

**Date:** 2026-12-26
**Branch:** `work/pr4-landing` (the record commit that carries this note)
**Cell:** the same trusted toolchain as `docs/qa/2026-12-26-g0-cargo-cell.md`
**Dispatch:** none. `cargo test` over offline unit tests; no device is opened
and no parity claim is made.

> Sanitized tracked record. Host identity and full raw output live in the local
> infra-info drop (gitignored).

## Why this cell exists

The 2026-12-26 G0 matrix ran `cargo test --locked --features cuda`, and the
drv-sel-03 test `cuda_is_explicitly_unavailable_in_cpu_only_build`
(`tests/cli.rs`) carries `#[cfg(not(feature = "cuda"))]`, so the matrix never
compiled it — the matrix reports `cli 3 passed` for that reason. The
drv-sel-03 citation therefore needed a default-feature cell to exist at all.

## Measurement

```text
rustc 1.100.1 (20ddd0171 2026-11-25)
cargo 1.100.1 (3acc79c0c 2026-11-05)

cargo test --locked --offline --test cli
running 4 tests
test malformed_cli_request_fails_without_running_inference ... ok
test cuda_is_explicitly_unavailable_in_cpu_only_build ... ok
test native_text_requires_both_features ... ok
test cpu_cli_runs_all_models ... ok

test result: ok. 4 passed; 0 failed
```

The two `cargo test` invocations are not interchangeable evidence: the
`--features cuda` matrix proves the suite in the CUDA build, this cell proves
the negated-feature test in the default build. Cite each for what it ran.

## What this does and does not move

- drv-sel-03's cited test is compiled and green in this cell (closure `DONE`
  stands on this measurement).
- Nothing else moves. Every device, driver, transfer and parity row stays
  `NOT_RUN`.
