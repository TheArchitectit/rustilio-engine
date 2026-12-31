# PT-0041 evidence: claim leases and the lead override

Recorded 2026-12-31. This record supports requirement `product-evidence-22`.

## Policy

A partition claim is a 24-hour lease, not ownership. Another session may
release a claim after 24 hours without activity. The lead may release another
holder's claim before that threshold only with `release --override --reason`;
the ledger records the override, the reason and the releasing agent. Active
delegated work sessions still block release, and no claim or override
authorizes device, model or driver work.

## Measured checks

At `061823bf9298fdd417666ad9dc824b1fe0f2abdf`,
`python3 -B -m pytest -p no:cacheprovider -q tests/test_collaborative_slices_protocol.py tests/test_slices_tracker.py tests/test_gate_wiring.py`
passes 45 tests with 121 subtests. The protocol suite alone passes 25 tests,
including:

- a fresh claim cannot be released by another agent;
- a lead override releases a fresh claim and records `override: true`, the
  reason and the agent;
- a claim whose last activity is 25 hours old is releasable by another agent
  without an override.

The same policy is applied to the AIGGP framework source, where these tools
originated: upstream PR
[TheArchitectit/AIGGP-Agentic-Framework#82](https://github.com/TheArchitectit/AIGGP-Agentic-Framework/pull/82)
carries the matching change and its protocol/setup suites pass 45 tests with
2 subtests.

## The PT-0016 override

PT-0016 was held by `claude-lead` with no activity since 2026-12-30T20:29:51Z
and no active delegated session. It was released with:

```
python3 -B scripts/collaboration.py release PT-0016 --agent integration-62 \
  --override --reason "No claude session activity in the last 24 hours; lead override to clear the abandoned claim"
```

The ledger records the override and the reason, and PT-0016 is `proposed`
again. This is a claim-state correction only: it does not authorize the P5.2
device work or any other hardware action.
