# PT-0044 independent review: the loopback web settings surface

Reviewer session: `ses_d32da43d4ffe5pM9udvje7HqQ1` (independent; did not write
this implementation). Reviewed commit
`426298f2f28db3d6878cc12ee7d24159aa028687` on
`work/2026-12-31-pt-0044-4c0ba81ad36e`, against `origin/main` `df52c85`. Slice
SL-0043, requirement `product-release:product-release-09`.

Source gate, recorded around this review:

```
PASS nvdriver master a3a935fe02adc915f3dbc089731d9421a6c482b0 up to date
PASS nvdriver master a3a935fe02adc915f3dbc089731d9421a6c482b0 matches expected a3a935fe02adc915f3dbc089731d9421a6c482b0
```

## Verdict

REVIEW PASS — no blocking security or correctness defect. Seven findings are
carried below; the two `M` rows should be closed before the requirement row is
called PASS, because one is a written acceptance scenario that the delivered
page does not fully meet and the other is a traceability statement that is false
at this SHA.

## What I inspected

Full diff `git diff origin/main..HEAD` (28 files, two commits: `a6f33aa`
partition registration, `426298f` implementation), the new
`src/local_chat_api/settings_ui{,/routes,/store}.rs`, its three assets, the
dispatch in `src/local_chat_api.rs` / `serve.rs`, `settings.rs`, the guard in
`exposure.rs`, `tests/local_chat_api_settings_ui.rs`, the evidence record, the
spec, README, installer docs and the slice/registry rows.

Static evidence I re-ran myself, at this SHA:

- `python3 -B scripts/partition-scopes.py` — 44 partitions, 177 task rows,
  78 bindings, 10 dispositions (matches the evidence record exactly).
- `openspec validate product-release --strict` — valid.
- `python3 -B tests/test_slices_tracker.py` — 12 passed.
- `python3 -B tests/test_installer.py` — 7 passed (matches the evidence).
- `rustfmt --check --edition 2024` on the four new/changed Rust files — clean
  (parses and is formatted).
- `scripts/partition-scopes.py` sha256 equals its `CHECKSUMS.sha256` entry, and
  the `product-release` spec sha256 stored in `requirement-tasks.jsonl`
  (`a9162c01…`) equals the file on disk.

Not re-run by me: `cargo test --locked --all-features` (the 619-pass and Clippy
lines in the evidence) and the laptop `systemctl --user restart` observation.
Those two remain the writer's measurements at this SHA; I did not reproduce
them, so nothing here should be read as my having confirmed them.

## Criterion verdicts

1. **Every setting with effective value and provenance — met at the API, partly
   met on the page.** `Document` covers exactly the six fields `Settings::load`
   reads (`context`, `max_new`, `kv_type`, `decode_kernel`, `prefill_kernel`,
   `q6k_chunks`), so the field set is complete and not a subset. The API returns
   `effective`, the raw `file`, the `env_overrides` key list, `path`,
   `restart_required` and `applies_on`; the page renders effective values plus
   the flat override list. See M1 for the per-setting gap.
2. **Same validation rules, invalid request cannot change the file — met.**
   `Document::validate` reuses `Settings::new` and `KernelSetting::parse` and
   re-applies the `q6k_chunks <= 32` bound, i.e. the same constructors the loader
   calls; the document is stricter than the loader only in requiring all six
   fields and `deny_unknown_fields`, never weaker. `store::save` validates
   before `write_atomic`, and the route returns 400 without touching the file
   (asserted against the on-disk bytes).
3. **Atomic persistence and honest restart semantics — met.** Same-directory
   `create_new` temporary, mode `0600`, `write_all`, `sync_all` (fsync), `rename`,
   then a best-effort directory sync; a failed rename removes the temporary and
   reports the error. `restart_required` is in-memory, so it is true only until
   the process restarts; the page says "applies on service restart" and the
   `effective` block keeps reporting the startup values rather than the saved
   ones.
4. **Guard — met.** `authorize` runs the existing exposure authorization, then
   requires `ExposureScope::Loopback`, a loopback peer, and a `Host` that is
   exactly `127.0.0.1:<port>` or `localhost:<port>`, and refuses any present
   `Origin` that is not the same listener's own origin. `one_header` returns
   `None` on a duplicated header, so a smuggled second `Host`/`Origin` is
   refused rather than first-wins. Dispatch happens before body parsing,
   admission and budget on both accept paths; inference and `/v1/models` keep
   `require_local`, which rejects any request carrying an `Origin` at all, and
   the route test proves that guard still answers 403 to a same-origin request.
   The non-loopback refusal is code-verified only; see L2.
5. **No backend or inference work on settings routes — met.**
   `serve_settings_ui` never receives a backend, is answered inline on the
   accept loop before `take_inference_slot`, and the test's backend stub records
   zero calls across the whole run.
6. **Explicit values are not rewritten by auto tuning — met.** The store writes
   exactly the submitted document, and `CudaTuning::resolve` returns a separate
   value that cannot write back into `Settings`. A saved explicit `kv_type`,
   `context`, `max_new`, kernel or chunk count survives, which the existing
   `auto_tuning_does_not_change_explicit_listener_settings` test and the laptop
   restart observation both record.
7. **Tests and evidence — accurate apart from the two findings below.** The
   route test's assertions hold against the code: the 403s come from the paths
   claimed, the file-equality checks are real byte comparisons, and the
   evidence's counts match what I re-ran. Overclaims are limited to M1's lede
   sentence and M2's traceability cell.

## Findings, by severity

### M1 — the page does not show per-setting provenance, and one scenario says it must

`spec.md` scenario "The settings page shows effective values" requires that
"every setting shows its effective value and whether it came from the file, an
environment override or a default". The delivered page shows the effective
values and one flat line naming the overridden keys
(`page.html` "Environment overrides", `page.js` `render`); the "came from the
file" and "came from a default" cases are never displayed, and a value taken
from the launch argument (`cli_context`, and the file-vs-argument precedence in
`Settings::load`) is indistinguishable from a default. The API carries enough to
derive this (`effective` beside the raw `file`), so the data exists and only the
presentation and the per-key source reporting are missing. Related overclaim:
the page lede says "Every value the listener uses", but the port, the exposure
scope, the model pack and the admission limits are operator-visible settings
the surface does not list.

Required fix: report a per-setting origin in the snapshot and render it, and
narrow the lede to the settings document it actually covers.

### M2 — the traceability row states the opposite of this commit

`openspec/changes/product-release/traceability.md` gains, in the very commit
that implements the surface, the row "No implementation yet; all rows
NOT_RUN" for `product-release-09`. That sentence is false at this SHA. The
spec's closure cell (PARTIAL / NOT_RUN until reviewed) is correct and should
stay; only the traceability note is wrong.

Required fix: state that the implementation is landed and awaiting this review.

### L1 — `settings_path()` is not actually shared with the loader

`settings.rs` adds `settings_path()` and the evidence says it "is shared with
the loader", but `Settings::load` still resolves the path with its own copy of
`RUSTILIO_CHAT_SETTINGS`-then-`default_path()`. The two copies agree today; they
can drift. Route `Settings::load` through `settings_path()` or reword the claim.

### L2 — the non-loopback refusal is untested

`authorize` refuses when the exposure scope is not `Loopback`, which is the
property the docs and the evidence's Guard section state, but no test builds a
listener with a wider exposure and asks for the page. The suite also never
fetches `/settings/page.js`, the `POST` alias, `405`, or the 413 body bound. Add
one test that builds an allowlist/LAN exposure and asserts 403 with the file
unchanged; the rest are cheap companions.

### L3 — the documented example port is inconsistent

`docs/INSTALL-ENGINE.md` names the example loopback port as 8090 in the
environment table and 8091 in the new "Web settings" section. Correct the new
line to the documented example port.

### L4 — task 6.3 names installer wiring that is not in the diff

"Wire the surface into the installer, settings file and docs" is recorded, but
no installer change is present: `scripts/install-engine.sh` mentions neither
the settings file nor the settings directory, and the directory is created
lazily by the first save. The tasks are correctly left unticked, so no status is
misstated; the evidence should say which part of 6.3 was not done rather than
leave it implied.

### L5 — `changed` and `restart_required` are measured against startup, not the file

`store::save` diffs the submitted document against the startup settings and sets
`restart_required` unconditionally. A second identical save therefore reports
the same changed keys although the file already holds them, and the flag stays
true even if the file is restored to the startup values. Both are defensible
("changes relative to the running configuration") but the field names invite the
other reading; rename or document them.

### L6 — the settings request is answered inline on the accept loop

A `PUT` body is read on the accept thread, bounded at 64 KiB, before the
inference slot is taken. A stalled loopback client therefore holds the loop that
admits inference. Loopback-only makes this a local availability question rather
than an exposure one; a short read timeout or the same off-loop treatment the
chat bodies get would remove it.

## Coordination notes (not code findings)

- The two commits are local-only at review time: `git ls-remote origin` reports
  no `refs/heads/work/*`, and `origin/main` is still `df52c85`. The claim itself
  is recorded (`refs/claims/ledger` tip `a790a413`, `PT-0044`, claim
  `4c0ba81ad36e`, agent `integration-62`). The lead owns the push and landing.
- No task box is ticked in this commit, which is correct: the independent
  post-commit audit owns the ticks.
- `openspec/slices/tracking.md` and the registry rows carry the regenerated
  boards; the counts agree with `partition-scopes.py`.

## Required fixes before acceptance

1. M1 — per-setting provenance on the page and API, and a lede that matches the
   document it lists.
2. M2 — correct the traceability cell.

L1–L6 are worth taking in the same pass; none of them blocks landing.
## Landing addendum

The claim was re-registered before the first push under handle
`bb8b8edfab71`; the branch is `work/2026-12-31-pt-0044-bb8b8edfab71`. The
final reviewed code is `5f45090fc19913ea8514a786d090d5c7c0351937`; the
original review above is retained as the record of the first pass.
