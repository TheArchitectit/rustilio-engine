# Proposal: lossless block verification on the pinned CPU model

## Why

Dense decode reads the packed weights for every token. Speculative decoding is
the only single-request lever that amortizes that pass: the verifier accepts a
prefix of drafted tokens and emits one verifier token per round, so effective
bytes/token fall by the expected accepted length `E[N]`.

The engine has no multi-token verification path and no state rollback. The
runtime exposes single-token `decode`, the SmolLM2 session appends KV per call,
and there is no way to discard a rejected suffix. This change adds that seam on
the smallest pinned dense model first.

## What changes

- Add an ignored, feature-gated `smollm2` research test/example that verifies a
  block of up to L tokens in one forward pass, compares the drafted prefix with
  the verifier argmax, commits only accepted tokens, and restores KV to the
  accepted prefix.
- Use a zero-weight prompt-lookup drafter (suffix match over prompt plus
  generated history) so the experiment needs no second model.
- Emit exact greedy output: same token IDs, decoded text and stop reason as the
  existing single-token path and the independent oracle.
- Report accepted-length distribution, `E[N]`, verifier forward calls and
  parameter bytes per emitted token. Timing is separate and descriptive.

## What does not change

- Default features, the shared greedy loop, API/model behavior, Cargo tests
  outside the ignored research gate, CUDA, Qwen/Inkling paths, tolerances or
  the held GGUF evidence.
- No sampler is added; this is greedy only. Approximate emission is out of
  scope.

## Acceptance

- Exact IDs/text/stop on fixed prompts, including a no-match prompt where every
  draft is rejected and a copy-heavy prompt where most are accepted.
- Rejected suffixes leave KV and session position exactly as before; retry
  matches an uninterrupted run.
- The gate prints observed `E[N]` and bytes per accepted token. A flat or
  negative result is recorded, not tuned away.
