# PT-0006 review — bounded admission and explicit exposure (P2.2b/P2.2c, SL-0008)

**Submission reviewed:** `21cb51c706eadadbd5c94b5b8f0b4e609fd44f01` (single commit on `~/wt-p6`, parent `4230728`).
**Verdict:** CHANGES REQUESTED (5 findings: 1 high, 2 medium, 2 low)
**Reviewer independence:** reviewer was not the partition holder and did not edit the tree.

## Scope reviewed

New `src/local_chat_api/admission.rs` and `src/local_chat_api/exposure.rs`; the `src/local_chat_api.rs` wiring (`pub mod`, `try_admit`, stream-buffer bound, `Failure::StreamBuffer`, `read_body` -> `exposure.authorize`); the `src/local_chat_api/anthropic.rs` gate; `tests/local_chat_api_admission.rs`, `tests/local_chat_api_exposure.rs`; `contracts/limits-manifest.v1.json`; the product-loopback-03 / product-loopback-08 closure rows in `specs/request-lifecycle/spec.md`; `evidence/pt0006-bounded-admission.md`; `tests/test_transport_contract.py` pin fixes. Cross-checked against `tasks.md` (2.2b/2.2c), `design.md` and both requirement specs. Security-first: exposure cannot widen, credential is never rendered, authorize precedes routing and model work, admission fails closed, 429 vs 400 classes are not interchanged.

## Findings (most severe first)

### 1. HIGH — IPv6 CIDR scope comparison masks the wrong 64-bit half, widening allowlist admission (and the supplied test would fail)

`src/local_chat_api/exposure.rs:83-106` (the `IpAddr::V6` arm of `ClientRule::contains`). The address is widened with `u128::from(net)`, but the mask is built as a `u64` (`mask = u64::MAX << (64 - prefix)`, `exposure.rs:87`) and applied as `mask as u128` (`exposure.rs:92`), which zero-extends into the low 64 bits. So for `prefix <= 64` the code compares the low half of the address, not the high (prefix) half; the `prefix > 64` branch (`exposure.rs:93-105`) is likewise mis-built.

Evidence (faithful re-implementation of the code path): `fd00::/8` reports `contains(::1) == true` and `2001:db8::/32` reports `contains(2002::1) == true`, both of which are wrong and mean an allowlist IPv6 rule admits every client outside its prefix. This is a scope-widening defect in the very surface the requirement guards, and it also makes `tests/local_chat_api_exposure.rs:169-170` (`ClientRule::parse("fd00::/8")` then `assert!(!ok.contains(::1))`) fail at run time. IPv4 (`exposure.rs:74-82`), the loopback `/128` rules and the tailnet `/10` path are unaffected, which is why the direct default tests do not catch it.

Smallest honest fix: replace the whole V6 arm with one top-aligned 128-bit mask and drop the split special-case:
`let mask: u128 = if self.prefix == 0 { 0 } else { u128::MAX << (128 - u32::from(self.prefix)) };` then `(u128::from(net) & mask) == (u128::from(ip) & mask)`. `prefix` is already bounded to `<= 128` by `ClientRule::new` (`exposure.rs:33-39`).

### 2. MEDIUM — the exposure surface has no production caller; the shipped server never consults it, so product-loopback-08 DONE overclaims

`src/local_chat_api.rs:1382` starts the server with `LoopbackChat::bind(port)`, which constructs `Exposure::loopback()` (`src/local_chat_api.rs:511`). `exposure::from_env` (`exposure.rs:583`), `bind_exposed` (`exposure.rs:642`) and `admission::bind_admission` (`admission.rs:546`) have zero callers anywhere under `src/` (grep). An operator cannot request `allowlist`/`lan`/`tailnet`/`any`, supply a credential, or trigger any of the "refuse to start" paths from the binary, because nothing builds or applies an `Exposure` other than the hardcoded loopback default. Yet `specs/request-lifecycle/spec.md` marks product-loopback-08 DONE. The evidence note concedes `bind_exposed` is NOT_RUN (`evidence/pt0006-bounded-admission.md:45`), but the closure row does not downgrade the state for it.

Smallest honest fix: thread `exposure::from_env()?` (plus the admission limits/demand) into `serve_verified_model` so the binary actually uses the constructed exposure and admits through it, OR downgrade product-loopback-08 off DONE and record the unwired bind as an explicit tracked NOT_RUN row naming `bind_exposed`. The safety direction is fine (nothing widens), but "DONE" claims a non-loopback server mode that does not exist end to end.

### 3. MEDIUM — `src/local_chat_api/exposure.rs` is 670 lines with no size override

`src/local_chat_api/exposure.rs` is 670 lines (wc -l). No `src/local_chat_api/exposure.rs` entry exists in `.guardrails/scope.json` `size_overrides`, whose only source-file overrides are the pre-existing-debt files. At the recorded source hard cap (600) this breaches the line gate; `admission.rs` (588) and the edited `src/local_chat_api.rs` (1397, override hard 1400) are within bounds. The AIGGP gate clone is absent in this worktree (no `.devgate/`), so the gate is not runnable here.

Smallest honest fix: split `exposure.rs` under the cap (the file already separates scope resolution, credential, and `HostAllowlist`, which line up as clean module seams), or add a reasoned `size_overrides` entry with a `hard` cap and the split follow-up named.

### 4. LOW — three `Counters` fields are never written; the "whole admission lifecycle" claim is not met for final-class rejections

`src/local_chat_api/admission.rs:299-301` declare `rejected_unsupported_pack`, `rejected_unknown_term`, `rejected_over_budget`, and `Counters::rejected` (`admission.rs:311-319`) can increment them, but the only callers are `admission.rs:480` (`queue_full`) and `admission.rs:516` (`capacity_contention`). `close()` (`admission.rs:415-466`) builds the final-class rejections without touching counters, and `admit()` calls `self.close(demand)?` (`admission.rs:474`) before locking the state. So a request rejected for an unsupported pack, an unknown term or over-budget is never counted, contradicting the module doc (`admission.rs:32-33`) and the TK-0029 claim "Counters record accepted/queued/rejected/completed" (`evidence/pt0006-bounded-admission.md:21`). No test asserts these three fields.

Smallest honest fix: in `admit()`, on `Err(rejection)` from `close`, take the state lock and call `state.counters.rejected(rejection.code())` before returning the error (and add a one-line counter assertion to the pack/over-budget tests).

### 5. LOW — test count overclaimed

The commit message and evidence (`evidence/pt0006-bounded-admission.md:9` "16 tests") say 16 tests across admission and exposure; `tests/local_chat_api_admission.rs` has 8 `#[test]` and `tests/local_chat_api_exposure.rs` has 7, i.e. 15. Smallest honest fix: correct the count to 15 (or, better, add the one capacity_contention test that finding 4's counter path also wants).

## What holds

- Authorization ordering is correct: `read_body` (`src/local_chat_api.rs:677-687`) calls `exposure.authorize` before the Origin check, before route selection, before method/body parsing and before any model work; both the OpenAI (`src/local_chat_api.rs:574-577`) and Anthropic (`src/local_chat_api/anthropic.rs:287-290`) paths call `try_admit` after `life.validated()` and before touching the backend.
- The credential is not observable: `Credential` redacts `Debug` (`exposure.rs:179-189`), `record()` prints only the source label (`exposure.rs:501-511`), the 401 message is generic (`exposure.rs:471-478`), and the test asserts the secret never appears in the record or the rejection message (`tests/local_chat_api_exposure.rs:174-190`).
- Exposure cannot widen without all three of scope+credential+allowlist: `configure` requires a `Host` allowlist and a loadable credential for every non-loopback scope (`exposure.rs:377-387`), an empty allowlist is refused (`exposure.rs:530-534`), and an unresolvable `lan`/`tailnet` scope errors instead of substituting a broader bind (`exposure.rs:546-569`).
- Admission fails closed: unknown terms refused not zeroed (`admission.rs:415-431`), beyond-memory packs refused before allocation (`admission.rs:435-447`), over-budget names tier/step/limiting term and is 400 (`admission.rs:448-464`), `queue_full`/`capacity_contention` are the only 429s (`admission.rs:238-243`). FIFO fairness holds: a queued waiter blocks new fast-path accepts via the `waiting == 0` guard (`admission.rs:476`), and taking a turn increments `serving` whether admitted or rejected (`admission.rs:504-510`) so the next waiter is never stranded. The Permit releases bytes and wakes the queue on drop (`admission.rs:360-372`).
- Stream-buffer bounds: `SafeText` carries a bound and returns `Failure::StreamBuffer` (`src/local_chat_api.rs:284-287`), the held tool stream bounds before push (`src/local_chat_api.rs:596-604`), and the 502 nil class maps (`src/local_chat_api.rs:974-978`).
- Manifest and pins are honest and green here: `tests/test_transport_contract.py` re-pins `MODEL_ID` to line 28, `MAX_BODY`/`MAX_NEW` to 30/31, `MAX_MESSAGES` to `chat_template.rs:16` (verified against source); the two new status classes `unauthorized` (401, `exposure.rs:472`) and `forbidden` (403, `exposure.rs:430`) window-match; the retryable 429s are deliberately not in `status_classes`, consistent with `test_serial_surface_declares_no_retryable_rejection`. `python3 -B -m unittest tests.test_transport_contract` = 28 OK, and `scripts/check-openspec-sync.py` = green (22 checked), both matching the evidence note.
- Both closure rows carry honest NOT_RUN caveats (live 429/400 wire path, bound-socket exposure, TK-0100 forward); no task row is ticked by this commit; `capacity_contention` is openly labeled inspection-only (`evidence/pt0006-bounded-admission.md:47`).

## Read-only gates run and dispositions

- `python3 -B -m unittest tests.test_transport_contract` — measured: green (28 tests).
- `python3 -B scripts/check-openspec-sync.py` — measured: green (22 checked).
- AIGGP size gate / `spec_index.py --check` / `gen-checksums.py verify` — NOT_RUN: the `.devgate/` clone and `scripts/spec_index.py` are absent in this worktree; no checksum-covered script was edited.
- Rust compile/test — NOT_RUN by design (no cargo/rustc this pass); compile-reasoning only (types, borrows, exhaustive `match Failure`, `Permit<'_>` lifetime, private-field access from sibling submodules) found no compile error, but the IPv6 test in finding 1 would fail on execution.

VERDICT: CHANGES REQUESTED (5)

FINDINGS: 1 HIGH (IPv6 scope mask widens admission, fails fd00::/8 test); 2 MEDIUM (exposure has no production caller yet product-loopback-08 is DONE; exposure.rs 670 lines over the 600 hard cap, no override); 2 LOW (three Counters fields never written; "16 tests" should be 15)
