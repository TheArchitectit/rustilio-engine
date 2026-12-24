## 1. Research

- [x] 1.1 Write the five research documents under `docs/research/alternate-driver-support/` and verify the ≥40,000-word floor with `wc -w`.
- [x] 1.2 Write the synthesis index and record the measured host facts (Pascal GP102/GP104, proprietary 580.196.11, NVRTC 12.9.86, nvdriver `1980a84`).
- [x] 1.3 Verify load-bearing nvdriver claims against the checkout (`kernel-open/nvidia/rmapi_node.c`, `docs/GPU_SUPPORT_MATRIX.md`, `docs/INSTALL.md`) rather than the research prose alone.

## 2. Fail-closed probe

- [x] 2.1 Implement `src/driver.rs` with a pure `classify`, injected `ProbeSources`, policy parsing, enforcement and `resolve_from`.
- [x] 2.2 Add `Error::Driver` and wire the probe into `Cuda::new` after the library gate and before `CudaContext::new`.
- [x] 2.3 Prove the pure surface with `cargo test --locked --test driver` (14 tests).
- [x] 2.4 Confirm the default CPU build and all existing tests are unchanged: `cargo test --locked`.

## 3. Guardrails and policy

- [x] 3.1 Add four overlay rules in `.guardrails/prevention-rules/pattern-rules.json`.
- [x] 3.2 Add `tests/driver_lane_policy.rs` (workflow/script no-install, rule presence, docs claim check, non-vacuity) — `cargo test --locked --test driver_lane_policy`.
- [x] 3.3 Run the scanner with the overlay active and require a clean pattern scan: `node .devgate/scripts/guardrails-scan.mjs`.

## 4. Specs

- [x] 4.1 Add `specs/cuda-driver-selection/spec.md` and `specs/nvdriver-ci-lane/spec.md` (heading-only, matching the existing tree).
- [x] 4.2 Pass `openspec validate --all --strict` with the new package.

## 5. CI lane (not provisioned)

- [ ] 5.1 Record the advisory lane contract and the exact infrastructure patch in `docs/research/alternate-driver-support/04-ci-runner-infra.md`; the patch is not applied.
- [ ] 5.2 Provision a pre-provisioned GPU host or VFIO guest and run `check-cuda 0`; require `CUDA parity PASS` and exit 0.
- [ ] 5.3 Record the first green run, then open the promotion decision (D-5) as a separate change.

## 6. Hardware evidence (owner decision)

- [ ] 6.1 Assign the owner of the hardware `NOT_RUN` row (D-4) and its expiry.
- [ ] 6.2 Capture the proprietary baseline on the same Pascal device before any nvdriver comparison, so the driver swap does not confound two unknowns.
