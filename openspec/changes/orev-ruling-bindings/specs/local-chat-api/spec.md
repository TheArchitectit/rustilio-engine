
<!-- validator-conformance-corrections (2026-12-27): `## Closure` section dissolved; each row moved byte-for-byte into a `#### Closure` table under the requirement it names, per D1. -->
## MODIFIED Requirements

### Requirement: Token budget precedence is rejection, not override
The adapter SHALL accept `max_completion_tokens`, `max_tokens`, or both only when both spellings carry the same value in the supported 1 to 96 range. A pair whose values disagree SHALL be rejected before inference; neither spelling may silently override the other.
<!-- id: chat-api-02 -->

Dated correction 2026-12-29: the ceiling was 32 when written; `ec04189` raised the shared `MAX_NEW` to 96 and the range above follows the source. See `docs/review-2026/corrections-2026-12-29.md`.
Correction, 2026-12-29: the `1 to 96` ceiling stated above is superseded by the remaining-context bound in `qwen36-local-chat-api-05`. The adapter now accepts any positive budget that fits the remaining served context and refuses only what cannot fit; the 96 figure records the earlier fixed-ceiling rule and is no longer the enforcement. See `docs/review-2026/corrections-2026-12-29.md`.

#### Scenario: Conflicting budgets are refused
- **WHEN** a request supplies `max_completion_tokens` and `max_tokens` with different values
- **THEN** the adapter returns a client error and performs no model work, substituting neither value

#### Scenario: One budget or two equal budgets are accepted
- **WHEN** a request supplies one valid budget from 1 to 96, or both spellings with the same value
- **THEN** the completion uses that budget

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| chat-api-02 | DONE | `src/local_chat_api.rs` | `tests/local_chat_api.rs` |

