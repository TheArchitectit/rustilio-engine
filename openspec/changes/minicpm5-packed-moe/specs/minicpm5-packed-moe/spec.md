## ADDED Requirements

### Requirement: Bounded MiniCPM5 GGUF indexing
<!-- id: minicpm5-packed-moe-01 -->
The shared GGUF reader SHALL index the pinned MiniCPM5-15B-A2.5B pack with alignment, bounds and overlap checks on every tensor extent, accepting the F32, Q4_K and Q6_K kinds the pack declares.

#### Scenario: Third actual release-listed family
- **WHEN** the pinned MiniCPM5 GGUF index is inspected
- **THEN** every descriptor, kind, offset and extent agrees with an independent reader

#### Scenario: Invalid or truncated layout
- **WHEN** a row width is not a whole block or the declared extents do not cover the object
- **THEN** indexing fails before decoding tensor payloads

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| minicpm5-packed-moe-01 | PASS | `src/gguf.rs` | `tests/minicpm5.rs` (ignored real-range test) indexes the pinned pack and matches every probed descriptor (shape, kind, offset, extent) and the data offset against the independent reader; `tests/gguf.rs` `bounded_index_checks_tensor_alignment_extents_and_types` covers the invalid and truncated layouts; evidence `evidence/pt0022-real-ranges.md` |

### Requirement: Checked MiniCPM5 routed expert transform
<!-- id: minicpm5-packed-moe-02 -->
The MiniCPM5 adapter SHALL require validated architecture, metadata, tensor kinds, shapes and a finite input before producing the bias-selected top-16 sigmoid-weighted expert output plus the shared expert, scaled by `expert_weights_scale`.

#### Scenario: Actual layer-one routed experts
- **WHEN** the transform runs on the pinned deterministic probe over verified real expert ranges
- **THEN** the selected expert ids, the normalized routing weights and the combined output agree with the independent reference within the declared tolerances

#### Scenario: Missing required payload
- **WHEN** a required tensor range is unavailable
- **THEN** validation fails rather than substituting bytes

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| minicpm5-packed-moe-02 | PASS | `src/minicpm5.rs` | `tests/minicpm5.rs` `real_minicpm5_descriptors_and_layer_one_packed_moe_match_oracle` and `the_routed_transform_reduces_real_q4k_gate_up_and_q6k_down_spans_when_packed` reproduce the reference selection, weights and output and refuse an unavailable payload; evidence `evidence/pt0022-real-ranges.md`. The real-range test is #[ignore] (needs the pinned pack), so it is NOT_RUN in CI |

### Requirement: Served MiniCPM5 graph bring-up
<!-- id: minicpm5-packed-moe-03 -->
The MiniCPM5 adapter SHALL serve the pinned publisher GGUF as a bound graph whose identity is verified before any conversion, and whose deterministic greedy token stream and teacher-forced logits on a pinned input agree with the independent CPU reference within a tolerance declared before the run.

#### Scenario: Publisher-GGUF identity before a served graph
- **WHEN** the served graph binds the pinned MiniCPM5 pack
- **THEN** the repository commit, file byte count and LFS digest match the PT-0022 evidence record, and a mismatch refuses the bind

#### Scenario: Same-artifact token parity
- **WHEN** the bound graph runs the pinned input on the CPU backend and on the stock device
- **THEN** both produce the declared greedy token stream, stops and EOS, and finite teacher-forced logits within the predeclared tolerance; any mismatch is FAIL

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| minicpm5-packed-moe-03 | NOT_RUN | `src/minicpm5_graph.rs`, `src/minicpm5_identity.rs`, `src/local_chat_api/minicpm5.rs` | `tests/minicpm5_graph.rs` `real_minicpm5_graph_greedy_is_deterministic_and_matches_reference` and `measured_identity_refuses_a_non_pinned_file`, plus `tests/device_selection.rs` for the served selection; both real-range cases are #[ignore] and the stock-device reproduction is NOT_RUN |

### Requirement: A MiniCPM5 layer is read at the quantization type its tensors store
<!-- id: minicpm5-packed-moe-04 -->
The MiniCPM5 adapter SHALL read each routed-expert down-projection at the quantization type its tensor declares, accept either of the two types the pinned publisher file stores (Q4_K and Q6_K), and refuse any other type before any tensor byte is read.
The pinned file stores the two types in blocks across its 28 layers; no single type describes the file.


#### Scenario: Each layer at its own stored type
- **WHEN** a layer whose down-projection is stored at Q4_K is bound, then one stored at Q6_K
- **THEN** both bind, and each down-projection is decoded by its own type

#### Scenario: A type the file never uses is refused
- **WHEN** a down-projection names a type outside the two the pinned file stores
- **THEN** the adapter refuses before any tensor byte is read and names the tensor and the type

#### Scenario: The pinned file binds end to end
- **WHEN** the pinned publisher file is bound as a full graph
- **THEN** every layer binds at its stored type and the graph reaches greedy generation

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| minicpm5-packed-moe-04 | PARTIAL | `src/minicpm5.rs` | `tests/minicpm5.rs` `a_down_projection_binds_at_either_stored_type_and_refuses_any_other` and `the_routed_transform_reduces_real_q4k_gate_up_and_q6k_down_spans_when_packed` |

### Requirement: A MiniCPM5 served row names the backend it ran and the operators it placed
<!-- id: minicpm5-packed-moe-05 -->
The MiniCPM5 listener SHALL print, in every served row, the backend it declared and prepared its graph on, and SHALL refuse a device declaration its prepared backend cannot honour instead of serving the host. It SHALL print the operators it put on the cell and the staging tier's declared state beside the identity.

#### Scenario: A device declaration that cannot be honoured is refused by name
- **WHEN** a device ordinal is declared and the prepared graph reports a host backend, or the binary was built without the cuda feature
- **THEN** the listener refuses with a message naming the adapter, the ordinal and the reason, and no request is served from the host

#### Scenario: A reference run is never reported as a device run
- **WHEN** a request is served with no device ordinal declared
- **THEN** its row carries the reference backend label and no device backend appears in it

#### Scenario: The row names what the run placed where
- **WHEN** the bound graph has printed its identity
- **THEN** the composition line names the operators on the cell and the operators kept on the host, derived from the prepared backend and not from the declaration alone

#### Scenario: The staging tier's state is printed with its ceiling
- **WHEN** the listener starts with or without a declared SSD pair
- **THEN** the tier line prints the ceiling the run attached and the state derived from that ceiling, so a zero reads as a disabled tier and never as an exercised one

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| minicpm5-packed-moe-05 | PASS | `src/local_chat_api/served.rs`, `src/local_chat_api/minicpm5.rs` | Both legs executed on the approved cell at 2027-01-01: `tests/minicpm5_device.rs` (LQ-026, 6/6 cases on both declared paths) and `crates/rustilio-cuda/src/cuda/tests.rs` (LQ-027, the real backend declares the device kind), and a real served request answered 200 with its row naming backend, operators and tier (`pt0050-device-kind.md`, `pt0050-device-cell-2027-01-01.md`) |
