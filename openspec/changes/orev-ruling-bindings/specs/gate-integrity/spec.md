
<!-- validator-conformance-corrections (2026-12-27): `## Closure` section dissolved; each row moved byte-for-byte into a `#### Closure` table under the requirement it names, per D1. -->
## MODIFIED Requirements

### Requirement: The definition of done counts tracked gate inputs only
The definition of done SHALL count gate inputs held in the tracked tree. A `.devgate/` overlay run SHALL be an optional local extra: its absence SHALL be recorded `NOT_RUN` in the optional local-extras table, outside the definition-of-done gate inventory, and SHALL be neither a pass nor a blocker to done. An overlay run that is present is local supplementary evidence and SHALL NOT upgrade a tracked `NOT_RUN` or `FAIL`.
<!-- id: gate-int-05 -->

#### Scenario: An overlay run is absent
- **WHEN** the `.devgate/` overlay was not run for a handoff
- **THEN** the tracked gate inputs remain the audited evidence, the optional row stays `NOT_RUN`, and the package can still meet its definition of done

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| gate-int-05 | RECORD | `openspec/SPRINTS.md` | NOT_RUN — prose definition-of-done rule with no executable surface (enforced by the tracked-input rule and the SPRINTS definition of done) |

