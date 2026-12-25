# Design — recover packed dense slice replay

## Decision

Recover the dense replay seam as pure CPU, caller-supplied arithmetic behind no default feature. Reuse first, wire later. The package records what a future P4.1/P4.2 sprint can adopt; it does not add a loader, backend or generator.

## Working reuse order

1. `quant_codecs` block geometry and row decode for `Q2_0`, `Q2_K`, `Q3_K`, `Q4_K`, `IQ2_XS`, `IQ1_S` and `IQ1_M`, with the pinned reference vectors.
2. GGUF geometry acceptance for `Q2_0`: index tag 42, 64 values / 18 bytes, never the NVFP4-shaped 64 / 36 fallback. `Q4_K`, `Q5_K` and `Q6_K` were already accepted tags before this work; `Q2_0` is the new one.
3. A row is decoded only at its exact declared length. Short rows, partial trailing blocks and overlong rows carrying whole extra blocks are all refused before any value is produced; a multiple-of-block-size check alone is not sufficient.
4. `shard_manifest` closed-tiling and digest binding over the same codec constants.
5. `ffn_shard` exact `gate`/`up` and `down` summation order.
6. `dense_text` config, tokenizer and head assertions.
7. `async_ring` ordering and backpressure skeleton.

## Synthetic versus real gates

All committed replay tests are synthetic: fixed blocks, LCG or xorshift payloads, tiny matrices and in-memory chunks; they prove geometry, ordering and arithmetic, not a model. The one real-data gate is artifact-specific and data-gated: it requires an owner-supplied manifest of exact packed ranges, pack length, per-range SHA-256, activation and an external oracle, and otherwise reports `NOT_RUN`. Target metadata in `docs/research/dense-targets.md` is historical; it is not that manifest, and its pack lengths and digests must not be presumed to match an owned variant. No pack, weight, device or timing evidence exists here.

## Tradeoffs and risks

Scalar prototypes are auditable but slow and non-vectorized. Per-bank sharding keeps decoder boundaries whole but constrains uneven splits. FNV-1a 64 catches truncation and accidental edits, not a hostile rewrite; it is named per shard and never substitutes for product identity, which stays with the pinned SHA-256 on the artifact side. `down` changes summation order, so it carries a measured FP64 relative-L2 bound while `gate`/`up` stay bitwise: `5e-6` for `down` and `1e-5` for the full FFN pass in `tests/ffn_row_shard.rs`. Both are historical synthetic-only bounds, not a product tolerance. The ring copies synchronously and has no pinning, threads or wall-clock measurement.

Known recovered lint state: the only recorded Clippy hit is `src/quant_codecs.rs:135` on historical head `46a2fa9`. Seven further sites of the same pattern were identified by static reading of the recovered tree, not by a Clippy run at the pinned snapshot. No waiver is recorded. Treat the replay suite as a source artifact until a future owner fixes or explicitly dispositions those sites.

## Rollback

Delete this package and the proposed capability spec; no runtime flag, dependency or default path changes. A future adoption is reversible per module because each replay surface is caller-owned and independent.
