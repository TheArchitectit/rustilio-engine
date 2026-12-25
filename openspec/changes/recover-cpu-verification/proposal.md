# Recover the CPU verifier evidence (proposed, documentation only)

## Why
PR1 (`3614cc4b973120b9315d75fd5e964e48d39eb78e`) proposed a lossless
`speculative-cpu-verifier` but shipped no code. PR2's tree
(`5ae33acae0270b97c8da6d4e6f441541a709b685`, source
`1ee096d8e685f5eacebc09af0e607bdf87cac447`) carries the CPU-only work:
greedy block verification with KV rollback, a zero-weight prompt-lookup
drafter, exact-ID batching, benchmark harness v2 and a per-bank quantization
ceiling. Main `461c9ca` lacks those sources. The owner wants the value kept as
a reviewed record and a future OpenSpec feature, not runtime acceptance.

Source review also found one concrete defect to fix before any port. After
accepted drafts, `src/smollm2/speculative.rs` tests the bonus target for EOS
before the token cap. A run that fills `max_new` with accepted non-EOS drafts
and would score EOS as the bonus returns `Eos`, while `Runtime::generate_prepared`
returns `TokenLimit` without inspecting that bonus. This package records the
required correction and its regression; it does not accept the recovered
behavior as exact.

## What Changes
Add proposed capability `cpu-verifier-replay`; this package adds no source,
test or runtime behavior. It preserves the verifier seam, the exact-case matrix
including the missing cap-before-EOS regression, the accounting split from
observed wall time, the independent-oracle rule, per-request isolation, the
JSONL benchmark contract, the interpreter pin, the non-monotone ceiling caveat
with drop-bank and quantize-bank experiments kept separate, and labelled source
review.

## Impact
Docs only. Default features, the greedy loop, API/model behavior, CUDA and
Qwen/Inkling paths are untouched; the future feature stays disabled by default.
The pinned SmolLM2 checkpoint is an environment input, never presumed present:
if `RUSTILIO_SMOLLM2_DIR` is absent the gate is `NOT_RUN` with that blocker, and
no download or weight copy occurs.

A candidate input to `local-inference-2026` (P1.2, P3.1b/P3.2b, P4.1) and to
the P6.2b speculative verifier-only differential in `product-release`
(`sprints/02-expansion-qualification.md`; `local-inference-2026/tasks.md`
item 13.4). It ratifies no P phase and neither restates nor supersedes the
product-measurement or product-efficiency contracts. No throughput, quality or
product claim is made; acceptance is not quality.
