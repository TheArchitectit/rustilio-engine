# Proposal: external-pr4-integration

## Why

PR #4 (`work/main-gate-fixes-and-q5-0`, head `ea5d23dbb8a6df9e5ef4e4ad59b1d541fe1c494f`, author wizzense) carries three genuinely good contributions — the GGUF `Kind::Q5_0` row-geometry support, a byte-exact Q5_0 row-geometry/decode test, and a real arithmetic correction to `product-efficiency/design.md` — beside five superseded hunks and two unverified layout claims. The owner's ruling: merge the PR so the creator's commit becomes an ancestor of `main` (proper credit), then re-lay our stronger verified-read chain on top, pull in the good content and fix the rest through OpenSpec process. No issue is carried unaddressed.

## What Changes

- Merge `ea5d23dbb8a6df9e5ef4e4ad59b1d541fe1c494f` into `main` with a real merge commit whose second parent is that exact SHA (GitHub indirect-merge marks the PR Merged; the contributor's commit is credited as an ancestor). Conflicted paths `src/cuda_soname.rs` and `src/local_chat_api.rs` resolve to the PR side at the merge commit; the other six paths take git's clean auto-merge.
- Re-lay on top: restore `src/cuda_soname.rs` and the `src/local_chat_api.rs` Stamp + `VerifiedPack` verified-read chain from pre-merge `main` (AUD-03/AUD-12), keeping the PR's two verbatim formatting hunks in `src/local_chat_api.rs` (json_rejects split, temp_dir/format! collapse) and re-shaping the third site (the control-marker assert) per `addendum-fmt-debt-multiarg-asserts.md`.
- Keep the good: `src/gguf.rs` `Kind::Q5_0` (tag 6, `from_tag`, dtype/geometry), `tests/gguf.rs` `q5_0_row_geometry_and_decode_matches_reference` (verified byte-exact against candle-core 0.11.1), the `product-efficiency/design.md` numeric correction (13.11 GiB table + 2.925 GiB spine = 16.04 GiB; fixes the false "a model holds many such per-layer tables" clause), and the valid rustfmt hunks in `src/inkling2_tokenizer.rs`, `src/nvrtc_compat/discovery.rs` and `src/nvrtc_compat/mod.rs`.
- Fix the rest: the two unverified layout claims the PR adds to `product-efficiency/design.md` (`qwen4exp.ple.layers = [1]` and "16 prime-sized n-gram hash heads") are labelled unverified with their provenance (issue #3 self-report; not in owned docs) and are not relied on — see `addendum-pr4-design-claims.md`. The superseded hunks (dev/ino tuple check, 20 ms ctime-tick sleep, the pre-AUD-12 `cuda_soname.rs` clippy reshape) do not survive the re-lay. SHA-PROVENANCE for product-efficiency is regenerated.

## Audit basis

A six-dimension adversarial audit of the PR ran 2026-12-26 (42 agents; dimensions: design-claims, q5-test-math, gguf-integration, supply-chain, supersede-map, merge-mechanics). Verdicts recorded in `traceability.md`. No cargo run (builds paused, page-cache investigation); every code verdict is inspected arithmetic against candle-core 0.11.1 sources in `Cargo.lock`, not measured execution.

## Impact

- Affected specs: `product-efficiency/design.md` (claims labels), `cuda-driver-selection` (`drv-sel-07` marker path unchanged — the re-lay restores the marked file).
- The PR's Q5_0 work does not change any requirement's behavior claims; it adds a quant kind and a test.
- Final size counts must stay inside `.guardrails/scope.json` caps (`src/local_chat_api.rs` lands at exactly 1150 = its hard override; `tests/gguf.rs` has 3 lines spare — see the hardening follow-up).
