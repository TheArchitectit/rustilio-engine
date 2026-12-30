# PT-0006 evidence — bounded admission and explicit exposure (P2.2b/P2.2c)

- Work: bounded admission (TK-0025..TK-0029) and explicit authenticated exposure
  (TK-0096..TK-0102) for the local chat API, on this branch.
- Code: `src/local_chat_api/admission.rs` (accept/queue/reject gate, P3.2a
  closure, bounds, counters, beyond-memory pack refusal), `src/local_chat_api/exposure.rs`
  (credential, `Host` allowlist, authorize-before-routing, exposure record),
  `src/local_chat_api/exposure_scope.rs` (scope resolution and IPv4/IPv6 client
  address matching), and the wiring in `src/local_chat_api.rs` (`try_admit` before
  inference, stream-buffer bound) and `src/local_chat_api/anthropic.rs` (same gate
  on the Anthropic route).
- Contract: `contracts/limits-manifest.v1.json` adds the `unauthorized` (401) and
  `forbidden` (403) status classes and re-pins every source line to the edited files.

## Task evidence

| Task | What landed | Test that enforces it | Evidence |
| --- | --- | --- | --- |
| TK-0025 | `Admission::admit` decides accept, queue or reject; `close` runs the P3.2a tier/term closure first | `tests/local_chat_api_admission.rs::a_request_inside_bounds_is_accepted_and_released`, `::an_unknown_demand_term_is_refused_not_guessed` | inspected (source); suite execution NOT_RUN by writer |
| TK-0026 | `AdmissionLimits` bounds in-flight, queue, per-stream buffer and per-tier bytes; finite in `serial()` | `::every_admission_bound_is_finite` | inspected |
| TK-0027 | FIFO queue (`next_ticket`/`serving`, a waiter is never barged); retryable class `queue_full`/`capacity_contention` = 429 | `::overload_is_the_documented_retryable_queue_full_class`, `::a_queued_request_is_admitted_when_the_slot_frees` | inspected |
| TK-0028 | `FLASH_NEXT`, `FLASH_NEXT_ALT`, `DEEPSEEK_FLASH` refused as `unsupported_pack` (400) before allocation | `::the_reviewed_beyond_memory_packs_are_refused_before_allocation` | inspected |
| TK-0029 | `Counters` record accepted/queued/every reject class/completed: the final-class refusals (`unsupported_pack`, `unknown_demand_term`, `over_budget`) are counted on the `close` error path inside `admit`, alongside `queue_full`/`capacity_contention`; the next request succeeds after overload | `::the_next_request_succeeds_after_overload`, `::the_reviewed_beyond_memory_packs_are_refused_before_allocation`, `::an_unknown_demand_term_is_refused_not_guessed`, `::demand_over_budget_names_the_tier_step_and_limiting_term` | inspected |
| TK-0096 | `Exposure::loopback` default; `allowlist`/`lan`/`tailnet`/`any` only when named via `RUSTILIO_CHAT_EXPOSURE` | `tests/local_chat_api_exposure.rs::the_default_exposure_stays_loopback_only` | inspected |
| TK-0097 | `CredentialSource::Env`/`File`; `Credential` redacts Debug/Display; value never in `record()` | `::the_credential_value_is_never_recorded_or_named` | inspected |
| TK-0098 | `HostAllowlist` checked in `authorize` before routing; `configure` refuses without hosts | `::an_exposure_without_a_credential_or_allowlist_is_refused`, `::an_exposed_scope_demands_a_credential_a_host_allowlist_and_a_client` | inspected |
| TK-0099 | `unauthorized` 401 and `forbidden` 403 added to the limits manifest; `authorize` rejects before model work | `tests/test_transport_contract.py` (`LimitsManifestTest::test_status_classes_are_named_at_the_cited_source_lines`), `::an_exposed_scope_demands_a_credential_a_host_allowlist_and_a_client` | measured (python test run) / inspected |
| TK-0100 | Single-use guest port forward | none | NOT_RUN — not implemented this pass |
| TK-0101 | Each scope resolves to client rules and a bind address; unresolvable scope refused; IPv6 CIDR rules match on the prefix bits (top-aligned 128-bit mask) | `::an_unresolvable_scope_is_refused_not_widened`, `::a_bad_allowlist_entry_is_refused`, `::an_ipv6_rule_admits_only_clients_inside_its_prefix` | inspected |
| TK-0102 | Per-scope allow/deny: one allowed and one denied client per scope | `::each_scope_admits_only_its_own_clients` | inspected |

The Rust suite is 16 tests (8 admission, 8 exposure); the count changed from 15
with the new IPv6 prefix test.

## Python gate dispositions (run over ssh on the laptop)

- `python3 -B -m unittest tests.test_transport_contract` — measured: green (28 tests) after the
  status-class additions and the line re-pins.
- `python3 -B scripts/check-openspec-sync.py` — measured: green at head (22 checked).
- `gen-checksums.py verify`, `spec_index.py --check`, `check_version_truth.py` — NOT_RUN:
  the `.devgate/` clone is not present in this worktree, so those gates are unavailable here.
  No checksum-covered script was edited, so `gen-checksums` is unaffected by this change.

## Open gaps

- The Rust suite (`tests/local_chat_api_admission.rs`, `tests/local_chat_api_exposure.rs`) was
  authored but NOT_RUN by the writer (cargo battery is the lead's). Compilation and execution are
  unverified here; the IPv6 prefix assertions are written to the corrected mask and are expected
  to pass, but are not executed by the writer.
- Production binding of the exposed scopes is NOT_RUN: no caller under `src/` builds an `Exposure`
  from the environment or binds a non-loopback listener — `exposure::from_env()` and
  `bind_exposed()` are unwired, so the served binary stays loopback-only. The exposure surface is
  proven only by direct `authorize()` unit tests. Wiring a network-exposed production path is a
  separate reviewed slice.
- TK-0100 (single-use guest host port forward, torn down with the session) is not implemented.
- A live bound-socket exposure (`bind_exposed`) and the 429/400 wire responses are NOT_RUN; the
  admission gate is proven by direct `admit` calls.
- `capacity_contention` (429) is exercised by code inspection only; no test forces two tiers to
  contend because the serial demand commits to one tier.

## Record notes

- **Frozen spec binding, disclosed.** `openspec/slices/requirement-tasks.jsonl`
  binds the `request-lifecycle` spec at `spec_sha256`
  `f9dbcb53597464c426f160c0774644052e72df5eb0970b70a17746e7f22e0702`, recorded
  at PT-0005 registration. The current spec hashes
  `45f4b35906de66db224a8ea2c077898971c840d0326de4f3bc9dd7e22bc5b5ad`. The pin
  is intentionally frozen (no gate enforces it) and the slices index is not
  edited by this record; this disclosure was added at the accept-time audit
  (2026-12-30).
- **Abbreviated parent SHA expanded.** The review record's submission line
  names the parent by its full value; the earlier abbreviation is corrected at
  the same audit.
