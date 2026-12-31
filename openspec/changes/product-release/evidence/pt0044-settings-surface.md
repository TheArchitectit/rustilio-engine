# PT-0044 evidence: the loopback web settings surface

Recorded 2026-12-31 on the laptop test cell. This record supports
`product-release:product-release-09`. It is a loopback UI and persistence
result, not a device qualification, a remote-management feature or a product
security claim beyond the checks below.

## Reference review and design choice

The `pi-mega-compact` dashboard was reviewed read-only. Its settings are not
in a separate settings database: most live in a per-repository env file
loaded at startup, while `game_state` and `model_thresholds` live in its main
SQLite database and telemetry spans several SQLite files plus JSONL. The
transferable ideas are a typed setting registry, explicit restart semantics,
provenance and a loopback-only server.

RUSTILIO uses one authority instead: the existing `chat.json` settings file.
The web surface is a view over that file, not a second store. It writes a
complete document atomically and reports `restart_required`; the listener
keeps the values it started with until the service restarts. This avoids the
reference project's cold-env/hot-DB split.

## Implementation (tasks 6.1–6.3)

- `src/local_chat_api/settings_ui.rs` — the settings route family and the
  per-listener handle (path, startup settings, pending-restart flag).
- `src/local_chat_api/settings_ui/routes.rs` — `GET /settings`,
  `GET /settings/page.css`, `GET /settings/page.js`, `GET /settings/api`,
  `PUT`/`POST /settings/api`. Responses carry `Cache-Control: no-store`,
  `nosniff`, a `default-src 'none'` content-security policy,
  `frame-ancestors 'none'`, `Referrer-Policy: no-referrer` and
  `X-Frame-Options: DENY`.
- `src/local_chat_api/settings_ui/store.rs` — a typed `Document` validated by
  `Settings::new` and `KernelSetting::parse`, so the page cannot persist a
  document the loader would refuse. The snapshot reports per-setting
  provenance (environment, file or default) beside the effective value.
  Saving writes a complete document to a same-directory temporary file with
  mode `0600`, `fsync`s it, renames it over `chat.json`, and syncs the
  directory where supported.
- `src/local_chat_api/settings_ui/page.{html,css,js}` — a dependency-free
  page with every setting the listener reads, its provenance badge and a
  restart-required banner. No inline script or style, so the strict CSP holds.
- `scripts/install-engine.sh` — the successful install line now also prints
  the settings-page URL.
- `src/local_chat_api.rs`, `serve.rs`, `exposure.rs` — the route is dispatched
  before body parsing and before inference admission, on both the serial and
  responsive accept paths. It never opens the backend.
- `src/local_chat_api/settings.rs` — `settings_path()` is shared with the
  loader, and `KernelSetting::parse` is reused by the store.

### Guard

The settings family first runs the existing exposure authorization, then
requires `ExposureScope::Loopback`, a loopback peer, an exact
`127.0.0.1:<port>` or `localhost:<port>` Host, and, when present, an Origin
equal to the same listener. The inference and `/v1/models` routes keep their
stricter no-Origin guard. A non-loopback exposure refuses the page even though
the listener itself may be reachable.

## Correctness (measured)

- `cargo test --locked --all-features`: 619 passed, 0 failed.
- `cargo clippy --locked --all-targets --all-features -- -D warnings`: PASS.
- `python3 -B tests/test_installer.py`: 7 passed.
- `openspec validate product-release --strict`: valid.
- `python3 -B scripts/partition-scopes.py`: 44 partitions, 177 task rows,
  78 bindings, 10 dispositions.
- The wrapped cargo/fixture gate (`scripts/rebuild.py` around fmt, both test
  suites, Clippy, release build, the three CPU fixtures, installer tests and
  the partition check) passed at nvdriver
  `a3a935fe02adc915f3dbc089731d9421a6c482b0`, Rust 1.101.0 [measured].
- The AIGGP suite ran at the same identity: 23 OK, 7 FAIL, 2 NOT_RUN, with
  `openspec validate --all --strict` 64/64 [measured]. The red rows are the
  documented baseline debt plus the pre-existing `openspec/INDEX.md` drift;
  `completion-audit` now counts 285 requirements because this partition adds
  one. No new gate row is introduced [inspected: per-gate logs and
  `docs/qa/2026-12-30-aiggp-gates-debt.md`].
- `tests/local_chat_api_settings_ui.rs` proves: HTML/CSS routes and security
  headers; effective-value and per-setting provenance JSON; a valid PUT and
  POST write the file and are accepted by `Settings::load`; an invalid
  `q6k_chunks` is refused with the file unchanged; a 64 KiB body is refused
  with 413; an unsupported method gets 405 with `Allow`; a foreign Origin and
  a foreign Host are refused; a same-origin request to `/v1/models` still gets
  the existing 403; and the backend is never called.
- `settings_ui::store::tests` prove validation, unknown-field refusal and
  atomic replacement with no temporary file left behind.

## Laptop observation (measured)

On the installed `webui` build, `GET /settings` returned 200 with
`text/html`, the CSP above and `X-Frame-Options: DENY`. `GET /settings/api`
returned the effective `context=32768`, `max_new=512`, `kv_type=Q4_0`,
`decode_kernel=auto`, `prefill_kernel=auto`, `q6k_chunks=0`, the file path and
no environment overrides.

A PUT of `context=4096`, `max_new=777`, `kv_type=Q8_0`,
`decode_kernel=split`, `prefill_kernel=split`, `q6k_chunks=0` returned
`saved=true`, `restart_required=true` and the five changed keys. The file on
disk held exactly those values. After
`systemctl --user restart rustilio-engine`, the API reported the new effective
values and `restart_required=false`. The original file was then restored and
the service restarted; the effective values returned to the prior
configuration. The explicit `Q8_0` survived the restart and was not rewritten
by automatic kernel tuning.

## Remaining gaps

- The page is loopback-only by design; remote administration is not provided.
- Apply is a service restart, not a live model rebuild. The UI reports the
  pending state rather than pretending the running engine changed.
- No browser-automation screenshot or accessibility audit was run; the
  observed checks are HTTP-level and the page is plain HTML/CSS/JS.
- No device, driver or P5 qualification claim is made.