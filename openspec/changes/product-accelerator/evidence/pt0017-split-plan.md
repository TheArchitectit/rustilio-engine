# PT-0017 — P5.2b multi-device split plan, rollback, and track boundaries (SL-0017)

**Partition:** PT-0017, change `product-accelerator`, slice SL-0017
**Date:** 2027-01-01 (all times UTC)
**Tasks:** TK-0076, TK-0077, TK-0078 (`openspec/changes/product-accelerator/tasks.md`; cited by TK id only, never by overloaded section number)
**Requirement:** `product-accelerator-12` (`openspec/changes/product-accelerator/specs/accelerated-inference/spec.md`)
**Implementation:** `src/split_plan.rs`, `src/split_plan/session.rs`, `src/split_plan/boundaries.rs`, exported from `src/lib.rs`
**Integration harness:** `tests/split_plan.rs`

> **Scope and non-claims (`D-REV-1`, `D-REV-2`, `O-REV-4`).** This record is
> planning and off-device contract verification only. No GPU was opened, no
> multi-device execution occurred, no model artifact was read or run, and no
> hostnames, usernames, personal paths, IP addresses, or device serials appear
> here (`D-REV-1`). Off-device injected-seam tests in `tests/split_plan.rs`
> verify static validation, fail-closed refusal, explicit rollback semantics,
> and track/pack boundaries only; they are **not** a substitute or double for
> real multi-device hardware execution or single-device qualification
> (`D-REV-2`). Multi-device execution remains **`NOT_RUN`** (`TK-0077`).
>
> Vocabulary (`O-REV-4`, `product-accelerator-13`): evidence classes are
> strictly `measured`, `inspected`, `inferred`, or `unverified`; gate
> dispositions are strictly `PASS`, `FAIL`, or `NOT_RUN` (`BLOCKED` is
> workflow status mapped to `NOT_RUN` with blocker, owner, and expiry;
> `BEHAVIOR-PENDING` is a non-gate narrative note only).

## Summary table

| Task | Evidence class | Gate disposition | Summary |
| --- | --- | --- | --- |
| `TK-0076` Written split plan and explicit rollback | `inspected` (contract and code); `measured` (off-device CPU unit/integration test execution) | `PASS` (off-device planning & contract checks only; no multi-device execution claimed) | Typed `SplitPlan`, `DeviceSlot`, `PeerAccessAssumption`, `FailurePolicy`, `RollbackTarget`, `ActiveSplit`, and `RollbackOutcome` landed in `src/split_plan.rs` and verified in `tests/split_plan.rs`. |
| `TK-0077` Multi-device split execution | `unverified` (no multi-device run performed) | `NOT_RUN` | Workflow status `BLOCKED: no passing single-device P5.2a primary parity or per-cell H2D/D2H transfer evidence yet`. Owner: `accelerator lead`. Expiry: next approved multi-device window after single-device P5.2a PASS. |
| `TK-0078` Track and beyond-memory pack boundaries | `inspected` (specs and policy); `measured` (off-device CPU boundary guard tests) | `PASS` (off-device boundary enforcement only) | `nvdriver` kept as a separately approved required track alongside stock controls (never replacing stock, `D-REV-4`); Flash-Next (~94 GB) and DeepSeek (116.84 GB) kept as separate 2/5 admission rejects (DeepSeek requiring an engram manifest); Ling 8.41 GB kept as a MoE isolation test, not beyond memory. |

## TK-0076 — Written multi-device split plan and single-device rollback

`inspected` from `openspec/changes/product-accelerator/design.md`,
`openspec/changes/product-accelerator/sprints/02-accelerated-inference.md`, and
`src/split_plan.rs`.

### 1. Placement contract

Any proposed multi-device run must declare a `SplitPlan` before execution:

- **Plan identity and layer partition:** non-empty `plan_id`, `total_layers > 0`,
  and at least two distinct `DeviceSlot` entries (`ordinal`, public `cell_id`,
  half-open contiguous layer range `[start_layer, end_layer)`, positive
  `weight_bytes`, and `kv_budget_bytes`) covering `0..total_layers` with zero
  gaps, overlaps, or duplicate ordinals.
- **Per-cell single-device prerequisite:** every planned `DeviceSlot` must
  carry `qualified_single_device = true` on its own cell (no cross-credit,
  `D-REV-3`). At establishment (`SplitPlan::establish`), the environment seam
  must additionally satisfy single-device real-model parity PASS, per-cell
  H2D/D2H transfer measurements, and per-cell `DriverTrackQualification`
  (stock controls PASS plus separately approved same-cell `nvdriver` PASS).
- **Placement reporting:** once established, `ActiveSplit::placement_report()`
  emits an immutable `PlacementReport` and deterministic audit line
  (`split-placement: plan=... devices=... peer_access=... rollback=... slots=[...]`)
  so the run reports the exact placement used.

### 2. Peer-access assumptions

`PeerAccessAssumption` declares cross-device exchange explicitly before launch:

| Variant | Contract | Establishment behavior |
| --- | --- | --- |
| `DirectP2pRequired` | Direct GPU-to-GPU P2P links required between every planned device pair. | Fails closed (`SplitError::PeerAccessUnavailable`) if any planned pair lacks verified P2P; never silently downgrades to host-staged or single-device. |
| `HostStagedExplicit` | Explicit host-RAM staged activation/state transfers between devices; no direct P2P assumed. | Establishes without P2P pairs; transfer bytes, counts, bandwidth, and variance must still be measured per cell (`product-accelerator-11`). |
| `Unverified` | Peer topology has not been verified on the declared cells. | Always rejected at `validate()` (`SplitError::PeerAccessUnverified`). |

### 3. Failure handling (fail closed; never silent fallback)

- Only `FailurePolicy::FailClosedExplicitRollback` is accepted.
  `FailurePolicy::SilentRebalance` and `FailurePolicy::SilentCpuFallback` are
  rejected at validation (`SplitError::SilentFallbackForbidden`).
- If establishment cannot satisfy prerequisites, device availability, cell
  identity match, free memory budget (`weight_bytes + kv_budget_bytes`), or
  declared peer-access links, `SplitPlan::establish` returns a typed placement
  error and opens no session.
- If a planned device fails mid-run (`ActiveSplit::execute_step` detects any
  planned ordinal missing from healthy ordinals), the split transitions to
  fail-closed (`SplitError::MidRunDeviceFailure`), refuses all subsequent steps
  (`SplitError::AlreadyFailedClosed`) even if the device later reappears, and
  never silently re-places layers onto surviving devices or substitutes CPU.

### 4. Explicit single-device rollback (CPU oracle is never a product fallback)

- Only `RollbackTarget::SingleDevice { ordinal, cell_id }` is a legal product
  rollback target (`RollbackTarget::is_product_rollback() == true`).
- `RollbackTarget::CpuOracleReferenceOnly` is rejected at `validate()`,
  `establish()`, and `rollback_explicit()` with
  `SplitError::CpuOracleNotProductFallback`. Product inference is GPU-only on
  open GGUF (`product-accelerator-09`); the CPU oracle remains the test-phase
  numerical reference of record only and is never a product fallback.
- Following a mid-run failure, the caller invokes
  `ActiveSplit::rollback_explicit()` explicitly. The returned
  `RollbackOutcome` names the declared single-device target and preserves the
  original `SplitError` verbatim with `GateDisposition::Fail` — a rollback
  never rewrites a failure as `NOT_RUN` (`design.md`, point 7).

## TK-0077 — Multi-device execution disposition (`NOT_RUN`)

Multi-device execution is **not executed** in this partition. Evidence class:
`unverified` (no multi-device hardware window or run exists).

| Field | Value |
| --- | --- |
| Task | `TK-0077` |
| Requirement | `product-accelerator-12` |
| Gate disposition | `NOT_RUN` |
| Workflow status | `BLOCKED: no passing same-cell single-device P5.2a primary parity or per-cell H2D/D2H transfer evidence yet (see Blocker row)` |
| Model / split narrative note | `BEHAVIOR-PENDING` (non-gate label only; never a gate value or evidence class) |
| Blocker | No passing same-cell single-device P5.2a primary real-model parity (`TK-0073`) or per-cell H2D/D2H transfer evidence (`TK-0075`), and no separately approved multi-device hardware window with current stock + same-cell `nvdriver` PASS (`D-REV-4`). |
| Owner role | `accelerator lead` (with `owner decision holder` for split scope authorization) |
| Expiry | Next approved multi-device window following passing single-device P5.2a primary parity and transfer evidence; does not carry forward automatically if prerequisites expire. |

## TK-0078 — Separate track and portfolio admission boundaries

`inspected` from `openspec/changes/product-accelerator/design.md`,
`openspec/changes/product-accelerator/proposal.md`,
`openspec/changes/product-accelerator/tasks.md`, and
`src/split_plan/boundaries.rs`.

| Surface | Boundary rule | Enforcement in code & tests |
| --- | --- | --- |
| Alternate kernel driver (`nvdriver`) | Separate approval track (`D-REV-4`). Current same-cell `nvdriver` PASS is required by every P5 qualification **in addition to** stock controls and **never replaces** stock controls. | `check_p5_driver_tracks` rejects `nvdriver_replaces_stock = true`, `nvdriver_separate_approval = false`, `stock_controls != Pass`, or `nvdriver_same_cell != Pass`. |
| Flash-Next ~94 GB (`94,525,391,424 B` set A / `93,944,958,144 B` set B, 10/512 experts) | Separate 2/5 beyond-memory admission reject; **not** a P5 cell and **not** a P5 task. | `classify_pack_boundary` rejects `PackRole::P5QualificationCell` (`BoundaryError::BeyondMemoryPackNotP5Cell`) and classifies as `BeyondMemoryAdmissionReject { p5_cell_allowed: false }`. |
| DeepSeek-V4.1-Flash 116.84 GB (`116,838,698,912 B`, 6/384 experts) | Separate 2/5 beyond-memory admission reject; **not** a P5 cell or P5 task; **requires an explicit engram manifest**; 2/5 partial engram-table set is rejected as unusable. | `classify_pack_boundary` rejects `PackRole::P5QualificationCell`, rejects missing engram manifest (`BoundaryError::EngramManifestRequired`), rejects partial `(2, 5)` shard sets (`BoundaryError::PartialSetRejected`), and keeps full sets as `BeyondMemoryAdmissionReject { requires_engram_manifest: true, p5_cell_allowed: false }`. |
| Ling 8.41 GB (`8,410,000,000 B`, Q8, 8/128 experts) | Separate MoE isolation test, **not** a beyond-memory reject. | `classify_pack_boundary` rejects `PackRole::AdmissionRejectTwoOfFive` (`BoundaryError::LingIsMoeIsolationNotBeyondMemory`) and classifies under `PackClassification::MoeIsolation { beyond_memory: false }`. |

## Off-device verification gates

All commands below were executed on the off-device CPU workspace (`measured`
for test and build exit outcomes; no GPU or model artifact touched).

## Tests executed

- `tests/split_plan.rs::declared_split_plan_establishes_and_reports_exact_placement`
- `tests/split_plan.rs::host_staged_peer_assumption_establishes_without_p2p_links`
- `tests/split_plan.rs::cpu_oracle_is_rejected_as_product_rollback_and_silent_fallback`
- `tests/split_plan.rs::static_validation_rejects_malformed_or_unqualified_plans`
- `tests/split_plan.rs::unavailable_split_fails_closed_without_silent_rebalance_or_fallback`
- `tests/split_plan.rs::mid_run_device_failure_stops_fail_closed_and_requires_explicit_rollback`
- `tests/split_plan.rs::nvdriver_stays_separate_required_track_and_never_replaces_stock_controls`
- `tests/split_plan.rs::beyond_memory_engram_and_ling_moe_isolation_boundaries_hold`
- `tests/split_plan.rs::tri_state_not_run_record_and_vocabularies_stay_disjoint`
- `tests/test_prevention.py`
- `tests/test_topology_hygiene.py`

## What this record does not claim

- No multi-device inference run, P2P bandwidth measurement, or multi-GPU model
  placement was executed (`TK-0077` is `NOT_RUN`).
- No single-device P5.1a, P5.1b, or P5.2a qualification is claimed or
  cross-credited.
- No `nvdriver` kernel module was built, installed, loaded, or run on a device.
- No task box in `openspec/changes/product-accelerator/tasks.md` was ticked;
  only the independent post-commit audit owns task ticks.
