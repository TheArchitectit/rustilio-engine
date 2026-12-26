# Proposal: external-audit-wave3-corrections

## Why

An external audit of `4a0b1b5` (adjudicated in
`docs/review-2026/external-audit-adjudication-2026-12-26.md`) found three
live gate/config defects the in-tree suite never ran: the tree-wide product
plan validator fails on a one-scenario requirement, the critical
`PREVENT-DRV-004` pattern rule cannot compile (its consumer swallows the error
and the rule is silently inert), and the enabled gitleaks gate will fail on
six SHA-256 false positives the day it is installed. Each is small, in-repo,
and red today.

## What changes

- `openspec/changes/product-evidence/specs/gate-integrity/spec.md` gains the
  second scenario the requirement prose already implies — an overlay run
  that is present is supplementary and cannot upgrade a tracked result — so
  `scripts/check-product-plan.py` passes tree-wide again.
- `.guardrails/prevention-rules/pattern-rules.json` rule `PREVENT-DRV-004`
  uses a portable pattern with no inline flags, and `tests/test_prevention.py`
  gains a test that compiles every enabled overlay pattern, so a bad regex
  fails a gate instead of vanishing into a scanner catch block.
- A root `.gitleaks.toml` allowlists 64-hex secret findings only on the four
  oracle scripts that carry public model-file digests.

## What does not change

No requirement is added, removed or restated. No Rust, no checksum-covered
script, no release note, no tag. PR #4 is not merged, commented on or
otherwise touched, and gitleaks is not installed. AUD-03 (verified-fd
retention), AUD-07/AUD-12 (Linux cfg gating) and AUD-10 (MSRV, pins) stay
deferred to their named owners.
