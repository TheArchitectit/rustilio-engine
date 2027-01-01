# PT-0050 — the backend's own kind, and the first measured MiniCPM5 device row

Date: 2027-01-01. Partition: PT-0050. Requirement served:
`minicpm5-packed-moe-05` (the served row names the backend it declared and the
operators it placed). Live-lane rows touched: `LQ-026` (device row, both weight
paths) and `LQ-027` (new: the real backend's declared kind).

Every claim is labelled **[measured]** in a real run, **[inspected]** read from a
file in the tree at the commit named, or **[unverified]**. Public labels only; no
device name, serial, host or topology is recorded.

## The defect, and why the suite was green

`impl Backend for Cuda` never overrode `kind`, so the real backend answered the
trait default `Host`. Everything that discloses *where* a projection ran reads
that answer: the MiniCPM5 operator row on both declared paths
(`src/minicpm5_device.rs:99`, `Operators::of`) and the served row behind it. A
device run therefore printed `projection=host` for work the kernel did on the
card.

The unit test beside the operator row could not catch it: it builds a
`Kernels` double (`src/minicpm5_device.rs:174-192`) whose `kind` field is
assigned `BackendKind::Device` at the call site, so it asserts the row formatter
against an answer it supplied itself. That double is why the row was green while
the backend was wrong. Fixed by declaring the answer on the backend and adding
two tests that can see the difference — one opening the real backend, one
asserting the row it prints.

## Matching: what the change does and does not alter

**[inspected]** `src/graph_state/dispatch.rs:12-16` — `kernel_available` required
`kind() == BackendKind::Cpu` for both `Q6KQ8KMatvec` and `F32Vector` before this
change. A CUDA backend answered `Host`, so it was already refused both kernels;
it still is, now by `Device` instead of by the old default. No kernel became
available and none became unavailable.

**[inspected]** `src/graph_state/graph.rs:308-318` — `prepare` refuses
`plan.backend != backend.kind()` with `MatchError::PlanKind` before any weight
byte is read. This is the one behaviour that tightens: a `Host` plan no longer
accepts this backend, and this backend no longer accepts a `Host` plan. It had
to, or a device backend could have run under a host plan and reported device
work as host work — the same false row, one layer up. Both directions are now
asserted (`a_device_backend_under_a_host_plan_and_a_host_backend_under_a_device_plan_are_refused`).

**[inspected]** No production call site pairs a plan with a CUDA backend:
`grep -rn "backend: BackendKind::" src/graph_state/` returns four sites, all
`Cpu` (`executors/qwen35.rs:73,82,91,1241`), and no `prepare(` in `src/` is
handed a `Cuda`. The tightening therefore changes no live path; it closes the
hole that let the wrong kind go unnoticed.

**[measured]** `a_device_backend_is_refused_the_kernel_the_graph_declares_per_kind`:
a backend that reports `Device` and publishes `supports_q6k_q8k() == true` is
refused `MatchError::Kernel` with zero bytes read. Publishing a kernel and being
matched to one are different facts, and the second is unchanged by this commit.

## The rows

**[measured]** at `e92cf6f7`, six cases, cell `0` of one visible card
(`CUDA_VISIBLE_DEVICES=1`, see "Cell ordinal" below), by
`bash scripts/check-minicpm5-device.sh 0`, wrapped as one rebuild:

```text
graph-operators: path=decoded projection=device q4k_weights=host_dequant q6k_weights=host_dequant activation_quant=host routing=host silu=host residual=host routing_bias=host top_k=host
graph-operators: path=packed projection=device q4k_weights=device q6k_weights=device activation_quant=host routing=host silu=host residual=host routing_bias=host top_k=host
```

Both rows name the card as where the projection ran. The stored-weight keys are
the backend's locale on a path only when the caller takes that path and the
backend publishes the kernel, so `decoded` reports the host decode it really did
and `packed` reports the device kernels it really ran.

## Measured agreement — the first real device numbers for MiniCPM5

**[measured]** decoded path, class `2e-4/2e-4` for selection and weights and
`1e-3/1e-4` for the 2048-wide output:

```text
MINICPM5_DEVICE_ORACLE cell=0 cases=6 logits_worst=1.4543533e-5 weights_worst=4.0978193e-8 values_worst=2.3245811e-6 pair=2e-4/2e-4 values_pair=1e-3/1e-4
```

| Case (layer, position) | Largest value | Selection | Logits | Mixture weights | Routed output |
| --- | --- | --- | --- | --- | --- |
| 1, 0 | 7.8421736e-1 | identical ids | inside 2e-4/2e-4 | inside 2e-4/2e-4 | inside 1e-3/1e-4 |
| 1, 1 | 6.601873e-1 | identical ids | inside | inside | inside |
| 1, 2 | 1.9260602e0 | identical ids | inside | inside | inside |
| 27, 0 | 1.4403862e0 | identical ids | inside | inside | inside |
| 27, 1 | 1.0174317e0 | identical ids | inside | inside | inside |
| 27, 2 | 8.200983e-1 | identical ids | inside | inside | inside |

Worst keys on this path: `values_worst = 2.3245811e-6` (routed output,
atol 1e-3), `logits_worst = 1.4543533e-5` (atol 2e-4) and
`weights_worst = 4.0978193e-8` (atol 2e-4). All six selections matched the
oracle's ids exactly.

**[measured]** packed path, judged under the declared engine-parity class
`3.4e-2`:

| Case (layer, position) | Peak fraction |
| --- | --- |
| 1, 0 | 1.2943315884552265e-2 |
| 1, 1 | 1.84496377562329e-2 |
| 1, 2 | 6.604065977370501e-3 |
| 27, 0 | 1.627319612905415e-2 |
| 27, 1 | 1.8489180694274618e-2 |
| 27, 2 | 2.3025676493422544e-2 |

```text
MINICPM5_DEVICE_PACKED cell=0 cases=6 worst_peak_fraction=2.3025676493422544e-2 class=3.4e-2
```

Worst key on this path: `worst_peak_fraction = 2.3025676493422544e-2` at
layer 27 position 2, inside the declared class.

Both paths pass at the numbers above. Nothing here is rounded up: the classes
are the declared ones and the measured worst is what the run printed.

## The predicted refusal that did not fire

The prediction carried into this task was a refusal at the runtime kernel: the
module compiled for `compute_61` (the capability of the cards on this host) by a
CUDA 13 NVRTC, which no longer emits Pascal code, while the preflight path only
ever exercises `compute_89` (`ADA_ARCH`, `crates/rustilio-cuda/src/cuda.rs:30`).

**[measured]** It did not fire on this host. The only NVRTC candidate here is the
12.9 toolkit (`/opt/cuda`, `nvcc` release 12.9 [inspected]), which still emits
`compute_61`; `nvrtc_compat::select` compiled it, the driver loaded the module,
and the run reached all six cases. `apply_packed` did not refuse, so there is no
verbatim refusal to quote.

Recorded as an honest row rather than as a pass of the prediction:

| Row | State | Blocker, owner, resolution |
| --- | --- | --- |
| A CUDA 13 NVRTC on a `compute_61` card | `NOT_RUN` — unmeasured, not passed | The host's only toolkit is 12.9. Owner: the device lane. Resolution: one run on a host whose NVRTC is 13.x and whose card is Pascal, recorded with the refusal verbatim. |
| Preflight exercises only `compute_89` | `BEHAVIOR-PENDING` | `compile_ada_ptx` and the dispatch-free preflight compile `ADA_ARCH` only, so the preflight proves a code path the runtime does not take on a non-Ada card. Owner: the driver lane. Resolution: a preflight that compiles for the device the run will use, or a recorded statement that it is deliberately a different path. |

## Host class and sanctity

**[measured]** This row ran on a workstation whose cards are display-active and
shared with interactive work; `CUDA_VISIBLE_DEVICES` named one visible card, that
card carried the desktop and other processes, and the run used ~6 GB of it. It
is a device-lane result on a non-sanctioned host class:

- it is **not** a bare-metal run on the approved node, which remains the only
  sanctioned cell for a P5.2 qualification;
- it feeds **no** P5 row and cross-credits nothing (D-REV-3, D-REV-4);
- it is **not** a fit or memory qualification: the run streamed the pack rather
  than measuring it against the card's capacity;
- nothing was installed, loaded, reset, rebooted or power-cycled.

## Cell ordinal

The cell a run names is the argument it passes to the backend, and the driver
answers it from the list `CUDA_VISIBLE_DEVICES` exposes — so one visible card
means cell `0` whatever that card's slot is, and `CUDA_VISIBLE_DEVICES=1` pairs
with cell `0`. This cost one run. Recorded in
`docs/GPU-TEST-PROCEDURE.md#hardware-and-selection` and enforced by
`scripts/check-minicpm5-device.sh`, which refuses the pair that reads right and
is not. **[measured]** `CUDA_VISIBLE_DEVICES=1` with cell 1 exits 2 naming both;
the same visible set with cell 0 proceeds.

## Tests executed:

At `a4e7c811`, the CI lane's own sequence, wrapped as one rebuild:
`cargo fmt --all -- --check`, `cargo test --locked`,
`cargo test --locked --all-features`, `cargo clippy --locked --all-targets
--all-features -- -D warnings` and `cargo build --locked --release
--all-features` all pass, and the device numbers above were measured at
`e92cf6f7`, which this tree contains unchanged. The AIGGP suite run in the same
sequence reports `23 OK, 7 FAIL, 2 NOT_RUN`; the seven red rows are the
documented baseline
([`2026-12-31-aiggp-pin-bump.md`](../../../docs/qa/2026-12-31-aiggp-pin-bump.md)),
the same set with the same causes, and none of them names a file this change
touches. openspec-sync, claim-ledger, work-branches and the python floors are
green.

- `crates/rustilio-cuda/src/cuda.rs`: `kind` returns `BackendKind::Device`.
- `the_real_backend_declares_the_device_kind` (LQ-027, device-gated).
- `real_minicpm5_layer_cases_match_the_independent_oracle_on_the_device` (LQ-026,
  the row above).
- `a_device_backend_under_a_host_plan_and_a_host_backend_under_a_device_plan_are_refused`,
  `a_device_backend_is_refused_the_kernel_the_graph_declares_per_kind` — the
  matching rule in both directions.
- `the_operator_row_splits_the_steps_by_where_they_ran`,
  `the_host_backend_reports_its_own_kernel_set_and_locale` — the row formatter's
  existing form, unchanged.
- `every_live_test_is_marked_and_has_exactly_one_row` — LQ-027 joins the
  manifest on the device-only cell, as LQ-009 and LQ-010 do.

## GPU tests executed:

- `cuda::tests::the_real_backend_declares_the_device_kind` — ok, on the cell.
- `real_minicpm5_layer_cases_match_the_independent_oracle_on_the_device` — ok,
  6/6 cases on both declared paths, numbers above.

## Not claimed

The served-row leg of `minicpm5-packed-moe-05` — the listener's own row naming
the backend it declared — still takes its name from the declaration
(`src/local_chat_api/minicpm5.rs:225`), not from `backend.kind()`. That is the
remaining gap on this requirement and is reported, not claimed. No speed, fit,
memory or support claim, and no qualification, is made from this record.
