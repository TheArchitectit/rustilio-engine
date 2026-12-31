# PT-0045 / SL-0044 review — tiered RAM+SSD residency

Reviewed SHA: `6aba33162c793c71da3ae94f3ebc014f0a92988a` (diff base `origin/main` = `b86aefc310daa0919b6e9700b4032d8a6f4deb1c`, 5 commits, 35 files).
Reviewer: independent (did not write this work). Branch: `work/2026-12-31-pt-0045-0c3cc8cccd5c`.

**Verdict: FAIL.** Two pre-push gates fail at the reviewed SHA (F1, F2) and the
declared SSD ceiling does not bound the one resource it names (F3).

Labels: **[inspected]** quoted source at the SHA · **[measured]** a command and
its output, run in this checkout · **[arithmetic]** computed from quoted figures.
No rebuild, wrapped gate, CUDA run, device run or model run was performed by this
review: every test/Clippy figure below that is not marked [measured] is the
writer's recorded claim, not reproduced here.

---

## Blocking findings

### F1 — the branch is local-only; `check-pushed` fails at the reviewed SHA **[measured]**

```
$ python3 -B scripts/check-pushed.py
FAIL: local-only work; commit and push before running checks
  - commit 6aba33162c79 is not on any remote branch        (exit 1)
```

`git ls-remote origin 'refs/heads/work/2026-12-31-pt-0045*'` returns nothing;
`origin/main` is still `b86aefc`. `CLAUDE.md` ("Never leave a commit local-only")
and `scripts/check-local.sh` (gate 1, before the release dispatch) both refuse
this state, so no local gate result for this branch can be reproduced.

Required fix: push the `work/` branch, verify the ref's new SHA equals
`6aba331`, re-record the evidence at that SHA.

### F2 — the release cadence gate fails at the reviewed SHA **[measured]**

```
$ python3 -B scripts/check-release.py --candidate v0.1.0-alpha.75
FAIL: candidate README: the note is unchanged from HEAD's first parent   (exit 1)
$ python3 -B scripts/check-release.py
FAIL: HEAD README: heading is '## Latest alpha: v0.1.0-alpha.75', expected '## v0.1.0-alpha.74'  (exit 1)
```

The `## Latest alpha: v0.1.0-alpha.75` block and the `Verify:` line claiming
"passes at the tagged commit with … `latest=v0.1.0-alpha.75`" arrived in
`bb2a469`/`93799c8` (mid-branch), not in the tip. `--candidate` requires the
release note to change against HEAD's first parent, and no `v0.1.0-alpha.75` tag
exists (`git ls-remote --tags origin` ends at `df52c85 … alpha.74`). The window
is 10 first-parent commits after `alpha.74` against `max_changes: 5`
**[measured] `git rev-list --count alpha.74..HEAD`]**, so the cut is mandatory
and must land in the final commit together with the tag.

Required fix: cut the release record and the tag in the landing commit (reset the
mid-branch README bump, or re-cut the note at the tip), then re-run the gate.

## Major findings

### F3 — the SSD byte ceiling does not bound the spill file **[inspected, arithmetic]**

`SsdTier::open` truncates once and `SpillStore` appends at a monotonically
increasing `next_offset`; `discard`, `discard_overlapping` and `promote` drop
entries from the map but never truncate, compact or reuse an extent
(`src/residency/spill.rs:105-190`, `src/residency/ssd.rs:20-45,71-110`).
`used` — the only thing compared to `ceiling` — counts live entries.
The file on disk therefore grows to the total ever spilled. The evidence shows it:
1,592,233,984 B demoted against 1,527,865,344 B live in the first measured run,
and the file is never shrunk **[arithmetic, evidence lines 74-89]**. With a small
`ssd_bytes` the file passes the declared budget immediately and keeps growing
until `ENOSPC`, at which point every RAM miss fails (F5's fail-closed path) and
the run dies. `TierPlan` then prints that same ceiling as `ssd_backing_bytes`,
so an operator sizes the filesystem from a number the file may exceed without
bound.

Required fix: reclaim space (reuse/compact on discard, or truncate at a
high-water mark), and add a test that the file's length stays within the declared
ceiling across demote/discard/promote churn.

### F4 — superseded SSD entries are dropped with no counter, so the counters do not reconcile **[inspected, arithmetic]**

On a RAM fill, `read_through` calls `ssd.discard_overlapping(start, end)`
(`cache.rs:221`); those bytes leave the tier with no `discarded_ranges`/
`discarded_bytes` increment and are not counted by `SpillStore` either (`discard`
is deliberately uncounted). The identity an operator needs is therefore
`demoted − promoted − discarded = backing`, with `discarded` unavailable.
The evidence's own two runs show the gap: 1,592,233,984 − 57,409,536 =
1,534,824,448 against `ssd_backing_bytes=1,527,865,344` (6,959,104 B), and
1,627,164,672 − 92,143,616 = 1,535,021,056 against `1,527,996,416` (7,024,640 B)
**[arithmetic]**. The spec scenario "Tier counters reconcile … with the tier's
own transfer counters" (`spec.md`, product-efficiency-14) has no reader at all:
`SsdTier::store.stats()` (`SpillStats`) is never called anywhere in `src/`.

Required fix: count discards (and any other silent drop), surface the tier's own
`SpillStats`, and add a test that asserts the identity closes.

### F5 — the promotion arm consumes the SSD entry before an eviction that can fail **[inspected]**

`promote_ssd` removes and decrements the entry, then `evict_to` runs
(`cache.rs:174-179`). If that eviction fails (F3's ceiling or a write error), the
error propagates: the promoted bytes are dropped, the promotion is still counted,
`ssd.used` is already lower, and the read fails. No artifact bytes are lost, so
this is not data loss — but it is the one path where the tier silently loses a
range it had, and it is the arm the fail-closed test does not cover.

Required fix: demote/restore or re-spill the promoted entry on failure (or defer
the promotion counter until the insert succeeds), and extend
`a_full_ssd_tier_keeps_the_range_resident_and_fails_closed` to the promotion arm.

## Medium findings

### F6 — the strongest correctness claim rests on an uncommitted harness **[inspected]**

Evidence §Correctness states the tier-on/off hidden-row parity ("1 passed in
5.66 s") came from a "temporary live-lane harness (not committed)". That is the
claim this partition most needs reproduced, and it cannot be re-run from the tree.
The evidence is honest about the gap; the requirement is not yet met by a tracked
procedure.

### F7 — three claimed behaviors have no test **[inspected]**

- SSD **write** failure: only the ceiling arm is tested
  (`tests/residency_cache.rs:262-278`); nothing exercises an unwritable sink
  (`/dev/full` would do it portably).
- `ssd_path`/`ssd_bytes` **pair refusal**: implemented twice
  (`settings.rs:149-153`, `settings_ui/store.rs:50-54`) and never asserted; the
  settings test only posts the all-empty pair.
- `TierPlan` reporting a **non-zero SSD budget**: only the live plan line in the
  evidence covers it; `the_plan_declares_each_tier_before_the_first_read` pins
  `ssd_backing_bytes=0`.

### F8 — the four new modules carry no `spec` binding **[inspected]**

`cache.rs`, `plan.rs`, `ssd.rs` and `stats.rs` open with a `//!` doc line; all
seven pre-existing `src/residency/` files open with `// spec: product-efficiency-…`,
and `mod.rs` was not extended with `product-efficiency-14`. The implementation
audit binds requirement rows to code through that line.

## Low findings

### F9 — `ssd_backing_bytes` means two different quantities

`TierPlan::ssd_backing_bytes` is the declared ceiling (`plan.rs:43`), while
`CacheStats::ssd_backing_bytes` is live occupancy (`cache.rs:63`). Both print
under the same key in the same log stream.

### F10 — promotion clones the whole range **[inspected]**

`data.clone().into_boxed_slice()` (`cache.rs:187`) transiently holds two copies of
the entry beside the RAM budget.

### F11 — history and ledger hygiene

`bb2a469` and `93799c8` are the same change committed twice and merged by
`a9b75c8` (message explains why; content is identical, so the merge is clean).
The claim event records `"slice": "PT-0045"` where the slice id is `SL-0044`
(`refs/claims/ledger:partitions/PT-0045.jsonl`).

---

## Verified good **[inspected]** (with the SHA and the file that pins it)

1. **Demotion writes once, promotion returns the same bytes, including a read
   starting inside a demoted window.** `SsdTier::demote` spills one entry per
   range; `covering` matches any read inside the entry, not only its start key;
   `promote` re-reads exactly the recorded length. Pinned by
   `an_evicted_range_demotes_to_ssd_and_promotes_with_identical_bytes` and
   `a_read_inside_a_demoted_window_promotes_that_window` (offset 8 into the
   0..16 window), and by the retained negative result in the evidence.
2. **RAM hits/misses and `bytes_read` are correct.** A promoted read counts a
   RAM miss, an SSD hit and no `bytes_read`; both tests assert `bytes_read`
   unchanged across the promotion. Stale copies cannot answer a read: every fill
   discards overlapping RAM and SSD ranges before it inserts.
3. **Ceiling refusal keeps the range resident and errors the read.**
   `evict_to` reinserts the victim and returns the error; the test asserts
   `used_bytes` unchanged, `ssd_backing_bytes=0` and no second artifact read.
4. **Preparation and per-token reads use the tiered source.** `prepare` and each
   session build one `CachedReader` over the shared `Rc<RefCell<RangeCache>>`
   (`packed_generate.rs:95,153`); `prefill_batch`, `step_token` and `step_logits`
   read through it. Tier on/off cannot change arithmetic: the tier only returns
   artifact bytes.
5. **Settings validate the pair and the plan reports the budget.** Env and file
   are merged, then `ssd_path.is_some() != (ssd_bytes > 0)` refuses a half pair in
   both the loader and the UI store; `for_run` takes `cache.ssd_budget()` and
   `threshold_for` restates the threshold from the same three terms. The evidence
   plan line is arithmetically right: 1,543,234,560 + 67,108,864 + 4,294,967,296
   = 5,905,310,720 **[arithmetic]**.
6. **Size gate and scope revisions.** No file this branch introduces or grows
   exceeds 500 lines (largest: `tests/residency_cache.rs` 308,
   `settings_ui/store.rs` 311, `qwen35.rs` 365; the four new modules are 82–234)
   **[measured] `wc -l`**. `route.rs` (1092) and `local_chat_api.rs` (1398)
   pre-exist and the branch shrinks the latter. Registration is complete and
   self-consistent: partitions/registry/requirement-map/slice-scope/task-map/
   requirement-tasks plus the spec, whose sha256 matches the
   `product-efficiency-14` row (`97d7e3f1…`), and
   `python3 -B scripts/slices-tracker.py` regenerates `openspec/slices/tracking.md`
   byte-identically **[measured]**. `tests/test_slices_tracker.py` and
   `tests/test_installer.py` pass **[measured]**.
7. **No NVMe or device overclaim in the evidence.** It says in three places that
   it is a locality/counter result, not an NVMe latency, endurance, placement or
   P5 claim. The 622-test figure is consistent with the arithmetic (619 at
   `alpha.75` + 3 new; 17 in `tests/residency_cache.rs` = 14 moved unchanged +
   3 new, the move verified by line-for-line diff) **[measured]** — but see the
   header: not reproduced here.

## Required before re-review

1. Push the branch and verify `6aba331` on origin (F1).
2. Land the release record and tag in the final commit; `--candidate
   v0.1.0-alpha.75` must pass (F2).
3. Bound the spill file by the declared ceiling, with a test (F3).
4. Count the discards and surface the tier's transfer counters; assert the
   identity closes (F4).
5. Make the promotion arm fail-closed without dropping the entry, and test a
   write failure (F5, F7).
6. Commit the parity harness behind an opt-in feature, or mark the parity figure
   as an unreproduced writer measurement (F6).
7. Add `// spec: product-efficiency-14` to the new modules (F8).
