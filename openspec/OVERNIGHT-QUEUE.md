# Overnight OpenSpec queue

**State:** documented, not armed. The scheduler is not enabled; see "Enabling".
**Branch:** `work/openspec-overnight` off `research/alternate-driver-support`.
**Cadence (default):** one queue item per run, every 60 minutes, until 07:00
local. Change this line and the cron if the owner chooses differently.

## Why this scope

Sprints 02–06 of `alternate-driver-support` cannot run unattended: they need an
approved GPU host or VFIO guest, and they install or swap a kernel driver. An
unattended loop must never do that. The queue therefore does the work that is
safe on a CPU: an inventory pass over the spec tree and runnable preparation for
the blocked sprints. It does not mutate spec text beyond adding the new
inventory files, and it makes no hardware claim.

Hard rules for every run:

- No driver install, module load, service restart, or device reset.
- No spec-text mutation of existing packages (no `<!-- id: -->` markers added to
  the 39 pre-existing packages, no `// spec:` bindings). ID adoption there is a
  separate owner decision.
- One item per run. Write a run log. Commit. Push. Stop.
- A red gate is recorded as a result, never retried into green.
- DevGate-only gates are `NOT_RUN` here (`.devgate/` is not on this branch);
  Rust and OpenSpec gates must run and pass.

## Queue

Each item names its output path, so two runs never collide.

| # | Item | Output | Gate |
| --- | --- | --- | --- |
| 1 | Inventory `inkling2-*` packages: requirements, scenarios, current evidence | `openspec/proposals/tree-inventory/inkling2.md` | openspec strict still 40/40 |
| 2 | Inventory `qwen36-*` packages | `openspec/proposals/tree-inventory/qwen36.md` | same |
| 3 | Inventory remaining packages (parity, smollm2, sessions, chat API) | `openspec/proposals/tree-inventory/misc.md` | same |
| 4 | Proposed ID/disposition map for the whole tree (proposal only) | `openspec/proposals/tree-inventory/id-map.md` | same |
| 5 | Gate wrapper: one script that runs the (a) gates and prints NOT_RUN for (b) | `scripts/check-openspec-branch.sh` | script runs, exits 0 |
| 6 | Sprint 02 harness: record-environment + baseline script (no installs) | `scripts/nvdriver/sprint02-baseline.sh` | `bash -n`, dry-run |
| 7 | Sprint 03 harness: module/firmware evidence checklist + verifier | `scripts/nvdriver/sprint03-evidence.sh` | `bash -n`, dry-run |
| 8 | Evidence bundle template for Sprints 04–05 | `ops/ci/nvdriver-lane/evidence-template.md` | openspec strict |
| 9 | Disposition ledger review: every NOT_RUN row has owner + expiry | `openspec/proposals/tree-inventory/dispositions.md` | traceability 0 unhandled |
| 10 | Final pass: index the above, update the capability plan, run all gates | edits to the two plan files | all (a) gates |

## Status (2026-12-24)

All ten items were executed on `work/openspec-overnight` in one working session
(no loop). Run logs: `docs/qa/overnight/2026-12-24T*-item-*.md`. Index:
`openspec/proposals/tree-inventory/README.md`. Item 8 recorded one pre-existing
parallel-suite flake (`anthropic_detected_tcp_reset_cannot_complete`); the test
passed 3/3 in isolation and the gate was not retried into green.

## Run recipe

```sh
cd /mnt/data/git/rustilio-engine
git switch work/openspec-overnight 2>/dev/null || git switch -c work/openspec-overnight

# 1. claim the next unchecked item
grep -n '^| [0-9]* |' openspec/OVERNIGHT-QUEUE.md

# 2. do the work, writing the run log
mkdir -p docs/qa/overnight
LOG="docs/qa/overnight/$(date +%Y-%m-%dT%H%M)-item-NN.md"

# 3. gates (a) — must pass
cargo fmt --all -- --check
cargo test --locked
cargo test --locked --all-features
cargo clippy --locked --all-targets --all-features -- -D warnings -A clippy::needless_range_loop
cargo build --locked --release --all-features
/home/build-host/.npm-global/bin/openspec validate --all --strict

# 4. commit one item, push
git add -A -- openspec docs scripts ops
git commit -m "openspec(queue): item NN — <title>"
git push origin work/openspec-overnight
```

The run log records: the item, what was produced, the exact gate exits, what is
`NOT_RUN` and why, and the commit hash. A run that produced nothing still gets a
log and a "no change" note; it does not commit an empty diff.

## Enabling

The queue is inert until a scheduler points at it. To arm it:

1. Confirm the scope and cadence in the header (default: new branch, 60 min).
2. Create one recurring job whose prompt is: "Run the next unchecked item in
   `openspec/OVERNIGHT-QUEUE.md` per its run recipe; commit and push; stop."
3. Watch the first two runs before leaving it unattended.

To disarm: delete the job. The branch stays; review it like any other.

## Stop conditions

- A gate in (a) fails for a reason this run introduced: fix it in the same run;
  if it cannot be fixed, leave the item unchecked and record the blocker.
- A gate fails for pre-existing reasons (the `gqa.rs:148` lint on local rustc):
  suppress only that lint, as the gate block says.
- Any temptation to touch hardware, drivers, or existing spec text: stop, and
  leave a note for the owner.
