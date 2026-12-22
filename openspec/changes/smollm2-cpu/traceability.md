# Requirements and evidence

| Requirement | Code/source | Evidence and negative cases |
| --- | --- | --- |
| Exact local model | `src/smollm2.rs`, Hugging Face model card and LFS metadata | Runtime size/hash gate, corrupted equal-size unit test, CLI missing file with empty stdout, acquisition reuse/overwrite failures |
| Shared prepared model, isolated state | `PreparedModel`, `ModelSession`, existing `Runtime::generate_prepared`; `src/smollm2.rs` | 2 real prompts interleaved, each 3 × 49,152 full-logit scores vs Transformers recomputing prefixes; wrong state/tokens/context checks |
| Greedy parity | `scripts/smollm2-oracle.py`, `tests/smollm2.rs`, `scripts/check-smollm2.sh` | Exact tokenizer IDs, 6 new IDs per prompt, stops, text, and real CLI text compared; CPU only |
| No unsafe defaults | Local verified bytes, `trust_remote_code=False`, no runtime network, feature flag and CPU only | Docs, offline oracle, unsupported-backend/invalid-arg path, no weights in ZIP |
| Correct claims scope | `docs/parity/` and recorded gate receipts | Device proof distinct from static assembly; feed packages distinct from validated cells; real Llama-layout checkpoint is not a Strata model |

RedEye is the AI review lane, not Roger. A source-and-hardware-receipt integration is not available in this repo: its extension must bind the exact tip, requirement IDs, actual log/output files, unsupported scopes and every claimed hardware cell. No central DevGate or RedEye execution is claimed. The runnable local gates give independent-oracle/checkpoint and regression evidence but do not substitute for either central gate or full product acceptance.
