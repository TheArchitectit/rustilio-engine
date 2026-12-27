# Driver offline preflight — measured cargo cell

**Date:** 2026-12-27
**Base commit:** `b8216611f909d5cee38f103ce96350937f191352`
**Toolchain:** `rustc 1.100.1 (20ddd0171 2026-11-25)`, `cargo 1.100.1 (3acc79c0c 2026-11-05)`
**Cell:** CPU-only, no device, no CUDA library, no downloaded model

> This is a sanitized tracked record. Host identity and raw logs are not
> reproduced; the measurements below are the exact commands and their summary
> lines. The diff that carries this record changes no preflight source and no
> existing preflight test, so the measured behaviour is the base commit's.

## Commands and results

```text
$ cargo test --locked --features cuda
... 42 test binaries ...
passed: 81  failed: 0  ignored: 2
```

The two ignored tests are the real-toolkit compile-success scenarios in
`tests/preflight_bin_test.rs` (`real_discovery_compiles_to_discovered_selection`,
`real_pin_compiles_to_pinned_selection`); they require a real NVRTC library at
`RUSTILIO_NVRTC_FIXTURE` and stay `#[ignore]`d because a double may not stand in
for success (D-REV-2). They are `NOT_RUN`, not measured.

```text
$ cargo clippy --locked --all-targets --features cuda -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.08s
```

No warning and no error: the clippy row is clean.

The preflight targets are `#![cfg(feature = "cuda")]`, so the default feature
set runs none of them; the `--features cuda` run above is the relevant one.

## What this measures

- The offline preflight tests run and pass: the four refusal families, the
  stage-named error, no parity line at the process boundary, no dispatch before
  identity, the fail-closed doubles, and the first-only pin policy.
- `cargo clippy --locked --all-targets --features cuda -- -D warnings` is clean.

## What it does not measure

- The two `#[ignore]`d real-toolkit compile-success tests — no NVRTC library is
  present; they remain `NOT_RUN` with the fixture pin as the named reason.
- Device acceptance of a compiled PTX — that needs a device dispatch and stays
  the named gap `device-acceptance-not-in-G0`.
- nvdriver or any device cell. This is not G1, G2 or G3 and confers no
  same-cell nvdriver result.
