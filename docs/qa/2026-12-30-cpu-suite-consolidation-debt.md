# CPU test-suite consolidation — a recorded debt, not a gate change

Recorded 2026-12-30 as a tracked debt item with a named owner. Nothing here
weakens, removes or skips a gate. No test is deleted by this record.

## What was asked

Whether the CPU test battery is correct for a GPU inference product, or
whether the CPU tests are surplus.

## What was measured

[measured: `ls tests/*.rs | wc -l`, `grep -L 'cuda\|Cuda\|gpu\|GPU' tests/*.rs`
at the PT-0025 rebased tip]

- 87 test binaries; 14 reference a device; 73 do not.
- The 73 no-device binaries fall into three kinds:
  - quantization and codec correctness of the CPU reference
    (`iq2_xs_decoder`, `q4_k_codec`, `gguf_q5_0`, `quant_codecs`, …);
  - the independent oracle the GPU is checked against
    (`graph_oracle_qwen35`, `oracle_qwen35`, `graph_state`, `qwen35_oracle`, …);
  - serving and policy plumbing (`local_chat_api_*`, `request_lifecycle`,
    `citation_policy`, `evidence_envelope_policy`, `shard_manifest`, …).

## The ruling on the oracle

The CPU path is the product's ground truth and never a serving mode
(`CLAUDE.md`, Default work). Every GPU correctness claim this project has
made — the exact cross-path parity `max_abs=0.000e0`, the deterministic
two-stage reduction — was established by comparing the device against the
CPU oracle. The oracle binaries are the instrument of correctness and stay
in full. They test whether the GPU is right; they are not a CPU backend.

## The debt

The per-model test sprawl is inherited weight, not correctness coverage:
fifteen `inkling2_*` binaries for one model, the `smollm2_*` variants, and
codec tests for formats the product may not ship. Each binary is a separate
link and a separate cargo invocation on every battery run.

**Action, as a consolidation and never a deletion:** parameterize the
per-model binaries by model fixture so fewer binaries carry the same
assertions. Every existing assertion must be present by name in the
consolidated binary; the test-floor gate (`tests/gen_floors.py`) is the check
that no assertion was lost, and it must read the same count after the
consolidation as before it.

**Owner:** the partition that next touches the test harness
(PT-0026's acceptance, or the lead by assignment).
**Timing:** after the three in-flight landings (PT-0024, PT-0015, PT-0025)
and never during a landing window — a gate change made mid-landing is the
shortcut `CLAUDE.md` forbids.
**Not done by this record:** any removal, any floor change, any skip.

## What is explicitly not claimed

No speed claim, no coverage claim and no claim that any existing test is
redundant. The consolidation is a hypothesis to be proven by the floor gate
reading the same assertion count before and after.
