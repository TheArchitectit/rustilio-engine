VERDICT: ACCEPT

Findings

none outstanding. The first submission was rejected on five findings; all
were resolved at `6f8ac96` by dated entries, and the re-review at that head
returned ACCEPT:

- Dimension correction stated as uncorrected while the tree carries it -
  resolved: p12b/00-summary.md keeps the old sentence and adds a 2026-12-29
  entry naming `6ad2c53`, the two files it flips and the non-square test;
  p12/00-summary.md adds a Resolved entry naming the same commit.
- "Not yet measured" for the measured comparison - resolved: tasks.md 1.2b.2,
  design.md and wc03/commands.md carry dated superseding entries with the
  measured FAIL at `488a516`.
- T-20 denominator - resolved: stated as 57 teacher-forced positions, which is
  consistent with 58 compared positions (last prompt plus 57 forced).
- Commit count and compare_logits line range - corrected: 50 commits at
  `9ce90b6`, records pass `3ed245f`, lines 121 to 171.
- No captured run log - added after the review by the lead: `01-oracle-run.txt`
  is the comparison at `a89b452`, whose runtime sources this head carries;
  `02-gates.txt` is the battery at `2d61f43`.

Re-checked clean: the comparison contract equals the pre-registration
(WC03_TOLERANCE 1e-3/1e-3 in `src/oracle/contract.rs`, pass rule and tie rule
as declared); the oracle and comparison tests are `#[ignore]` and refuse
without the artifact named; the pin file holds ids and digests, never logits;
data hygiene clean; no task box ticked; the FAIL, LC-4096 NOT_RUN and
product-core-08 open are stated honestly. Behaviour-neutral lint and ASCII
fixes at `8d7f1f1` and `6f8ac96`; the proof ledger was rebuilt at the
submission head with no hash drift.

Ledger note

Independent review of PT-0002 (SL-0006, tasks 1.2b.1-1.2b.3, product-core) at
`6f8ac96` returns ACCEPT after a rejection round that was resolved by dated
entries, not rewrites: the P1.2a projection dimension correction is attributed
to `6ad2c53` with its non-square test in both the p12b and p12 records; the
three places that still said the runtime-against-oracle comparison was "not
yet measured" now carry the measured FAIL at `488a516` (36 of 36 compared
positions outside the declared 1e-3 pair, largest logit agreeing everywhere);
the T-20 denominator is stated as 57 teacher-forced positions; the commit
count and the compare_logits line range match the tree. The contract equals
the pre-registration, the oracle and comparison tests stay gated behind the
named artifact, no data path enters the tree, no task row is ticked, and the
open requirement product-core-08 is stated as open. The lead added the
captured comparison run (`01-oracle-run.txt`, at `a89b452`) and the battery
at `2d61f43` (`02-gates.txt`) before the phase closed.
