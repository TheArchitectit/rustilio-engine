
<!-- validator-conformance-corrections (2026-12-27): `## Closure` section dissolved; each row moved byte-for-byte into a `#### Closure` table under the requirement it names, per D1. -->
## MODIFIED Requirements

### Requirement: The cadence limit fails closed at the threshold
The gate SHALL read the limit from the tracked `scripts/release-policy.json` key `max_changes`, a positive integer with no default and no command-line override; an absent, malformed, boolean or non-positive value SHALL block the gate instead of falling back silently. It SHALL evaluate every window, not only the first. The limit SHALL block in every mode, including candidate mode: an open window, or a candidate batch, that reaches the limit SHALL be refused, not warned. A window already closed by a validated tag is checked, and any over-limit release there is recorded as a labelled overdue-recovery notice, because a released window cannot be rewritten; that notice never lets a pending over-limit batch pass. It SHALL never rebase, reset, amend or rewrite history.
<!-- id: alpha-rel-03 -->

#### Scenario: limit reached in the open window
- **WHEN** the current count is at or above `max_changes` and no validated tag closes the window, in default or candidate mode
- **THEN** the gate is blocked and names the count, the limit and the missing release

#### Scenario: candidate over the limit is refused
- **WHEN** a candidate release would sit at or above `max_changes`
- **THEN** the gate refuses the candidate, names the count and the limit, and does not downgrade the refusal to a warning

#### Scenario: release below the limit
- **WHEN** at least one validated release exists and the open count is below the limit
- **THEN** the gate passes and reports the remaining budget

#### Scenario: closed window over the limit is recorded, not passed
- **WHEN** a window already closed by a validated tag contains more counted changes than the limit
- **THEN** the gate records a labelled overdue-recovery notice and leaves every commit object unchanged; the notice documents released history and does not let any pending over-limit batch pass

#### Scenario: no command-line override
- **WHEN** the limit is set, missing or malformed in the policy file
- **THEN** the gate uses that value or blocks; no argument changes it

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| alpha-rel-03 | DONE | `scripts/check-release.py` | `tests/test_release.py` |

