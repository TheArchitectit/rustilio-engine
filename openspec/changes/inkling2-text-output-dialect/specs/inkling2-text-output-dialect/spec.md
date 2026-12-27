
<!-- validator-conformance-corrections (2026-12-27): `## Closure` section dissolved; each row moved byte-for-byte into a `#### Closure` table under the requirement it names, per D1. -->
## ADDED Requirements

### Requirement: Token-aware text and reasoning
<!-- id: inkling2-text-output-dialect-01 -->

The engine SHALL produce typed visible-text and reasoning deltas from a per-reply Inkling token stream. Only recognized genuine special IDs SHALL act as protocol markers in supported phases. Ordinary text that spells a marker SHALL stay in its current lane.

#### Scenario: Framed and unframed output

- **WHEN** a tested no-tools stream contains explicit thinking, visible text, plain prefilled continuation, unframed header fallback, or a quoted end marker
- **THEN** the ordered per-token deltas SHALL match the independently replayed raw Strata token-aware dialect on that input.

#### Scenario: Literal marker and split Unicode

- **WHEN** ordinary tokens form marker spellings or split a UTF-8 character across several token IDs
- **THEN** marker spellings SHALL remain literal and complete Unicode SHALL be emitted without a split character or channel change.

#### Scenario: Deferred surrogate prefixes

- **WHEN** either tested split two-byte surrogate prefix is followed by text, caller finish, or a true stop, including during end lookahead
- **THEN** deltas SHALL match the checked incremental decoder's deferral and the server's no-flush close behavior.

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| inkling2-text-output-dialect-01 | PARTIAL | `src/inkling2_text_output.rs` | NOT_RUN - the real-range integration test is `#[ignore]` and needs external provider artifacts; it carries no // spec: marker, so no test is bound; independent review of the exact candidate and the clean-tree check/hash record are open (tasks 3-4); cargo validation measured green 2026-12-27 (59 passed / 0 failed); the gap is the unbound test, not the build |


### Requirement: Stop and failure boundaries
<!-- id: inkling2-text-output-dialect-02 -->

The engine SHALL distinguish a real model stop token from ordinary data spelling the same marker. Finishing SHALL close only the single reply parser. The text-only adapter SHALL not buffer or emit a structured invocation payload.

#### Scenario: Real stop or caller finish

- **WHEN** either pinned end token arrives, or the caller explicitly finishes an open stream
- **THEN** the parser SHALL close, never emit the stop marker, and reject subsequent input. A repeated finish SHALL emit no further events.

#### Scenario: Unsupported or malformed token

- **WHEN** a genuine JSON/text/XML tool invocation control arrives or end lookahead exceeds 64 KiB
- **THEN** the parser SHALL report a terminal failure without releasing buffered payload or whitespace. An invalid vocabulary ID SHALL be rejected before changing parser state.

#### Scenario: UTF-8 pending before a genuine marker

- **WHEN** an incomplete ordinary character is followed by a genuine nonterminal marker eligible in the current phase
- **THEN** its replacement SHALL remain in the previous lane and SHALL NOT hide the control ID. This is a RUSTILIO invariant separate from upstream parity.

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| inkling2-text-output-dialect-02 | PARTIAL | `src/inkling2_text_output.rs` | NOT_RUN - the real-range integration test is `#[ignore]` and needs external provider artifacts; it carries no // spec: marker, so no test is bound; the stop/failure invariants are asserted only in the ignored real-range tests; cargo validation measured green 2026-12-27 (59 passed / 0 failed); the gap is the unbound test, not the build |

