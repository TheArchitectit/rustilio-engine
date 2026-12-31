# PT-0035 evidence: the push-before-checks gate

Recorded 2027-01-01 (CPU path only; no device work). This record supports
requirement `product-evidence-18`.

## What the gate refuses

Measured against a private bare remote and clone (tests/test_check_pushed.py,
five tests, all passing):

| Condition | Result |
| --- | --- |
| a tracked file with local changes | refused, the first change named |
| an untracked file | refused, the file named |
| a branch whose remote exists but that has no upstream set | refused: the commit is on no remote branch |
| a pushed branch with one more local commit | refused by the ahead-of-remote rule, that rule named |
| a clean checkout whose commit is on a remote branch | passes |

The ahead-of-remote rule is covered, not assumed: with that one rule removed
from the gate the fourth test fails; with it restored all five pass.

## Where the gate runs first

- `scripts/check-local.sh` runs it as its first action, before its own usage
  and release dispatch, so no check at all runs on local-only work.
- `scripts/check-before-run.sh` is the command to run by hand before any
  check sequence.
- `.github/workflows/gates.yml` runs it as its first check step.

On this branch the gate ran first and passed on each pushed commit before
the wrapped gates ran.

## Correction to the release note

The `v0.1.0-alpha.66` note says the gate is tested "for its four refusals".
At the tagged commit that overstated the coverage: the ahead-of-remote rule
had no test of its own. The test was added in the commit after the tag. The
note's text is kept exactly as tagged, because a published tag is not
rewritten; this record carries the correction.

## Gate battery at the reviewed tip

24 OK, 7 FAIL, 1 NOT_RUN. The seven failures are the standing baseline
(semantic-scan, secret-scan, charset, manifest-join, proof-gate, spec-index,
completion-audit); the one NOT_RUN is spec-state, which has no published
specs to scan at this revision.
