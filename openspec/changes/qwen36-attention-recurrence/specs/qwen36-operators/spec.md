## ADDED Requirements

### Requirement: Stateful Qwen3.6 CPU components
<!-- id: qwen36-attention-recurrence-01 -->

The project SHALL expose checked token-at-a-time recurrent and full-attention CPU-reference operators with reusable projection weights and separate mutable state per request.


#### Scenario: Recurrent update over multiple inputs
- **WHEN** actual pinned GGUF layer-0 projections and convolution weights run on distinct supplied states
- **THEN** outputs and representative recurrent and convolution states match a separate packed-layout oracle across multiple updates

#### Scenario: Causal attention and state separation
- **WHEN** the actual pinned layer-3 attention tensors run at a sequence of positions across two sessions
- **THEN** each output matches independent full-prefix causal attention with correct gates and cache separation

#### Scenario: Invalid input does not advance state
- **WHEN** a hidden input has wrong size or non-finite values, or a request reaches its declared local cache limit or a backend projection fails
- **THEN** the call fails without changing the already accepted state or interfering with another request

**Tolerance reference.** Acceptance is falsifiable only against the tracked table `openspec/changes/qwen36-gguf-foundation/tolerances.md` revision `2026-12-25a`; with no approved value there this requirement is NOT_RUN (`BLOCKED: architect input (see evidence-governance-addenda)`).

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| qwen36-attention-recurrence-01 | PARTIAL | `src/qwen36_operators.rs` | NOT_RUN - no spec marker cites this id; the real-range gate is opt-in and has not been re-run at a recorded head, and external numerical review remains open. |
