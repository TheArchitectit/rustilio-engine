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
