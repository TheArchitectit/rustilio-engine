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
| minicpm5-packed-moe-02 | PASS | `src/minicpm5.rs` | The same real-range test reproduces the reference selection, weights and output (max error 8.23e-7, tolerances 1e-3 atol / 1e-4 rtol) and refuses an unavailable payload; unit tests cover the bias selection, the tie order and the silu form; evidence `evidence/pt0022-real-ranges.md` |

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
| minicpm5-packed-moe-03 | PARTIAL | `src/minicpm5_graph.rs`, `src/minicpm5_chat.rs`, `src/local_chat_api/minicpm5.rs` | Identity-gated graph, tokenizer/chat binding and CPU loopback adapter landed. Tests `tests/minicpm5_graph.rs` (`measured_identity_refuses_a_non_pinned_file`, `covered_reader_refuses_reads_outside_pinned_ranges`, and ignored `real_minicpm5_graph_greedy_is_deterministic_and_matches_reference`) plus the `src/minicpm5_graph.rs` unit tests. Every parity, greedy, device and fit run is NOT_RUN pending the lead (see `evidence/pt0024-served-graph.md`) |
