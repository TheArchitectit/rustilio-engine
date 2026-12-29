# Independent review — PT-0023 loopback models listing

- **Reviewer:** independent session, no writer context.
- **Reviewed revisions:** `39780625f58adcbe0c505177cdf4f86060e7ff0d` (round 1), `ccbca642e4351b1f5650e41ad582517ac3f332b2` (control fix), then
  `de0ddd10fecb2ba85bbb63c1a58d7c7d90ed2a9c` (ledger rebind; accepted head).
- **Verdict:** ACCEPT at `de0ddd10fecb2ba85bbb63c1a58d7c7d90ed2a9c`.
- **Scope:** `src/local_chat_api/models.rs`, the `src/local_chat_api.rs` dispatch
  hook, guard extraction and `created` field, `tests/local_chat_api_models.rs`,
  the `tests/support/loopback.rs` allowances and the proof-ledger bindings.
- **Rounds:** round 1 ACCEPT at `39780625f58adcbe0c505177cdf4f86060e7ff0d` with two low findings (the zero-backend
  assertion was unfalsifiable; the main file sits 9 lines under its 1350 cap as
  pre-existing debt the override already names); round 2 found the control fix
  left the proof-ledger binding stale, fixed in `de0ddd10fecb2ba85bbb63c1a58d7c7d90ed2a9c`; ACCEPT.

## What the reviewer verified

- The models dispatch sits ahead of the body policy and is double-gated: the
  local-client guard runs on every method before any answer is built, so a
  wrong Host, an Origin or a non-loopback peer gets the shared `local_only` 403
  and never reaches the route.
- Route matching is exact-path (plus a tolerated trailing slash); anything
  else falls through to the existing 404 path.
- Non-GET on the models route is 405 advertising `Allow: GET` from its own
  responder, not the chat route's `Allow: POST`.
- The listing reads the bound model id (`self.model`), not `MODEL_ID`, proven
  by binding a non-default id in the test; `created` is the bind instant.
- The test drives the full matrix (list, one bound id, unknown id, wrong
  method, Origin 403, foreign-Host 403) against a real socket with a backend
  whose every entry point counts and refuses, and a control chat request after
  the matrix proves the counter can move — so the zero observed across every
  models route is a real observation.
- `src/local_chat_api.rs` grew only the module declaration, the guard lifted
  verbatim out of `read_body`, the `created` field and the dispatch hook; no
  behaviour change on the chat path.
- All 218 proof-ledger bindings match the head tree; `check-openspec-sync.py`
  passes.

Findings closed: the falsifiability control landed in `ccbca642e4351b1f5650e41ad582517ac3f332b2`; the stale
binding it introduced was rebound in `de0ddd10fecb2ba85bbb63c1a58d7c7d90ed2a9c`. Recorded debt, not fixed here:
the main file sits at 1341/1350 and the next touch trips the gate, which is the
split the existing override names.

The compile and suite disposition is the writer's battery record at the code
under review; the reviewer ran no cargo or rustc. This note is a review record,
not a measurement or a release claim.

## Holder follow-up, 2026-12-29

The terminal-outcome fix for the `/v1/models` early return landed with this
partition's execution line: the route now records exactly one terminal
outcome (`Terminal::from_outcome` / `from_status` per arm) before returning,
which the accept-time audit verified. The accept-time audit verdict is PASS;
its two findings are dispositioned here. The stale proof ledger observed at
the accepted head was rebuilt at the PT-0006 merged head and stays current.
F-P23a (the release reason attributing the rows-15-16 refresh to the merge)
is append-only and is adjudicated in `pt0023-scope-and-closure.md`; no
history was rewritten.
