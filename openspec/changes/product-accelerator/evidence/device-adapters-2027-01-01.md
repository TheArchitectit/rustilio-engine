# Real device backends for the two served models that were CPU-only — 2027-01-01

Qwen3.6 (`qwen36`, `serve-qwen36`) and MiniCPM5 (`minicpm5`, `serve-minicpm5`)
were served by the CPU reference backend: `FileBackedQwen36` prepared its decoder
through `prepare_file_backed_cpu`, and `serve-minicpm5` bound `crate::Cpu`. Both
now declare a backend, accept a device ordinal, and run their projections through
the packed CUDA operators. This note is the design record the change rests on:
how the working device adapter dispatches, what each of the two graphs needs per
layer, which of those operators already exist as device kernels, and what is
still refused.

Public labels only: cell **`ada-cell-0`** (`sm_89`), device **`gpu-0`**. No
hostname, address, serial, UUID, path, store layout or topology appears below.

Labels: **[measured]** is a value this session's commands printed;
**[inspected]** is a value read from the tree without a run.

Requirement ids: product-accelerator-06, minicpm5-packed-moe-03,
qwen36-local-chat-api-04, product-efficiency-16. This record grants no P5 row,
no qualification and no speed, fit or support claim.

## Fold-in state (2027-01-01): the refusal landed, the device arm did not

This record is the design record of the CUDA arm this branch built. The
consolidated change that carries its shared content onto `main` —
`work/2027-01-01-fold-device-refusal`, cut from `fb9c2212` — lands the part both
served models had earned: `local_chat_api::device::require_declared_backend`,
the CPU-reference declaration the served row prints, and the selection tests.

It does **not** land the device arm this note describes: `Declared`,
`declare`, `absent_cell`, `require_backend`, the graph-side backend threading
(`prepare_file_backed`, `prepare_with_backend`) and the CUDA arm of either
listener stay on `work/2027-01-01-device-adapters` and are not in the folded
tree. The reason is scope and evidence, not disagreement with the design: the
fold-in carries the refusal, and a device arm for a model is claimed only with a
row on the cell, which this note already records as `NOT_RUN` for both models.
Everything below is the record of the branch at its own revisions; read
`device::declare` and `require_backend` there, not in the folded tree.

## Revisions

| Object | Value | Label |
| --- | --- | --- |
| Branch base | `d61e25e5` of `work/2027-01-01-qwen36-minicpm5-device` (itself `6f528d3f` `origin/main` + 16) | [inspected] |
| Device kernels read | `crates/rustilio-cuda/cuda/matvec.cu` at this revision | [inspected] |
| Device row for either model | **none** — neither artifact is on the cell, see *Rows* | [measured] |

## How the working device adapter selects a cell and dispatches

`serve-qwen35` (Qwen3.8 2B Q6_K) is the reference path
(`src/local_chat_api/qwen35.rs`, `src/packed_generate.rs`,
`src/packed_operators.rs`):

1. the CLI parses the ordinal; `Cuda::new(ordinal)` runs the dispatch-free driver
   and NVRTC preflight, opens that one context and compiles/loads
   `cuda/matvec.cu` for the card's compute capability [inspected];
2. `TierPlan::for_run` prints the declared placement from the header index,
   before the backend exists [inspected];
3. the model is prepared against `&Cuda`: every projection is a
   `PreparedMatvec`, so a projection is a device upload plus a device launch, and
   the packed Q6_K tiles stay in their device layout [inspected];
4. between projections the element-wise math (RMS norm, RoPE, softmax, the
   gated-delta scan, SiLU, residual add) runs on the host over `Vec<f32>`
   [inspected]. That is the served device path today: device projections, host
   activations.

The kernel inventory is eight `extern "C" __global__` entry points
(`crates/rustilio-cuda/cuda/matvec.cu`): `matvec_f32`, `matvec_q6k_q8k`,
`matvec_f32_batch`, `matvec_q6k_q8k_batch`, `matvec_q6k_q8k_fused`,
`reduce_q6k_partials`, `relu_f32`, `add_input_f32` [inspected].

## Operators per layer, and what the device can run

Both graphs resolve every projection through `Backend` (`prepare_matvec` for a
resident tile, `Decoded::matvec` for a streamed one). Everything else is a host
function in the model's own module.

### Qwen3.6 — 40 base layers, attention every 4th, gated delta otherwise

| Operator, per layer | Where it runs on a device run | Packed device kernel |
| --- | --- | --- |
| token embedding row gather | host (`TensorSpan::read_rows`) | none |
| input RMS norm, pre-MoE RMS norm | host (`qwen36_block::rms`) | none |
| attention `q/k/v/o` projections | device | `matvec_f32` / `matvec_q6k_q8k` |
| gated-delta `q/k/v`, `ssm_alpha/beta`, `ssm_out` projections | device | same |
| RoPE, KV append, softmax attention | host | none |
| conv1d + gated-delta scan | host (`qwen36_operators`) | none |
| MoE router, expert `gate/up/down`, shared expert | device projections, host routing top-k and SiLU | same |
| residual adds | host | none |
| terminal RMS norm | host | none |
| untied 248,320-row head | device after this change (was `&Cpu`) | `matvec_f32` / `matvec_q6k_q8k` |

### MiniCPM5 — 28 blocks, gated attention everywhere, MoE from block 1

| Operator, per layer | Where it runs on a device run | Packed device kernel |
| --- | --- | --- |
| embedding row gather | host | none |
| attention + FFN RMS norms | host (`minicpm5_graph::rms`) | none |
| `q/k/v/attn_gate/output` projections | device | `matvec_f32` / `matvec_q6k_q8k` |
| RoPE, KV append, softmax, output gating | host | none |
| dense FFN on block 0 (`gate/up/down`) | device | same |
| MoE router, 4-bit expert `gate/up/down`, shared expert | device projections, host routing and SiLU | same |
| 130,560-row head | device | `matvec_f32` / `matvec_q6k_q8k` |

## The gap, per model, named

- **Qwen3.6 — missing kernels: every non-projection operator.** No kernel exists
  for RMS norm, RoPE, KV append, softmax attention, the gated-delta conv/scan,
  SiLU, residual add or the MoE top-k. The graph is correct on the device because
  those stay on the host and each projection round-trips; it is not a
  fully-resident device graph, and no fit or speed claim follows. Owner:
  product-accelerator (device activation kernels), open.
- **MiniCPM5 — the same class, and one name of its own.** No kernel exists for
  RMS norm, RoPE, softmax attention, output gating, SiLU, residual add or MoE
  top-k. Owner: the model's next device partition, open.
- **Neither model has a resident device tier.** Both prepare
  `ProjectionStorage::FileBacked` / `PackedMoe` spans, so each projection decodes
  its tile from the indexed artifact and uploads it per call. That is device
  execution with no placement set, not a residency claim.

None of these is a silent approximation: a projection runs on the device or the
call fails. The element-wise operators are host by construction, and both module
docs say so.

## What this change implements

- `local_chat_api::device` declares the arm (`cpu-reference` or `cuda`), refuses
  a device index in a binary built without the feature, names an ordinal the cell
  could not bind, and holds a prepared graph to the backend kind it reports.
- `Cuda` answers `BackendKind::Device`. It answered the host-mediated default
  before, so no caller could distinguish a device graph from a host one.
- Qwen3.6: the prepared decoder, the generation session and the head carry the
  backend they resolve through (`prepare_file_backed`, `prepare_with_backend`);
  the CPU constructors delegate to them. `serve-qwen36 <pack> <tokenizer>
  [port] [context] [device-index]` opens the cell before the artifact is read.
- MiniCPM5: `serve-minicpm5 <pack> <tokenizer> [port] [context] [max-new]
  [device-index]` prepares the same identity-gated graph against the declared
  backend.
- The served row prints the listener's own declaration instead of the literal
  `backend=cuda`, which closes F-MW-06: a CPU run can no longer be reported as a
  device run.

## Rows — `NOT_RUN`, with the blocker

No device row executed for either model. The CPU gate holds neither artifact: a
22,853,663,008-byte Qwen3.6 pack and a 9,115,883,936-byte MiniCPM5 publisher pack
are absent, and the serving lane's download is still in progress. The engine
refuses a substitute by name on both commands, so no run was invented. Device
rows for both models are recorded `NOT_RUN — artifact absent on the cell`, owner
the pack-download lane, to be executed on `ada-cell-0` when the packs land.

What the CPU gates do prove is the selection contract: the index is parsed, a
refused selection is named, and a device request never becomes a ready reference
listener.

## Tests executed, and the device leg that did not run

The check path for a model adapter is the device, not the CPU suite. This change
carries no device execution, so the partition is unaccepted and the leg below is
an open finding (F-MW-02/F-MW-03/F-MW-04), not a footnote.

**Tests executed:** the named selection tests of this change at the gate run
quoted in *Process* — `device::tests::an_absent_cell_names_the_ordinal_it_could_not_bind`,
`device::tests::a_device_declaration_cannot_be_bound_to_a_host_backend`,
`device::tests::the_requested_ordinal_is_kept_and_declared_as_cuda`,
`qwen36::tests::a_requested_device_cannot_be_served_by_the_reference_backend`,
`minicpm5::tests::a_requested_device_cannot_be_served_by_the_reference_backend`,
`local_chat_api::tests::a_reference_listener_never_reports_a_device_backend` and
the four in `tests/device_selection.rs` (usage, malformed index, a device
request never becomes a ready listener, the reference arm reaches the artifact
gate). These prove selection and refusal. None of them runs a model layer.

**GPU tests executed:** none. Neither artifact is on the cell, and no oracle run
against the decoded GGUF layers exists for either model at this revision, so no
device execution is claimed; the device rows stay `NOT_RUN` with the artifact
blocker and the activation-kernel gap named above.

## Process

- **Claim:** none. `scripts/collaboration.py status` and `next` both refuse at
  this tree (`refused: PT-0016 release: not yours and not stale`), so no
  partition was claimable and this work is on the dated work branch
  `work/2027-01-01-device-adapters`, based on the sibling lane's tip
  `d61e25e5`. The claim is a named blocker for the lead, not a silent skip.
- **CPU gates:** the CPU gate lane only, by dispatch; no local cargo. Run
  `53103212069` on `work/2027-01-01-device-adapters` at `758982ad` was still
  queued with the sibling lane's two runs ahead of it when this record was
  written, so the gate totals are recorded with the run, not guessed here.
