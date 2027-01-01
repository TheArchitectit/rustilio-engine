# Model-workload rows for Qwen3.6 and MiniCPM5 on the ada cell — 2027-01-01

The continuation of the model-workload run class
([`docs/GPU-TEST-PROCEDURE.md`](../../../../docs/GPU-TEST-PROCEDURE.md)) for the
two served models whose real-weight device rows are still `NOT_RUN`, plus the
engine defect those rows exposed in the served path. The earlier record at this
class is
[`gpu-model-workload-2026-12-31.md`](gpu-model-workload-2026-12-31.md); nothing
in it is changed or superseded here.

Public labels only: cell **`ada-cell-0`** (`sm_89`), device **`gpu-0`**. No
hostname, address, serial, UUID, path, store layout or topology appears below.

Labels: **[measured]** is a value this session's commands printed;
**[inspected]** is a value read from the tree or the host without a run.

Requirement ids: device-parity-window-2026-12-26-01, product-accelerator-06,
product-efficiency-17. This record executes a run class and records a fix; it
grants no P5 row, no qualification, no cross-cell credit (D-REV-3) and no speed,
fit or support claim.

## Fold-in state (2027-01-01): which half of this record the folded tree carries

The consolidated change `work/2027-01-01-fold-device-refusal`, cut from
`fb9c2212`, carries the SSD half and the served-row half of this record:

- `residency::served_cache`/`served_cache_from` are the construction both
  CPU-reference adapters use, each prints the tier state from
  `residency::ssd_tier_state`, and `TierPlan::line` carries `ssd_tier=` (F-MW-05
  / F-SSD-02, F-SSD-03).
- The served row prints the adapter's own declaration, and both CPU-reference
  listeners declare the CPU reference (F-MW-06).
- The three SSD tests and the source scan named below are in the folded tree
  (`tests/residency_cache.rs`, `tests/served_cache_env.rs`), with the scan's
  Qwen3.6 entry read from `src/local_chat_api/qwen36.rs`, the module the adapter
  now lives in.

It does **not** carry the CUDA arm F-MW-03 and F-MW-04 were closed on:
`prepare_with_backend`, `serve_on`, `device::declare` and `device::require_backend`
stay on `work/2027-01-01-device-adapters`. In the folded tree both served models
refuse a device index by name instead of running one, so those two rows read
**the refusal is landed; the device arm is not**. No measurement, SHA or gate
line below changes, and no device row is claimed by either tree.

## Revisions and identities

| Object | Value | Label |
| --- | --- | --- |
| Branch base | `273976a6` of `origin/main` | [inspected] |
| Code reviewed and fixed | `8de4399b` (the SSD wiring), `cb09c142` (its formatter follow-up) | [inspected] |
| Code any device row executed | **none** — no row executed this session, see the build blocker | [measured] |
| nvdriver identity at session start | `PASS nvdriver master 3f4ed98817dfbff3c514f16257db170eb688b54f up to date` | [measured] |
| nvdriver identity at handoff (the record's final identity; the provenance section quotes the same SHA) | `PASS nvdriver master 8a8631c8948a0fbb7c23dbbf2358f67bcdf248f1 advanced from 3f4ed98817dfbff3c514f16257db170eb688b54f` | [measured] |
| nvdriver identity at handoff of this correction (refreshed after upstream advanced mid-write) | `PASS nvdriver master 047f9e73aa63243542187e4867df2643c512b519 advanced from e7dfbc514d392ec3141f02a96d2963761406f29e` | [measured] |
| Rust on the cell | `rustc 1.101.0 (4fe83d837 2026-12-22)`, `cargo 1.101.0 (6b5fa4792 2026-12-16)` | [measured] |

## Readiness and headroom on the cell — `NOT_RUN` at this revision

`workload.headroom` is **`NOT_RUN`** for every revision on this branch, and this
record quotes no free-memory figure of its own. Nothing is borrowed from the
2026-12-31 record either: that record's `15902 MiB` headroom line is evidence at
its own revision and cell, and a figure printed there cannot be re-quoted as a
measurement at a later tree. The row is not emitted here because the runner
reaches it only after an artifact path is declared, and none was:

- the headroom line the runner prints carries the revision it ran on
  (`scripts/run-gpu-workload.sh:250`), and no such line exists for any commit on
  this branch;
- the class's own guard (`:84`) answers "no artifact" before the headroom query
  at `:104`, so the row the runner actually prints for this tree is the
  no-artifact set quoted under "Rows" below.

Read as history, at its own SHA and cell only: the 2026-12-31 run reported
`15902 MiB` free with no service stopped or reconfigured, and the cells hold the
class's Qwen3.8 2B Q6_K control artifact and the pinned tokenizer at the sizes in
the inventory below. This record derives no headroom claim from either.

## Artifact inventory, per model, model + quant only

The inventory was read from the host's model store; nothing was downloaded,
copied, staged or modified [measured].

| Target model | Artifact the engine serves | Present on the cell | Label |
| --- | --- | --- | --- |
| Qwen3.6 (`qwen36`, pinned pack 22,853,663,008 bytes, whole-file sha256 `55983c5a…`) | `serve-qwen36` refuses any other file by name (`Qwen3.6 GGUF whole-file SHA-256 does not match the pinned artifact`) | **no** — the store holds a Qwen3.6-family directory with its `tokenizer.json` only, no weights | [measured] |
| MiniCPM5 (`minicpm5`, publisher pack 9,115,883,936 bytes, sha256 `658e7b69…`) | `serve-minicpm5` verifies the identity before the graph binds | **no** — no publisher pack of any quant | [measured] |
| Qwen3.8 2B, Q6_K (the class's control artifact) | `serve-qwen35` | **yes**: 1,606,323,584 bytes, sha256 `0c9fc69b74d8be52…`, the identity `tests/calibration_parity.rs` pins | [measured] |
| Qwen-family tokenizer (12,807,982 bytes, sha256 `5f9e4d49…`) | the served request's token vocabulary | **yes**, and it matches the engine's pin exactly | [measured] |

Two independent refusals therefore stand in front of the two target rows, and
the second one is an adapter property, not a store property [inspected]:

1. the artifact is absent, and the engine refuses to serve a substitute;
2. neither adapter has a device path. `serve-qwen36` builds
   `FileBackedQwen36`, whose decoder is `prepare_file_backed_cpu`; `serve-minicpm5`
   binds `crate::Cpu` and its own module doc states "there is no device path in
   this partition". A `served.device-request` row for either model is therefore
   `NOT_RUN` even with the artifact staged.

## Rows

**No row of this class executed at any revision on this branch.** This record
quotes no runner output, because none exists for it: the class's guard answers
"no artifact" before any row executes, and no `GPU workload: revision …` header
naming a commit on this branch was produced or recorded. What follows is the
runner's own no-artifact branch, read from `scripts/run-gpu-workload.sh:85–88` and
labelled **[inspected]**, not pasted from a run. It is what the runner prints; it
is not what it printed here.

```text
GPU tests executed:
  workload.artifact-identity     NOT_RUN  this host holds no open GGUF of the engine's model, so no artifact row can execute; nothing is downloaded for a test
  live-lane.LQ-016               NOT_RUN  no artifact of the engine's model on this host
  live-lane.LQ-018               NOT_RUN  no artifact of the engine's model on this host
  workload.served.device-request NOT_RUN  no artifact of the engine's model on this host
```

Those four and their detail strings are the guard's, verbatim. Three consequences
the earlier draft of this section got wrong, stated so the correction is explicit:

1. **`workload.headroom` and `workload.tokenizer` are not in it.**
   `run-gpu-workload.sh` emits headroom only after the artifact guard and the
   tokenizer only after it (`:115–128`); a run that holds no artifact prints
   neither. A headroom `PASS` in this record would be a row the tree it names
   cannot produce.
2. **There is no build row.** The runner has no `build` row on any path: the
   device binary is built inside the served row (`:164`) and a failed build is a
   `FAIL` on `workload.served.device-request` (`:166`). F-MW-02 is a finding
   here, not a row name.
3. **`workload.rows.pair` and `workload.rows.head-resident` have no `NOT_RUN`
   form.** They exist only once a served request has run (`:208–219`), so with no
   request there is no row of theirs to quote — not a row with a blocker.

Per model, the two target rows and the exact blockers, none of which is a runner
line:

| Model | `served.device-request` | Blocker |
| --- | --- | --- |
| `qwen36` (Qwen3.6) | `NOT_RUN` | (a) no artifact of the pinned pack on the cell; (b) the adapter is CPU-only; (c) no engine binary can be built on the cell this session (F-MW-02) |
| `minicpm5` (MiniCPM5) | `NOT_RUN` | (a) no publisher pack on the cell; (b) the adapter binds the CPU backend and has no device path; (c) the same build blocker |

No pass was invented, no artifact was modified, and no substitute file was
served to make a row exist. The artifact inventory above is a store read, not a
device row, and it stands on its own measurements.

## The build blocker on the cell — F-MW-02

The server binary for this class cannot be built on the cell, at two revisions
and in both profiles [measured]:

```text
debug   build, 25 sequential single-job attempts: 53 rustc SIGSEGVs, 0 successes
release build,  3 sequential single-job attempts:  8 rustc SIGSEGVs, 0 successes
```

The failing crate differs between attempts (`gemm-f32`, `gemm-c32`,
`proc_macro2` were observed in the logs), so this is not a deterministic source
fault; every attempt was `CARGO_BUILD_JOBS=1 CARGO_INCREMENTAL=0`, with the
compiler stack raised to 1 GiB, `debuginfo=0` and `codegen-units=1`, and the
toolchain is the preinstalled `rustc 1.101.0` the same host has used before.
This is the environment finding already carried in the 2026-12-31 record,
now blocking every model-workload row of this class on this cell rather than one
test binary. Nothing was installed, re-pinned or replaced to work around it.

## The engine fix this session made — the SSD tier on the served path

**Recorded finding:** the device row of 2026-12-31 printed
`ssd_backing_bytes=0` and `ssd_hits=0` beside the product claim of RAM + SSD
staging. Three causes were possible: a missing device-path wiring, an unset
budget, or the design's disabled default.

**Answer [inspected]:** all three readings were partly right, and they separate
by adapter:

- `serve-qwen35` (Qwen3.8, the only adapter that had run on the device) attaches
  the tier from a validated `ssd_path`/`ssd_bytes` pair and prints the ceiling in
  its plan line. With no pair declared the row is `0` **by design**: the tier is
  disabled by default and the settings surface validates the pair together
  (PT-0045). The recorded zero is an unset budget, not a broken device path.
- `serve-qwen36` and `serve-minicpm5` built `RangeCache::from_env()`, which reads
  the RAM budget and the window only, and never attached an SSD tier at all. The
  env pair (`RUSTILIO_CHAT_SSD_PATH`/`RUSTILIO_CHAT_SSD_BYTES`) and the settings
  file reached only the Qwen3.8 entry point, so for those two models the SSD half
  of the claim was **unreachable with any budget**: a missing wiring, fixed here.

At `8de4399b` [inspected]: the pair's two key names are declared once in
`src/residency/mod.rs` (`ENV_SSD_PATH`, `ENV_SSD_BYTES`), the settings surface
reads those constants instead of repeating the literals, `declared_ssd_tier`
resolves a non-empty path with a positive byte ceiling (both or neither),
`served_cache`/`served_cache_with` build the one cache the two CPU-reference
adapters now use, and `served_cache_from` is the boundary that refuses a half
pair instead of dropping it — the rule `validate_ssd` already applied to
`serve-qwen35`, now stated once for all three listeners. The Qwen3.6 and MiniCPM5
entry points call it and print the declared ceiling beside readiness, so the row
says `0` only when the process declared no pair. `report_request_cache` keeps its
one definition, `ServedFacts` is untouched, and
`src/local_chat_api/served.rs` stays at 494 lines, under the source cap.

**The coverage, stated at what it is.** Three tests, none of which executes a
listener — each needs a pinned 22.8 GB or 9.1 GB artifact the CPU gate does not
hold — so none of them is device evidence:

| Test | What it pins | Behavioural? |
| --- | --- | --- |
| `the_served_cache_attaches_the_declared_ssd_tier` (`tests/residency_cache.rs`) | the construction: `0` with no pair, 4 MiB with a declared one, the same ceiling from `TierPlan::for_run` | yes, and it pins the constructor only. The review's experiment `47b9f74c` reverted both adapter call sites to the base and it still passed — that is the gap this commit closes |
| `the_served_boundary_refuses_a_half_declared_pair` (`tests/residency_cache.rs`) | the declaration rule the listeners reach: a declared pair attaches, nothing stated is the disabled default, a half pair / zero ceiling / unparseable ceiling is refused with the settings surface's wording | yes: it calls `served_cache_from`, the function `served_cache` is, with the pair as a process states it |
| `the_served_cache_reads_the_declared_pair_from_the_process_environment` (`tests/served_cache_env.rs`) | the environment seam: the real `served_cache()` reads `ENV_SSD_PATH`/`ENV_SSD_BYTES`, attaches 4 MiB, refuses a ceiling with no path and returns the disabled default again | yes: it calls the entry point the adapters call, under the keys it reads |
| `both_cpu_reference_adapters_build_their_cache_through_the_one_construction` (`tests/residency_cache.rs`) | the two call sites: each adapter's source contains `residency::served_cache()`, prints through `ssd_tier_state`, and constructs no cache of its own | **no — this one is a source scan** (`include_str!` at compile time). It fails if either call site reverts to `RangeCache::from_env()`, which the review's `47b9f74c` tree confirms by inspection; its residue is named below |

Residue, so the claim is not read as stronger than it is: a source scan reads the
call text, so an adapter that keeps the call and hands the model a *different*
cache, or a refactor that moves the call behind a local helper in another module,
would pass it. The behavioural tests above cover the construction and the keys;
executing a listener is what would cover the call statement itself, and no test
in the tree does that today.

The consolidation with the SSD record of the same date added the tier's state
word, derived once in `residency::ssd_tier_state` and read by both the placement
plan line (from that record) and the two readiness lines here, so a plan and a
listener cannot disagree about one run. The device refusal the SSD record added
is the tree's only one; this branch carried no second copy to reconcile.


**Device proof of the fix: `NOT_RUN`.** The affected adapters cannot reach the
cell's device path (no device path in either adapter) and no row of this class
could execute there this session (F-MW-02). The fix is pinned by the CPU-side
named test only; the device row that would prove it is the same row the artifact
blocker already holds, and it stays `NOT_RUN` with that blocker named.

## Findings registered by this session

| Id | State | Row | Measured | Owner | Resolution criteria |
| --- | --- | --- | --- | --- | --- |
| F-MW-02 | **OPEN** | `workload.served.device-request` and every device test of this class on the ada cell | cell `ada-cell-0` (sm_89), trees `8de4399b` and `cb09c142`: 25 sequential single-job debug attempts produced 53 rustc SIGSEGVs and no binary; 3 release attempts produced 8 more; the failing crate differs per attempt (`gemm-f32`, `gemm-c32`, `proc_macro2`) | the lane holding the ada cell; the cell owner for the host itself | a `cargo build --locked --features cuda,local-chat-api --bin rustilio-engine` completes on the cell from a clean tree, and one row of this class executes there; until then every row stays `NOT_RUN` with this blocker |
| F-MW-03 | **FIXED in code at `758982ad`; device row pending** | `served.device-request` for `minicpm5` | cell `ada-cell-0`: `src/local_chat_api/minicpm5.rs` binds `crate::Cpu` and its module doc declares no device path in this partition; the store holds no publisher pack of the pinned identity either | the MiniCPM5 served-graph partition (PT-0024) The adapter now prepares the same identity-gated graph on the declared backend (`serve_on`), the graph reports its backend, and the declaration is held to it; the device row stays `NOT_RUN` because no publisher pack is on the cell. | the MiniCPM5 served row answers a request on a device cell with the same two-row pair, or the row is recorded as a CPU-only capability with the owner's ruling naming it |
| F-MW-04 | **FIXED in code at `758982ad`; device row pending** | `served.device-request` for `qwen36` | cell `ada-cell-0`: `serve-qwen36` is CPU-only (`FileBackedQwen36` prepares `prepare_file_backed_cpu`) and refuses any pack that is not the pinned 22,853,663,008-byte artifact; the store holds the family tokenizer only | the Qwen3.6 served-model partition (PT-0047's served-model set) `serve-qwen36 ... [device-index]` prepares `FileBackedQwen36` through `prepare_with_backend` and projects the untied head on the declared backend; the device row stays `NOT_RUN` because the pinned pack is not on the cell. | the Qwen3.6 served row answers a request on a device cell, or the row is recorded as CPU-only under an owner ruling; either way the artifact prerequisite is recorded beside it |
| F-MW-05 | **FIXED in code at `8de4399b`; device row pending** (`NOT_RUN`, F-MW-02); canonical id F-SSD-02 | the SSD half of the served path | `serve-qwen36` and `serve-minicpm5` never attached an SSD tier; the pair reached only `serve-qwen35` | product-efficiency PT-0047 (slice SL-0047) | closed when the named tests and the CI gate are green and a device row prints a non-zero `ssd_backing_bytes` with a declared pair. The code and test half is met; the device half is `NOT_RUN`, so the state is not `FIXED` bare. Alias of F-SSD-02 in [`pt0045-ssd-tier-state-2027-01-01.md`](../../product-efficiency/evidence/pt0045-ssd-tier-state-2027-01-01.md), which the residency owner holds and where the state is kept: one finding, two readings of the same wire, never two states |
| F-MW-06 | **FIXED at `758982ad`** | the served row's `backend=` key | `ServedRequest::line()` prints the literal `backend=cuda` for every adapter, so a CPU-served Qwen3.6 or MiniCPM5 request prints a device fact it did not measure | product-accelerator-18, partition **PT-0026** (batched prefill for the served dense graph), which owns `src/local_chat_api/served.rs` — not PT-0018, which is P6.1 release candidate assembly in `product-release` `ServedRequest` carries the listener's own declaration and `local_chat_api::device` supplies it; `a_reference_listener_never_reports_a_device_backend` fails on the old literal. Key order and the two-row contract are unchanged. | either the row names the backend the session actually ran (with a named test) or an owner ruling states that the key means the product backend; the key order and the two-row contract do not change |
| F-MW-07 | **FIXED** on this branch by `912d6cd5` and `ccd45dbc` (carried in from `work/2027-01-01-ssd-tier-models`); both rows were red at the base | `checksums` and `openspec-validate`, both red at the base | tree `41f02b2` (and unchanged at `origin/main`): `scripts/partition-scopes.py` records `6a21e82a…` and hashes `c1400d14…`; `change/product-accelerator` adds a requirement whose text is over 500 characters | the partitions that own the workspace tooling and the engine-parity package respectively | the recorded digest matches the script, or the script and the record are re-cut together; and the requirement's text moves into scenarios under the pinned validator's limit. Met on the merged tree by the checksum regeneration and the requirement shortening; the two rows read `OK` in the merged gate run below, and neither row was turned green by editing the standard or the validator |

| F-MW-08 | **OPEN** | the device activation path of `qwen36` | the graph's projections run on the declared backend, but no device kernel exists for RMS norm, RoPE, KV append, softmax attention, the gated-delta conv/scan, SiLU, residual add or MoE top-k (`crates/rustilio-cuda/cuda/matvec.cu` has eight entries, all projections or pointwise on a matrix); every one of them is host math between device projections | product-accelerator, device activation kernels | the operator inventory in [`device-adapters-2027-01-01.md`](../../product-accelerator/evidence/device-adapters-2027-01-01.md) shrinks for Qwen3.6, each entry named and gated by a parity test against the reference arm |
| F-MW-09 | **OPEN** | the device activation path of `minicpm5` | the same class for MiniCPM5: no kernel for its RMS norm, RoPE, softmax, output gating, SiLU, residual add or MoE top-k; and neither model has a resident device tier, because both prepare file-backed spans that are decoded and uploaded per projection call | the MiniCPM5 device partition | the same inventory shrinks for MiniCPM5, and a placement set is declared for the model before any residency claim |

F-MW-05 is fixed in code with its tests; its device row is held by F-MW-02 and
F-MW-03/04. Nothing else here is green: every device row of this class on this
cell is `NOT_RUN` with the blocker F-MW-02 names. The two findings the SSD
record of the same date raised are the same wire seen twice, so they are not
restated here as separate states: F-SSD-01 (the declared 50%-of-free-NVMe share
has no implementation anywhere in the tree) is **OPEN** with the residency owner
and is untouched by this branch, and F-SSD-03 (a zero `ssd_backing_bytes` read as
a measured tier) is **FIXED** for the plan line there.

## Gates at this branch tip

Rust is gated by the fleet CPU runner, not by a local build; the device rows
above are the only device-side work and they executed nothing.

- Run `53092883782` at tree `8de4399b`: **rc=1**, rustfmt only — the new test's
  tuple and call were over the 100-column width.
- Run `53093580419` at tree `cb09c142`: **rc=1**, rustfmt again, on the
  `prepare_with_cache` call in the Qwen3.6 entry point.
- Run `53094047574` at tree `41f02b2`: the Rust gates are green — `cargo fmt
  --check`, `cargo test --locked` (224 test-result lines ok, including
  `the_served_cache_attaches_the_declared_ssd_tier ... ok` in
  `tests/residency_cache.rs`), `cargo test --locked --all-features` (the same
  test ok again), `cargo clippy --all-targets --all-features -D warnings` and
  `cargo build --release --all-features` [measured]. The suite step is **rc=1**
  with `totals: 22 OK, 9 FAIL, 1 NOT_RUN`, of which the seven red rows are the
  documented baseline and the two differences from the 2026-12-31 baseline are
  pre-existing drift on the base, not this branch [measured]:

  | Row | Report line at `41f02b2` | Cause |
  | --- | --- | --- |
  | `checksums` | `gen-checksums: VERIFY FAIL — 1 problem(s): scripts/partition-scopes.py: DIGEST MISMATCH` | the tree records `6a21e82a…` for that script and the file at the base hashes `c1400d14…`; `git diff origin/main -- scripts/` is empty, so the drift arrives with the base |
  | `openspec-validate` | `✗ change/product-accelerator … ADDED "A quantizing engine path is judged under a declared engine-parity class": Requirement text is very long (>500 characters)` | the requirement the engine-parity partition landed at the base; this branch touches no part of that package |

  Both are carried as F-MW-07. Neither was made green here, and no tolerance,
  requirement or checksum was rewritten to turn a row green.
- Run `53095480079` at tree `f425c897` (this record): **rc=1** at the suite's
  `work-branches` step, which reports
  `work/2027-01-01-topology-redaction 43694d9d…: landed in origin/main and still
  open` — another session's branch, not this one; the step stops the job, so the
  Rust gates did not re-execute in that run and the green Rust result above
  stands at the last tree they ran on [measured].
- Run `53095989834` at tree `41c7972b`: `work-branches OK — 7 checked; 2 open
  with a live claim, none landed or stale`, so the whole sequence ran [measured].
  The Rust gates are green again
  (`the_served_cache_attaches_the_declared_ssd_tier ... ok` in both suites) and
  the suite step is **rc=1** at the same `totals: 22 OK, 9 FAIL, 1 NOT_RUN`,
  with the same seven documented baseline rows and the same two base drift rows
  of the table above.
- **The runs above are all older than this tree.** `d0fdda79` (the merge of the
  SSD tier record and the listener refusal) and this correction carry no run yet,
  so no green Rust line exists for the tree this record is read at. The sentence
  in `fb23a45f` — "the CPU gate never executed and this branch is uncompiled" —
  remains true of the tip until a run reports, and the rows added by the second
  record and by this correction are unexecuted, not green.
- **Lane state at `1ac0beed` — `NOT_RUN`.** The correction was dispatched twice
  (`53101089300`, `53101526531`), and both `rustilio-ci-2` and `rustilio-ci-3`
  report `offline` on every check, so each run sat `queued` with no runner
  assigned and was then `cancelled` by the next dispatch for the same ref
  (concurrency); a third dispatch at this SHA came from another session
  (`53101837179`) and is `queued`. There is therefore **no Rust line and no suite
  total at this tree**: `cargo fmt --check`, `cargo test --locked`, the
  all-features run and Clippy are all `NOT_RUN` here, and the two new tests and
  the refusal in `served_cache_from` are unexecuted until a runner picks the ref
  up. Nothing local compensates: no `cargo` command was run for this correction.

No local `cargo` command was run for this record: the CPU lane owns the Rust
gate and this cell is loud.

## nvdriver provenance for this record

The gate was checked at session start, at every evidence write and at handoff,
synchronously, against this session's own clean full clone [measured]:

```text
start     PASS nvdriver master 3f4ed98817dfbff3c514f16257db170eb688b54f up to date
handoff   PASS nvdriver master 8a8631c8948a0fbb7c23dbbf2358f67bcdf248f1 advanced from 3f4ed98817dfbff3c514f16257db170eb688b54f
verify    PASS nvdriver master 8a8631c8948a0fbb7c23dbbf2358f67bcdf248f1 matches expected 8a8631c8948a0fbb7c23dbbf2358f67bcdf248f1
correction PASS nvdriver master 047f9e73aa63243542187e4867df2643c512b519 advanced from e7dfbc514d392ec3141f02a96d2963761406f29e
```

The `correction` line is the gate at handoff of the evidence block's rewrite,
on the same per-session clone; upstream advanced three times while the block was
being corrected, and each advance is recorded at its own SHA rather than folded
into one "current" value. The revisions table carries the same four identities in
the order they were read.
`8a8631c8948a0fbb7c23dbbf2358f67bcdf248f1` is the handoff identity this record's
own run ends on, and the superseded `a5809b31` reading is not cited as current
anywhere.

The tip advanced while this session worked. This record derives no claim from
nvdriver: it executes no driver work, installs, loads and resets nothing, and the
cell's own identity line is not part of it. The identity is recorded because the
gate requires it at the SHA it names, not because anything here depends on it.

## What this record does and does not establish

Establishes: the cell holds the class's Qwen3.8 2B Q6_K control artifact and the
pinned tokenizer and neither target model's pack; both target adapters are
CPU-only; the SSD tier was unreachable from two served adapters and is now wired
through one shared construction, with the declaration rule and the environment
read covered behaviourally and the two call sites covered by a source scan; and
the cell cannot build this tree (F-MW-02). It establishes no headroom row: none
executed at any revision on this branch.

Does not establish: any model-workload row for Qwen3.6 or MiniCPM5; any headroom
or tokenizer row for this branch; any device proof of the SSD fix; any speed,
fit, quality or support claim; any P5 row; any cross-cell or cross-lane credit.
The CPU path stays the oracle and the test phase, never a product backend or
fallback.
