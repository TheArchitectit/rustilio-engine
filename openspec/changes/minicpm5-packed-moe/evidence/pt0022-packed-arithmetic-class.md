# Packed arithmetic class over the separate expert spans (minicpm5-packed-moe Sec. 1.3)

Recorded 2027-01-01 on the authoring host. This record supports task Sec. 1.3 of
`openspec/changes/minicpm5-packed-moe/tasks.md` and nothing else. Every row that
needs the pinned artifact or the Ada qualification cell is `NOT_RUN` below with a
named blocker; no row here is a pass for a device, a served graph or a speed.

## What the engine held before this change (inspected)

- `src/minicpm5.rs` reduced every stored expert row by decoding it to F32 and
  calling the backend's `matvec`. That is an F32 comparison: the stored Q4_K and
  Q6_K rows never reached a packed kernel.
- The backend surface (`crates/rustilio-base/src/lib.rs`) declared a packed
  Q6_K x Q8_K kernel only. A Q4_K x Q8_K kernel existed nowhere: not in the
  reference backend, not in `crates/rustilio-cuda` (whose kernels are compiled
  for `compute_89`, `crates/rustilio-cuda/src/cuda.rs:31`).

## What this change adds (measured)

- `crates/rustilio-gguf/src/gguf.rs`: `packed_blocks_q4k`, `matvec_q4k_q8k` and
  `accumulate_q4k_q8k`, the scalar form of `ggml_vec_dot_q4_K_q8_K_generic`:
  per 32-value sub-block `d*sc*sum(q*yq) - dmin*m*sum(yq)` in integer
  accumulation, scaled once by the activation block scale. Sub-block scale and
  min come from `quant_codecs::q4_k_scale_min`, the decoder the row proof pins.
  `TensorSpan::read_packed_q4k_rows` retains the stored blocks.
- `crates/rustilio-base`: `supports_q4k_q8k`, `matvec_q4k_q8k`,
  `matvec_q4k_q8k_batch`, defaulted to refuse.
- `crates/rustilio-fixtures` (`Cpu`): the reference backend now declares and runs
  the Q4_K kernel, beside its existing Q6_K one.
- `src/minicpm5.rs`: a declared `Arithmetic` class. `F32` is unchanged and stays
  the default for `PackedMoe::forward`, so every earlier MiniCPM5 number remains
  an F32 comparison. `Arithmetic::Packed` reduces the stored Q4_K gate/up and the
  stored Q6_K down spans through the backend's packed kernels, quantizing the
  activations once per call, and refuses a stored type the backend declares no
  kernel for, naming the type.

## Proof by measurement

`cargo test --locked --features gguf --test q4_k_packed_projection` — 4 passed.
The projection is held to `decode_q4_k`, which `tests/q4_k_row_proof.rs` pins
bit-for-bit to the GGML reference: for the three pinned blocks and for a
multi-block row, the packed reduction equals the F32 reduction of the decoded
block against the same Q8_K activations within 1e-6 relative, and non-whole-block
shapes, a short packed buffer, a zero row count and a non-finite input are all
refused.

`cargo test --locked --features gguf --test minicpm5` — 2 passed, 1 ignored.
`the_routed_transform_reduces_real_q4k_gate_up_and_q6k_down_spans_when_packed`
binds a synthetic pack whose expert spans are real Q4_K and Q6_K blocks (finite
scale, free codes), routes on the F32 router and compares the two arithmetic
classes over the same layer: the selected expert ids and the routing weights are
identical, and the routed output differs by a worst absolute error of
8.230377e-5 on a largest reference value of 2.3620293e-2, 3.484e-3 relative,
inside the 1e-6 atol / 3e-2 rtol declared before the first run. The difference is
the Q8_K activation quantization and nothing else. A backend without the packed
kernels is then refused by the stored type name (`Q4K`).

Rest of the default suite: `cargo test --locked --no-fail-fast` is green except
`tests/double_scope_policy.rs`, which fails on an untracked `review-qwen36-ssd/`
copy in the tree and passes when that directory is moved aside; the failure
predates this change and belongs to that copy, not to the code.

## Rows this record does not fill

| Task | Disposition | Blocker and owner |
| --- | --- | --- |
| Sec. 1.3 packed Q4_K path on the cell | NOT_RUN | `crates/rustilio-cuda` has no Q4_K kernel; adding one that has never been compiled or run is not evidence. Owner: GPU lead, next same-cell window. |
| Sec. 1.4 pinned ranges vs the independent reader | NOT_RUN | the pinned 9.1 GB publisher pack is not on the authoring host; nothing downloads. Owner: artifact holder. |
| Sec. 2.2 CPU graph on the pinned pack | NOT_RUN | same missing artifact. |
| Sec. 2.3 graph gated against the reference | NOT_RUN | same missing artifact. |
| Sec. 2.4 served row on the stock device | NOT_RUN | needs the artifact and the Ada qualification cell; the authoring host carries the Pascal research-control cards only. |
| Sec. 3.1 per-layer stored type | already landed through PT-0034; re-run here and still green (`a_down_projection_binds_at_either_stored_type_and_refuses_any_other`). |
| Sec. 3.2 full pinned greedy run | NOT_RUN | same missing artifact. |

A comparison at this stage is F32 unless Sec. 1.3's packed path actually runs on the
cell. This record does not move that line: the packed class is proven on the
reference backend, and the device arm is NOT_RUN.
