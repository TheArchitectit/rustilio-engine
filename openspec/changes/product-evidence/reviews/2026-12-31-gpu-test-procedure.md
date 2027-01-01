# Review — GPU test procedure + supervised battery lane

- **Branch:** `work/2026-12-31-gpu-test-procedure`
- **Verdict: PASS** at `432a586d5b208803f62aa138130ba8081cad91f5`
  (base `a9763a64c90152da9cdc9ff13cb824048a2ba531` = `origin/main` at the lane's
  start; the lane merged `origin/main` `cd8ac6948aebc2d19f3f584b4cf98a6cab258d7a`
  in `2c3c4fa981306daa6a1056847a60bfa396f58c7a`)
- Commits reviewed: `8d644f8` (procedure + runner + evidence), `2c3c4fa` (merge of
  `origin/main` with a regenerated `CHECKSUMS.sha256`), `432a586` (docs-only:
  merged-tip evidence column and its README status line).
- Reviewer: independent; did not write this code and did not modify the worktree,
  any tag, ref, ledger or registry. The only file added is this note, left
  uncommitted.

Scope of the review: `git diff a9763a6..432a586` plus each commit's own diff.

## Ruling on point 1 — the procedure is sound, safe and anonymous

`docs/GPU-TEST-PROCEDURE.md` (179 lines) defines **exactly one** run class, the
supervised fixture-parity device-lane check of the 2026-12-26 owner ruling, and
names the three neighbouring classes as outside it in a table that states *why*
each is excluded (qualification/P5, model-workload, unattended). It carries:

- selection rules — one designated GPU via `CUDA_VISIBLE_DEVICES`, a list such as
  `0,1` refused, the public label `gpu-0` plus a cell label, the identity line
  redacted to `gpu-0 cell=<label> sm_<capability>, driver=<kind>, nvrtc=<maj>.<min>`;
- a readiness record written by the battery itself (`device-node`, `watchdog`,
  `model-server-ports`, `clean-tree`, `page-cache`) with the rule that an
  unsatisfiable row is a named `NOT_RUN`, and the plain statement of why
  `page-cache` is `NOT_RUN` (needs root, changes host state, and a bitwise parity
  result cannot be biased by cache warmth);
- the exact commands for all four executed rows, the exact parity string
  `CUDA parity PASS (atol=0.00001, rtol=0.00001)`, the three-integer fixture set
  with `tiny` excluded by reason, and the LQ-009/LQ-010 test names;
- the evidence format, `GPU tests executed:` rows, `measured` with revision, cell
  and lane, and the machine-readable summary as the authority for the row set;
- NOT_RUN discipline: name kept, real blocker, never dropped, never a pass, a
  refusal recorded the same way, a FAIL reported as FAIL with no retry;
- an explicit never-list: no driver install, module load/unload, reset, reboot or
  power cycle, no container/VM/guest target, no download, no model run, no
  qualification cell, no cross-cell or cross-lane credit (D-REV-3), and the CPU
  side is the oracle only.

**D-REV-1 audit.** I grepped every added and removed line in
`a9763a6..432a586` for hostnames, dotted-quad addresses, user and personal paths,
serials, UUIDs, vendor model names and topology. None is present. The only
device-shaped facts recorded are the public cell label (`pascal-control`), the
capability class `sm_61`, the driver kind `proprietary (proc_version)` and
`nvrtc=12.9` — exactly the set the procedure declares it records. The host is
referred to as "the dev host"; no name, address or path appears. `README.md` and
`docs/README.md` additions repeat only that redacted set. **PASS.**

## Ruling on point 2 — the runner executes what the procedure says

`scripts/run-gpu-tests.sh`, read in full, 289 lines (under the 500-line script
cap), mode 755, sha256 `9ca0e47f56979b1819fe2b6acd92a6464a0e176ac65ade0ce607b34f62473722`
matching its `CHECKSUMS.sha256` entry.

| Claimed behaviour | Where | Verified |
| --- | --- | --- |
| refuses a multi-device `CUDA_VISIBLE_DEVICES` | `65-68`, regex `^[0-9]+$` | yes; exit 2 |
| refuses outside a git checkout (result must name a revision) | `71-74` | yes; exit 2 |
| one build, then the rows | `116-121` before every row | yes; a build failure exits 1 and reports no green row |
| three integer fixtures vs the CPU oracle's payload | `127-146` | yes; `backend=cpu …` stripped and compared to `backend=cuda …` exactly, per fixture, `timeout` bounded |
| stock `check-cuda` gate + its one exact parity line | `153-173` | yes; `grep -c` must be exactly 1, a run without it is FAIL, not a boundary pass |
| redaction of the engine identity | `159-165` | yes; the `CUDA device N: <name>, ` prefix is rewritten to `CUDA gpu-0 cell=<cell> `, the name dropped; the unredacted output never leaves `$LOG_DIR` |
| device-gated packed Q6_K tests | `177-191` | yes; both `cuda::tests::packed_q6k_*` names grepped from the executed output, matching `crates/rustilio-cuda/src/cuda/tests.rs:65-89` |
| residency row-format check | `200-243` | yes; the pair's key order and the cumulative row's lack of `req=`; the CUDA build is `--features cuda,local-chat-api` |
| auto-detected request-id join | `202-204`, `223-241` | yes; `pub fn request_id(` in `src/local_chat_api/served.rs` selects the contract, else a named `NOT_RUN` |
| JSON summary + `GPU tests executed:` block | `252-282` | yes; `schema rustilio-gpu-battery/v1`, `device":"gpu-0"`, class `supervised-fixture-parity-device-lane` |
| exit 1 executed failure / 2 refusal | `286`, refusals at `50,67,72,76` | yes |
| no `unsafe`, no dependency, no network, no writes outside its output dir | whole file | yes; no `unsafe`, no `Cargo.toml` in the diff, no `curl|wget|git fetch`, logs go to `mktemp -d` under `TMPDIR`, and the only other write is `--summary-out` |

Its row set is also self-consistent with the repository: the identity format it
redacts is produced by `describe_device` (`src/cuda.rs:55`), and the parity line
it asserts is printed at `src/main.rs:176` with `ATOL = 1e-5`
(`src/main.rs:89`), which renders `0.00001`.

**Independent re-execution.** I ran the battery once myself at this tip
(`CARGO_TARGET_DIR=/var/tmp/gpu-proc-review-target`, `TMPDIR=/var/tmp/gpu-proc-review-tmp`,
`CUDA_VISIBLE_DEVICES=0`, cell `review-check`, one device, nothing installed or
loaded, supervised fixture-parity class). Exit 0, and the row set matched the
evidence note exactly, row for row: readiness `device-node`/`watchdog`/
`model-server-ports`/`clean-tree` PASS, `page-cache` NOT_RUN; `build.cuda-binary`,
the three `fixtures.cuda.*`, `device.identity`, `check-cuda`, `LQ-009`, `LQ-010`,
`rows.residency-format` PASS; `rows.request-id-join`, `LQ-016`, `LQ-018`,
`served.device-request`, `model-workload.gpu` NOT_RUN. The identity row came out
redacted in the documented form. This re-run was **unwrapped** (not
`scripts/rebuild.py`), so it carries no nvdriver or Rust identity claim of its
own; it is a row-set reproduction at `432a586`, not provenance for the note's
wrapped runs. Temporary directories were deleted afterwards.

## Ruling on point 3 — the evidence is honest

`openspec/changes/product-evidence/evidence/gpu-battery-2026-12-31.md` labels the
identity and the payloads `[measured]`, names the three revisions
(`173c307`, `893366c`, `2c3c4fa`), the cell `pascal-control`, the run-start and
run-end wrapper identity lines verbatim, and the invocation as written. The
per-row table matches the report and my re-run. The two round trips through the
wrapper are disclosed with their exact identities, including the earlier
drift-and-re-run at the `n1-merge` lane, which is the honest handling of a
fail-closed wrapper.

The NOT_RUN blockers are real and named: the pinned Qwen3.8 Q6_K artifact for
`LQ-016`/`LQ-018` and `served.device-request`; no staged pinned GGUF artifact for
`model-workload.gpu`; root and a host-state change for `readiness.page-cache`.
`rows.request-id-join` NOT_RUN at `893366c` and `2c3c4fa` is correct by ancestry —
I confirmed `git merge-base --is-ancestor 173c307 432a586` fails, so the join
branch is not in the merged tip, and the runner's own detection agrees.

The **row-format scope** is stated plainly and in the two places that matter:
procedure Sec. 4 ("This row is a **row-format** check in the CUDA build: it
dispatches no device work, and a served request on the device stays `NOT_RUN`")
and the evidence note's *Scope of this row* paragraph. No device-dispatch claim
is made for `rows.residency-format` or `rows.request-id-join` anywhere, and the
served device request stays in the NOT_RUN table. **PASS.**

## Ruling on point 4 — the merge is clean

`cd8ac69` is an ancestor of `2c3c4fa`. `git diff cd8ac69..2c3c4fa` lists exactly
the branch's six files (`docs/GPU-TEST-PROCEDURE.md`, `docs/README.md`,
`scripts/run-gpu-tests.sh`, the evidence note, the README status block and
`CHECKSUMS.sha256`) — nothing from main is dropped, reverted or rewritten, and
the branch's own files are intact through the merge. `CHECKSUMS.sha256` is 127
lines = 2 header lines + 125 entries, the only conflict was that file, and
`gen-checksums.py verify` reports `125 checksums match`.

`432a586` is docs-only: `README.md` and the evidence note. No code, no runner, no
checksum entry.

## Point 5 — gates re-run at `432a586` (inspected, CPU-only, unwrapped)

```
python3 -B scripts/check-release.py
  PASS count=3 limit=5 remaining=2 latest=v0.1.0-alpha.80 head=432a586d5b208803f62aa138130ba8081cad91f5 next=v0.1.0-alpha.81
  total=585 excluded=52  (the same historical WARNING lines as before; nothing new)
python3 -B .devgate/scripts/gen-checksums.py verify --repo .
  gen-checksums: VERIFY OK — 125 checksums match
openspec validate --all --strict
  Totals: 64 passed, 0 failed (64 items)
cargo test --locked
  exit 0, passed=375 failed=0 ignored=1
cargo clippy --locked --all-targets -- -D warnings
  exit 0, Finished dev profile
scripts/run-gpu-tests.sh (one supervised run, gpu-0, cell review-check)
  exit 0, row set identical to the evidence note
```

The cargo and clippy runs used `CARGO_TARGET_DIR`/`TMPDIR` outside the checkout,
so the tree stayed clean and the battery's `readiness.clean-tree` row reported
PASS in my run; they are labelled **inspected**, not the wrapped rebuild.

## Point 6 — hygiene

No `.devgate` content is committed (`git ls-tree -r 432a586` has no path under
`.devgate`). The README change adds two dated status paragraphs in the status
section and touches no `## Latest alpha:` block (`git diff a9763a6..432a586 --
README.md` contains no such line). No tag points at any branch commit; no
`[x]` task box is added by the diff; both the content commit `8d644f8` and the
docs commit `432a586` carry `Slice: SL-0015`.

## Findings, by severity

No blocking finding.

1. **Low — the procedure's fixture invocations are not literally the runner's.**
   Sec. *The battery* gives `cargo run --locked --features cuda -- run cuda <fixture>`
   and `check-cuda 0`, while the runner executes the once-built binary as
   `$BIN run cuda <fixture>` and `$BIN check-cuda 0` (same arguments, same CUDA
   feature, so the rows are the ones the acceptance finding names). The difference
   is a documentation precision gap: a reader diffing the two documents sees a
   command the runner does not run. Naming the built binary in the procedure
   ("built once, then invoked as `<target>/debug/rustilio-engine run cuda …`")
   would close it.
2. **Low — the evidence note records the readiness block incompletely.** The
   procedure's evidence format says the printed readiness record follows the row
   list, and the note carries only `readiness.page-cache` (in the NOT_RUN table).
   Nothing is overclaimed — my re-run shows the other four readiness rows PASS at
   this tip — but the record does not reproduce the block its own format names,
   so the PASS readiness rows rest on the summary rather than on the note.
3. **Low — "Both runs" precedes a third run.** The Invocations section says "Both
   runs, from a clean checkout", then documents the merged-tip run below; the
   third run is disclosed, the sentence is just stale.
4. **Info — failure rows may carry names the evidence format does not list.**
   `fail` emits `fixtures.cpu.<fixture>` and the combined
   `live-lane.LQ-009-and-LQ-010` on a failing path, which are not in the
   documented row set. It is a reporting shape for a failed run only, so no green
   row is affected, but a consumer keyed on the documented names would see an
   unknown row.
5. **Info — an unwritable `--summary-out` only warns.** The note calls the
   summary "the authority for the row set", yet a write failure is a `note` and
   the run still exits 0. Not reachable in the reviewed runs; worth tightening if
   the summary ever becomes machine-consumed.
6. **Info — the merge commit carries no `Slice:` trailer.** `2c3c4fa` is a
   generated merge message; its two content commits carry `Slice: SL-0015`.
7. **Info — the redaction assumes the device name has no comma.** The
   substitution matches `[^,]*, `; a market name containing a comma would leave
   the tail of the name in the row. No current name does, and both the reviewed
   run and mine came out redacted.

## What this review does not establish

Only the run class above, in this cell, at this SHA. No qualification row, no
model-workload, parity, quality, performance or support claim, and no cross-cell
or cross-lane credit (D-REV-3). No driver was installed, loaded, unloaded or
reset, no power state changed, no container, VM or guest was used, and no model
artifact was staged or downloaded. The device run I made was the one explicitly
permitted supervised re-execution and carries no provenance beyond its own row
set; the nvdriver source gate does not apply to this review (no nvdriver or
alternate-driver surface is touched) and I ran neither it nor any network, CI or
landing action.
