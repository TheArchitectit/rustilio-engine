# The MiniCPM5 device arm, and what it does not claim — 2027-01-01

This note records the MiniCPM5 device adapter (`serve-minicpm5 <publisher-gguf>
<tokenizer.json> [port] [context] [max-new] [device-index]`): the arm it selects,
the composition it reports, the operators it leaves on the host, the tests that
pin both, and the device row that is **`NOT_RUN`**.

Requirement ids: `minicpm5-packed-moe-03`, `product-accelerator-06`,
`product-efficiency-16`. This record grants no P5 row, no qualification and no
speed, fit or support claim.

## Fold-in state (2027-01-01): this note's arm is not in the folded tree

The arm recorded below (`device::declare`, `device::require_backend`, the
graph's backend threading, `serve-minicpm5 ... [device-index]` running the
identity-gated graph through CUDA) is **not** carried by the consolidated change
`work/2027-01-01-fold-device-refusal`, cut from `fb9c2212`. That change lands the
shared half instead: the CPU-reference listener declares its backend and
`local_chat_api::device::require_declared_backend` refuses a device index by
name. This tree keeps `serve_minicpm5`'s own CUDA entry point as it stands on
`main` and selects it from the CLI; nothing here is added to it. Read the arm
below as the record of `work/2027-01-01-minicpm5-composition` at its revisions,
never as a description of the folded tree. No measurement or SHA below changes.

Public labels only: cell **`ada-cell-0`** (`sm_89`), device **`gpu-0`**. No
hostname, address, serial, UUID, personal path, store layout or topology appears
below.

## The order this pass followed

The authority is [the model ordering decision](../../../../docs/MODEL-CANDIDATES.md),
`docs/MODEL-CANDIDATES.md:207-217` (section *Ordering decision, 2026-12-29*), and
the order below is quoted from it, not invented here:

1. **Qwen3.8 2B** (M-13, serving) — first;
2. **MiniCPM5-15B-A2.5B** (2.5B active, Q4_K_M 9.12 GB, routed experts verified
   on CPU under PT-0022) — second;
3. **Inkling-2-Mini** — third;
4. **Qwen4-35B-A3B** — the Phase-2 daily-primary jump, sequenced separately.

Qwen3.6-35B-A3B is a candidate row only and is **not** in that ordering: the
register records `qwen35moe` code on the CPU test path with no GPU path
(`docs/MODEL-CANDIDATES.md:165` and the paragraph at `:171`).

This pass therefore worked **MiniCPM5 first** and is the work claimed here. The
Qwen3.6 device selection carried in the base commit below is **beyond the
current order**: it is kept so it is not lost, it is not extended here, and it is
not claimed as work in this order. Inkling-2-Mini was not started.

## Revision

| Object | Value | Label |
| --- | --- | --- |
| Base | `758982ad86567fbfe0a8fd1776d4d402f013ebf1`, the tip of `work/2027-01-01-device-adapters` (the commit that made both served models select a backend) | [inspected] |
| Device kernels read | `crates/rustilio-cuda/cuda/matvec.cu` at the base | [inspected] |
| MiniCPM5 pack | absent on the gate cell — 9,115,883,936 bytes, LFS SHA-256 `658e7b698a9ad0a7bd061b9a676a48c5c6acc0cf8bb98e327d6b3c8b306cf523` | [measured] |
| Device row for MiniCPM5 | **none**, see *Rows* | [measured] |

## What the arm does

`local_chat_api::device::declare` turns the CLI's index into a declaration: no
index is `cpu-reference`, an ordinal is `cuda`, and an ordinal in a binary built
without the `cuda` feature is refused by name. The cell is opened before the
artifact is read, so a device run that cannot bind its ordinal never reaches the
identity check.

The graph is then prepared against the declared backend and
`device::require_backend` holds the declaration to the kind the prepared graph
itself reports. A device declaration that resolves through a host backend is
refused there — it is never served quietly from the host and never reported as a
device run.

## The composition, derived rather than declared

A device declaration names the projections. It does not turn the graph into a
resident device graph, and the record now says so in one place.
`minicpm5_graph::OPERATORS` lists every operator a block (and the head) runs, each
with `Placement::Device` or `Placement::Host`, and
`minicpm5_graph::Composition` derives the reported composition from that table
and the projections' backend kind:

| Operator class | Placement | Kernel |
| --- | --- | --- |
| `q/k/v/attn_gate/output` projections, dense FFN, MoE router and expert and shared-expert projections, 130,560-row head | device | `matvec_f32`, `matvec_q6k_q8k` |
| token embedding row gather, both RMS norms and the terminal norm, RoPE, KV append, softmax attention, output gate, SiLU gate multiply, residual add, MoE top-k | host | none |

A ready listener prints the result on one line:

```
minicpm5 composition: projections=device activations=host residency=none
```

`residency=none` is a fact, not a default: every projection is a file-backed
span, so it decodes and uploads its tile per call. No run has a resident tier.

The table is an inventory, so it cannot drift ahead of the engine: a new kernel
has to change `OPERATORS`, and both unit tests below fail if the device set and
the reported device set disagree. That is the guard against a run claiming a
device activation path it does not have.

## Tests

Unit tests, model-owned, no GPU and no artifact:

- `src/minicpm5_graph.rs` `a_device_run_declares_host_activations_and_no_residency`
  — a device run reports `projections=device activations=host residency=none`,
  names the norm, softmax and RoPE operators host, and never reports
  `activations=device`.
- `src/minicpm5_graph.rs` `a_reference_run_reports_the_host_on_both_sides` — a
  reference run puts nothing on a cell.
- `src/minicpm5_graph.rs` `the_operator_inventory_has_no_duplicates`.
- `src/local_chat_api/minicpm5.rs` `no_device_index_keeps_the_reference_adapter`
  — no index is a reference run, not a device run.
- `src/local_chat_api/minicpm5.rs`
  `a_requested_device_cannot_be_served_by_the_reference_backend` — the device arm
  refuses a host backend (CPU-gated under `feature = "cuda"`; it asserts the rule,
  it is not a device row).

Selection tests at the CLI, `tests/device_selection.rs`: the usage advertises the
ordinal, a malformed index is refused by name, a requested device never becomes
a ready reference listener, and a run with no index reaches the artifact gate.

**Executed state:** these tests were **not** executed in this session. The
session holds no local build; the CPU gates run on the CI lane and their report
lines are the evidence. Until those lines exist at this SHA the test column is
`NOT_RUN`, not PASS.

### Tests executed:

`NOT_RUN — no local build in this session.` The named unit and CLI tests above
are the set the CPU gate (`cargo test --locked` and `--all-features`, per
`scripts/check-local.sh`) runs; the gate's own report lines at this SHA are the
only accepted execution evidence, and none had been produced when this record was
written. A reviewer must not read the test names above as a pass.

### GPU tests executed:

`NOT_RUN — no cell and no artifact in this session.` A device row needs the
9,115,883,936-byte pinned pack on `ada-cell-0`, and device execution is outside
agent scope (hardware HOLD). Owner: the pack-download lane for the artifact, the
approved window for the device run.

## Rows

| Row | State | Blocker and owner |
| --- | --- | --- |
| MiniCPM5 device token/logit parity on `ada-cell-0` | **`NOT_RUN`** | the pinned 9,115,883,936-byte pack is absent on the gate cell; owner the pack-download lane |
| MiniCPM5 device row at all | **`NOT_RUN`** | device execution is outside agent scope: hardware is an independent HOLD |
| Qwen3.6 device row | **`NOT_RUN`, beyond the current order** | kept from the base commit, not extended here |

`minicpm5-packed-moe-03`'s same-artifact device arm of its parity scenario stays
unmet by this record: a selection contract and a composition line are not a token
parity result, and the closure row keeps reading `NOT_RUN`.

## The gap this record names

The missing kernels are unchanged and named: no device kernel exists for the RMS
norms, RoPE, KV append, softmax attention, the output gate, SiLU, residual add or
MoE top-k. Each round-trips a `Vec<f32>` through the host. Owner: the model's next
device partition, open. What changed is that a run now reports this instead of
leaving a `backend=cuda` row to imply otherwise.

## What this record refuses

- No CPU product backend, serving mode or fallback was added, and no gate was
  weakened.
- No throughput, fit, quality or support claim is made for the device arm.
- No device, driver or runner action was taken.
