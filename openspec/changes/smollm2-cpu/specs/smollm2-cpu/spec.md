## ADDED Requirements

### Requirement: Verified CPU checkpoint
<!-- id: smollm2-cpu-01 -->

The engine SHALL load the pinned configuration, model and tokenizer from explicitly supplied local files and reject absent or changed assets without replacement or fallback.

#### Scenario: Pinned files are used
- **WHEN** the CPU adapter opens a model directory with the exact three assets
- **THEN** it reads the tokenizer and prepares the model for raw text completion on CPU

#### Scenario: Model input is missing or mismatched
- **WHEN** an asset is absent, has the wrong size, or fails the pinned digest
- **THEN** the command fails and produces no generated text or substitute model output

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| smollm2-cpu-01 | PARTIAL | `src/smollm2.rs`, `src/smollm2/batch.rs` | `tests/smollm2.rs` `true_checkpoint_same_runtime_full_vocab_and_isolation` and `missing_checkpoint_fails_without_generation` - #[ignore], needs the pinned checkpoint, so NOT_RUN in CI |

### Requirement: Isolated decode in the shared runtime
<!-- id: smollm2-cpu-02 -->

The adapter SHALL dispatch via the shared Rust request loop, retain KV only within a request, and reject prompts exceeding its 1024-token effective context before prefill.

#### Scenario: Two requests use the same checkpoint
- **WHEN** requests alternate prefill and decode steps on one prepared model
- **THEN** each request yields the same independently referenced results without sharing mutable KV state

#### Scenario: Greedy reference matches
- **WHEN** the offline real-checkpoint gate runs both pinned prompts
- **THEN** tokenizer IDs and greedy outputs match exactly and each compared FP32 logit satisfies the declared absolute plus relative bound

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| smollm2-cpu-02 | PARTIAL | `src/smollm2.rs`, `src/smollm2/batch.rs` | `tests/smollm2.rs` `true_checkpoint_same_runtime_full_vocab_and_isolation`, `tests/sessions.rs` `same_last_token_can_predict_differently_and_requests_are_isolated` and `tests/smollm2_batching.rs` `batched_decode_matches_sequential_ids_on_the_pinned_checkpoint` - the pinned-checkpoint cases are #[ignore], so NOT_RUN in CI |
