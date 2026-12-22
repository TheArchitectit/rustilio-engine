# Qwen3.6 stateful CPU operator components

Carry forward the exact Drop 05 Qwen3.6 GGUF and evidence. Add independent, bounded CPU reference checks for one Gated DeltaNet layer's state transitions and one full gated attention layer's cache, based on the pinned packed tensor layout. Keep states per request and all projections behind existing backend APIs. Do not claim token generation, a full decoder block, GPU execution or performance on the strength of component tests.
