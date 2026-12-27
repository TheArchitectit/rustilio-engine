# Traceability: device-parity-window-2026-12-26

## Requirement coverage

| Capability / requirement | Change | Where | Evidence for this window |
| --- | --- | --- | --- |
| device-qualification / "Device qualification follows recorded safety approval on a stock driver" | MODIFIED (two run classes; no new ids) | `specs/device-qualification/spec.md`; `docs/GPU-PLAN.md` | inspected (spec delta + plan amendment) — the delta is the proof of the rule change; the run evidence below is evidence, not a qualification |
| gpu-cell-separation / gpu-cell-01..04 | unaffected, exercised | `openspec/changes/evidence-governance-addenda/specs/gpu-cell-separation/spec.md` | every row in `docs/BENCH.md` names cell A16 and its lane; the unrun nvdriver lane stays NOT_RUN (gpu-cell-04) |
| p5-nvdriver-gate / p5-nv-01..05 | unaffected, NOT_RUN | `openspec/changes/evidence-governance-addenda/specs/p5-nvdriver-gate/spec.md` | this window feeds no P5 row; the supervised class may not be cited as a P5 control |
| alternate-driver-support / drv-lane-* | unaffected | `openspec/changes/alternate-driver-support/` | no alternate-driver work in this window; nvdriver lane NOT_RUN |

## Evidence index

| Claim | Class | Command / path |
| --- | --- | --- |
| Device identity and lane | measured | `./target/debug/rustilio-engine check-cuda 0` line 1 (name, compute capability, driver kind, NVRTC); driver version `580.196.07` from `nvidia-smi` (check-cuda prints no version); raw board identity in the gitignored window record (D-REV-1) |
| 14 fixture deltas all zero; parity PASS | measured | `check-cuda 0` retained logs; `docs/BENCH.md` |
| Repeat wall times 0.18/0.19/0.18 s | measured | three timed runs, `/usr/bin/time -f 'wall %e s'` |
| Prepared-logit fixtures match reference | measured | `check-cuda 0` fixture loop parity lines (retained logs) |
| Readiness record (watchdog, ports, cache mitigation, LLM OFF) | measured + inspected | gitignored `infra-info/qa/2026-12-26-cuda-parity-window.md` |
| NVRTC compile-success paths (both tests, real toolkit) | measured | `cargo test --features cuda --test preflight_bin_test -- --ignored` with `RUSTILIO_NVRTC_FIXTURE` |
| Build-tree revision and binary equivalence | inspected | `git diff --name-only cb2b6738 3b52a0066da5b6c45f198852ec7055612ab8e2b0` = README + openspec only |
| nvdriver lane NOT_RUN | inspected | `docs/BENCH.md` rows; no nvdriver cell exists yet |

## Open items carried

- Switched-PDU reachability and restart-counter alerts — named blockers for the first *qualification* window; not required for the supervised class.
- nvdriver cell provisioning — the named resume goal before any public opening.

## Archive-refused delta (validator-conformance-corrections D4)

The pinned openspec 1.14.3 validator reports `[INFO] device-qualification/spec.md:
Archive would refuse this delta: device-qualification: target spec does not
exist; only ADDED requirements are allowed for new specs` because no archived
main spec exists at HEAD. Disposition: **recorded pairing, not a conversion**.
The requirement "Device qualification follows recorded safety approval on a
stock driver" is defined by the `product-accelerator` package
(`openspec/changes/product-accelerator/specs/device-qualification/spec.md`,
ADDED); this delta is its genuine MODIFIED rendition (it adds the supervised
fixture-parity device-lane class and rewrites the run envelope). The `##
MODIFIED Requirements` header and every requirement word stay unchanged. The
delta becomes archivable after `product-accelerator` is archived first.
