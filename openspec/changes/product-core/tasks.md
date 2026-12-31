# Tasks — product-core (P1)
## P1.1a — checked ingest and identity
- [x] 1.1a.1 Adopt the identity tuple and held-descriptor rule; add a fixture proving a same-size, same-time different inode is rejected.
- [x] 1.1a.2 Implement shard-count/index/tensor-table joins with typed failures for missing, duplicate or conflicting shards.
- [x] 1.1a.3 Label every owned candidate complete or partial and record whole-file versus sparse evidence state without reading weight bodies.

## P1.1b — tensor truth, adapters, transaction
- [x] 1.1b.1 Parse per-tensor dtype, shape, offset and span; report misleading file labels and reject contradictory binding tensor declarations without reinterpretation.
- [x] 1.1b.2 Produce the same checked artifact view from the GGUF and native adapters, keeping container logic out of the runtime.
- [x] 1.1b.3 Implement staged load with publish-on-pass and drop-on-fail; inject a failure after staging and prove no artifact remains.
- [x] 1.1b.4 Treat an absent component table as a declared dependency: fail closed when a required companion is missing or unproven, reject the 2/5 `engram_embd` set as a base, bind it only by a proving manifest, and never discard it as scrap.

## P1.2a — immutable model state and operator matching
- [x] 1.2a.1 Split the prepared graph (immutable) from request-owned KV, recurrent/repeat, scratch and sampler state; prove two interleaved sessions stay independent and an errored session leaves no state.
- [x] 1.2a.2 Declare operator dtype/layout/shape/backend capabilities and match each tensor before execution with a typed refusal for unsupported combinations.
- [x] 1.2a.3 Apply the P3.2a resource contract at admission and reject an over-budget load before allocation.

## P1.2b — independent oracle, then cumulative model support
- [ ] 1.2b.1 Build a CPU oracle on a separate path that runs the same artifact with pinned inputs, exact expected token streams, stops and EOS, and a logit tolerance recorded before the run.
- [ ] 1.2b.2 Qualify the Phase 1 owned Qwen3.8 2B Q6_K graph against the oracle when authorized, including its supported state and operator set. Records of this row: the pre-registration and the oracle result are in `evidence/p12b/00-declarations.md`, and the evidence record of the phase is `evidence/p12b/00-summary.md`. The comparison of the runtime against the oracle was measured on
2026-12-29 at `488a516` and failed at all 36 compared positions, so the row
stays open because it failed (`evidence/p12b/00-summary.md`). Superseded,
2026-12-29: the earlier text here read "not yet measured."
- [ ] 1.2b.3 Qualify each later model's graph through the same contracts as its own phase starts; record any family branch, token/stop/EOS mismatch or logit-tolerance change as a failed qualification.

## 4. Crate split (row product-core-09)

- [ ] 4.1 Move the error type, the backend contract and the counters into the base crate, and make the engine re-export them.
- [ ] 4.2 Move the GGUF reader and its codecs into the GGUF crate, depending on the base crate.
- [ ] 4.3 Move the device backend and its helpers into the CUDA crate, behind the existing cuda feature.
- [ ] 4.4 Move the integer fixtures and the CPU oracle into the fixtures crate, and confirm it builds and tests without a device.
- [ ] 4.5 Build and test the engine with every feature on at the split, and record that no call site changed and no test changed.
