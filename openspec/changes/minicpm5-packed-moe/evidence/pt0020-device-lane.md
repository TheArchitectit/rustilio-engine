# PT-0020 — MiniCPM5 device lane against the independent oracle

Date: 2027-01-01. Partition: PT-0020. Requirement served:
`minicpm5-packed-moe-03` (the identity-gated served graph and its stock-device
reproduction), whose own partition PT-0024 is held by the lead.

Every claim below is labelled: **[measured]** inspected in a real run,
**[inspected]** read directly from a file in the tree at this commit,
**[unverified]** asserted but not executed. Public labels only.

## What was built

| Piece | Location | Status |
| --- | --- | --- |
| Independent oracle, stdlib only, own GGUF reader | `scripts/minicpm5-device-oracle.py` | [inspected] |
| Device lane disclosure and cell refusal | `src/minicpm5_device.rs` | [inspected] |
| Device serve path `serve-minicpm5 <pack> <tokenizer> [port] [context] [max-new] <cell>` | `src/main.rs`, `src/local_chat_api/minicpm5.rs` | [inspected] |
| Per-request backend declaration in the served row (additive) | `src/local_chat_api/served.rs` | [inspected] |
| Device-vs-oracle comparison | `tests/minicpm5_device.rs` | [inspected], **NOT_RUN** |
| The opt-in run procedure | `scripts/check-minicpm5-device.sh` | [inspected] |

## The oracle

`scripts/minicpm5-device-oracle.py` imports nothing outside the standard
library. It parses the GGUF tensor table itself, dequantizes Q4_K, Q6_K and F32
blocks itself, and shares nothing with the engine but the file on disk. For each
point of a named grid it computes the routed-plus-shared transform:

router F32 2048→160 → sigmoid + `exp_probs_b` bias → top-16 by score with ties
toward the lower id → mixture weights = raw sigmoids normalised over the
selection → gate/up over the selected expert rows → `silu(gate)*up` → down →
routed sum × `expert_weights_scale` → shared expert added unscaled.

**The named set is layers {1, 27} × positions {0, 1, 2}**, six cases: layer 1 is
the first routed block and layer 27 the last. The routed transform takes no
position argument, so a position is part of the case's name and of its input
seed and nothing else. Stated plainly: the grid is six distinct points, and it
is not evidence about how the transform behaves over time.

## Honest composition

The graph is backend-generic, so the device lane is a backend choice plus a
disclosure. What the device actually executes, printed before the backend
exists and again in the composition line:

- **projections on the device**: every attention and FFN projection ends in a
  matvec on the selected cell, in F32 on the decoded path and over the stored
  blocks on the packed path below;
- **dequant on the host (decoded path only)**: each projection reads its rows
  through the tiered cache and dequantizes them to F32 before the device call;
- **packed weights on the device (packed path)**: since this revision the device
  backend publishes `matvec_q4k_q8k` beside the existing Q6_K kernel, so a
  Q4_K span reduces on the cell from its stored 144-byte blocks instead of being
  decoded first. The projection input is quantized to Q8_K **on the host** and
  uploaded; that quantization is a property of the operator, not a host
  fallback;
- **activations on the host**: RMSNorm, rope, softmax, the attention reduction,
  `silu`, the routing arithmetic and the residuals;
- **residency none**: the placement set places all weight tensors on the RAM
  tier and none on the device, so `device_tensors=0 device_bytes=0`, and the
  streamed count and byte total are the whole pack.

Each of those facts is printed as a row before the first case runs, from the
backend's own answers rather than from a literal:

```text
graph-operators: path=decoded projection=device q4k_weights=host_dequant q6k_weights=device activation_quant=host routing=host silu=host residual=host routing_bias=host top_k=host
graph-operators: path=packed projection=device q4k_weights=device q6k_weights=device activation_quant=host routing=host silu=host residual=host routing_bias=host top_k=host
```

`path=` is the path the caller asked for, so a decoded row never reports a
packed key; the stored-weight keys are the backend's locale only when that path
is taken and the backend publishes that kernel; and every activation step is
named one by one as a host step. The comparison test's device call is therefore
proof of the device projection operators on each declared path, not of a
resident device graph.

## The comparison

`tests/minicpm5_device.rs` derives the same case input from the same seed, binds
each case's layer, runs `PackedMoe::forward` on the cell named by
`RUSTILIO_MINICPM5_CELL`, and compares selection, logits, mixture weights and
the full 2048-wide output. The pack is named by `RUSTILIO_MINICPM5_MODEL`, the
pin `minicpm5-q4km` in `tests/live-lane.json`, and the case file sits beside it.
The decoded path's bounds are the pair PT-0022 measured on this transform: the
selection identical, the mixture weights and the router logits inside
`2e-4/2e-4`, and the 2048-wide routed output inside `1e-3/1e-4`. The packed path
is a different operator, the projection input quantized to Q8_K, so it is judged
under the declared engine-parity class (`ENGINE_PARITY_PEAK_FRACTION = 3.4e-2`,
the class every quantizing path of this engine is held to) and prints the
measured peak fraction per case. The run prints the *measured* worst error on
both paths. **Measured agreement: NOT_RUN —
no number is claimed.** `scripts/check-minicpm5-device.sh <cell>` is the
tracked procedure: the oracle first, then the ignored device test.

The lane's live row is `LQ-026` (device, cell `cuda-device-minicpm5`, HOLD); it
carries both paths. `LQ-025` was registered as the CPU drift control and
withdrawn: the live-lane policy holds a manifest row for a test that reads a live
input or opens CUDA, and the drift control is neither, so the row and its marker
are gone and the control keeps a plain `#[ignore]`.

A separate ignored test runs the same cases on the CPU backend as the
end-of-change drift control. It is not the proof and does not stand in for the
device run.

## Why the device row is NOT_RUN

1. **The pinned pack was absent when this row was first written.** The identity
   pin requires exactly 9,115,883,936 bytes with SHA-256
   `658e7b698a9ad0a7bd061b9a676a48c5c6acc0cf8bb98e327d6b3c8b306cf523`. At that
   time the only MiniCPM5 file on this host was a 2,791,874,560-byte GGUF probe,
   static across a recheck, outside the repository, and refused by
   `verify_identity` before any graph binds. [measured then: byte count and stat
   time; the SHA-256 was not computed because the byte count already refused]
   **Corrected 2027-01-01** [measured]: the pin is now present at
   `the pinned MiniCPM5 pack in the model store`
   at 9,115,883,936 bytes with the exact pinned digest, and the engine's own
   `Identity::measure` accepted it in the graph run recorded in
   `pt0022-merge-real-pack.md`. This half of the blocker is closed; the cell half
   below is not.
2. **The cell is sanctioned and this session cannot reach it.** The owner ruling
   of 2027-01-01 names bare metal on the approved one-GPU Ada node as the device
   lane and withdraws the guest requirement; that node is not reachable from this
   workstation, and this workstation is not a run target (its two cards are
   display-active and shared, and the host could not clear the free-memory
   floor). The row stays `NOT_RUN` with that blocker named, and the procedure
   below is what the operator runs on the node.

No tolerance class, fit figure or speed claim is derived from an unexecuted
row.

## What the device row will report on the node, and in which class

Stated before the run, so the number cannot pick its class afterwards:

- the two `graph-operators:` rows above, which name every step and where it ran;
- the decoded path inside the PT-0022 pair (`2e-4/2e-4` selection and weights,
  `1e-3/1e-4` routed output) — an **f32 comparison**. On that node this is the
  only class the decoded path can carry until the packed path is exercised
  there, and the record will say f32 rather than implying a quantized class;
- the packed path under the declared `3.4e-2` peak-fraction class, printing the
  measured fraction per case. A packed row that is green while the f32 row is
  red, or the reverse, is a finding and neither is reported as the other.

Nothing here claims the node will pass. The classes are declared; the values are
`NOT_RUN`.

## What still refuses, and why

| Refusal | Where | Message class |
| --- | --- | --- |
| A cell that cannot be opened | `src/local_chat_api/minicpm5.rs` | `MiniCPM5 device lane: device cell N is not available: <reason>` — the requested cell's number is kept, never replaced by cell 0 |
| A build without the device path | `src/main.rs` | `requires rebuilding with --features local-chat-api,cuda; no CPU backend was substituted` |
| A dense or out-of-range layer in the routed transform | `src/minicpm5.rs` | `layer is a dense block, not a routed MoE block` / `physical layer out of range` |
| A down-projection at a type the file does not store | `src/minicpm5.rs` | names the tensor and the pinned types |
| A foreign architecture | `src/minicpm5.rs` | `expected a minicpm5_moe GGUF` |
| A pack that is not the pin | `src/minicpm5_identity.rs` | byte count or SHA-256 mismatch, before any tensor byte |

There is no CPU fallback: the device serve path constructs the device backend,
and when it cannot, the run stops under the device lane's name.

## Tests

Run at this revision, one wrapped rebuild each
(`python3 -B scripts/rebuild.py -- COMMAND`, nvdriver identity
`PASS nvdriver master 111ddbb30bcbd7c7b293b1a7d2cc492bf4fa788e` before and
after):

```text
Tests executed:
  cargo fmt --all -- --check              PASS
  cargo test --locked                     PASS   (default features)
  cargo test --locked --features gguf,cuda PASS  (the device target compiles; its two tests are ignored)
  cargo build --locked --release           PASS
  cargo test --locked --features gguf --test q4_k_packed_projection PASS 4 passed
  cargo clippy --locked --all-targets      PASS
  cargo test --locked --all-features       NOT_RUN  pre-existing: `residency::served_cache` and `ssd_tier_state` are absent at the base, so the all-features build does not link
  scripts/check-local.sh                   NOT_RUN  refuses on the release cadence (count=6, limit=5) before it reaches the test block; the release is the lead's
```

Named tests added or repaired:

- `the_case_input_is_the_oracle_fixture` — the two derivations agree and the six
  cases are six distinct inputs;
- `a_device_request_prints_its_own_row_and_the_cumulative_row_beside_it` — the
  two-row contract with the admitted id, the cumulative row without `req=`, and
  the backend declaration;
- `the_device_lane_declares_every_tensor_streamed_and_no_resident_weight` — the
  placement set the lane prints;
- `an_absent_cell_refuses_before_any_graph_binds`, `the_composition_line_never_claims_a_resident_graph`,
  `the_routed_transform_refuses_a_foreign_architecture_and_an_unsupported_set`,
  `the_case_grid_covers_the_first_and_last_routed_layer`,
  `the_comparison_bound_is_the_f32_class`;
- `real_minicpm5_layer_cases_match_the_independent_oracle_on_the_device` —
  ignored, the proof, needs the pack and a cell;
- `real_minicpm5_layer_cases_match_the_oracle_on_the_cpu_control` — ignored, the
  drift control;
- `the_operator_row_splits_the_steps_by_where_they_ran`,
  `the_decoded_path_never_reports_a_packed_key`,
  `a_packed_kernel_changes_only_its_own_stored_weight_key`,
  `the_host_backend_reports_its_own_kernel_set_and_locale` — the operator row;
- `the_packed_projection_reproduces_the_codecs_own_decode` — the Q4_K operator
  against `quant_codecs::decode_q4_k`, **measured** worst_abs
  `5.6048583984375` at peak `1488.0454`, peak fraction `3.766590965694367e-3`
  against the declared `3.4e-2`;
- `the_packed_projection_is_a_function_of_the_row_it_reads`,
  `a_shape_outside_the_packed_layout_is_refused`,
  `the_packed_reader_refuses_another_stored_type`.

Three defects found in the committed device test and fixed here: it did not
compile (a `BTreeSet` of `Vec<f32>`), two of its five pinned case inputs were
rounded to a value the fixture does not produce, and its foreign-architecture
header declared no tensors. A target that does not compile proves nothing, so
they are named rather than quietly corrected.

`Tests executed:` none in this session. `GPU tests executed:` none. The device
row LQ-026 is `NOT_RUN` with its blocker, so the partition is not accepted on
this record.

## Gate record

CI lane only (`gh workflow run gates.yml --ref <branch>`), at the branch tip
`8215e607`. Rust gates, in the order `check-local.sh` runs them: `cargo fmt
--all -- --check` OK, `cargo test --locked` OK, `cargo test --locked
--all-features` OK, `cargo clippy --locked --all-targets --all-features -- -D
warnings` OK, `cargo build --locked --release --all-features` OK, the three
integer fixtures OK, and the AIGGP fleet reported **25 OK, 6 FAIL, 1 NOT_RUN**.

The six failures name no file in this change and are the set main itself fails
in run `53108836172` at `99ad0efb`: `secret-scan`
(`changes/product-loopback/contracts/pack-M-13.json`), `charset`
(`changes/product-loopback/evidence/p21b/02-suite.txt`), `manifest-join`
(`test_text_contract`, `test_transport_contract` unwired), `spec-index`
(`INDEX.md` drift from other changes' rows), `proof-gate` and
`completion-audit`. `spec-state` is NOT_RUN for the same reason on both. The
[measured] total for this change is 25 OK; a red count it did not cause is not a
green one.
