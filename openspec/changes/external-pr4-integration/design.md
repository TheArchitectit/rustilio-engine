# Design: PR #4 integration mechanics

## Credit-preserving merge

The merge commit M has first parent the pre-merge `main` tip and second parent `ea5d23dbb8a6df9e5ef4e4ad59b1d541fe1c494f` verbatim. No squash, no rebase, no cherry-pick: GitHub's indirect-merge detection marks PR #4 Merged when that exact SHA becomes reachable from `main`, and the contributor's commit becomes a credited ancestor. Neither M nor the re-lay carries `Closes`/`Fixes` keywords (keyword linking could record a plain close instead of the indirect merge). The head branch is kept until the state flips.

Conflict handling is per-path (`git checkout --theirs -- src/cuda_soname.rs src/local_chat_api.rs` at the merge), never `-X theirs`: that option resolves conflicted *hunks* per-hunk inside the two conflicted files, so cleanly-merged regions inside them keep main's content — a hybrid of the PR's one-arg `driver_soname_alias` call sites and main's two-arg non-allocating helper that is neither tree and need not compile — and the conflicted paths would no longer be byte-identical to the PR head for credit inspection. The non-conflicted paths are untouched by either option: `src/nvrtc_compat/discovery.rs` and `src/nvrtc_compat/mod.rs` auto-merge cleanly and keep `pub(crate) fn discover` (called at `src/driver/preflight.rs:51`) and the GAP-DRV-07 select at both M and HEAD. The other six paths are byte-identical to base on main or touch no main-changed region, so git's auto-merge is the PR content (the credit path).

## Re-lay

R restores `src/cuda_soname.rs` (AUD-12: bounded stack alias, two-arg helper, test-module wiring) and the `src/local_chat_api.rs` verified-read chain (AUD-03: Stamp `(dev,ino,len,mtime,ctime,ctime_nsec)`, retained-fd `VerifiedPack::reopen`, `DigestTable` re-hash, `Index::parse_prefix`, fail-closed tests) from pre-merge `main`, then applies the PR's still-applies formatting hunks and the fmt-debt fix below. The PR's dev/ino tuple check and 20 ms ctime-tick sleep die: the Stamp + `VerifiedPack` chain is the stronger binding and the sleep is the rejected fix for the coarse-timestamp residual. `src/verified_pack.rs` takes the same fmt-debt treatment (it is the same chain's test home).

The proof ledger is rebuilt inside the same diff (5.11): the kept rustfmt hunks change the bound source hashes of `src/nvrtc_compat/mod.rs` and `src/nvrtc_compat/discovery.rs` (`nvrtc-sel-01/-02/-04`). A separate ledger commit is not used; it would spend an extra cadence slot.

## Claims fix

See `addendum-pr4-design-claims.md`. The verified numbers stay; the two unverified internals carry an explicit `unverified` label with issue #3 provenance; "prime-sized" is not asserted (160,003,584 / 16 = 10,000,224 is composite).

## Size caps and the fmt-debt ruling

Measured against the restored 1149-line `src/local_chat_api.rs` (cap 1150): the PR's three fmt hunks net **+2** (json_rejects reshape 0, temp_dir collapse −2, control-marker assert vertical split +4), so the audit's "lands at exactly 1150" arithmetic does not hold — all three verbatim land at 1151 and would block on the size gate. The measured ruling (`addendum-fmt-debt-multiarg-asserts.md`): keep hunks 3 and 4 verbatim; the hunk-6 site and two AUD-03-wave sites of the same defect class (over-width multi-arg `assert_eq!`) use the binding-extract fixpoint (+1 each) instead of the vertical form, and the two `src/verified_pack.rs` sites of the class take rustfmt's canonical vertical split (that file has headroom). The file lands at **exactly 1150/1150**; `src/verified_pack.rs` at 360/500.

Other caps: `tests/gguf.rs` lands at 2497/2500 (3 spare — why the fixture hardening is a follow-up), `src/gguf.rs` at 495/500, `src/nvrtc_compat/mod.rs` at 493/500. Nothing else is folded into files at caps.

## Publishing

M is an expected-red intermediate (clippy `dead_code` on the orphaned `verified_pack` binding; `drv-sel-07` marker briefly absent). It is never the tip of a push: M, R and the claims-fix commit land as one atomic push of the final tree, so `gates.yml` runs once, on the final state. Push targets the GitHub URL with the gh askpass credential helper (the worktree's `origin` is a local audit mirror); compare-and-swap, fast-forward only.
