## ADDED Requirements

### Requirement: One terminal outcome per request
<!-- id: product-loopback-01 -->

Each admitted request SHALL follow one recorded state path from validation through completion and SHALL produce exactly one terminal outcome: stopped, failed, cancelled or disconnected.
#### Scenario: A normal request ends exactly once
- **WHEN** a request finishes by EOS, stop string, token limit or context limit
- **THEN** it reports the matching stop reason once, with no later success, error or usage event for the same request
#### Scenario: Failure or cancellation ends the request once
- **WHEN** inference fails, the client cancels, or the peer disconnects during any phase
- **THEN** the request records that single terminal outcome, discards its session state and never emits a success finish afterward

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-loopback-01 | RECORD | `openspec/changes/product-loopback/design.md` | NOT_RUN - docs-only proposed contract: no implementation, path, cell or measured result exists and no review record adjudicates this requirement. |

### Requirement: Isolated per-session state
<!-- id: product-loopback-02 -->

The prepared model SHALL remain immutable and shared, while each session SHALL own only its request-scoped KV, SSM, activation and decoding state, which SHALL be unreachable by another session and released on every terminal path.
#### Scenario: Overlapping sessions on two graphs stay independent
- **WHEN** two sessions interleave A, B, A on the primary graph, and the second graph repeats the pattern
- **THEN** every response matches its own independent oracle and no output, cache or stop reason crosses sessions
#### Scenario: A failed or cancelled session leaves no residue
- **WHEN** a session fails, cancels or is dropped by a slow reader, and a later request reuses the runtime
- **THEN** the later request matches a fresh oracle run, and no state from the ended session is read or retained

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-loopback-02 | RECORD | `openspec/changes/product-loopback/design.md` | NOT_RUN - docs-only proposed contract: no implementation, path, cell or measured result exists and no review record adjudicates this requirement. |

### Requirement: Bounded admission and backpressure
<!-- id: product-loopback-03 -->

Admission SHALL use the declared resource contract to accept, queue or reject a request before allocation; queue length, in-flight sessions, per-stream buffers and per-tier bytes SHALL be bounded, and overload SHALL return a documented retryable class.
#### Scenario: A request inside declared bounds is served
- **WHEN** a request fits the declared context, token and memory budget and capacity is available
- **THEN** it is admitted and served under its pack contract, and a slow reader cannot grow its buffer without bound
#### Scenario: Overload or a beyond-memory pack is rejected before allocation
- **WHEN** the queue is full, the declared budget is exceeded, or a Flash-Next (~94 GB) or DeepSeek (116.84 GB) pack is requested on an insufficient tier
- **THEN** the request is rejected with the documented retryable or unsupported class before any allocation, the server stays live and the next valid request succeeds

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-loopback-03 | RECORD | `openspec/changes/product-loopback/design.md` | NOT_RUN - docs-only proposed contract: no implementation, path, cell or measured result exists and no review record adjudicates this requirement. |
