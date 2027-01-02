# PT-0018 evidence: release candidate assembly and offline operator controls (SL-0018 / P6.1a, TK-0079 through TK-0082)

Implementation revision: the commit on branch `work/2027-01-01-pt-0018-b4da8b7d55f5`
carrying this record. This record supports requirement `product-release:product-release-07`
(tasks `TK-0079`..`TK-0082`).

This is CPU contract, library, and integration-test evidence for P6.1a release
candidate assembly and packaged operator-control verification. It is **not** a
release signoff, a real Qwen4 35B-A3B owned-pack run, a P5/P5.2 GPU qualification,
a throughput claim, or an independent acceptance review. Every unrun real-artifact
and GPU/P5.2 primary cell remains explicitly `NOT_RUN` below.

## Scope and implementation (`inspected`)

- `src/release_assembly.rs` (`// spec: product-release-07`):
  - Exports `AssemblyError` and sub-modules for candidate pinning, release manifest
    ledger assembly, and offline operator package controls (exported from `src/lib.rs`
    under `#[cfg(unix)]`).
- `src/release_assembly/candidate.rs` (`TK-0079` / task `1.1`):
  - `CandidateRecord::qwen4_header_pin` pins Qwen4 35B-A3B header facts
    (`38,576,714,016 B` reused from `residency::policy::QWEN4_FILE_BYTES`,
    `QWEN4_HARDLINK_COUNT = 3` aliases on 1 inode, `8/256` experts, SSM + attention,
    embedded `nextn`, `SidecarCoupling::EmbeddedInSingleAsset`) while keeping
    `fit_proof` and `usable_context_proof` explicitly `ProofState::UnprovenHeaderOnly`.
  - `CandidateRecord::validate_for_release_gate` refuses non-open-GGUF containers,
    `Coverage::SparseHeader`, `DigestState::NotMeasured`, unproven sidecar coupling,
    and `ProofState::UnprovenHeaderOnly` (`AssemblyError::HeaderFactNotProof`).
  - `verify_hardlink_inode_group` verifies on the filesystem that all alias paths
    resolve to one shared `(dev, ino)` inode and rejects distinct-inode copies.
- `src/release_assembly/manifest.rs` (`TK-0080` / task `1.2`):
  - `GateStatus` enforces tri-state `PASS | FAIL | NOT_RUN` (`BLOCKED` workflow
    status maps to `NOT_RUN` via `GateStatus::from_workflow_status`); `EvidenceClass`
    enforces the `O-REV-4` vocabulary (`measured`, `inspected`, `inferred`, `unverified`).
  - `ReleaseManifest::assemble` aggregates `P0-P4`, `P5-accelerator`,
    `P5.2-primary-gpu`, and `P6.1a-packaging-controls`, auto-populates any missing
    cell as `NOT_RUN` with validated `owner`, `blocker`, and `expiry`, refuses any
    CPU product fallback on GPU stages (`AssemblyError::CpuProductFallbackForbidden`,
    enforcing `D-LI-06`), and refuses non-`measured` `PASS` claims.
  - `ReleaseManifest::evaluate_release_readiness` keeps the verdict `NOT_RUN`
    whenever candidate proofs or any P0-P5 / P5.2 primary GPU cell is absent.
- `src/release_assembly/controller.rs` & `src/release_assembly/pin_verify.rs`
  (`TK-0081` / task `1.3`):
  - `OperatorPackageControl` enforces offline-only packages (`offline_only = true`,
    refusing `http://`, `https://`, `ftp://`, `hf://`, `s3://`), rejects
    `ProductBackendKind::CpuForbidden` (`D-LI-06`), pins runtime binary SHA-256
    and model `(dev, ino, len, sha256)` on disk, runs P3.2a `graph_state::admission::close`
    pre-allocation fit/reject (`allocations_performed` remains `0` on over-budget
    or identity failure), persists state atomically (`package_state.kv.tmp` ->
    `sync_all` -> `rename`), verifies saved state on `restart`, retains the exact
    prior package across `upgrade`, and refuses `rollback` or `restart` if model or
    backend silently substitutes (`AssemblyError::SilentSubstitution`).
  - Per `D-REV-2`, synthetic fixture files and negative backend/state inputs in tests
    prove fail-closed, refusal, lifecycle, and error-boundary contracts only; they
    do not stand in for any real GPU run or device pass.

## Integration tests (`tests/release_assembly.rs`, `measured`)

| Test | Tasks covered | Observed result (`measured`) |
| --- | --- | --- |
| `qwen4_candidate_pin_separates_header_facts_from_fit_and_usable_context_proofs` | `TK-0079` | 3 real hardlinks on 1 inode pass `verify_hardlink_inode_group`; distinct-inode copy fails closed (`HardlinkMismatch`); Qwen4 `38,576,714,016 B` / 8-of-256 / SSM+attention / embedded `nextn` header pin refuses release gate on sparse coverage, missing digest, and unproven `fit` / `usable_context`. |
| `manifest_enforces_not_run_for_missing_gpu_p5_2_and_forbids_cpu_product_fallback` | `TK-0080` | `BLOCKED: primary GPU evidence is missing; maps to NOT_RUN`; omitted `P5.2-primary-gpu` is auto-marked `NOT_RUN` with owner/blocker/expiry and holds verdict at `NOT_RUN`; empty `NOT_RUN` owner fails closed; CPU fallback on `P5.2-primary-gpu` fails with `CpuProductFallbackForbidden`; `inferred` `PASS` fails with `UnmeasuredPassClaim`. |
| `packaged_operator_controls_exercise_full_lifecycle_restart_and_rollback` | `TK-0081` | Full offline lifecycle (`install`, `select_model`, `start`, `status`, `logs`, `restart`, `stop`, `upgrade`, `rollback`) verifies status and logs match observed state, restart preserves saved model/backend from disk, and rollback restores and runs exact prior package (`rc-v1`, `model-b`, `gpu-cuda`). |
| `over_budget_rejects_before_allocation_and_offline_identity_guards_fail_closed` | `TK-0081` | Over-budget start fails with `FitRejected(OverBudget { limiting: "weights" })` leaving `state == Stopped` and `allocations_performed == 0`; in-place same-length model tamper fails closed (`IdentityMismatch`) with 0 allocations; `offline_only=false`, remote URI (`https://...`), and `CpuForbidden` backend pin all fail closed. |
| `rollback_and_restart_refuse_silent_model_or_backend_substitution` | `TK-0081` | Rollback refuses silent model substitution (`SilentSubstitution { field: "model" }`) and silent backend substitution (`SilentSubstitution { field: "backend" }`); tampered on-disk state substituting backend fails `restart` closed. |

## NOT_RUN release cells (no signoff)

Per `product-release-04`, `product-release-07`, and `D-LI-06`, the following cells
remain `NOT_RUN`; no daily-use or release signoff is recorded:

| Cell | Status | Owner | Blocker | Expiry |
| --- | --- | --- | --- | --- |
| Qwen4 35B-A3B owned single-GGUF whole-file SHA-256, 3-hardlink inode audit, and header tensor-table dump (`TK-0079`) | `NOT_RUN` | release-engineer | Owned model file is outside clean CPU workspace; no model read/download authorized in this partition window | Next authorized P6.1 model-access window |
| P0-P4 actual measured ledger population on owned models (`TK-0080`) | `NOT_RUN` | release-engineer | Upstream P0-P4 owned-model measurement records not yet closed on `main` | Next P0-P4 closure window |
| P5 accelerator & same-cell P5.2 primary GPU qualification (`D-LI-06`, `D-REV-4`) (`TK-0080`) | `NOT_RUN` | device-qualification-lead | No qualified GPU backend / same-cell P5.2 primary result and matching nvdriver lane exist in this CPU partition window; CPU product fallback is forbidden | Next authorized P5/P5.2 GPU hardware window |
| Shipped host-account packaged install/start/stop/restart/rollback against real GPU binary and owned model (`TK-0081`) | `NOT_RUN` | release-engineer | Requires qualified GPU build and authorized host/service execution window | Next authorized P6.1 packaging window |
| Independent QA auditor review of PT-0018 (`TK-0082`) | `NOT_RUN` | independent-qa-auditor | Pending independent review and post-commit audit (writer never ticks `tasks.md`) | Prior to landing PT-0018 on `main` |

## Gate results (exact commands, `measured` / `inspected`)

All commands below were executed in the clean worktree on branch
`work/2027-01-01-pt-0018-b4da8b7d55f5`:

- `cargo fmt --all -- --check`: `PASS` (`measured`).
- `cargo test --locked --test release_assembly`: `PASS` (`5 passed; 0 failed`, `measured`).
- `cargo test --locked -q`: `PASS` (`0 failed`, `measured`).
- `cargo test --locked --all-features -q`: `PASS` (`0 failed`, `measured`).
- `cargo clippy --locked --all-targets --all-features -- -D warnings`: `PASS` (`0 warnings`, `measured`).
- `cargo build --locked --release --all-features`: `PASS` (`measured`).
- `for f in bigram residual contextual; do cargo run --locked -- run cpu "$f"; done`: `PASS` (`bigram tokens=[1, 2]`, `residual tokens=[2, 1]`, `contextual tokens=[1]`, all `stop=Eos`, `measured`).
- `python3.11 -B scripts/check-openspec-sync.py --repo .`: `PASS` (`openspec-sync OK — 22 checked`, `measured`).
- `python3.11 -B scripts/slice_partitions.py --registry-ref HEAD check`: `1` pre-existing unrelated finding on `PT-0049` (`claimed scope changed during a live claim`), `0` findings on `PT-0018` (`measured` / `inspected`).
- `python3.11 -B tests/test_prevention.py`: `PASS` (`rows=10 named_tests=10 registry=AIGGP append_only=clean`, `measured`).
- `python3.11 -B tests/test_topology_hygiene.py`: `PASS` (`11 tests OK`, `measured`).
- `/tmp/py-clean-test/bin/python -B tests/gen_floors.py < /dev/null`: `PASS` (`20/20` suites OK, including `test_slice_ledger` 38 tests and `test_slices_tracker` 12 tests after refreshing derived `spec_sha256` via `scripts/partition-scopes.py --write`, `measured`).
- `NVDRIVER_SOURCE=<clean-nvdriver-clone> python3.11 -B scripts/check-nvdriver.py`: `PASS` (`master e1cf6c7b68e9100fc3f675b34fad463657ad522b up to date`, `measured`).
- Line-count check (`wc -l`, all new/modified `.rs` files strictly `< 500`, `src/lib.rs` cap `600`, `inspected`): `src/lib.rs` (179), `src/release_assembly.rs` (167), `src/release_assembly/candidate.rs` (202), `src/release_assembly/manifest.rs` (311), `src/release_assembly/controller.rs` (415), `src/release_assembly/pin_verify.rs` (193), `tests/release_assembly.rs` (471).
- No checkbox in `openspec/changes/product-release/tasks.md` was ticked; no file under `scripts/` was modified; no git tag was created (`inspected`).

