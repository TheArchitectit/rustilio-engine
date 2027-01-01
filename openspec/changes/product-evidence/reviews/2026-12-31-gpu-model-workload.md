# Review — the model-workload run class (procedure extension, runner, evidence, F-MW-01)

- **Branch:** `work/2026-12-31-gpu-model-workload`
- **Verdict: PASS** at `6943ac9a48dceba077823d8dfc6040709cb8ed11`
  (base `1a75098ed0c6af9299feb51cb6a0d111be7d307b` = `origin/main` =
  `v0.1.0-alpha.82`; the reviewed tip is the merge of that base into the branch)
- Commits reviewed: `b72460b` (procedure + runner + evidence + README +
  CHECKSUMS), `86dbf46` (docs-only: the gate record), `6943ac9a` (merge of
  `origin/main` with a regenerated `CHECKSUMS.sha256`).
- Reviewer: independent; did not write this code and did not modify the worktree,
  any tag, ref, ledger or registry. The only file added is this note, left
  uncommitted in a review worktree of my own.
- Diff reviewed: `git diff 1a75098..6943ac9a` (5 files, +710 −14) and each
  commit's own diff. I did **not** re-run the GPU workload: it needs the artifact
  and a device, and this review has neither.

## Ruling on point 1 — SAFETY AND SCOPE: PASS

The class is safe and self-limiting.

- `docs/GPU-TEST-PROCEDURE.md` states the boundaries in the class table and in
  the artfact/service rules: bare metal, the one-GPU machine, one device via
  `CUDA_VISIBLE_DEVICES`, engine process only, an artifact the host already
  holds, no download, no copy/stage, no container or guest, no driver install,
  load/unload, reset, reboot or power cycle, and the standing statement that a
  live service is "never stopped, throttled, reconfigured or displaced".
- The headroom gate is real and runs first. `scripts/run-gpu-workload.sh:104`
  reads `nvidia-smi` free memory on the ordinals named by
  `CUDA_VISIBLE_DEVICES`, compares it with `GPU_WORKLOAD_MIN_FREE_MIB`
  (default 6144), and the first `cargo` invocation is at `:133`. Below the floor
  the class records `workload.headroom NOT_RUN`, records LQ-016, LQ-018 and the
  served row `NOT_RUN` with "the serving stack holds the device", executes
  nothing and exits 0. An unreadable figure is also `NOT_RUN`, never a pass.
- Measured headroom in the record: 15,902 MiB free against the 6,144 floor on
  `ada-cell-0` — above the floor, so the run proceeded, and the row states that
  nothing was stopped or reconfigured.
- Runner audit: no `unsafe`, no new dependency (no `Cargo.toml`/`Cargo.lock`
  change in the diff), no network fetch (only the loopback chat request and local
  `nvidia-smi`/`stat`/`sha256sum`), no write outside the `mktemp` log directory,
  `CARGO_TARGET_DIR` and the optional `--summary-out` path. Device selection is
  refused (exit 2) unless the value matches `^[0-9]+$`, so a list such as `0,1`
  cannot select two devices. Exit codes are as documented: 0 = every executed row
  passed and every remaining row names its blocker, 1 = an executed row failed,
  2 = refusal (bad device selection, bad argument, not a git checkout). The
  served row refuses when its loopback port is already bound and kills only the
  engine process it started.

## Ruling on point 2 — NO IDENTIFIER LEAKAGE: PASS

I scanned every added line of all five files, not only the evidence.

- IPv4 literals in added lines: only `127.0.0.1` (three occurrences: the runner's
  loopback URL and the two `http://127.0.0.1:<port>` lines). No private LAN
  address.
- Absolute paths in added lines: none. No `/home`, `/mnt`, `/var`, `/tmp`, `/opt`
  literal. The artifact path is an environment variable and never reaches a row,
  the summary or the record (`run-gpu-workload.sh` prints only model and quant).
- No UUID, serial, PCI bus id, `GPU-…` device UUID, username, `user@host`,
  machine hostname or SSH target in any added line.
- Public labels only in the evidence: `host-ada`/`host-pascal`,
  `ada-cell-0`/`pascal-cell-0`, `gpu-0`, `sm_89`/`sm_61`, `qwen3.8-2b Q6_K`, the
  request id redacted to `chatcmpl-rustilio-<pid>-<clock>-<seq>`, and the loopback
  port redacted to `<port>`.
- Commit SHAs quoted in the record (`9c4f4457`, `e42255b5`, `cc724c10`,
  `b72460b`, `cd8ac694`, `173c307b`) all resolve in the repository, and the
  nvdriver line is the source-tree identity, not a host fact.

One borderline observation, not a leak: the record states the two pascal cells'
device memory (11 GiB, 8 GiB) and the model store's set sizes (finding 5). No
hostname, address, account, path, serial or UUID accompanies them.

## Ruling on point 3 — THE EVIDENCE IS HONEST AND COMPLETE: PASS

- Every PASS row the task names is stated: `workload.headroom`,
  `workload.artifact-identity`, `workload.tokenizer`, `live-lane.LQ-016`
  (prefill repeatability, 25.93 s), `workload.served.device-request` (two real
  requests, 200, the residency pair joined to the admitted `chatcmpl-…` id, with
  the `placement-set: device_tensors=187 device_bytes=1543234560
  streamed_tensors=0` line quoted), `workload.rows.pair` and
  `workload.rows.head-resident` (the last honestly annotated: `head_resident=-`
  is a build without the counter, not a device fact).
- LQ-018 is a FAIL, in the row block, in its own section ("LQ-018 fails, and the
  failure is not softened"), in the README paragraph and in F-MW-01. The measured
  numbers appear as measured: device-vs-oracle `max_abs 7.738166e-1` and
  `8.763494e-1` against the declared `atol 1e-3 rtol 1e-3`, argmax equal
  (57590, 248046), and the CPU oracle digest differing from the pin at position
  0 (`4e75385a…` vs `8dccc98b…`) and position 1 (`62466d22…` vs `5d490939…`).
  No row is reclassified, no result is retried into green, and nothing is
  described as "approximately" or "bounded".
- Artifact provenance is model + quant only (`qwen3.8-2b`, `Q6_K`,
  1,606,323,584 bytes) with no path and no store layout, and the identity the
  runner checks is the pin the tree declares: `PIN_SHA`
  (`0c9fc69b…eba8d4df`) and `PIN_BYTES` (1,606,323,584) in the runner are
  character-for-character the `PACK_SHA` (`tests/calibration_parity.rs:46`) and
  `PACK_SIZE` (`:45`) pins, and the declared tolerance is
  `src/oracle/contract.rs`'s `WC03_TOLERANCE` (1e-3/1e-3), unchanged.

Caveat (finding 1, non-blocking): the `GPU tests executed:` block in the record
is abridged — several detail strings are shortened from what the runner emits
(e.g. the recorded LQ-018 detail "the device does not reproduce the reference"
vs the runner's "the device test did not pass on gpu-0; its log names the refusal
or mismatch"). Every row name, state and number is preserved and no red row is
softened by the shortening, but a fenced block that reads as pasted output should
be pasted verbatim or labelled abridged.

## Ruling on point 4 — THE LQ-018 FINDING ROW: PASS

- F-MW-01 is **OPEN**, with a named owner (PT-0015, P5.1b calibration parity, the
  partition whose evidence carries this harness and this row) and a resolution
  criterion that is exactly the test's own bar: LQ-018 reports `ok` on the ada
  cell "against the same pinned artifact and the same declared tolerance, with
  the oracle digests matching the pin at every compared position", re-run from a
  tracked procedure with its own summary as the evidence. That matches
  `tests/calibration_parity.rs`, which fails on a moved oracle digest at any
  compared position and on the device-vs-oracle comparison at `pins.tolerance`.
- The diff changes no tolerance, no oracle pin and no `src/` file: the five
  changed paths are `CHECKSUMS.sha256`, `README.md`, `docs/GPU-TEST-PROCEDURE.md`,
  the evidence record and `scripts/run-gpu-workload.sh`. `tests/` is untouched.
- The record cites the earlier measurement of the same disagreement —
  `openspec/changes/product-core/evidence/p12b/00-summary.md` — and its quotation
  of the README's model-level correctness row ("failed all 36 compared positions
  … worst per case 0.59 to 0.77") matches README.md:94 verbatim, so the device
  FAIL is correctly described as the same defect measured on the cell.
- Consistency check: the recorded `max_abs 7.738166e-1` sits inside the earlier
  record's 0.36–0.77 band, so the two records do not contradict each other.

## Ruling on point 5 — MERGE AND HYGIENE: PASS

- `git merge-base --is-ancestor 1a75098 6943ac9a` holds; `origin/main` is
  `1a75098`.
- `CHECKSUMS.sha256` was regenerated in the merge and verifies (point 6).
- README keeps main's `## Latest alpha: v0.1.0-alpha.82` block byte-for-byte
  (the diff against the base adds 17 lines and deletes none), and both status
  paragraphs are present: the 2026-12-31 battery paragraph and the new
  model-workload paragraph.
- No task box is ticked anywhere: no `openspec/**/tasks.md` is in the diff and no
  added line contains a checked box.
- No tag moved: `v0.1.0-alpha.82` resolves to `1a75098` locally and upstream.
- `Slice: SL-0047` is in both content commits (`b72460b`, `86dbf46`); the merge
  commit carries the generated merge message without one, as elsewhere in the
  tree.
- The branch is pushed at the reviewed SHA
  (`refs/heads/work/2026-12-31-gpu-model-workload` = `6943ac9a`) and is not
  local-only.
- The two classes do not contradict each other: the procedure opens as one
  document with two classes, the battery's exclusion table now points at the
  class "defined below" while the battery keeps emitting those rows `NOT_RUN`
  with their blocker, and both scripts document the same 0/1/2 exit contract and
  the same `GPU tests executed:` evidence shape. The battery's rows and the
  workload rows share no row name.

## Ruling on point 6 — GATES: PASS

Run in my own worktree at `6943ac9a`, read-only, nothing written outside this
note:

- `python3 -B scripts/check-release.py` → `PASS count=0 limit=5 remaining=5
  latest=v0.1.0-alpha.82 head=6943ac9a… next=v0.1.0-alpha.83`, rc=0.
- `python3 -B .devgate/scripts/gen-checksums.py verify --repo .` → `gen-checksums:
  VERIFY OK — 126 checksums match`. The generator is untracked and absent from a
  fresh worktree, so I copied the devgate scripts plus the `hub` package out of
  the shared checkout into mine (read-only on that checkout). Its gate-report
  sidecar then returned `checksums NOT_RUN — 0 checked` because the copied
  framework lacks a further dependency of `hub`, so the process exit is 3 even
  while the manifest verdict is VERIFY OK. I cross-checked independently:
  `tail -n +3 CHECKSUMS.sha256 | sha256sum -c --quiet` exits 0 with all 126
  entries matching, including the new `scripts/run-gpu-workload.sh` row.
- `openspec validate --all --strict` → `Totals: 65 passed, 0 failed (65 items)`.
- `python3 -B tests/test_slice_ledger.py` → 38 tests, OK.

Provenance of the recorded run (inspected, not re-executed): the code revision
`9c4f4457` and runner revision `e42255b5` quoted in the record both resolve, and
`git show e42255b5:scripts/run-gpu-workload.sh` hashes to the tracked file's
`2c5d18cb…455d`, so the recorded invocation matches the runner under review. The
test names and environment variables the runner calls exist in the tree
(`prefill_batched_parity`, `calibration_parity`, the `residency-request:`,
`placement-set:` and `PROFILE` printers). I did not execute the workload, so the
row values rest on the record and on internal consistency, not on a device run of
mine.

## Findings by severity

No blocking finding. No softened LQ-018, no tolerance, oracle-pin or `src/`
change.

1. **Minor — the evidence row block is abridged but reads as pasted output.**
   Detail strings differ from the runner's own (LQ-018, artifact identity,
   headroom, the served rows). States and numbers are intact. Paste verbatim or
   mark the block abridged.
2. **Minor — the wrapped rebuild interface was not used for the ada workload
   rows.** Environment finding 2 discloses it and records the identities
   separately (`rustc 1.101.0`, nvdriver `PASS … 056e4c39…` before and after), but
   the standing rule has no cold-build exception, and the procedure's own
   invocation block shows the wrapped form. Disclosed, so not a provenance
   failure; it should not become precedent.
3. **Minor — no summary is written when nothing executes.** On the no-artifact
   and below-floor paths the runner prints rows and exits without honouring
   `--summary-out`, while the procedure calls the summary "the authority for the
   row set". The host-pascal `NOT_RUN` set therefore has no machine-readable
   form to cite.
4. **Info — the public device label is hardcoded.** Rows and the JSON summary say
   `gpu-0` regardless of the selected ordinal (`run-gpu-workload.sh:112`, `:139`,
   `:147`, `:211`, `:242`). A run on ordinal 1 would be mislabelled; not a leak,
   since the label is public.
5. **Info — new spec-scale hardware detail in evidence.** The record adds the two
   pascal cells' device memory (11 GiB, 8 GiB) and the model store's set sizes
   (18.50 GB, a 27B Q4_K_S-MIX set). The stated allowed set for this class was
   public cell and capability labels plus model name and quant. Nothing
   identifying accompanies these numbers, but generic phrasing ("neither cell can
   hold a 27B set") would keep the record inside the declared vocabulary.
6. **Info — the placement plan's `artifact_bytes` is unexplained.** It quotes
   1,595,361,536 while the identity row and the pin use 1,606,323,584 (a
   10,962,048-byte gap, plausibly the index's tensor extent versus the file's
   whole length). One line in the record would stop a reader reading it as an
   identity mismatch — the two are consistent with the identity row as written.
7. **Info — the owner pointer is defensible but not the only candidate.**
   PT-0015 carries this harness and this row in its evidence; PT-0016 ("LQ-018
   divergence", in review) also touches the same defect. Naming one owner is
   correct; the resolution criteria do not depend on which.
8. **Info — the README's model-level correctness row is now stale.** It still
   says "the device run against the oracle is the validation, and it is NOT_RUN",
   while the same-defect device FAIL now exists in the record and in the new
   status paragraph. Not a softened claim, just an unrefreshed row.
9. **Info — one attribute sentence over-credits the test file.**
   `docs/GPU-TEST-PROCEDURE.md` says the model name and quant are "as
   `tests/calibration_parity.rs` declares them"; the test declares size and
   digest, while name and quant come from the runner's `PIN_NAME`/`PIN_QUANT`.
10. **Info — the engine is stopped with a single `kill` and a `wait`.** No
   escalation if it ignored SIGTERM. Not reachable in the recorded run.

## What this review does not establish

Only the diff above, at `6943ac9a`. I ran no GPU workload and no device command,
installed, loaded, unloaded or reset no driver, changed no power state, used no
container, VM or guest, and downloaded or staged no artifact. No row in this
review is a device result; the LQ-018 FAIL and every device PASS are quoted from
the record at its own revisions. No qualification, P5, parity, performance, fit,
quality or support claim is made or endorsed, and no cross-cell or cross-lane
credit (D-REV-3) is given. The nvdriver source gate does not apply to this review
(no nvdriver or alternate-driver surface is touched by the diff), and I ran
neither it nor any network, CI, landing or publishing action.
