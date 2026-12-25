## 1. Artifact and scope

- [x] Extract the pinned Strata raw special and decode behavior; pin the exact first-party tokenizer and packed prefix.
- [ ] Confirm all token spellings, types and ordered merges match and record both source identities.

## 2. Implementation and review

- [ ] Route both encode modes and lossless byte decode through one family codec, with no automatic wrapper IDs.
- [ ] Replay the pinned independent Strata implementation across both source paths with real metadata; verify every ID and fail-closed cases, plus unchanged full local tests.
- [ ] Have an independent QA agent review references, expected IDs, test counts and evidence labels before promotion; leave RedEye/central DevGate integration open if unavailable.
- [ ] Commit only this slice and preserve the numerical investigation outside the candidate. Promoting a bundle still requires the separate guarded clean authenticated import and exact-tip gates.

## State note (INK2-DOC-01, 2026-12-25)

The checkbox states above are frozen records; they are not evidence of the tree
state. Inspected at HEAD: the codec (`src/inkling2_tokenizer.rs`), its opt-in
provider test (`tests/inkling2_tokenizer.rs`,
`real_inkling_tokenizer_matches_strata`, ignored without the pinned provider
bytes and oracle), the replay scripts (`scripts/check-inkling2-tokenizer.sh`,
`scripts/inkling2-tokenizer-oracle.py`) and the slice commit
(`4dc94d6a8687b66997fa958204cf8f863efd9fd2`, "Recovery only: record
independently accepted Inkling raw tokenizer") all exist.
That test asserts the figures `docs/inkling2-raw-tokenizer.md` reports: the
200,058-ID vocabulary, 424,413 ordered merge pairs, 1,402 inputs and 167,827 IDs
across both encode modes, and an all-ID byte digest that covers every ID's
bytes. The honest done and not-done split is therefore:

- Present in the tree and recorded as measured in the doc (tasks 2-4): the
  token-table confirmation with both source identities, one family codec for
  both encode modes and lossless byte decode with no automatic wrapper IDs, and
  the independent Strata replay with exact IDs and fail-closed cases.
- Committed but not promoted (task 6, first clause): the slice commit exists; the
  separate guarded clean authenticated import and exact-tip gates are not
  recorded, so promotion stays open.
- Not recorded anywhere in the tree (still open): a promotion-stage independent
  QA review of references, expected IDs, test counts and evidence labels, and
  the task 6 promotion preconditions. The documentation audit in
  `docs/review-2026/audit/inkling-b.md` compared this doc with the test and is
  not the task 5 promotion review.

Do not read the five open boxes as "the raw tokenizer is absent", and do not
read the doc as "the slice is promoted". The doc's numbers remain its measured
record; this pass did not re-run the opt-in replay, so they are unverified here,
and this note changes no checkbox.
