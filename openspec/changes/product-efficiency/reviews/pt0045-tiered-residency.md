# PT-0045 / SL-0044 review — tiered RAM+SSD residency

Re-reviewed SHA: `f07e0e1b487ca5b7dc385723c06f0bbcc70c9909` ("Bound the SSD tier
and reconcile its counters"), diff base `origin/main` =
`b86aefc310daa0919b6e9700b4032d8a6f4deb1c`. First review: `6aba331` (below,
Sec. "Prior findings"). Reviewer: independent (did not write this work). Branch
`work/2026-12-31-pt-0045-0c3cc8cccd5c`.

**Final SHA: `80d94e437fc8dd4d457a001fde4d49da969187f2` — verdict PASS stands.**
See Sec. "Final-SHA confirmation" at the end. F1–F5 (blocking/major) and F6–F8
(medium) are closed at `f07e0e1`, three of the five compaction findings (N1
partly, N2, N3) are closed or documented at `efec0fd`, and N4–N5 are naming
observations. Nothing found at any SHA loses or mis-serves a byte.

Labels: **[inspected]** quoted source at the SHA · **[measured]** a command and
its output, run in this checkout · **[arithmetic]** computed from quoted figures.
No rebuild, wrapped gate, CUDA run, device run or model run was performed by this
review: the `626 passed` / Clippy figures are the writer's recorded claim, not
reproduced here. The gates below are the ones that need no build.

## Gates at this SHA

```
$ python3 -B scripts/check-pushed.py
PASS: f07e0e1b487c is pushed; the checkout is clean                      (exit 0)
$ python3 -B scripts/check-release.py
PASS count=3 limit=5 remaining=2 latest=v0.1.0-alpha.75 \
     head=f07e0e1b487ca5b7dc385723c06f0bbcc70c9909 next=v0.1.0-alpha.76  (exit 0)
$ git ls-remote origin refs/heads/work/2026-12-31-pt-0045*
…f07e0e1b487ca5b7dc385723c06f0bbcc70c9909  refs/heads/work/2026-12-31-pt-0045-0c3cc8cccd5c
$ git rev-parse v0.1.0-alpha.75^{commit}
bb2a4690a74fe6674ade0ebd8cfbebc3c9f76dea                                alpha.75 at bb2a469
$ python3 -B scripts/slices-tracker.py | diff - openspec/slices/tracking.md   (identical)
$ python3 -B scripts/check-openspec-sync.py   gate-report: OK — 22 checked
$ python3 -B tests/test_slices_tracker.py     12 tests OK
$ python3 -B tests/test_installer.py          7 tests OK
```
## Closure of the prior findings

| prior | what it was | closure at `f07e0e1` | state |
| --- | --- | --- | --- |
| F1 | branch local-only | pushed at the reviewed SHA; `check-pushed` PASS **[measured]** | CLOSED |
| F2 | release candidate gate failed; no `alpha.75` tag | tag `v0.1.0-alpha.75` = `bb2a469`; `check-release` PASS `count=3 latest=v0.1.0-alpha.75` **[measured]** | CLOSED |
| F3 | ceiling bounded live bytes, not the file | `SsdTier` now tracks `file_len` and compacts before a write would pass the ceiling; churn test asserts `metadata().len() <= 64` and `ssd_spilled_bytes > demoted_bytes` **[inspected]** | CLOSED |
| F4 | superseded entries dropped uncounted; tier counters unsurfaced | `discard` counts `discarded_ranges`/`discarded_bytes`; `SpillStats` surface as `ssd_spilled/reread_*`; identity asserted in the churn test and reconciled in the evidence **[inspected, arithmetic]** | CLOSED |
| F5 | promotion consumed the entry before a fallible eviction | `evict_to(entry_len)` runs first, then `promote_ssd_entry`; `ssd.rs` fault-injection test proves a write failure leaves the range resident **[inspected]** | CLOSED |
| F6 | parity claim on an uncommitted harness | `tests/tiered_prepare.rs` tracked as row `LQ-022` (pin `qwen35-q6k`, cell `cpu-reference-q35`, `opt_in`, blocker, budget) with the `live-lane LQ-022` marker the policy test joins on **[inspected]** | CLOSED |
| F7 | pair refusal, SSD plan budget and write failure untested | `the_ssd_pair_is_all_or_nothing` (5 cases), `the_plan_declares_a_configured_ssd_budget`, `an_injected_write_failure_keeps_the_range_resident` **[inspected]** | CLOSED |
| F8 | new modules carried no spec binding | `// spec: product-efficiency-14` on `cache.rs`, `plan.rs`, `ssd.rs`, `stats.rs`, `tests/tiered_prepare.rs`; `mod.rs` extended **[inspected]** | CLOSED |

Verified arithmetic in the evidence **[arithmetic]**: 1,592,233,984 − 57,409,536 −
6,959,104 = 1,527,865,344 and 1,627,164,672 − 92,143,616 − 7,024,640 =
1,527,996,416, both equal to the reported `ssd_used_bytes`. `ssd_spilled_bytes`
equal to `demoted_bytes` in both runs is consistent: neither run compacted. The
test total is consistent too: 622 + 2 (`residency_cache`) + 1 (`ssd.rs`) + 1
(`settings.rs`) = 626, and `tests/residency_cache.rs` holds 19 tests **[measured]**.

## New findings (non-blocking)

### N1 — `compact()` does not restore its entry map when it fails **[inspected]**

*Partly closed at `efec0fd`* (`ssd.rs:167-182`): the per-entry reread loop now
re-spills every already-read entry before returning, so the entry map, `used` and
the store agree again after a reread failure. Two narrow remainders:

- the re-spill on that path updates neither `file_len` nor (on failure) the map:
  if a re-spill itself fails it is ignored (`let _ =`), and if it succeeds the
  physical file has grown by the re-spilled bytes while `file_len` has not, so a
  later demote can pass the `file_len + len > ceiling` test with the file already
  past the ceiling. It resynchronises at the next successful compaction
  (`file_len = saved_bytes`), so the drift is bounded and self-correcting;
- the older error path in `write_compacted`'s caller still restores the map only
  if every re-spill succeeds (`ssd.rs:187-200`), unchanged from `f07e0e1`.

Every later `promote`/`discard` for a key the store no longer holds fails with
`UnknownSegment`, and the failure propagates into `read_through`, so the tier
stops serving. Still fail-closed and no byte is mis-served.

### N2 — the ceiling bounds each file, not peak disk usage **[closed at `efec0fd`]**

`write_compacted` writes the whole live set to a second file before the rename
(`ssd.rs:216-262`), so a compaction transiently needs up to `2 × ceiling`. The
evidence now says so in plain words ("the filesystem needs temporary headroom up
to twice the ceiling"). A tier on a filesystem sized to exactly `ssd_bytes` still
fails its first compaction and then every demotion, but that is now a documented
operating requirement rather than an undocumented surprise.

### N3 — LQ-022 did not verify the artifact identity it relies on **[closed at `efec0fd`]**

`tests/tiered_prepare.rs` now takes its path from `live_lane::acquire("LQ-022")`,
which verifies the pinned size and SHA-256 through `HostSources` before the path
is used, and the evidence says so. The literal `RUSTILIO_Q35_MODEL` read is kept
deliberately so the static live-lane detector still classifies the test as the
row it declares.

### N4 — the plan line still calls a budget "backing" **[inspected]**

`TierPlan::ssd_backing_bytes` is the declared ceiling (`plan.rs:44`); `CacheStats`
now prints `ssd_used_bytes` for live occupancy, so the two log keys no longer
collide on the stats side, but the plan key still names a budget with the word
used for occupancy. The plan test pins the value, so a rename is cheap.

### N5 — `ssd_used_bytes` now names two different quantities across structs **[inspected]**

`RouteBudget::ssd_used_bytes` (`route.rs:496`) is route-admission occupancy,
`CacheStats::ssd_used_bytes` is cache-tier occupancy. Both appear in logs beside
the same tier name. Not a defect; a naming collision that will read wrong in a
post-mortem.

## Prior findings as recorded at `6aba331` (superseded)

The first review returned **FAIL** at `6aba33162c793c71da3ae94f3ebc014f0a92988a`
on F1 (`check-pushed` exit 1: "commit 6aba33162c79 is not on any remote branch"),
F2 (`check-release.py --candidate v0.1.0-alpha.75` exit 1: "the note is unchanged
from HEAD's first parent"), F3 (append-only spill file: the declared ceiling
bounded live bytes only, and the file grew to total-ever-spilled), F4
(`demoted − promoted − discarded` undecidable; `SpillStats` never surfaced), and
F5 (promotion consumed the entry before a fallible eviction), with F6–F8 medium
(uncommitted parity harness, missing tests, missing spec bindings). That verdict
stands as the record for that SHA; every item is closed above.

## Residual limits

- This review inspected code, tests, the manifest and the evidence; it did not
  build, so a compile or Clippy break would not have been caught here.
- No device, NVMe, driver or P5 row is claimed, and the evidence continues to say
  so in three places.
- Unchanged from the first review and still true: no per-tensor placement policy,
  no real-NVMe latency or endurance claim, Qwen3.6's adapter uncached, and
  per-route attribution at tier boundaries still open.

## Final-SHA confirmation — `efec0fd499f788d32faae75fe2090825235f4e57`

**Verdict: PASS.** One commit since `f07e0e1` (`Harden SSD compaction and verify
the live-lane artifact`), five files, no behavioural change on any non-error
path. Reviewed in full; the tree is clean and the branch is pushed at this SHA.

Gates **[measured]**, re-run at the final SHA:

```
$ python3 -B scripts/check-pushed.py
PASS: efec0fd499f7 is pushed; the checkout is clean                       (exit 0)
$ python3 -B scripts/check-release.py
PASS count=4 limit=5 remaining=1 latest=v0.1.0-alpha.75 \
     head=efec0fd499f788d32faae75fe2090825235f4e57 next=v0.1.0-alpha.76   (exit 0)
$ git ls-remote origin refs/heads/work/2026-12-31-pt-0045*
…efec0fd499f788d32faae75fe2090825235f4e57  refs/heads/work/2026-12-31-pt-0045-0c3cc8cccd5c
$ python3 -B scripts/slices-tracker.py | diff - openspec/slices/tracking.md   (identical)
$ python3 -B scripts/check-openspec-sync.py   gate-report: OK — 22 checked
$ python3 -B tests/test_slices_tracker.py 12 OK · tests/test_installer.py 7 OK
```

What changed, and that it is not a regression:

- **Compaction reread-failure path** (`ssd.rs:167-182`): the already-read entries
  are re-spilled before the error returns, so `entries`, `used` and the store agree
  again. Re-read of the diff: the success path, the `entries.is_empty()` truncate
  path and `write_compacted` are byte-identical to `f07e0e1`, so the churn test's
  ceiling and identity assertions are untouched. Two narrow remainders stand, both
  recorded under N1 (no `file_len` update or fallback on that path; the
  `write_compacted` re-spill still best-effort) and both self-correcting at the
  next successful compaction.
- **LQ-022** (`tests/tiered_prepare.rs`): the artifact now comes from
  `live_lane::acquire("LQ-022")`, which verifies the pinned size and SHA-256. The
  literal `RUSTILIO_Q35_MODEL` read is kept so the static detector still joins the
  test to its manifest row; the row, marker, pin, cell, opt-in flag, blocker and
  budget are unchanged, so `every_live_test_is_marked_and_has_exactly_one_row`
  keeps its join in both directions.
- **`tests/support/live_lane.rs`**: a module-scoped `#![allow(dead_code)]` for the
  now-shared module. It hides dead code inside that one support module only; no
  library or product source is covered.
- **Evidence**: the 2×-ceiling headroom and the `acquire` verification are written
  down; the counter identity, the demotion/promotion figures and the
  no-NVMe/no-device disclaimers are unchanged and still reconcile **[arithmetic]**.

N4 and N5 remain open naming observations, as recorded above. Nothing at this SHA
changes a served byte, a counter, a ceiling decision on a healthy tier, the spec
binding or the release record, so the PASS at `f07e0e1` carries forward unchanged.

## Final-SHA confirmation — `80d94e437fc8dd4d457a001fde4d49da969187f2`

**Verdict: PASS — no code behaviour changed since `efec0fd`.** The only `src/`
change is a rustdoc link in `with_device`'s doc comment (`plan.rs:54-58`,
``[`Route::admit`]`` → `` `RouteRun::admit` ``); the rest of the range is the
evidence line for the wrapped gate and `bebef45`, which already carried the
release record and this note. Re-run at this SHA **[measured]**: `check-pushed`
PASS (`80d94e437fc8 is pushed; the checkout is clean`), tracker regenerates
`tracking.md` identically, `check-openspec-sync` OK. A doc comment cannot alter a
demotion, a promotion, a counter, a ceiling decision or the churn test.

Recorded landing precondition, not a code defect: `check-release.py` exits 1 at
this SHA in both modes — `FAIL: HEAD README: heading is '## Latest alpha:
v0.1.0-alpha.76', expected '## Latest alpha: v0.1.0-alpha.75'` and `FAIL:
candidate README: the note is unchanged from HEAD's first parent` — because the
alpha.76 record landed in `bebef45` and no `v0.1.0-alpha.76` tag exists locally or
on origin. Cutting the tag at `bebef45` (first-parent, contiguous after alpha.75,
carrying the matching section) satisfies the plain gate; until then the gate
blocks the push. Same shape as F2, one release record later.

