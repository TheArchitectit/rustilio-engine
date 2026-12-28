
<!-- validator-conformance-corrections (2026-12-27): over-long requirement text restructured (D2): examples, edge cases and quoted outputs moved verbatim into that requirement's scenarios; SHALL wording, ids and states unchanged. -->

<!-- validator-conformance-corrections (2026-12-27): SPLIT-NEEDED requirements split into one-behavior requirements per O-REV-7; new ids continue the package slug scheme. -->

## ADDED Requirements

### Requirement: Immutable prepared graph and request-owned state
<!-- id: product-core-06 -->

A prepared graph SHALL expose weights, tables and shared constants as immutable state, and every request SHALL own all mutable state it can touch, including KV, recurrent or repeat state, activation scratch and sampler state; interleaved sessions SHALL share only immutable data, and session state SHALL drop on success or error without altering the prepared graph.

#### Scenario: Two interleaved requests
- **WHEN** two sessions with different prompts alternate predictions on one prepared graph
- **THEN** each session sees only its own state and produces the tokens it would produce alone

#### Scenario: Shared mutable state or a failed request
- **WHEN** a path attempts to mutate prepared state or share a mutable buffer, or a request ends in error
- **THEN** the attempt is rejected before execution and the failed session's state is discarded without affecting the prepared graph or another session

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-core-06 | RECORD | `openspec/changes/product-core/design.md` | NOT_RUN - docs-only proposed contract: no implementation, path, cell or measured result exists and no review record adjudicates this requirement. |

### Requirement: Explicit operator capability matching
<!-- id: product-core-07 -->

Every operator SHALL declare the dtype or quant layout, shape constraints and backend it supports, and the engine SHALL match each tensor's requirement against a declaration before execution; an unmatched tensor or device SHALL return a typed error naming the operator and tensor, and SHALL NOT dequantize, change precision, switch backend or otherwise substitute silently.

#### Scenario: Mixed-quant graph
- **WHEN** a prepared graph contains tensors of several declared dtypes
- **THEN** each tensor is dispatched only to an operator whose declaration covers its actual dtype and layout

#### Scenario: Unsupported tensor or device
- **WHEN** no declared operator covers a tensor's dtype, layout or backend
- **THEN** the run stops before that tensor executes with a diagnostic naming the tensor, the operator set and the unsupported fact

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-core-07 | RECORD | `openspec/changes/product-core/design.md` | NOT_RUN - docs-only proposed contract: no implementation, path, cell or measured result exists and no review record adjudicates this requirement. |

### Requirement: Independent CPU oracle over the owned graph
<!-- id: product-core-08 -->

Each graph selected for an active phase SHALL be qualified against a CPU oracle on a separate path, using the same artifact and pinned inputs. Token streams, stops and EOS SHALL match exactly and deterministically; finite teacher-forced logits SHALL agree within a tolerance declared before the run. The 2026-12-28 phased D-LI-02 record selects Qwen3.8 2B Q6_K for Phase 1, with the second graph left to a later phase and its own evidence.

#### Scenario: Oracle agreement on the selected graph
- **WHEN** the graph selected for the active phase runs the pinned inputs on the same artifact
- **THEN** token streams, stops and EOS match its independent same-artifact CPU oracle exactly, and teacher-forced logits are finite and agree within the declared tolerance

#### Scenario: No cross-credit between second-graph gates
- **WHEN** a P1.2b CPU-oracle result or a P5.2 device-path result is offered as evidence for another second-graph gate
- **THEN** the claim is rejected, the receiving gate stays NOT_RUN without its own evidence, and no cross-credit is recorded (O-REV-1)

When the later second-graph phase runs, its P1.2b oracle evidence supplies the runtime contract that the release-envelope qualification in product-release P6.2a consumes, but it is not cited in the device-path second-graph qualification in P5.2; each gate records its own evidence and neither cross-credits the other (O-REV-1).

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-core-08 | RECORD | `openspec/changes/product-core/design.md` | NOT_RUN - docs-only proposed contract: no implementation, path, cell or measured result exists and no review record adjudicates this requirement. |

### Requirement: One runtime and session contract extends beyond one graph
<!-- id: product-core-01 -->

Graph- and container-specific behavior SHALL stay in adapters. The runtime SHALL NOT hide a mismatch or a family-specific branch by retrying, widening the logit tolerance or relabelling the result. Phase 1 qualifies one owned graph; a later materially different graph SHALL pass this requirement and its own independent gate, with the second graph NOT_RUN in Phase 1.

#### Scenario: Divergence or shared-runtime family branch
- **WHEN** a token stream, stop or EOS differs, a teacher-forced logit is non-finite or exceeds tolerance, or the runtime needs a family-specific state path
- **THEN** qualification fails, the result is recorded as a failure, and no capability or support claim is made for that graph
