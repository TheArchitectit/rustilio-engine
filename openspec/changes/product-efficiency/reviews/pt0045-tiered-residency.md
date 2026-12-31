# PT-0045 / SL-0044 review — tiered RAM+SSD residency

Re-reviewed SHA: `f07e0e1b487ca5b7dc385723c06f0bbcc70c9909` ("Bound the SSD tier
and reconcile its counters"), diff base `origin/main` =
`b86aefc310daa0919b6e9700b4032d8a6f4deb1c`. First review: `6aba331` (below,
§"Prior findings"). Reviewer: independent (did not write this work). Branch
`work/2026-12-31-pt-0045-0c3cc8cccd5c`.

**Verdict: PASS.** F1–F5 (blocking/major) and F6–F8 (medium) are closed at this
SHA. Five new non-blocking findings (N1–N5) come from the compaction work; none
of them loses or mis-serves a byte, and each fails closed.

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

Two early returns leave `self.entries`/`used` describing ranges the store no
longer holds: the per-entry `reread(...)?` loop (`ssd.rs:167-175`) discards every
already-reread entry from the store map, and the re-spill loop on the error path
(`ssd.rs:187-195`) returns before restoring the map if a re-spill itself fails.
Every later `promote`/`discard` for such a key then fails with `UnknownSegment`,
and the failure propagates into `read_through`, so the tier stops serving. It is
fail-closed and no byte is mis-served, but the entry map is now a claim the tier
cannot honour. Save the map first, or drop the affected entries from `entries`
and `used` on every error path.

### N2 — the ceiling bounds each file, not peak disk usage **[inspected]**

`write_compacted` writes the whole live set to a second file before the rename
(`ssd.rs:206-247`), so a compaction transiently needs up to `2 × ceiling` on the
filesystem. The evidence says "the declared budget bounds both logical occupancy
and file length", which is true per file and silent about the transient. A tier
pointed at a filesystem sized to exactly `ssd_bytes` will still fail the
compaction, and then every demotion.

### N3 — LQ-022 does not verify the artifact identity it relies on **[inspected]**

`tests/tiered_prepare.rs` opens `RUSTILIO_Q35_MODEL` directly instead of through
`tests/support/live_lane.rs`, so a live run proves the tier changes no arithmetic
for *whatever* file that variable names, not for the pinned SHA-256. `LQ-022` is
a HOLD row, so this is not a contradiction today, but the evidence's "the pinned
Qwen3.8 2B Q6_K artifact" is the harness's assumption, not its check.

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
