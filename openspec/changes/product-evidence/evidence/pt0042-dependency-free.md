# PT-0042 evidence: dependency-free claim eligibility

Recorded 2026-12-31. This record supports requirement `product-evidence-23`.

## Policy

`depends_on` remains in the registry as route metadata, but it no longer gates
a claim. `parent_unmet` and `part_unmet` now return explicit `blocked_on`
holds only, and `eligible` no longer checks dependency acceptance or unknown
partition dependencies. The metadata check still reports an unknown
dependency, and an explicit `blocked_on` hold still prevents a claim.

## Measured checks

At the submitted revision:

- `python3 -B scripts/collaboration.py --human next` lists PT-0016, PT-0017,
  PT-0018, PT-0019, PT-0020 and PT-0021. Before the change only PT-0016 was
  offered; the other five were waiting on dependencies.
- `tests/test_collaborative_slices_protocol.py` passes 26 tests, including
  dependent partitions claimed in either order, an unknown dependency that
  does not block a claim but is reported by `check`, and the existing
  explicit-blocker refusal.
- The protocol, tracker and gate-wiring suites pass 46 tests with 122
  subtests.
- `openspec validate --all --strict` passes 64 of 64;
  `check-openspec-sync` is OK.

No device, model or driver work is authorized by a claim or by this change.
