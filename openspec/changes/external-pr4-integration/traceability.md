# Traceability: audit finding → resolution

Audit run: 2026-12-26, six dimensions over PR #4 (`ea5d23dbb8a6df9e5ef4e4ad59b1d541fe1c494f`), 42 agents with adversarial verification. Base for the diff analysis: merge-base `67ed423f2c26b777378d154ad8b7bb226262e85a` (the PR's `base.sha` field is stale).

| Finding | Dimension | Verdict | Resolution |
| --- | --- | --- | --- |
| `Kind::Q5_0` = 6, `from_tag` placement, dtype/geometry derives 32/22 from candle-core 0.11.1 | gguf-integration | CONFIRMED correct | Kept as-is (PR content lands via merge) |
| `q5_0_row_geometry_and_decode_matches_reference` byte-exact vs candle-core 0.11.1 `BlockQ5_0::to_float` | q5-test-math | CONFIRMED | Kept as-is |
| Row-1 read not discriminating (8 identical blocks) | q5-test-math | CONFIRMED LOW | Follow-up row (size cap + builds paused) |
| `d = 1.0` multiplicative identity (scale path untested) | q5-test-math | CONFIRMED LOW | Follow-up row (same) |
| design.md line-21 arithmetic: 13.11 GiB + 2.925 GiB = 16.04 GiB; one-table fact fixes the false "many per-layer tables" clause | design-claims, supply-chain | CONFIRMED | Kept as-is |
| `qwen4exp.ple.layers = [1]` and "16 prime-sized n-gram hash heads" have zero owned evidence | design-claims | CONFIRMED (unverified claims) | Relabelled per `addendum-pr4-design-claims.md` |
| cuda_soname.rs hunks 1/2 (nested-if-let clippy reshape) | gguf-integration, supersede-map | SUPERSEDED (9423c4b AUD-12 rewrite) | Dropped at re-lay |
| local_chat_api.rs hunks 1/2/5 (dev/ino tuple, 20 ms sleep) | supersede-map | SUPERSEDED (Stamp + VerifiedPack chain) | Dropped at re-lay (the sleep is the rejected fix) |
| local_chat_api.rs hunks 3/4/6 (fmt-only) | supersede-map | STILL-APPLIES in intent | Hunks 3/4 kept verbatim; hunk 6's site re-shaped (binding-extract) — verbatim three-hunk set measures 1151 > 1150 cap. See `addendum-fmt-debt-multiarg-asserts.md` |
| Over-width multi-arg `assert_eq!` class (5 sites: 1 merge-base + 4 AUD-03 wave) | landing-prep static width audit (2026-12-26) | CONFIRMED (new finding) | All 5 fixed in the re-lay: binding-extract in `local_chat_api.rs` (1150/1150), vertical split in `verified_pack.rs` (360/500) |
| inkling2_tokenizer.rs / discovery.rs / mod.rs fmt hunks | supersede-map | STILL-APPLIES | Kept (auto-merge; mod.rs lands 493/500) |
| Conflict set exactly two files; per-path `--theirs`, never `-X theirs` | merge-mechanics | CONFIRMED | Followed |
| Merge commit first parent must be `main` tip; push GitHub URL; atomic push after re-lay | merge-mechanics | CONFIRMED | Followed |
| Indirect-merge marks PR Merged only for the exact head SHA; no `Closes`/`Fixes` keyword | merge-mechanics | CONFIRMED | Followed |
| Proof-ledger sha256 drift from kept rustfmt hunks | merge-mechanics | CONFIRMED | Ledger rebuilt inside the landing diff (5.11) |
| Cadence: cut alpha.9 before the merge so the window stays in budget | merge-mechanics | CONFIRMED | alpha.9 cut at the 6f0f06f audit record, before M |
| Stale adjudication doc line (cuda_soname issues "still live") | gguf-integration | CONFIRMED LOW | Dated correction in the landing diff |
| SHA-PROVENANCE product-efficiency row stale after merge | supply-chain | CONFIRMED | Mechanical regen in the landing diff |
