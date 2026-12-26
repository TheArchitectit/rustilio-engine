# Addendum: over-width multi-arg assert debt (found during PR #4 landing prep)

Date: 2026-12-26. Package: external-pr4-integration. Affects: `src/local_chat_api.rs`, `src/verified_pack.rs` (both in the AUD-03 verified-read chain the re-lay restores).

## Issue

While measuring the re-lay's line budget against the 1150 hard override for `src/local_chat_api.rs`, a static width audit found a class of `cargo fmt --check` violations the PR's rustfmt pass only partially covered: single-line multi-argument `assert_eq!` calls whose argument list exceeds rustfmt's `fn_call_width` (60). The PR split one such line (its local_chat_api hunk 6) and its own rustfmt-verified tree contains **zero** remaining instances (`git grep` over `ea5d23db`: 15 args==60 survivors kept single-line, 0 args>60), which fixes the rule empirically: multi-arg macro calls break when args width > 60, stay single-line at ==60; single-arg macros (`assert!`) only break at `max_width`.

At HEAD the class has five instances — one at merge-base (the PR's hunk-6 site) and four introduced by the AUD-03 wave, which landed while rustfmt was unavailable (not installed on the paused 1.100.1 toolchain; builds paused for the page-cache investigation):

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

113 lines exceed 100 columns across the tree, overwhelmingly string literals and one 961-column `USAGE` constant (`src/main.rs:12`) — rustfmt cannot break string literals, and the PR author's rustfmt pass left every one of them; they are tolerated form, not debt from this wave. The two code-shaped ones in `src/local_chat_api.rs` (424, 780) predate the AUD-03 wave and sit inside `matches!`/`json!` macro bodies rustfmt does not reformat.
