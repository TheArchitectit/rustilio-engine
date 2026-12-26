# G0 cargo cell — offline preflight and interposer proofs on a trusted toolchain

**Date:** 2026-12-26
**Branch:** `work/pr4-landing` (commits `fc5c09d`, `0de3b73` and the record commit that carries this note)
**Cell:** one Ada-generation 16 GiB card present (`nvidia`/`nvidia_uvm`/`nvidia_drm`
loaded), two real NVRTC toolkits installed (CUDA 13.1.1 default, CUDA 12.4)
**Dispatch:** none. Every run below is `cargo test`/`cargo clippy`/`cargo fmt`
over offline tests and doubles; no device is opened, no Xid or DMAR window is
touched, and no parity claim is made.

> Sanitized tracked record. Host identity and full raw output live in the local
> infra-info drop (gitignored).

## Toolchain cell (measured)

```text
rustc 1.100.1 (20ddd0171 2026-11-25)     # the recorded run toolchain (the pin at the time)
cargo 1.100.1 (3acc79c0c 2026-11-05)
clippy 0.1.100 (20ddd01716 2026-11-25)
rustfmt 1.11.0-stable (20ddd01716 2026-11-25)
```

The `rustfmt` and `clippy` components were added to the then-pinned 1.100.1
toolchain for this cell (dated note 2026-12-26: the project toolchain is now
Rust `1.101.0`; 1.100.1 is the toolchain these results were measured with, not
the current pin); `rustfmt` had been absent, which is why the formatting
gate had never been run there. `1.97.1` is also installed; the two toolchains
agree on every result below except where stated.

NVRTC and CUDA library presence (measured with `ldconfig -p`):

```text
libnvrtc.so.13    -> /usr/local/cuda/targets/x86_64-linux/lib/libnvrtc.so.13
libnvrtc.so.12    -> /usr/lib/x86_64-linux-gnu/libnvrtc.so.12
libcuda.so.1      -> /usr/lib/x86_64-linux-gnu/libcuda.so.1
```

This resolves the open "trusted toolchain" caveat: the full Rust gate list runs
on this host. It does not move any device row — every device, driver and
transfer result stays `NOT_RUN`.

## Full matrix (measured)

`cargo test --locked --features cuda --no-fail-fast`:

```text
lib                   17 passed
main (bins)            0 passed
cli                    3 passed
driver                16 passed
driver_lane_policy     4 passed
pipeline               5 passed
preflight             16 passed
preflight_bin_test     1 passed (process-boundary refusal test)
resident               4 passed
runtime                6 passed
sessions               5 passed
inkling2*/gguf/smollm2/strata targets: 0 tests (fixture-gated)
total: 77 passed, 0 failed, 2 ignored
```

The 2 ignored tests are the real-toolkit compile-success tests in
`tests/preflight_bin_test.rs`, gated on `RUSTILIO_NVRTC_FIXTURE`; the section
below measures them. Running them counts as measured real-toolkit compile
evidence, dispatch-free — not device acceptance.

## Interposer recorder race — found, fixed, re-measured

First parallel run of `cargo test --locked --features cuda` failed 2 of the 17
lib tests (`interposer_forwards_the_alias_first_then_the_original_name`,
`interposer_forwards_unchanged_when_the_alias_exceeds_the_stack_bound`) with
the *other* test's fixture inside `take_calls()`. The three loader-recording
tests share the process-global `CALLS` recorder while the harness runs tests on
parallel threads. A 40-run stress measured **13/40 failing**; single-threaded
runs were 17/17. Fix `fc5c09d`: each test holds `isolated()` (a static serial
mutex) for its whole body, which also drains residue a previously failed test
left behind. Post-fix stress: **0/40**, full matrix 77/0/2. Registered as
`FAIL-SONAME-TEST-RACE` in `.guardrails/failure-registry.jsonl` with a named
regression test in `tests/test_prevention.py`.

## Lint and formatting (measured)

- `cargo clippy --locked --features cuda` — clean (the row's exact command).
- `cargo clippy --locked --all-targets --features cuda -- -D warnings` — clean.
  Before `fc5c09d` this form failed 5 times on `manual_dangling_ptr`
  (`1 as *mut c_void`); the test doubles now use
  `std::ptr::dangling_mut::<c_void>()`.
- `cargo fmt --all -- --check` — **was red at the previous head**: 17 diffs
  over 7 files, all predating the test fix and identical on rustfmt 1.100.1 and
  1.97.1. Closed by the mechanical formatting commit `0de3b73` (import order and
  line wrapping only); the gate now reports clean and the matrix above is the
  post-format run.

## Real-toolkit NVRTC tests (measured, dispatch-free)

`RUSTILIO_NVRTC_FIXTURE=<toolkit> cargo test --locked --features cuda --test
preflight_bin_test -- --ignored`:

```text
fixture = CUDA 13.1 (libnvrtc.so):
  real_pin_compiles_to_pinned_selection ............ ok
  real_discovery_compiles_to_discovered_selection .. ok
fixture = CUDA 12.4 (libnvrtc.so.12):
  real_pin_compiles_to_pinned_selection ............ ok
  real_discovery_compiles_to_discovered_selection .. FAILED
    selected was libnvrtc.so.13.1.115, fixture was libnvrtc.so.12.4.127
```

The pin test passes against both installed toolkits. The discovery test asserts
the selected candidate canonicalizes to the fixture and therefore binds a
single-toolkit cell: on this two-toolkit host it passes only for the toolkit
discovery selects (13.1). That is a host conditionality of an `#[ignore]`d
test, recorded here rather than worked around; it does not weaken drv-pf-03,
whose ordered-candidate refusal behaviour is covered by the fail-closed
`FakeNvrtc` doubles and is green in the matrix above.

## Post-split re-measure (repair commit 34cd629, measured)

The fmt-debt repair split `local_chat_api.rs` -> `local_chat_http.rs` and
`tests/preflight.rs` -> `tests/common/preflight_doubles.rs`. The whole matrix
was re-run on that tree:

- `cargo test --locked --features cuda --no-fail-fast` -> 77 passed / 0 failed
  / 2 ignored (the cell table above is unchanged by the split).
- `cargo test --locked --features cuda,local-chat-api --lib` -> 32 passed /
  1 ignored (this is the feature set the split's new module compiles under).
- `cargo clippy --locked --all-targets --features cuda,local-chat-api -- -D
  warnings` -> clean; the cuda-only form clean.
- `cargo fmt --all -- --check` -> clean.
- `regression_check.py --pre-commit` over the repair diff -> 0 over hard limit;
  line counts at 34cd629 `src/local_chat_api.rs` 1066/1150,
  `src/local_chat_http.rs` 107, `tests/preflight.rs` 432/500,
  `tests/common/preflight_doubles.rs` 105 (the later record commits add header
  lines to the two test files; the gate measurement, not these figures, is the
  authority).
- Proof ledger rebuilt on the same tree: 29/62 proven, the honest 34-failure
  check (33 unproven + `__gap-manifest__`). The doubles module is bound by a
  `// spec:` marker block added in the follow-up record commit, so the ledger
  hashes it.

## What this cell does not prove

No device dispatch, no driver-kind fact, no parity line, no baseline or
alternate-driver result. drv-sel-04's in-envelope fail-closed proof, every
Sprint 02/03 device row and every nvdriver lane row remain `NOT_RUN` until a
qualification window runs under the GPU plan's safety and recovery authority.
