## ADDED Requirements

### Requirement: One terminal outcome per request
<!-- id: product-loopback-01 -->

Each admitted request SHALL follow one recorded state path from validation through completion and SHALL produce exactly one terminal outcome: stopped, failed, cancelled or disconnected.
#### Scenario: A normal request ends exactly once
- **WHEN** a request finishes by EOS, stop string, token limit or context limit
- **THEN** it reports the matching stop reason once, with no later success, error or usage event for the same request
#### Scenario: A CUDA Qwen3.8 request omits its output budget
- **WHEN** an admitted request omits both output budget fields
- **THEN** generation ends once at EOS, context exhaustion or the configured output limit, whichever occurs first, with the actual stop reason
- **AND** a stated zero, conflicting or over-limit budget is refused before inference; Qwen3.6 still requires its own explicit budget
#### Scenario: Failure or cancellation ends the request once
- **WHEN** inference fails, the client cancels, or the peer disconnects during any phase
- **THEN** the request records that single terminal outcome, discards its session state and never emits a success finish afterward

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-loopback-01 | RECORD | `src/local_chat_api/lifecycle.rs`, `src/local_chat_api/qwen35.rs` | `tests/request_lifecycle.rs` `every_path_records_exactly_one_terminal_outcome`, `a_stream_records_its_stop_once_and_a_failure_once`, `a_stalled_reader_cannot_grow_the_stream_past_the_cancel` |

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
| product-loopback-02 | RECORD | `src/graph_state/session.rs` | `tests/request_isolation.rs` `the_primary_graph_interleaves_a_b_a_without_crossing_state`, `the_second_graph_interleaves_a_b_a_without_crossing_state`, `a_failed_or_dropped_session_leaves_no_residue`, `a_failed_second_graph_session_leaves_no_residue` |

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
| product-loopback-03 | DONE | `src/local_chat_api/admission.rs`, `src/local_chat_api.rs` (`try_admit`, stream-buffer bound) | `tests/local_chat_api_admission.rs` (accept/queue/reject before allocation; retryable `queue_full` 429; the next request succeeds after overload; Flash-Next and DeepSeek packs refused before allocation; unknown term and over-budget refused naming tier/step/limiting term; every bound finite). The live HTTP 429/400 response path and the guest port forward are NOT_RUN (no Rust battery run here; TK-0100 forward unimplemented). |

### Requirement: Host exposure is explicit, authenticated and bounded
<!-- id: product-loopback-08 -->

The HTTP server SHALL bind loopback by default. Explicit exposure SHALL bind and admit clients only within one declared scope, never inferred from the bind address, interfaces or environment. It SHALL refuse startup without a resolvable scope, bearer credential or `Host` allowlist. It SHALL check scope, credential and `Host` on every exposed request and reject violations before model work with a stable unauthorized or forbidden class.

#### Scenario: Default start stays loopback-only
- **WHEN** the server is started without an explicit exposure request
- **THEN** it binds only the loopback address and behaves exactly as today, with no credential required

#### Scenario: Exposed start demands a credential and an allowlist
- **WHEN** a non-loopback exposure is requested with a scope, a credential and a declared `Host` allowlist
- **THEN** the server serves only that scope, accepts a request only with the valid bearer credential and an allowlisted `Host`, and rejects anything else before any model work with a stable unauthorized or forbidden class

#### Scenario: Each scope admits only its own clients
- **WHEN** the exposure scope is `allowlist`, `lan`, `tailnet` or `any`
- **THEN** `allowlist` admits only the named client addresses or CIDRs, `lan` admits only clients on the host's own local-network addresses, `tailnet` admits only clients on the tailnet interface within its documented address ranges, and `any` admits clients on every interface. Each scope still enforces the credential and `Host` allowlist and rejects out-of-scope clients as forbidden before model work

#### Scenario: An unresolvable scope is refused, never widened
- **WHEN** an exposure names `lan` or `tailnet` and the host has no such address or interface to bind, or the named `allowlist` entries do not parse
- **THEN** the server refuses to start and reports the unresolved scope, and it never substitutes a wider scope or an unauthenticated listener

#### Scenario: Exposure without a credential or allowlist is refused
- **WHEN** a non-loopback exposure is requested with no credential, an empty credential, or no `Host` allowlist
- **THEN** the server refuses to start and reports the missing requirement, and it never falls back to an unauthenticated listener

#### Scenario: The exposure is recorded as evidence
- **WHEN** an exposed-server run is recorded
- **THEN** the record names the scope, the bind address class, the client allowlist, the `Host` allowlist, the credential source (never the credential value), and the client result, and the CPU path is still never a product backend

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| product-loopback-08 | PARTIAL | `src/local_chat_api/exposure.rs`, `src/local_chat_api/exposure_scope.rs`, `src/local_chat_api.rs` (`read_body` authorizes before routing) | `tests/local_chat_api_exposure.rs` (loopback default stays local; an exposed scope needs credential, `Host` allowlist and in-scope client; each scope admits one and denies one client; unresolvable scope refused, never widened; IPv6 CIDR rules admit only their prefix; bad allowlist entry refused; the credential value is never recorded; `unauthorized` 401 and `forbidden` 403 landed in `limits-manifest.v1.json`). PARTIAL: the exposure is proven only by direct `authorize()` unit tests; no production caller builds or binds an exposure other than the hardcoded `Exposure::loopback()` — `exposure::from_env()` and `bind_exposed()` have no caller under `src/`, so an operator cannot select `allowlist`/`lan`/`tailnet`/`any` or trigger the refuse-to-start paths from the binary. Production binding of the exposed scopes is NOT_RUN and is a separate reviewed slice; the single-use guest port forward (TK-0100) is also NOT_RUN. |

