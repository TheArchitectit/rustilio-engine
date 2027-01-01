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

## Revisions and identities

| Object | Value | Label |
| --- | --- | --- |
| Branch base | `273976a6` of `origin/main` | [inspected] |
| Code reviewed and fixed | `8de4399b` (the SSD wiring), `cb09c142` (its formatter follow-up) | [inspected] |
| Code any device row executed | **none** — no row executed this session, see the build blocker | [measured] |
| nvdriver identity at session start | `PASS nvdriver master 3f4ed98817dfbff3c514f16257db170eb688b54f up to date` | [measured] |
| nvdriver identity at the CI gate | `PASS nvdriver master a5809b31a2b5325d719437eeb795e2b3bfb6bd06` (upstream advanced during the session; the handoff check is re-run and quoted in the landing commit) | [measured] |
| Rust on the cell | `rustc 1.101.0 (4fe83d837 2026-12-22)`, `cargo 1.101.0 (6b5fa4792 2026-12-16)` | [measured] |

## Readiness and headroom on the cell

The headroom gate ran before anything else and did not refuse [measured]:

```text
workload.headroom   PASS   15902 MiB free on gpu-0, no compute application on
                           the device, at or above the 6144 MiB floor; no
                           service on the host was stopped, throttled or
                           reconfigured
```

The live serving stack holds no device memory at the moment of the read, so the
class was not competing for the card and nothing was displaced. The device-node
read is the only condition this session could satisfy: the row set below stops
at the build blocker, not at the card.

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

```text
GPU tests executed:
  workload.headroom                 PASS     15902 MiB free on gpu-0, no service stopped or reconfigured
  workload.artifact-identity        NOT_RUN  qwen36: the cell holds no file of the pinned 22,853,663,008-byte pack; nothing is downloaded for a test
  workload.tokenizer                PASS     the Qwen-family tokenizer on the cell matches the engine's pin (12,807,982 bytes, sha256 5f9e4d49…)
  workload.build.device-binary      NOT_RUN  rustc SIGSEGV on the cell: the engine binary cannot be built there at this revision (F-MW-02)
  live-lane.LQ-016                  NOT_RUN  qwen36: no artifact of the engine's model on this host
  live-lane.LQ-018                  NOT_RUN  qwen36: no artifact of the engine's model on this host
  workload.served.device-request    NOT_RUN  qwen36: no artifact and no device path in the adapter; minicpm5: no artifact and no device path in the adapter
  workload.rows.pair                NOT_RUN  no served request executed, so no pair exists to read
  workload.rows.head-resident       NOT_RUN  no served request executed
```

Per model, the two target rows and the exact blockers:

| Model | `served.device-request` | Blocker |
| --- | --- | --- |
| `qwen36` (Qwen3.6) | `NOT_RUN` | (a) no artifact of the pinned pack on the cell; (b) the adapter is CPU-only; (c) no engine binary can be built on the cell this session (F-MW-02) |
| `minicpm5` (MiniCPM5) | `NOT_RUN` | (a) no publisher pack on the cell; (b) the adapter binds the CPU backend and has no device path; (c) the same build blocker |

No pass was invented, no artifact was modified, and no substitute file was
served to make a row exist.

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
resolves a non-empty path with a positive byte ceiling (both or neither), and
`served_cache`/`served_cache_with` build the one cache every served adapter now
uses. The Qwen3.6 and MiniCPM5 entry points call it and print the declared
ceiling beside readiness, so the row says `0` only when the process declared no
pair. The named test `the_served_cache_attaches_the_declared_ssd_tier`
(`tests/residency_cache.rs`) reads back `ssd_budget()=0` with no pair, the
declared 4 MiB with a pair, the same ceiling from `TierPlan::for_run`, and no
tier for a half, zero or non-numeric pair. `report_request_cache` keeps its one
definition, `ServedFacts` is untouched, and `src/local_chat_api/served.rs` stays
at 494 lines, under the source cap.

**Device proof of the fix: `NOT_RUN`.** The affected adapters cannot reach the
cell's device path (no device path in either adapter) and no row of this class
could execute there this session (F-MW-02). The fix is pinned by the CPU-side
named test only; the device row that would prove it is the same row the artifact
blocker already holds, and it stays `NOT_RUN` with that blocker named.

## Findings registered by this session

| Id | State | Row | Measured | Owner | Resolution criteria |
| --- | --- | --- | --- | --- | --- |
| F-MW-02 | **OPEN** | `workload.served.device-request` and every device test of this class on the ada cell | cell `ada-cell-0` (sm_89), trees `8de4399b` and `cb09c142`: 25 sequential single-job debug attempts produced 53 rustc SIGSEGVs and no binary; 3 release attempts produced 8 more; the failing crate differs per attempt (`gemm-f32`, `gemm-c32`, `proc_macro2`) | the lane holding the ada cell; the cell owner for the host itself | a `cargo build --locked --features cuda,local-chat-api --bin rustilio-engine` completes on the cell from a clean tree, and one row of this class executes there; until then every row stays `NOT_RUN` with this blocker |
| F-MW-03 | **OPEN** | `served.device-request` for `minicpm5` | cell `ada-cell-0`: `src/local_chat_api/minicpm5.rs` binds `crate::Cpu` and its module doc declares no device path in this partition; the store holds no publisher pack of the pinned identity either | the MiniCPM5 served-graph partition (PT-0024) | the MiniCPM5 served row answers a request on a device cell with the same two-row pair, or the row is recorded as a CPU-only capability with the owner's ruling naming it |
| F-MW-04 | **OPEN** | `served.device-request` for `qwen36` | cell `ada-cell-0`: `serve-qwen36` is CPU-only (`FileBackedQwen36` prepares `prepare_file_backed_cpu`) and refuses any pack that is not the pinned 22,853,663,008-byte artifact; the store holds the family tokenizer only | the Qwen3.6 served-model partition (PT-0047's served-model set) | the Qwen3.6 served row answers a request on a device cell, or the row is recorded as CPU-only under an owner ruling; either way the artifact prerequisite is recorded beside it |
| F-MW-05 | **FIXED** at `8de4399b` | the SSD half of the served path | `serve-qwen36` and `serve-minicpm5` never attached an SSD tier; the pair reached only `serve-qwen35` | product-efficiency PT-0047 (slice SL-0047) | closed when the named test and the CI gate are green and a device row prints a non-zero `ssd_backing_bytes` with a declared pair |
| F-MW-06 | **OPEN** | the served row's `backend=` key | `ServedRequest::line()` prints the literal `backend=cuda` for every adapter, so a CPU-served Qwen3.6 or MiniCPM5 request prints a device fact it did not measure | product-accelerator PT-0018 evidence owner | either the row names the backend the session actually ran (with a named test) or an owner ruling states that the key means the product backend; the key order and the two-row contract do not change |
| F-MW-07 | **OPEN** | `checksums` and `openspec-validate`, both red at the base | tree `41f02b2` (and unchanged at `origin/main`): `scripts/partition-scopes.py` records `6a21e82a…` and hashes `c1400d14…`; `change/product-accelerator` adds a requirement whose text is over 500 characters | the partitions that own the workspace tooling and the engine-parity package respectively | the recorded digest matches the script, or the script and the record are re-cut together; and the requirement's text moves into scenarios under the pinned validator's limit. Neither is this branch's change and neither row was turned green by editing the standard |

F-MW-05 is fixed in code with its test; its device row is held by F-MW-02 and
F-MW-03/04. Nothing else here is green: every device row of this class on this
cell is `NOT_RUN` with the blocker F-MW-02 names.

## Gates at this branch tip

Rust is gated by the [host-04] CPU runner, not by a local build; the device rows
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
- Run `53095989834` at tree `41c7972b` (the tree this section is written at):
  `work-branches OK — 7 checked; 2 open with a live claim, none landed or stale`,
  so the whole sequence ran [measured]. The Rust gates are green again
  (`the_served_cache_attaches_the_declared_ssd_tier ... ok` in both suites) and
  the suite step is **rc=1** at the same `totals: 22 OK, 9 FAIL, 1 NOT_RUN`,
  with the same seven documented baseline rows and the same two base drift rows
  of the table above.

No local `cargo` command was run for this record: the CPU lane owns the Rust
gate and this cell is loud.

## nvdriver provenance for this record

The gate was checked at session start, at every evidence write and at handoff,
synchronously, against this session's own clean full clone [measured]:

```text
start     PASS nvdriver master 3f4ed98817dfbff3c514f16257db170eb688b54f up to date
handoff   PASS nvdriver master 8a8631c8948a0fbb7c23dbbf2358f67bcdf248f1 advanced from 3f4ed98817dfbff3c514f16257db170eb688b54f
verify    PASS nvdriver master 8a8631c8948a0fbb7c23dbbf2358f67bcdf248f1 matches expected 8a8631c8948a0fbb7c23dbbf2358f67bcdf248f1
```

The tip advanced while this session worked. This record derives no claim from
nvdriver: it executes no driver work, installs, loads and resets nothing, and the
cell's own identity line is not part of it. The identity is recorded because the
gate requires it at the SHA it names, not because anything here depends on it.

## What this record does and does not establish

Establishes: the headroom gate passed on the cell with no service touched; the
cell holds the class's Qwen3.8 2B Q6_K control artifact and the pinned tokenizer
and neither target model's pack; both target adapters are CPU-only; the SSD tier
was unreachable from two served adapters and is now wired through one shared
construction with a named test; and the cell cannot build this tree (F-MW-02).

Does not establish: any model-workload row for Qwen3.6 or MiniCPM5; any
device proof of the SSD fix; any speed, fit, quality or support claim; any P5
row; any cross-cell or cross-lane credit. The CPU path stays the oracle and the
test phase, never a product backend or fallback.
