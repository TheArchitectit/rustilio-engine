# Design

## Scope

SmolLM2-135M-Instruct on CPU, pinned revision and oracle. The change targets the
`PreparedModel`/`ModelSession` seam without changing the runtime loop.

## Verifier semantics (greedy)

For a draft block `d[0..L]`:

1. Run one forward over the block and obtain verifier logits at each position.
2. For `i` in order, compare `d[i]` with `argmax(logits[i])` using the existing
   lowest-ID tie-break.
3. On the first mismatch, emit the verifier argmax at `i`, discard all state
   after `i`, and stop.
4. If all match, emit the bonus argmax from the last position.
5. Commit KV only through emitted tokens; a carried bonus token is not yet in
   KV and must be included in the next verifier round consistently.

No drafted token is emitted without verifier agreement.

## State transaction

SmolLM2 appends KV per layer per decode. The test must snapshot the per-layer KV
lengths and recurrent/normalization state before the block, run the block, then
truncate/replace KV to the accepted prefix. A failed read or invalid block
leaves the snapshot and position unchanged. Recurrent models would require a
full state copy; SmolLM2 here is standard attention, but the test must not
assume reversibility it has not checked.

## Drafter

Suffix/prompt lookup over the exact prompt plus generated history, proposing up
to `L` tokens only on a match; otherwise propose nothing and fall back to the
normal single token. Zero weights, deterministic, no state.

## Evidence

- Gate against baseline and the existing independent oracle: exact IDs, text,
  stop.
- Negative controls: forced-wrong draft, all-rejected prompt, EOS inside a
  draft, token cap hit mid-block, context cap.
- Report `E[N]`, accepted-length histogram, verifier forward calls and bytes per
  emitted token; wall time in a separate table with thread count and raw
  samples.

## Non-goals

Sampling exactness, MTP/DFlash drafters, CUDA, Qwen/Glimmer adapters, batching.
Those build on this seam later.
