# Independent review — PT-0007 bare-metal run ruling and run methods

- **Reviewer:** independent session, no writer context.
- **Reviewed revisions:** `b645412b6d265f2ef5b03f9a73852d39c409aaaa`, then
  `c670996`, then `8615476`.
- **Verdict:** PASS at `86154763c7588fc8627158781a79f824213c9688`.
- **Scope:** owner record 13 of `decisions.md`, `CLAUDE.md`'s sequencing
  section, C3/C4/C12 and Amendment 2 of the safety envelope, the single-GPU
  requirement of both device-qualification specs, `run-methods.md`, owner
  record 14 (live model swap), and the QA note's run 011/012 sections.
- **Rounds:** round 1 REJECT at `b645412` (N-1 the envelope stated both bare
  metal and guest-bound identity clauses; N-2 run-methods cited a Section 11
  preservation that does not exist; N-3 the QA note retroactively rewrote the
  run class); round 2 REJECT (narrow) at `c670996` (R-1 C4/C12 dropped the
  "stock" qualifier that separates the control lane from the alternate-driver
  arm); round 3 PASS at `8615476`.

## What the reviewer verified

- The bare-metal executor is stated once and the guest-bound checklist items
  are satisfiable by it, with the stock qualifier and every cross-adding rule
  intact.
- The run-methods note documents both methods and points its guest entry at
  history and Method B, not at a preservation that does not exist.
- The QA note's arithmetic and the failed primes request are recorded as
  measured and failed, not retried green; no host, user or serial data appears.
