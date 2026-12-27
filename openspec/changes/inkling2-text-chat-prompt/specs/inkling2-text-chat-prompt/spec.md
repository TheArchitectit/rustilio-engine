
<!-- validator-conformance-corrections (2026-12-27): `## Closure` section dissolved; each row moved byte-for-byte into a `#### Closure` table under the requirement it names, per D1. -->
## ADDED Requirements

### Requirement: Named effort and text-history framing
<!-- id: inkling2-text-chat-prompt-01 -->

The shared Rust engine SHALL construct the pinned Inkling no-tools text prompt using typed system, user, and assistant messages. It SHALL preserve message body bytes except for the sourced omission of nonfinal whitespace-only assistant examples. Assistant history SHALL end the sampling turn.

#### Scenario: Multiturn ordinary history

- **WHEN** the caller supplies leading system text, multiline user content, a completed assistant example, and a follow-up
- **THEN** the rendered bytes and exact IDs SHALL match the independently pinned template, Strata frontend, and tokenizer for that typed input.

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| inkling2-text-chat-prompt-01 | PARTIAL | `src/inkling2_text_chat.rs` | NOT_RUN - the real-range integration test is `#[ignore]` and needs external provider artifacts; it carries no // spec: marker, so no test is bound; the scoped spec is not sealed by independent review and the candidate gate/hash record is open (tasks 1.3, 2.3-2.4); cargo validation measured green 2026-12-27 (59 passed / 0 failed); the gap is the unbound test, not the build |


### Requirement: Named effort and generation boundary
<!-- id: inkling2-text-chat-prompt-02 -->

The prompt SHALL render the pinned named effort levels 0, 0.1, 0.2, 0.7, 0.9, and 0.99, with the default equal to `low`. The effort turn SHALL precede the first retained non-system message, or follow the history when no such message exists.

#### Scenario: No-thinking generation opener

- **WHEN** named effort `None` is selected for the no-tools generation prompt
- **THEN** the finished prompt SHALL end with exactly one model visible-text opener, while other named efforts SHALL use the template end without this appended opener.

#### Scenario: Whitespace and empty histories

- **WHEN** history is empty, all-system, or contains an empty final assistant turn and an earlier whitespace-only assistant turn
- **THEN** the renderer SHALL preserve the pinned effort and frame ordering and the pinned omission rule.

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| inkling2-text-chat-prompt-02 | PARTIAL | `src/inkling2_text_chat.rs` | NOT_RUN - the real-range integration test is `#[ignore]` and needs external provider artifacts; it carries no // spec: marker, so no test is bound; the named-effort values are recorded but the independent review and candidate gate remain open; cargo validation measured green 2026-12-27 (59 passed / 0 failed); the gap is the unbound test, not the build |


### Requirement: Structural controls stay separate from literal content
<!-- id: inkling2-text-chat-prompt-03 -->

The tokenizer-backed prompt API SHALL only emit control IDs for renderer-generated framing. No literal text field, including a complete control spelling or adjacent fragments, SHALL produce a framing or stop ID solely because that text resembles a protocol marker.

#### Scenario: Literal structural spelling inside a message

- **WHEN** the caller supplies a user body containing complete model, end-message, sampling-end or other control spellings
- **THEN** ordinary encoding SHALL preserve their literal bytes and SHALL NOT allow them to add protocol control IDs to that prompt.

#### Scenario: Private-use thinking marker in a message

- **WHEN** any supported role contains the private-use empty-thinking marker that Strata removes during finishing
- **THEN** RUSTILIO SHALL preserve its bytes and ordinary IDs without changing the frame IDs; this is a deliberate API invariant, not a Strata equivalence claim.

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| inkling2-text-chat-prompt-03 | PARTIAL | `src/inkling2_text_chat.rs` | NOT_RUN - the real-range integration test is `#[ignore]` and needs external provider artifacts; it carries no // spec: marker, so no test is bound; the literal-control invariant is asserted only in the ignored real-range test; cargo validation measured green 2026-12-27 (59 passed / 0 failed); the gap is the unbound test, not the build |

