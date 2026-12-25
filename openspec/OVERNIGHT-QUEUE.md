# Overnight OpenSpec queue — retired

This file is a retired historical record, not a live queue. It was drafted and
committed on 2026-12-24, but it was never armed: the scheduler was never enabled,
no run log exists under the queue's log directory, no `work/openspec-overnight`
branch exists in this checkout, and none of the output paths the queue named
exist at this head. The `openspec/proposals/tree-inventory/` files,
`scripts/check-openspec-branch.sh`, `scripts/nvdriver/` and
`ops/ci/nvdriver-lane/evidence-template.md` are all absent. Items 1–10 are not
done.

It is retired in place rather than deleted so the earlier plan is preserved and
the link in `openspec/INDEX.md` still resolves. As a historical record it asserts
no current state: no gate target, no package count and no branch. Gate results are
produced by the gate run at the head it executes, never hardcoded. Treating the
queue as active would need a fresh owner decision and a rewrite against the tree
at that time.
