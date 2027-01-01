## 1. Pinned MiniCPM5 GGUF slice

- [ ] Resolve the exact provider pin (repo commit, file, byte count, LFS digest) and prove bounded header retrieval.
- [ ] Bind the full real descriptor list through checked GGUF v3 parsing and test malformed layouts.
- [ ] Implement the layer-one routed transform over the separate Q4_K gate/up and Q6_K down expert spans through the shared backend.
- [ ] Match real pinned ranges against the independent stdlib reader; reject unavailable ranges and non-finite values.
- [ ] Verify cumulative clean-main import and run local regressions.

## 2. Served graph bring-up (PT-0024)

- [ ] Re-verify the publisher-GGUF identity (repository commit, file, byte count, LFS digest) against the PT-0022 evidence before any served graph binds; refuse a mismatch.
- [ ] Stand up the MiniCPM5 small-MoE graph on the CPU backend: all layers, attention, routed experts and the shared expert, with tokenizer and chat-template binding; deterministic greedy tokens on a pinned input.
- [ ] Gate the CPU graph against the independent reference: declared greedy token stream, stops, EOS and finite teacher-forced logits within the tolerance declared before the run.
- [ ] Serve the bound graph on the stock device through the loopback server: /v1/models lists it and a chat completion reproduces the CPU-reference token stream; record fit and usable context from measured allocation.
- [ ] Record evidence rows and open gaps; no throughput or quality claim, and no DSpark draft (separate track).

## 3. Per-layer quantization types (row minicpm5-packed-moe-04)

- [ ] 3.1 Read each routed-expert down-projection at its stored type, accepting Q4_K or Q6_K, and refuse any other type by name.
- [ ] 3.2 Bind the pinned publisher file as a full graph through every layer and run the pinned greedy input; record the result and no speed claim.

## 4. Served row on a declared device (row minicpm5-packed-moe-05)

- [ ] 18.1 Select the backend the CLI declares, prepare the MiniCPM5 graph on it, and refuse a device declaration the prepared backend cannot honour instead of serving the host.
- [ ] 18.2 Print the composition an executed run actually placed, from the prepared backend's own kind, beside the graph identity and the staging tier's declared state.
- [ ] 18.3 Run the served row on a supervised cell against the independent oracle and record the two rows, the admitted id, the placement set and the tier state at the commit that ran.
