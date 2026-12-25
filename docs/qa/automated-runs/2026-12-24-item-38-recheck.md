# Queue item 38, second pass — reconciliation note refreshed and one blocker corrected

Why this file is not named `item-38.md`: `2026-12-24-item-38.md` (commit `62aa4cd`)
already holds that item's first execution. This is a later invocation re-running the
same row, kept as a separate log so the first record is not rewritten.

- **Item:** Wave 5 / 38, "Reconcile CI/gates branch with driver branch". Output: a
  merge/rebase note. Gate: all four CI checks.
- **Picked as:** the first unchecked row in contract order. Item 16 is no longer in
  that order — commit `1f389e6` moved it to `[~] … ON HOLD` and changed
  `RUNNER-CONTRACT.md:11-14` to "Skip 16 (owner-gated)". Of the remaining rows, 38
  precedes 39, so 38 is first. H1–H6 were never candidates.
- **Outcome:** the item's **deliverable was refreshed** (the driver line moved after
  the first pass, which is the condition its own log set for a refresh) and one
  recorded blocker was **corrected as wrong**. Its gate ("all four CI checks") still
  cannot pass from this line, so item 38 stays **unticked** and this run changed no
  queue policy.
- **Branch:** `work/queue-wave2`, `git fetch origin` + `--ff-only` pull at the start,
  already current at `1f389e6`. `main` and `research/alternate-driver-support`
  untouched; no other worktree written.
- **Scope:** `git` inspection, `git merge-tree` into a throwaway object (no ref
  moved), two `git archive` extracts under `/mnt/data/build-host/tmp/opencode/`, two
  read-only `gh` queries, the local workflow lint, and the gate block. No merge,
  rebase or cherry-pick; no CI dispatch; no PR action; no device, driver, module,
  service, GPU or weight work.

## Lock — one concurrent invocation removed it, and that is recorded

`docs/qa/automated-runs/.runner.lock` was absent at start and was created at
`2026-12-24T18:59:43-06:00`. At `19:00:00` a **second invocation** committed
`1f389e6` into this same worktree and removed the lock; the lock was re-acquired at
`19:00:15` and removed at the end of this run.

That invocation is not this contract's automation: it edited `RUNNER-CONTRACT.md`,
`AUTOMATED-RUN-QUEUE.md` and `.gitignore`, which step 3/5 do not authorise (`the
automation may tick a completed row and nothing else`). It is recorded here because
the contract's step 1 assumes a single runner per worktree, and a 5-minute scheduler
plus an owner-side session on one working tree breaks that assumption: step 1's
"younger than 2 hours → exit" never fired, because the live lock was deleted rather
than respected.

## What changed since the first pass — and why a refresh was in scope

The first log set the condition: "a later run should refresh it (merge base, conflict
set, lint probe) only if either line moved, not rewrite it." The driver line moved
`f46f0bb` → `1f389e6` (48 → 75 commits since the merge base), and two of those
commits touch paths the note reasons about:

| Commit | Relevant change |
| --- | --- |
| `c342eaf` | `.guardrails/failure-registry.jsonl` gains `FAIL-b6334b72` (930 bytes); two `# guardrails-allow PREVENT-003` markers in the oracle scripts |
| `1f389e6` | `.gitignore` gains `.devgate/`; queue and contract edited (not this run's work) |

The gates line (`3614cc4`) and `origin/main` (`fed1fd5`) did not move, so the merge
base and the gates-side evidence are unchanged.

## Re-measured, not carried over

| Measurement | First pass | This pass |
| --- | --- | --- |
| Merge base | `fed1fd5` | `fed1fd5` |
| `git merge-tree --write-tree --name-only origin/work/native-gates-and-bench HEAD` | `dc66004`, exit 1, 6 paths | `c143f42`, exit 1, **the same 6 paths** |
| `.gitignore` union test (`comm -23 gates driver`) | empty | **empty** — driver is still a superset, now with `.devgate/` added |
| `.guardrails/failure-registry.jsonl` | not examined | gates `0` bytes, driver `930` bytes, merged tree keeps the driver entry |
| `scripts/lint-workflows.py --root <gates tree>` | 14 findings / 5 workflows | **14 findings / 5 workflows** — identical list |
| OpenSpec, gates tree | 40 passed | 40 passed |
| OpenSpec, union tree (driver `openspec/` + `speculative-cpu-verifier`) | 42 passed | **42 passed, 0 failed** |
| Runs on `work/queue-wave2` | none | **one**: `51683259435`, CI, dispatch, failure at Clippy |
| Workflow triggers, re-read per file | `main` only | `main` only |
| `workflow_dispatch` reachability | recorded unavailable | **available — the first pass was wrong** |

The six conflicted paths are unchanged: `.github/workflows/{ci,specs,guardrails-compliance,secret-validation}.yml`
(add/add each), `docs/ci.md` (add/add) and `.gitignore` (content).

## The correction: `workflow_dispatch` works on this branch

The first note argued dispatch was unavailable because `origin/main` carries no
`.github` files. The branch's own history disproves the inference: run `51683259435`
**is** a `workflow_dispatch` run of `CI` on `work/queue-wave2`
(2026-12-24T23:04:58Z), and `gh run view` shows the job executing its steps —
Checkout, Toolchain probe, Formatting and both test suites all `success`, Clippy the
only `failure`. So the registered-workflow dispatch path is available even with an
empty `.github` tree on `main`, and item 38's gate is reachable from this branch
without re-targeting PR #2.

What that changes for the owner: the cheapest route to the gate is now "settle item
39's Clippy decision, then dispatch all four on this branch", not "re-target PR #2",
which drops to an equally valid alternative. What it does **not** change: the gate
still cannot be produced by this run, for reasons in the next section.

## Why the gate still is not run here

1. **CI's dispatch is already a recorded red.** Re-dispatching it would be the retry
   the queue rules forbid ("a red gate is recorded, not retried into green"). The red
   is `clippy::chunks_exact_to_as_chunks` at `src/quant_codecs.rs:135`, fired by the
   lane's clippy `0.1.100`; this host's clippy `0.1.97` cannot even name the lint, so
   no local gate can reproduce it. The code under the failing run is unchanged.
2. **The gate is conjunctive.** `Specs`, `Guardrails Compliance Check` and `Secret
   Validation` have never run on this branch and have no recorded red, so dispatching
   those three would be legitimate first-time evidence — but it would still leave the
   item unticked, while spending three build-host lane slots on a row whose lane execution
   belongs to item 39. Queue rules put lane runs in item 39's budget, not this one's.
3. **Nothing else is dispatchable evidence for the right question.** The gate that
   matters is "do the reconciled checks pass on the merged line"; the merge is not
   this run's to make, so even a full green set now would answer the narrower
   question the first note already flagged.

## Gates

Gate block run serially on this tree with the note refresh added.

| Gate | Exit | Result |
| --- | --- | --- |
| `cargo fmt --all -- --check` | 0 | pass |
| `cargo test --locked` | 0 | pass — 55 binaries, 193 passed, 0 failed, 0 ignored |
| `cargo test --locked --all-features` | 0 | pass — 55 binaries, 305 passed, 0 failed, 106 ignored |
| `cargo clippy --locked --all-targets --all-features -- -D warnings -A clippy::needless_range_loop` | 0 | pass (host clippy `1.97.1`/`0.1.97`) |
| `cargo build --locked --release --all-features` | 0 | pass |
| `openspec validate --all --strict` | 0 | pass — 41 passed, 0 failed (41 items) |
| `python3 scripts/lint-workflows.py` (this line) | — | not part of this item's block; the probe above runs it against the **gates** tree (14 findings) |

- Item gate "all four CI checks": **NOT_RUN** — blockers above. Not red, not green,
  not claimed.
- DevGate scanners: **NOT_RUN**. `.devgate/` is on zero tracked paths
  (`git ls-files .devgate` → 0) and is now gitignored by `1f389e6`; the local
  untracked tree is not an asset of this branch, so the queue rule still applies.
- Test counts are identical to the first pass, as a documentation-only run must show.

## Not claimed

- No merge, rebase, cherry-pick or branch rewrite; no conflict resolved in a working
  tree; no ref moved (`c143f42` is a throwaway merge-tree object).
- No CI run dispatched, no PR retarget, no workflow or `Cargo.toml` edit, no `src/`
  change. `src/`, `Cargo.toml`, `.github/`, `ops/`, `scripts/lint-workflows.py` and
  `openspec/` are byte-identical to `1f389e6`.
- No four-check result for `work/queue-wave2`; the four green gates-line runs quoted
  in the note are `3614cc4`'s.
- Item 38 is **not** ticked, and item 39 was not attempted.
- No device, driver install, module load, service restart, device reset, GPU work or
  weight download.
