# PT-0047 / SL-0046 review — Qwen3.6 and MiniCPM5 reads through the tiered cache

Reviewed SHA: `0ef4467be39219f478c4c9e2fc169c6cacc202cc` ("Fit PT-0047 inside the
size gate and report each request's cache row"), tree clean, branch
`work/2026-12-31-pt-0047-eae7a4b39ecc`, diff base `2fa2f2f6efa382ed448f27ffe9a5024a5aae7898`
(registration commit). The branch is pushed at this SHA (verified by
`git ls-remote origin refs/heads/work/2026-12-31-pt-0047*` →
`0ef4467be39219f478c4c9e2fc169c6cacc202cc`). Reviewer: independent; did not write
this work. Requirement: `product-efficiency:product-efficiency-16`, tasks
11.1–11.3.

**Verdict: FAIL.** F1 is blocking and is a false label on the requirement's own
measured surface: the new per-request cache row prints a request delta through
`CacheStats::line()`, which says `scope=cumulative`. Everything else in the
partition holds up, including the size-gate fix and all gates.

**Superseded: this FAIL is closed. Final verdict PASS at
`71e8aafa278cb58952bfae19fe65dab47f75eab7`** — see the re-review section at the
end of this file.

Labels: **[measured]** a command and its output, run in this checkout ·
**[inspected]** quoted source at this SHA · **[arithmetic]** computed from
quoted figures. No device, model, CUDA or NVMe run was made; nothing here
qualifies a device.

## Gates at this SHA [measured]

```
$ cargo fmt --all -- --check                                    exit 0
$ cargo test --locked                  368 passed, 0 failed, 1 ignored, 108 suites
$ cargo test --locked --all-features   634 passed, 0 failed, 138 ignored, 108 suites
$ cargo clippy --locked --all-targets --all-features -- -D warnings     clean
$ cargo test --locked --all-features --test qwen36_tiered_reads
    8 passed, 0 failed   (all eight rows the evidence names)
$ python3 -B .devgate/scripts/regression_check.py --all
    gate-report: regression OK — 27 checked
    its size half reports 3 blocking breaches and 2 scope-gap errors, all in
    paths this diff never touches (below), and reports the base snapshot's
    counts for the files it does touch (below)
```

Default and all-features counts match the record exactly (368 / 634, 108
suites), so the recorded totals are honest. `scripts/check-pushed.py` exits 1
only because the gitignored `.devgate/` tooling checkout is present as
untracked; the push itself is confirmed by ref above.

## Findings, ordered by severity

### F1 — blocking: a request delta is printed under `scope=cumulative`

- `served::report_request_cache` **[inspected]** `src/local_chat_api/served.rs:120-124`
  prints `stats.line()`. `CacheStats::line()` **[inspected]**
  `src/residency/stats.rs:78` hardcodes the literal `scope=cumulative`. Both
  call sites pass the **delta**: `served::request_facts(&…since(&before), "-")`
  at `src/local_chat_api.rs:213` and `:240`, and
  `src/local_chat_api/minicpm5.rs:81`.
- So at every Qwen3.6 and MiniCPM5 request with `RUSTILIO_PROFILE=1` the log
  gains `residency: scope=cumulative hits=<request delta> … req=-`: every keyed
  field carries the delta and the row differs from the Qwen3.8 cumulative line
  only in the trailing `req=-`, so nothing in the line itself says per request
  **[inspected]** `src/local_chat_api/qwen35.rs:114-122`,
  `:183`, `:213`. The Qwen3.8 baseline deliberately keeps the two apart: the
  facts come from `since`, the printed line from the process snapshot.
- The repository has already ruled this exact class a defect:
  `evidence/p42a-ram-tier.md:125` records N-04 — "the counters were unlabelled
  and the record called them per request" → "The line carries
  `scope=cumulative`, and the record says process-cumulative". This commit
  re-introduces it at two new call sites, and the record calls it a cumulative
  line: `evidence/pt0047-qwen36-cache.md` heading "Per-request cumulative
  residency line: wired", plus README "Each request now also prints its own
  cache row".
- Requirement tie: `product-efficiency-16` scenario 2 requires the report to
  give the request delta **beside the unchanged cumulative counters**. No
  cumulative line is emitted by these two listeners, and the delta that is
  emitted claims to be the cumulative one, so the scenario is not met and the
  artifact misleads a log consumer into double counting.
- Required fix (small, local): give the delta row a truthful scope —
  `CacheStats::line_scoped(&self, scope: &str)` with `line()` delegating as
  `line_scoped("cumulative")` (keeps `tests/residency_cache.rs:354` as the
  cumulative contract), and have `report_request_cache` print
  `scope=request`. Then either print the real
  `self.model.residency_stats().line()` after each request in
  `src/local_chat_api.rs` and `minicpm5.rs` (the Qwen3.8 shape) or keep that
  row NOT_RUN, and correct the evidence heading and the README sentence.

### F2 — minor: `tests/gguf.rs` is left over its override and is not reported

`tests/gguf.rs` is 2,539 lines against a 2,500 hard override, and this diff adds
+17 to it (2,522 at base) **[measured]**. The gate's own classifier called with
this diff's touched set reports exactly one blocking breach, this file
**[measured]**. The evidence's "File size" paragraph lists every other touched
file and its count but omits this one. Required: report it, and prefer shrinking
the `quiet_cache` call sites (a 6-line helper plus five four-line call sites)
over leaving a touched file over cap.

### F3 — minor: the new reporting helpers have no test

`cache_facts`, `report_request_cache` and `request_facts` are uncovered
**[measured]** `grep -rn` over `tests/` and `src/` finds only the three call
sites. `served.rs`'s `line()` contract test never exercises them, so neither the
scope label nor the facts mapping is pinned. F1 would have been caught by a
three-assertion unit test. Required: assert the delta row's scope and that the
facts carry exactly `file_bytes`/`cache_hits`/`cache_misses` from `since`.

### F4 — minor: wrong spec id on the new module

`src/minicpm5_identity.rs:1` carries `// spec: product-efficiency-16`
**[inspected]**, but the module is the pinned-identity surface
(`minicpm5-packed-moe-03`); it contains no cache code. The tag was evidently
added to satisfy the "spec line on new modules" rule and it misstates what the
module implements. Required: `// spec: minicpm5-packed-moe-03`.

### F5 — minor: the other adapter's spec line was not extended

`src/minicpm5_graph.rs:1` still carries only `// spec: minicpm5-packed-moe-03`
**[inspected]** although it now holds the cache field, the source opener and the
second constructor; `src/qwen36_generate.rs:1` did get `product-efficiency-16`.
Required for consistency: add the id there too.

### F6 — observation: the MiniCPM5 preparation source is caller-owned

`PreparedMiniCpm5::prepare` takes `source: &mut (impl Read + Seek)`
**[inspected]** `src/minicpm5_graph.rs:136-146`, so the adapter cannot route
preparation through the cache itself; only the served listener does, by passing
`cached_source` (`src/local_chat_api/minicpm5.rs:164-166`). The Qwen3.6 seam owns
its factory and therefore cannot be bypassed. The evidence scopes the claim to
the served path, which is honest; the asymmetry is worth naming so nobody later
reads "every source" as unconditional for MiniCPM5.

### F7 — observation: the SSD reconciliation assertion is bookkeeping, not proof

`tests/qwen36_tiered_reads.rs:182-186` asserts
`bytes_read + ssd_hit_bytes + hit_bytes == miss_bytes + hit_bytes`
**[inspected]**, which is a counter invariant that holds only because every
request length equals the window in that test; the evidence sentence it supports
("so no byte is served both by the artifact and the tier") is stronger than the
identity proves. The genuinely independent assertion is the next one,
`assert_eq!(delta.bytes_read, served)` against the counting cursor
(`:189`). Suggest pointing the record at that assertion.

### F8 — observation: one-line margin on the listener ceiling

`src/local_chat_api.rs` is 1,398 lines against a 1,400 override **[measured]**,
reached by folding two `let` statements into a tuple (`src/local_chat_api.rs:180`,
`:223`). Behaviour is identical (same evaluation order), but the margin is one
edit wide and the file's named submodule split is the real fix.

### F9 — observation: "shared" is per caller-supplied handle

Each listener still builds its own `RangeCache` — the Qwen3.6 one inside
`FileBackedQwen36::prepare` (`src/qwen36_generate.rs:88-93`), the MiniCPM5 one in
`src/local_chat_api/minicpm5.rs:164` — so two listeners report two counter sets.
The evidence states this precisely and claims no measured cross-listener
sharing, which is accepted as recorded.

## Size gate — the fix is real, not a waiver [measured]

| file | base | this SHA | cap |
| --- | --- | --- | --- |
| `src/minicpm5_graph.rs` | 686 | 673 | 700 override |
| `src/minicpm5_identity.rs` | — | 77 | 500 |
| `src/local_chat_api.rs` | 1398 | 1398 | 1400 override |
| `src/local_chat_api/served.rs` | 307 | 335 | 500 |
| `src/qwen36_generate.rs` | 241 | 294 | 300 soft |
| `tests/qwen36_tiered_reads.rs` | — | 281 | 600 |
| `tests/gguf.rs` | 2522 | 2539 | 2500 override (F2) |

The MiniCPM5 overage is fixed by extracting the identity block, not by raising a
cap; the applied override carries a reason and stays visible as a warning. The
moved block is byte-identical to the base apart from one added inner
`use std::io::Read;`, and `pub use crate::minicpm5_identity::{Identity,
PACK_BYTES, PACK_SHA256, REPOSITORY_COMMIT, verify_identity}` keeps
`minicpm5_graph::Identity` and `…::PACK_BYTES` working **[measured]** by diffing
the moved text against `git show 2fa2f2f:src/minicpm5_graph.rs`.

Two gate facts belong to the environment, not this partition: the sweep reports
`src/packed_operators.rs` (1,087 > 1,000), `src/packed_decoder.rs` (665 > 500)
and `tests/placement_streaming.rs` (555 > 500) as blocking, and `crates/` and
`docs/` as out-of-scope errors **[measured]**; none of those paths is in
`git diff --name-only 2fa2f2f..HEAD`. Its per-file counts for the touched files
are the base snapshot's (`served.rs 307`, `minicpm5_graph.rs 686`,
`tests/gguf.rs 2522`), so the table above was measured on disk and with the
gate's own `check_file_sizes`.

## What was verified and accepted

1. **Singular read site.** `qwen36_generate::cached_source`
   (`src/qwen36_generate.rs:70-77`) is the adapter's only source construction
   site: `prepare` opens preparation through it (`:121`) and `start_session`
   every session source (`:148`); the session field is `CachedReader<R>`; the
   session's `residency_stats` reads the same handle (`:257`). No `File::open`
   remains in the adapter **[measured]** by grep. MiniCPM5 replaces
   `std::fs::File::open(&self.artifact)` in `start_session` with
   `cached_source` (`src/minicpm5_graph.rs:231`), and the remaining opens are
   the identity/verify paths the record already scopes out.
2. **Counted, not tautological.** The eight rows move `misses`, `hits`,
   `hit_bytes`, `miss_bytes`, `bytes_read`, `ssd_hits`, `promoted_bytes` and
   `since()` deltas, and the independent checks are real: `bytes_read` equals
   the counting source's own served bytes (`:87`, `:269`), the second pass
   serves 0 artifact bytes (`:101`, `:179`), and `delta.bytes_read == served`
   (`:189`). The recorded negative result — an earlier assertion comparing
   `bytes_read` with `hit_bytes + miss_bytes` and failing 65,536 against
   131,072 — is described honestly in the record and the corrected semantics
   (an SSD-served miss is still a miss counted in `ssd_hit_bytes`) matches the
   implementation **[inspected]** `src/residency/cache.rs:181-182`, `:216-218`.
3. **`ServedFacts` additive only.** The struct is untouched; both adapters fill
   exactly `file_bytes`/`cache_hits`/`cache_misses` from `since`, the same three
   keys the Qwen3.8 path fills (`qwen35.rs:104-106`); no field renamed, removed
   or added **[measured]** by diff.
4. **The quiet cache does not weaken the rollback row.** `RangeCache::new(0, 1)`
   takes the bypass branch (`cache.rs:185-190`): no fill, no read-ahead, error
   propagated unchanged. `tests/gguf.rs` keeps both assertions
   (`fault_count == 1`, `:1524`) and the original error string (`:1521`,
   `:1551`) **[measured]** by diff; the test doubles implement the `End(0)` seek
   `CachedReader::new` performs (same file, `:1372-1379`).
5. **Traps.** Zero budget stays honest and still counts (`tests/…:256-270`); no
   `unsafe` in the diff; no dependency change (`Cargo.toml`/`Cargo.lock` absent
   from the diff); `// spec: product-efficiency-16` is on the new test module
   (see F4/F5 for the two mis-stated spec lines).
6. **Evidence and README hygiene.** `[measured]`/`(measured)` sections and
   NOT_RUN rows with owner and blocker are present; no hostname, user name,
   personal path or private address appears in the record **[measured]** by
   grep for `/home/`, `/mnt/`, `user00`, `localhost` and dotted quads; no device,
   qualification, NVMe-latency or P5 claim is made and the record says so
   explicitly. The closure row stays `PARTIAL` + "NOT_RUN until PT-0047's
   evidence is reviewed", task boxes 11.1–11.3 are unticked, and the
   traceability row still reads "Implementation on PT-0047 … NOT_RUN"
   **[inspected]** — nothing was pre-ticked.
7. **Naming.** `src/minicpm5_identity.rs` is a single-model module and carries
   its model name; `served::request_facts`/`cache_facts` are cross-model helpers
   with no model facts; the two adapters share no adapter file; the duplicated
   `cached_source` is per adapter by design. Rule respected.

## Required before this partition can be accepted

1. **F1** — scope the delta row truthfully (`scope=request` or equivalent) and
   either publish the real cumulative line from these listeners or keep it
   NOT_RUN; correct the evidence heading and the README sentence. Re-run the
   gates and quote the new report lines.
2. **F2** — report `tests/gguf.rs` (2,539 vs its 2,500 override, +17 here) in the
   evidence's size paragraph and bring the touched file back under cap.
3. **F3** — add a unit test for `request_facts`/`report_request_cache`
   (scope label + the three facts).
4. **F4, F5** — correct the two spec lines.

F6–F9 are observations: record them or accept them, they block nothing.

---

## Re-review at `71e8aafa278cb58952bfae19fe65dab47f75eab7` — verdict PASS

Re-reviewed SHA: `71e8aafa278cb58952bfae19fe65dab47f75eab7` ("Reconcile the
tests/gguf.rs size cap with the cache window"), tree clean, branch
`work/2026-12-31-pt-0047-eae7a4b39ecc`, pushed at this SHA
(`git ls-remote` → `71e8aafa278cb58952bfae19fe65dab47f75eab7`). Two commits since
the failed review: `2b4445c` ("Scope the request cache row and publish the
cumulative row beside it") and `71e8aaf`. Same diff base
`2fa2f2f6efa382ed448f27ffe9a5024a5aae7898`.

**Verdict: PASS.** F1 is closed, the four minors are closed, and nothing
regressed. One merge note (N1) and the untouched observations (F6, F8, F9)
remain; none of them is a defect in this tree.

### F1 — closed at `2b4445c`

- `served::request_line` **[inspected]** `src/local_chat_api/served.rs:122-149`
  builds the row itself and its literal is
  `residency-request: scope=request req={req} …`; it never passes a delta to
  `CacheStats::line()`. `report_request_cache(now, before, req)`
  **[inspected]** `:152-157` prints that row and then `now.line()`, the real
  post-request cumulative snapshot, both under the same `served_recording()`
  gate the two listeners already used.
- All three call sites pass `(now, before)` **[measured]**:
  `src/local_chat_api.rs:213`, `:240`, `src/local_chat_api/minicpm5.rs:82`.
- `scope=cumulative` is now emitted by exactly one place, the cumulative line
  itself **[measured]** `grep -rn "scope=cumulative" src/` → `src/residency/stats.rs:78`
  (plus the assertion at `served.rs:392`). No site prints a delta under it, so
  the N-04 class is not present. The Qwen3.8 baseline is unchanged and still
  prints the cumulative line from the process snapshot
  (`src/local_chat_api/qwen35.rs:114-122`).
- Requirement scenario 2 is now met as written: the delta is published beside
  the unchanged totals rather than as them.

### Prior minors — closed

| prior | closure at this SHA |
| --- | --- |
| F2 `tests/gguf.rs` over cap and unreported | reported in the record with the true figures (2,522 base, +12, 2,534 now) and reconciled as a reasoned override (Sec. "Size cap reconciliation" below) |
| F3 no helper tests | three tests added and passing (below) |
| F4 wrong spec id on the new module | `src/minicpm5_identity.rs:1` now `// spec: minicpm5-packed-moe-03`, the binding the moved code carried |
| F5 adapter spec line not extended | `src/minicpm5_graph.rs:1` now `minicpm5-packed-moe-03, product-efficiency-16` |

The three tests do assert what they claim **[measured]** `src/local_chat_api/served.rs:384-427`:
`the_request_row_is_scoped_to_the_request` pins the `scope=request req=` prefix,
the tier key order and the absence of `scope=cumulative`;
`the_cumulative_row_is_unchanged_beside_the_request_row` pins the cumulative
literal and that it carries no `req=`;
`the_facts_carry_exactly_the_request_delta` pins `file_bytes`/`cache_hits`/
`cache_misses` to the same `since` values and that nothing else is filled.

### Size cap reconciliation (was F2) — reasoned, in the documented place

`.guardrails/scope.json` raises only `tests/gguf.rs` from 2500 to 2600 with a
reason that matches the tree **[measured]**: 2,534 lines at this tip, 2,522 at
the base, +12 from this window, cap strictly above the current count, parser
split named as the follow-up. With the diff's touched set the gate's own
classifier reports **no blocking breach** and lists only `overridden` warnings
(`tests/gguf.rs` 2,534/2,600, `src/local_chat_api.rs` 1,398/1,400,
`src/minicpm5_graph.rs` 673/700). `python3 -B .devgate/scripts/gen-checksums.py
verify --repo .` → `VERIFY OK — 124 checksums match`, exit 0. The diff changes
no other guardrail, cap or gate configuration.

### Gates at this SHA [measured]

```
$ cargo fmt --all -- --check                                    exit 0
$ cargo test --locked                  368 passed, 0 failed, 1 ignored, 108 suites
$ cargo test --locked --all-features   637 passed, 0 failed, 138 ignored, 108 suites
$ cargo clippy --locked --all-targets --all-features -- -D warnings     clean
$ cargo test --locked --all-features --lib served
    7 passed (the 3 new helper tests among them)
$ python3 -B .devgate/scripts/regression_check.py --all
    gate-report: regression OK — 27 checked
$ python3 -B .devgate/scripts/gen-checksums.py verify --repo .
    VERIFY OK — 124 checksums match
```

368 and 637 match the record exactly (637 = 634 + the 3 helper tests). The two
independent runs used separate target directories, so the counts are not a warm
cache artefact.

### N1 — merge note (not a defect here)

The request row stops at `window_bytes=` **[inspected]**
`src/local_chat_api/served.rs:124`, while PT-0048's `CacheStats::request_line`
**[inspected]** `src/residency/stats.rs:126` in that lane carries one more key,
`read_ahead_bytes=`. Every earlier key and its order are identical, and the
occupancy keys are excluded by both lanes for the same reason. `read_ahead_bytes`
does not exist in this tree's `CacheStats`, so the omission is unavoidable here
and cannot be "documented" beyond what the record already says ("reconcile at
merge with the sibling's version of the same name"). It is harmless for a
`key=value` consumer and only matters to a positional parser.

The two lanes also export the same name with different signatures — this branch
`report_request_cache(now, before, req)` printing two rows, the sibling
`report_request_cache(stats, req)` printing one. At merge keep the sibling's
`CacheStats::request_line` (it owns the extra key) and have this branch's helper
delegate to it and keep printing the cumulative row beside it. Name the missing
key in the merge note so the join does not silently drop it.

### F6, F8, F9 — unchanged and accepted

F6 (MiniCPM5 preparation source is caller-owned) and F9 (each listener builds its
own `RangeCache`) are documented in the record exactly as they are; F8 (1,398
against the 1,400 override) is untouched and stays a named follow-up. F7 was
adopted: the record now calls the SSD identity counter bookkeeping and points at
`delta.bytes_read == served` as the independent assertion.

### Merged-tip confirmation at `ec28ec80fb687834ea06884778c1f138014266ba` — verdict PASS

Confirmed at the merged tip: `ec28ec80fb687834ea06884778c1f138014266ba` ("Merge
origin/main into the PT-0047 branch") — tree clean at that SHA, branch
`work/2026-12-31-pt-0047-eae7a4b39ecc` pushed at it (`git ls-remote`), with
`4ff41ba` (PT-0048) and the prior verdict `71e8aaf` both ancestors of HEAD. The
combined diff against each parent was read; no PASS item regressed. This
paragraph is the only working change in the checkout.

1. **The seam is intact.** `qwen36_generate::cached_source`
   (`src/qwen36_generate.rs:70-77`) is still the adapter's only source
   construction site (`:121`, `:148`), the session source is still
   `CachedReader<R>`, and MiniCPM5 still opens through its `cached_source`
   (`src/minicpm5_graph.rs:231`, `src/local_chat_api/minicpm5.rs:166`). No
   `File::open` bypass in either adapter **[measured]** by grep over
   `src/local_chat_api/` and both graph modules.
2. **The facts are unchanged.** `ServedFacts` gains no field; Qwen3.8 fills
   exactly `file_bytes`/`cache_hits`/`cache_misses` from
   `residency_stats().since(&before.cache)` (`src/local_chat_api/qwen35.rs:78`,
   `:104-106`) and `served::cache_facts` is the same mapping from `since`.
3. **The quiet cache still proves the rollback.** `RangeCache::new(0, 1)` takes
   the bypass branch (`src/residency/cache.rs:190-197`, `len > self.fill_len()`),
   and `tests/gguf.rs` keeps `fault_count == 1`/`2` and both original error
   strings (`:1514-1521`, `:1544-1551`) **by diff** — PT-0048's window change
   touches no line of that test, so its meaning is unweakened.
4. **Two rows, every lane.** One `residency-request: scope=request` row and one
   `residency: scope=cumulative` row per request: Qwen3.6 complete and stream
   (`src/local_chat_api.rs:213`, `:240`), MiniCPM5 complete and stream
   (`src/local_chat_api/minicpm5.rs:104`, `:143` via `:82`), Qwen3.8 complete and
   stream (`src/local_chat_api/qwen35.rs:185`, `:215` via `:124`). Each lane
   reaches the printer exactly once, and
   `served::report_request_cache(now, before, req)` is the only printer
   **[measured]** `grep -rn "println!"` over the four files. Qwen3.8's old
   `hits + misses > 0` quiet gate is gone, so a request that read nothing prints
   zeros instead of silence — a behaviour change the record states, not a
   defect.
5. **One formatter.** The local `served::request_line` is deleted; the only
   builder is `CacheStats::request_line` (`src/residency/stats.rs:124`), whose
   key list is byte-identical to PT-0048's literal in
   `tests/cache_attribution.rs:177-179`, `read_ahead_bytes=` last. No duplicate
   or divergent builder remains **[measured]** `grep -rn "residency-request" src/`.
6. **The size entry and merge note are honest.** `tests/gguf.rs` is 2,534 lines
   on disk against the 2,600 override whose reason names 2,522 base, +12 from
   this window and the landing tip (`.guardrails/scope.json:92-95`); the merge
   added no line to it. `evidence/pt0047-qwen36-cache.md:204-242` states the
   unified formatter, the single reporter, the gate change, the row count and
   the post-merge counts, all of which this run reproduces.

### Gates at `ec28ec8` [measured]

```
$ cargo fmt --all -- --check                                    exit 0
$ cargo test --locked                  375 passed, 0 failed, 1 ignored, 109 suites
$ cargo test --locked --all-features   644 passed, 0 failed, 138 ignored, 109 suites
$ cargo clippy --locked --all-targets --all-features -- -D warnings     exit 0
$ cargo test --locked --all-features --lib served     7 passed (3 helper tests among them)
```

375 and 644 match the merged record exactly. The 7 tests between 637 and 644 are
PT-0048's: six in `tests/cache_attribution.rs` and one in
`tests/residency_gather.rs`. One note, not a blocker: `README.md:200` still reads
"all-features suite 637 passing" on the PT-0047 milestone line — true at
`71e8aaf`, 644 at this tip; the evidence merge note carries the current figure.

### Process observation (for the lead, not a code finding)

This review file, left uncommitted by the reviewer as the handoff requires, was
committed by the writer at `2b4445c`. Its content was not altered **[measured]**
by reading the committed file against the reviewed text, but the reviewer's
verdict now travels as author-side content. A re-review is appended rather than
rewritten so the history stays legible.
