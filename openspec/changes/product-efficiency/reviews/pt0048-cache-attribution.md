# PT-0048 / SL-0047 review — per-request cache delta and a bounded read-ahead fill

Reviewed SHA: `41f9480c8c2e54fb2dcdb1d1fd1f1cc95d015566` ("Report one request's
cache delta and bound the read-ahead fill"), diff base `2fa2f2f6efa382ed448f27ffe9a5024a5aae7898`
("Register the cache partitions"). Branch `work/2026-12-31-pt-0048-22dbf09a5787`,
worktree `wt-pt0048` in the session scratch root. Reviewer: independent; the
reviewer did not write this work and changed no file.

**Verdict: PASS.** No blocking defect. The requirement's two scenarios are met
by real assertions, the cumulative row's key contract holds, and the one test
contract change is deliberate and recorded. The findings below are evidence,
documentation and binding discipline, not correctness.

Labels: **[measured]** a command and its output in this checkout ·
**[inspected]** quoted source at the SHA · **[arithmetic]** computed from quoted
figures.

## Gates at this SHA [measured]

Run in this worktree; `CARGO_HOME` and `TMPDIR` as prescribed. One deviation:
`CARGO_TARGET_DIR` was `/var/tmp/wt-pt0048-review-target` instead of
`…/wt-pt0048-review-target`, because `[operator-volume]` was at 100% with 1.6 GiB free
when the review started (the first attempt into the worktree filled the volume
and its `target/` was removed). The build is otherwise the prescribed one.

```
$ cargo fmt --all -- --check                        exit 0
$ cargo test --locked                               375 passed, 0 failed, 1 ignored
$ cargo test --locked --all-features                634 passed, 0 failed, 138 ignored
$ cargo clippy --locked --all-targets --all-features -- -D warnings
                                                    Finished `dev` profile … exit 0
```

The writer's recorded counts (`375` / `634` / `138 ignored`) reproduce exactly.
`python3 -B scripts/check-release.py` reads `PASS count=4 limit=5 remaining=1
latest=v0.1.0-alpha.76 head=41f9480…`, so this commit opens no release window.
`scripts/check-openspec-sync.py` reports `OK — 22 checked`.
`scripts/check-pushed.py` fails only on the pre-existing untracked `.devgate`
directory that was present before this review started; the pushed branch tip is
`41f9480…`, equal to the reviewed SHA, and `main` is still `2fa2f2f…`.

## Requirement scenarios

| scenario | where | verdict |
| --- | --- | --- |
| 1. per-request delta: RAM hits/misses, SSD hits, promotions, demotions, discards, artifact bytes, stable order, cumulative keys unchanged | `CacheStats::request_line` (`src/residency/stats.rs:120`), printed by `served::report_request_cache` (`src/local_chat_api/served.rs:205`) from the Qwen3.8 path (`src/local_chat_api/qwen35.rs:128`); pinned by `tests/cache_attribution.rs:149` | MET |
| 2. a fill stays inside the declared window, no whole-table promotion, a wider request is refused not widened | `RangeCache::fill_len` and the bypass (`src/residency/cache.rs:161`, `:193`), tail counted at `:244`; `tests/cache_attribution.rs:247,264,293,320`, `tests/residency_gather.rs:427` | MET |
| 3. delta + prior snapshot = cumulative counters | `CacheStats::since` (`src/residency/stats.rs:49`); `assert_reconciles` over all 16 subtractable counters (`tests/cache_attribution.rs:57`) | MET |
| row-format discipline: `ServedFacts.file_bytes/cache_hits/cache_misses` untouched; helper gated by `served_recording()`; unknowns still `-` | no diff under `src/local_chat_api.rs`; gate at `served.rs:206`; served row format unchanged | MET |
| size gate, no `unsafe`, no new dependency | largest touched source 371 lines (`qwen35.rs`), largest test 479 (`residency_gather.rs`); `Cargo.toml`/`Cargo.lock` untouched; no `unsafe` added | MET |

Checked and correct, in detail:

- The cumulative row (`stats.rs:84`) keeps every prior key in place and appends
  `read_ahead_bytes` last. `tests/residency_cache.rs:360` pins the new exact
  string; the only other change in that file is the `read_ahead_bytes: 24`
  field of the same fixture. No historical record was rewritten: the older
  cumulative row quoted in `docs/qa/2026-12-29-laptop-endpoint-generation.md:142`
  is untouched, and `git log -S` finds the pinned string only in the test and
  this commit [inspected].
- The gauges are excluded from the request row and `since()` copies
  `used_bytes`/`ssd_used_bytes`/`budget_bytes`/`window_bytes` from the after
  snapshot rather than differencing them (`stats.rs:54-70`); `request_line`
  prints none of the two gauges and prints `window_bytes` as the declared bound
  [inspected].
- `served_facts` still computes `file_bytes = cache.bytes_read` from the same
  `since()` delta, so the sibling lane fills existing keys and the change is
  additive only [inspected].
- The changed `tests/residency_cache.rs` case is legitimate and is recorded as a
  deliberate contract change in both the commit message and
  `evidence/pt0048-cache-attribution.md` Sec. Design (task 12.2). The new bound is
  the requirement's own wording ("refused rather than silently widened"); the
  replacement asserts strictly more (no eviction, no retention, no read-ahead).
- `read_ahead_bytes` is credited only in the artifact fill path
  (`cache.rs:244`), never on an SSD promotion and never on a bypassed read,
  which the tests pin with a counting source that agrees byte for byte.
- No task box was ticked in this commit (`openspec/…/tasks.md` 12.1–12.3 are
  still open) and the requirement's closure row still reads `PARTIAL` /
  `NOT_RUN until PT-0048's evidence is reviewed` [inspected].

## Findings, by severity

**F1 — the evidence record names no revision. [required fix, not blocking]**
`evidence/pt0048-cache-attribution.md` records the measured counts with their
commands but no SHA, so per this repository's rule ("a result is evidence for the
exact SHA it names") the numbers cannot be cited for `41f9480`. Fix: add the
reviewed SHA (and, if claimed, the run-start/verify-only nvdriver lines — none
are needed here because this partition touches neither nvdriver nor the
alternate-driver track).

**F2 — the request row is described as covering "the subtractable counters", but
four of them are absent. [required fix, low]**
`CacheStats::request_line`'s doc (`stats.rs:112-119`) and evidence Sec. Design both
say the row runs over the subtractable counters; the row actually omits
`ssd_spilled_bytes`, `ssd_reread_bytes`, `ssd_spill_events` and
`ssd_reread_events`, four real `sub()` counters, without naming them among the
exclusions. The scenario does not require them, so this is an accuracy defect,
not a missing counter. Fix: either append them before `window_bytes`, or state
the omission in the doc comment and the evidence.

**F3 — two of the gather test's no-whole-table signals are vacuous. [required
fix, low]**
`trace.whole_table_promoted` is a constant `false` in the only construction site
(`src/residency/gather.rs:253`), so `tests/residency_gather.rs:461` and the
evidence line "records `whole_table_promoted=false`" prove nothing; likewise
`read_ahead_bytes_fetched <= window * fetch_count` holds trivially because the
measured value is 0 (the evidence says so honestly). The claim is nevertheless
carried by real assertions in the same test and in the cache test —
`g.resident_bytes() <= window`, every coalesced span `end - start <= window`,
the non-vacuous `check_no_whole_promotion` `Err` equality on a 352 KiB table
against a 16 KiB budget, and, in `tests/cache_attribution.rs:329-344`,
per-iteration `used <= budget`, `peak == budget`, `evictions > 0`,
`fills == 64`, `hits == 192` and `peak < table size`. Fix: point the evidence at
those figures instead of the constant field; no code change is required for the
verdict.

**F4 — `product-efficiency-17` is bound in only two of the six touched places.
[required fix, low]**
`// spec: product-efficiency-17` is present in `src/residency/stats.rs` and
`tests/cache_attribution.rs`. The four sites that implement or exercise the
requirement keep their older headers: `src/residency/cache.rs` (the bounded fill,
bypass and tail counter), `src/local_chat_api/served.rs` (the helper),
`src/local_chat_api/qwen35.rs` (the call site) and `tests/residency_gather.rs`
(the added gather test). Fix: append the id to those four header lines.

**F5 — the printing gate is not asserted. [required fix, low]**
`report_request_cache` is a two-line `served_recording()` gate, and the in-file
test says so but runs with recording off and pins only the formatter, so no test
proves "no row unless `RUSTILIO_PROFILE=1`" (nor that a warm request still
prints a hits row). Fix: a test that drives the gate both ways, or a note in the
evidence that the gate is [inspected] only.

**I1 — the Qwen3.8 row cannot be joined by key. [open, owned, not blocking]**
The adapter prints `req=-` (`qwen35.rs:128`) and relies on row adjacency. The
evidence records this as `OPEN` with a concrete one-line patch and the lead as
owner. Acceptable for this partition.

**I2 — a wide read now skips the SSD covering path. [observation]**
The bypass returns at `cache.rs:198` before `ssd_covering`, so a read wider than
the window that was previously served by promotion (window < len ≤ budget) now
re-reads the artifact and leaves the SSD entry in place. That follows from the
new bound and loses no byte; worth one line in the record so the next reader does
not take it for a regression.

**I3 — gates differ between the two rows. [observation]**
The cumulative row is suppressed when `hits + misses == 0`, while the request row
still prints (all zeros) for a request that touched no cache. Intentional per the
evidence ("a fully warm request prints a row of hits, not silence"), but the two
rows have different silence rules.

## Overclaim check

No device, NVMe, model-quality or qualification claim in the evidence or the
README line [inspected]. Both NOT_RUN rows carry a blocker and a named owner; the
OPEN row carries both. No hostname, username, personal path or topology appears
in either file. The README paragraph labels the result "unit evidence only".

## Final-SHA confirmation: verdict PASS at `03524ae`

The diff `41f9480..03524ae` is exactly the F1/F2/F4/F5 fixups plus this review
note, and nothing regressed. `CacheStats::request_line` appends the four SSD
physical counters (`ssd_spilled_bytes`, `ssd_reread_bytes`, `ssd_spill_events`,
`ssd_reread_events`) in the cumulative row's order, ahead of the trailer, and no
existing key moved or was renamed; the exact-string test at
`tests/cache_attribution.rs:178` pins the whole new row, and the helper's own
tests assert only a prefix and a suffix, so no consumer parses a key list that
moved. The gate refactor is behavior-preserving:
`served_recording()` now delegates to the pure `recording_enabled(Option<&OsStr>)`
with the same `== "1"` test, and `report_request_cache` prints through
`request_cache_row(stats, req, served_recording())`, which yields the same string
under the same switch and `None` otherwise, with the once-per-process
environment read still behind `OnceLock`; the new test drives both positions
through the predicate without mutating the environment and lives in the
`local-chat-api`-gated module, so it counts in `--all-features` only. All four
module headers now carry `product-efficiency-17`, and the evidence names
`41f9480…` and labels the fixups comment, format and test only [inspected]. No
historical record was rewritten in the delta: `docs/`, `README.md`,
`tests/residency_cache.rs` and `Cargo.toml`/`Cargo.lock` are byte-identical to
`41f9480` [measured]. Gates re-run at this SHA: `cargo fmt --all -- --check`
exit 0; `cargo test --locked` 375 passed / 0 failed / 1 ignored, unchanged;
`cargo test --locked --all-features` 635 passed / 0 failed / 138 ignored, the one
added test; `cargo clippy --locked --all-targets --all-features -- -D warnings`
clean [measured]. F3 and the I-observations stand as recorded and are still
non-blocking. One landing item, not a code defect: `scripts/check-release.py` at
this SHA now reads `FAIL: cadence overrun: count=5 since v0.1.0-alpha.76 reached
limit=5`, so the push that lands this branch must carry `v0.1.0-alpha.77` with
its README release record in the same commit, per the O-REV-5 cadence [measured].
The PASS stands for the exact SHA `03524aebf8c7dbb855fc0d425c95d4a7d6c9768a`.
