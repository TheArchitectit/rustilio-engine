
<!-- validator-conformance-corrections (2026-12-27): `## Closure` section dissolved; each row moved byte-for-byte into a `#### Closure` table under the requirement it names, per D1. -->
## MODIFIED Requirements

### Requirement: Token budget precedence is rejection, not override
The adapter SHALL accept `max_completion_tokens`, `max_tokens`, or both only when both spellings carry the same value in the supported 1 to 32 range. A pair whose values disagree SHALL be rejected before inference; neither spelling may silently override the other.
<!-- id: chat-api-02 -->

#### Scenario: Conflicting budgets are refused
- **WHEN** a request supplies `max_completion_tokens` and `max_tokens` with different values
- **THEN** the adapter returns a client error and performs no model work, substituting neither value

#### Scenario: One budget or two equal budgets are accepted
- **WHEN** a request supplies one valid budget from 1 to 32, or both spellings with the same value
- **THEN** the completion uses that budget

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| chat-api-02 | DONE | `src/local_chat_api.rs` | `tests/local_chat_api.rs` |

