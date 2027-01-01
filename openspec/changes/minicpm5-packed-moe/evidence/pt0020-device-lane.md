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

- **projections on the device**: every attention and FFN projection is an F32
  matvec on the selected cell;
- **dequant on the host**: each projection reads its rows through the tiered
  cache and dequantizes them to F32 before the device call. This lane has no
  packed Q4_K/Q6_K device kernel, and the row must not be read as if it had one;
- **activations on the host**: RMSNorm, rope, softmax, the attention reduction,
  `silu`, the routing arithmetic and the residuals;
- **residency none**: the placement set places all weight tensors on the RAM
  tier and none on the device, so `device_tensors=0 device_bytes=0`, and the
  streamed count and byte total are the whole pack.

The comparison test's device call is therefore proof of the device projection
operators, not of a resident device graph.

## The comparison

`tests/minicpm5_device.rs` derives the same case input from the same seed, binds
each case's layer, runs `PackedMoe::forward` on the cell named by
`RUSTILIO_MINICPM5_CELL`, and compares selection, logits, mixture weights and
the full 2048-wide output. The pack is named by `RUSTILIO_MINICPM5_MODEL`, the
pin `minicpm5-q4km` in `tests/live-lane.json`, and the case file sits beside it.
The gate bound is the F32 accumulation class (`atol=1e-3`, `rtol=1e-4`), and the
run prints the *measured* worst error per case. **Measured agreement: NOT_RUN —
no number is claimed.** `scripts/check-minicpm5-device.sh <cell>` is the
tracked procedure: the oracle first, then the ignored device test.

The lane's live rows are `LQ-026` (device, cell `cuda-device-minicpm5`, HOLD) and
`LQ-025` (CPU drift control, cell `cpu-reference-minicpm5`, NOT_RUN).

A separate ignored test runs the same cases on the CPU backend as the
end-of-change drift control. It is not the proof and does not stand in for the
device run.

## Why the device row is NOT_RUN

1. **The pinned pack is absent.** The identity pin requires exactly
   9,115,883,936 bytes with SHA-256
   `658e7b698a9ad0a7bd061b9a676a48c5c6acc0cf8bb98e327d6b3c8b306cf523`. The
   only MiniCPM5 file on this host is a 2,791,874,560-byte GGUF probe, static
   across a recheck, outside the repository, and refused by `verify_identity`
   before any graph binds. [measured: byte count and stat time; the SHA-256 was
   not computed because the byte count already refuses]
2. **Device qualification is a HOLD.** No device, runner or driver execution
   happens from agent work. The row stays `NOT_RUN` with that blocker named.

No tolerance class, fit figure or speed claim is derived from an unexecuted
row.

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

`cargo test --locked` was not run in this session: the check path is the CI
lane (`gh workflow run gates.yml --ref <branch>`). Named tests added:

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
  drift control.

`Tests executed:` none in this session. `GPU tests executed:` none. The
partition is therefore not accepted on this record.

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
