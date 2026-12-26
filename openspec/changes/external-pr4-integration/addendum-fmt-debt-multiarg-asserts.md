# Addendum: over-width multi-arg assert debt (found during PR #4 landing prep)

Date: 2026-12-26. Package: external-pr4-integration. Affects: `src/local_chat_api.rs`, `src/verified_pack.rs` (both in the AUD-03 verified-read chain the re-lay restores).

## Issue

While measuring the re-lay's line budget against the 1150 hard override for `src/local_chat_api.rs`, a static width audit found a class of `cargo fmt --check` violations the PR's rustfmt pass only partially covered: single-line multi-argument `assert_eq!` calls whose argument list exceeds rustfmt's `fn_call_width` (60). The PR split one such line (its local_chat_api hunk 6) and its own rustfmt-verified tree contains **zero** remaining instances (`git grep` over `ea5d23db`: 15 args==60 survivors kept single-line, 0 args>60), which fixes the rule empirically for `assert_eq!`: multi-arg calls break when args width > 60, stay single-line at ==60. Single-arg macro calls (`assert!` with one expression) only break at `max_width` and are out of class; the qualified rule is about multi-arg calls of the `assert_eq!` shape this wave fixed. A later static scan (landing audit, 2026-12-26) found the sibling class — multi-arg `assert!(cond, "fmt", …)` calls over 60 args-width — at four sites (`src/nvrtc_compat/pin_policy_tests.rs:48` width 61, `tests/preflight.rs:246` width 65, `tests/preflight.rs:370` width 64, `tests/preflight.rs:483` width 67); those are recorded here and tracked as a follow-up class, not fixed in the re-lay (out of the re-lay's stated scope, and rustfmt is not runnable on the paused toolchain to verify new fixpoints). Coordinates are pre-split: they were measured on the 493-line `tests/preflight.rs` at `6f0f06f` (the landing-audit head `252f036`), where the three cited lines hold exactly the width-65/64/67 asserts. The commit message of `adcb428` misattributed them to `7140fab` (515 lines), where the cited lines hold different text (a 46-width assert, a `let`, a panic arm); that message is immutable, and this sentence is the correction. After the `34cd629` split (432 lines there, 433 after the `3adfad2` header edit) the cited lines no longer resolve to the described asserts, `src/nvrtc_compat/pin_policy_tests.rs:48` is now the vertical form rustfmt produced, and `cargo fmt --check` at HEAD is clean — so the follow-up row must re-derive the class against the formatted tree before fixing anything; the historical coordinates stay here as the class's origin record.

At pre-merge `main` (`7894bef`) the `assert_eq!` class has five instances — one at merge-base (the PR's hunk-6 site) and four introduced by the AUD-03 wave, which landed while rustfmt was unavailable (not installed on the paused 1.100.1 toolchain; builds paused for the page-cache investigation). All five are fixed in the re-lay:

| Site | args width | Origin |
| --- | --- | --- |
| `src/local_chat_api.rs:1146` (control-marker assert) | 61 | merge-base; the PR's hunk 6 splits it |
| `src/local_chat_api.rs:1086` (rewrite keeps inode) | 67 | AUD-03 wave |
| `src/local_chat_api.rs:1122` (swap same size) | 71 | AUD-03 wave |
| `src/verified_pack.rs:268` (seek+read offset) | 62 | AUD-03 wave |
| `src/verified_pack.rs:295` (second cursor) | 61 | AUD-03 wave |

## Ruling (evidence rule; no red gate is waived)

All five are fixed in the re-lay — fixing one of five would be arbitrary. Two formulations, both rustfmt fixpoints (rustfmt reformats; it never rewrites AST, so a `let` + short `assert_eq!` pair is as much a fixpoint as the vertical form):

1. **`src/verified_pack.rs` (headroom to SRC_HARD 500)**: rustfmt's canonical vertical split (the PR's hunk-6 shape), +4 lines each → 360.
2. **`src/local_chat_api.rs` (1149 lines, cap 1150)**: the vertical form cannot land — 1149 − 2 (PR hunk 4 collapse) + 4 = 1151 > 1150, measured, and raising the override would waive a red gate. The three sites use a binding-extract fixpoint instead (`let ino = rewritten.ino(); assert_eq!(ino, original.ino(), …)`, same for `len`, `enc`): +1 line each, assertions byte-identical in semantics and message. With the PR's hunk 3 (net 0) and hunk 4 (net −2) the file lands at **exactly 1150/1150**.

`cargo fmt` itself is `NOT_RUN` in this landing (builds paused; rustfmt not installed on the pinned toolchain); the fixpoint claim is inspected arithmetic against the PR-head empirical boundary, not measured execution. The 5.10 runner image follow-up (fleet Containerfile + toolchain) owns making `cargo fmt --check` runnable again.

## Also measured and left alone

113 lines exceed 100 columns across the tree, overwhelmingly string literals and one 961-column `USAGE` constant (`src/main.rs:12`) — rustfmt cannot break string literals, so they are tolerated form, not debt from this wave. Of those 113 (counted at HEAD), 24 do not exist at PR head `ea5d23db` (which carries 89; they were added on `main` after the `67ed423f` merge-base), and the PR author's rustfmt pass did split the 103-column `pub(crate) fn order_candidates(...)` signature — it left the string-literal long lines, not every long line at HEAD. The two code-shaped ones in `src/local_chat_api.rs` (424, 780) predate the AUD-03 wave and sit inside `matches!`/`json!` macro bodies rustfmt does not reformat.
