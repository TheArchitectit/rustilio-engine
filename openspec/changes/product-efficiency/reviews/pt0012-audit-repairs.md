# Independent review — PT-0012 post-land audit repairs

- **Reviewer:** independent session, no writer context.
- **Reviewed revisions:** `75b1ff13c2783fff431af03dce40cc13be5d2e53`, then
  `9178bbc`, then the branch tip named at acceptance.
- **Verdict:** PASS at the final revision, on the scope listed in the next line.
  The gather/policy engine code that landed alongside the split is not in
  this record's scope and is adjudicated in `pt0012-gather-policy.md`.
- **Scope:** the residency split (`src/residency/mod.rs`,
  `src/residency/reader.rs`), `.guardrails/openspec-proof-ledger.json`,
  `openspec/changes/product-efficiency/evidence/pt0012-audit-repairs.md`, and
  the corrections to `evidence/p42a-ram-tier.md`,
  `reviews/pt0011-tier-plan.md` and the residency-policy spec rows.
- **Rounds:** round 1 REJECT at `75b1ff1` (F-A ledger SHAs matched no committed
  object; F-B proven-count claim contradicted the parent; F-C post-split paths
  cited under a pre-split revision; F-D round-1 split unverifiable); round 2
  PASS after `9178bbc`.

## What the reviewer verified

- The ledger binds the committed blobs of both residency files and every other
  bound source hash-matches at the head; the proven count really moves 129 to
  132 and the record names all three rows.
- The split is mechanical: the moved type present once, re-exported, public
  surface unchanged.
- The evidence record's read-ahead and reject-threshold description is
  literally true against the code, and no task row is ticked.
