# Addendum: PR #4 design.md layout claims adjudication

Date: 2026-12-26. Package: external-pr4-integration. Affects: `openspec/changes/product-efficiency/design.md` (the "Row gathers and expert banks" paragraph).

## Issue

The PR's design.md correction replaces the false clause *"yet a model holds many such per-layer tables"* with a parenthetical that asserts three internals of the Qwen4 per-layer table: the tensor name `per_layer_token_embd.weight`, the metadata binding `qwen4exp.ple.layers = [1]`, and "16 prime-sized n-gram hash heads packed into one 14,080,315,392 B Q5_0 table".

The independent audit (dimension `design-claims`, confirmed by two adversarial verifiers) found:

- **Owned and verified** (inspected — `docs/review-2026/README.md:11`, `docs/review-2026/local-models.md:102`, `docs/review-2026/engine-comparison.md:125`, README.md arithmetic): the tensor name, the `[128, 160003584]` shape, type 6 `Q5_0`, 88 B per row, 14,080,315,392 B ≈ 13.11 GiB, the ~2.925 GiB spine, the ~16.04 GiB sum, and the one-table fact (one tensor; the pre-PR "many such per-layer tables" clause was false). The corrected fit conclusion (a 16 GiB envelope cannot hold the model) is sound.
- **Unverified, zero owned evidence**: `qwen4exp.ple.layers = [1]` and "16 prime-sized n-gram hash heads". Neither string appears in any owned doc or artifact; both trace only to the contributor's issue #3 self-reported header inspection. "Prime-sized" is also arithmetically unconfirmed against the owned totals: 160,003,584 / 16 = 10,000,224, which is composite (even), so "prime-sized" does not follow from anything we own.

## Ruling (evidence rule: claims are labelled inspected, measured, inferred or unverified, with the command or path that produced them)

Keep every verified number and the corrected one-table conclusion. Carry the two internals only as an explicitly unverified note with their provenance (PR/issue #3 self-report, not re-derived; no owned metadata dump exists in this repo). Do not assert them as fact and do not rely on them for any placement decision. The word "prime-sized" is not asserted at all: the arithmetic does not support it.

This is a labelling fix, not a content removal: the contributor's observation is preserved as a lead for a future owned `inspect-gguf` capture (`unverified` until then).

## Exact replacement text (claims-fix commit)

The merged paragraph's tail — `…and the Qwen4 per-layer table (`per_layer_token_embd.weight`, `qwen4exp.ple.layers = [1]`, 16 prime-sized n-gram hash heads packed into one 14,080,315,392 B Q5_0 table at about 13.11 GiB) combines with the ~2.925 GiB spine to ~16.04 GiB before experts, KV, or workspace, so per-model fit exceeds the 16 GiB envelope; promotion of any whole table is not a legal default.` — is replaced by:

> …and the Qwen4 per-layer table (`per_layer_token_embd.weight`, one 14,080,315,392 B Q5_0 table at about 13.11 GiB) combines with the ~2.925 GiB spine to ~16.04 GiB before experts, KV, or workspace, so per-model fit exceeds the 16 GiB envelope; promotion of any whole table is not a legal default. Unverified (the contributor's issue #3 header self-report only; no owned metadata dump exists in this repo): a `qwen4exp.ple.layers = [1]` binding and 16 n-gram hash heads packed into that one table — recorded as a lead for a future owned `inspect-gguf` capture, not relied on here. See `openspec/changes/external-pr4-integration/addendum-pr4-design-claims.md`.
