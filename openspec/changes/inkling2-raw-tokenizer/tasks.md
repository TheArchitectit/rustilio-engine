## 1. Artifact and scope

- [x] Extract the pinned Strata raw special and decode behavior; pin the exact first-party tokenizer and packed prefix.
- [ ] Confirm all token spellings, types and ordered merges match and record both source identities.

## 2. Implementation and review

- [ ] Route both encode modes and lossless byte decode through one family codec, with no automatic wrapper IDs.
- [ ] Replay the pinned independent Strata implementation across both source paths with real metadata; verify every ID and fail-closed cases, plus unchanged full local tests.
- [ ] Have an independent QA agent review references, expected IDs, test counts and evidence labels before promotion; leave RedEye/central DevGate integration open if unavailable.
- [ ] Commit only this slice and preserve the numerical investigation outside the candidate. Promoting a bundle still requires the separate guarded clean authenticated import and exact-tip gates.
