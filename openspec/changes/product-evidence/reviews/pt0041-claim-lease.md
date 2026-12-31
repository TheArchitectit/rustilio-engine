# PT-0041 independent review: claim leases and the lead override

Reviewer session: `ses_d3392cbd1ffeOVcZ1L9blCDbcD` (independent; did not
write the implementation). The accepted commit is the submitted tip recorded
in the claim ledger.

## Scope reviewed

- `STALE_HOURS` is 24, and the release handler bypasses the holder/age check
  only when the event carries `override`. The state guard, reason guard and
  active-session guard are unchanged.
- `slice_partitions.py` and `collaboration.py` expose `release --override`
  only on `release` and write `override: true` into the event. `block
  --override` is rejected by argparse.
- The protocol suite covers fresh-claim refusal by another agent, override
  recording (event `override`, `reason`, `agent`) and a 25-hour stale release.
- The active delegated-session guard still refuses release with and without
  the override.
- The PT-0016 ledger event records `override: true`, the reason and agent
  `integration-62`; PT-0016 is `proposed` with no holder, and the append-only
  ledger was not rewritten.

## Verification at the submitted tip

- `python3 -B -m pytest -p no:cacheprovider -q
  tests/test_collaborative_slices_protocol.py tests/test_slices_tracker.py
  tests/test_gate_wiring.py`: 45 passed, 121 subtests.
- The protocol suite alone: 25 passed.
- Full suite: 382 passed, 1 failed, 1 error; the two failures reproduce at
  the base and are pre-existing.
- `openspec validate --all --strict`: 64 passed, 0 failed;
  `check-openspec-sync`: OK; checksums verify.
- Docs consistently say 24 hours; no live 48-hour claim rule remains.
- No device, speed, fit or quality claim; no host, account, personal path,
  serial, private address or secret.

REVIEW PASS — fit to land at the submitted tip.
