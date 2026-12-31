# GPU acceptance battery — executed at five lane revisions

**Date:** 2026-12-31
**Run class:** supervised fixture-parity device-lane check
(`openspec/changes/device-parity-window-2026-12-26/`, owner ruling 2026-12-26). It
is not a qualification, model-workload or unattended run, it feeds no P5 row and
it makes no performance, quality or support claim.
**Device:** one designated device, public label `gpu-0`; cell label
`pascal-control`. Identity as the engine reports it, redacted:
`CUDA gpu-0 cell=pascal-control sm_61, driver=proprietary (proc_version),
nvrtc=12.9` [measured]. The device name, serial, UUID, driver build string and the
host topology are deliberately not recorded here.
**Procedure:** [`docs/GPU-TEST-PROCEDURE.md`](../../../../docs/GPU-TEST-PROCEDURE.md).
**Runner:** `scripts/run-gpu-tests.sh` (this branch).

## Revisions

| Lane | Revision | Note |
| --- | --- | --- |
| request-id join | `173c307b45bb6731679f9eb3595bfab60f0c3323` | branch `work/2026-12-31-reqid-join`, throwaway checkout |
| single-merge arrival | `893366c398ef4d27f055ae472502f01564fbbc0e` | branch `work/2026-12-31-n1-merge`, throwaway checkout; tooling-only, the standing battery result at the SHA satisfies it |
| procedure merge | `2c3c4fa981306daa6a1056847a60bfa396f58c7a` | merge of `origin/main` `cd8ac6948aebc2d19f3f584b4cf98a6cab258d7a` into `work/2026-12-31-gpu-test-procedure`; the battery re-ran at the merged tip so no row rests on a pre-merge revision |
| pin-bump merge | `5db874073a2941420ee914c04f69452476f28efa` | merge of `origin/main` `01fec3937d600843eeac9d997401e1a602bebbb0` plus the review record and the two Low findings; the battery re-ran at the merged tip |
| request-id join merge | `e30e16dbe8249955b8d7c3ebec4eaca15b2474d5` | `work/2026-12-31-reqid-join` after merging `origin/main` `2e688aa4de9fe7f7536c6e47de0f451cf96dd24c`; `173c307b45bb6731679f9eb3595bfab60f0c3323` is an ancestor, and the battery re-ran at this tip |

The two throwaway checkouts were created from `origin/main`
`a9763a64c90152da9cdc9ff13cb824048a2ba531` at the exact lane SHA; the runner was
copied in as local tooling and excluded from the tree's own `info/exclude`, so
the tree stayed clean and the result is attributable to the recorded revision
(the battery's `readiness.clean-tree` row reports PASS in both runs).

## Invocations

The two lane runs, from a clean checkout, as one wrapped rebuild:

```sh
NVDRIVER_SOURCE=<this session's own clean full nvdriver clone> \
CARGO_TARGET_DIR=/var/tmp/gpu-battery-target \
TMPDIR=/var/tmp/gpu-battery-tmp CARGO_BUILD_JOBS=2 GPU_TEST_CELL=pascal-control \
CUDA_VISIBLE_DEVICES=0 \
  python3 -B scripts/rebuild.py -- bash scripts/run-gpu-tests.sh \
    --summary-out <private run directory>/summary.json
```

Run-start identity printed by the wrapper, verbatim:
`PASS nvdriver master 2ba8066d52c5c607ceb4e8fbd61542c29fb3e7ce up to date`, and
`PASS rust stable 1.101.0 4fe83d837d4fb63f0c49e9bf5c74ea07cb8ced25`. The
wrapper re-verified both after the battery and printed
`PASS rebuild verified nvdriver 2ba8066d52c5c607ceb4e8fbd61542c29fb3e7ce rust 1.101.0 4fe83d837d4fb63f0c49e9bf5c74ea07cb8ced25`.
An earlier attempt in the `n1-merge` lane ran while upstream advanced from
`c0ec4d32a04dbb1fd17aa15e87de0c920cbd3945` to `2ba8066d52c5c607ceb4e8fbd61542c29fb3e7ce`;
the wrapper failed closed and both tips were re-run at the new identity, so no
row below rests on a drifted run.

The pin-bump run at `5db874073a2941420ee914c04f69452476f28efa` used the same
invocation in the same worktree, with the run-start identity
`PASS nvdriver master 056e4c3972e6bc1f957bb728f8ecd86b97433d0f up to date` and
`PASS rust stable 1.101.0 4fe83d837d4fb63f0c49e9bf5c74ea07cb8ced25`; the wrapper
re-verified both after the battery and printed
`PASS rebuild verified nvdriver 056e4c3972e6bc1f957bb728f8ecd86b97433d0f rust 1.101.0 4fe83d837d4fb63f0c49e9bf5c74ea07cb8ced25`.
Both ends of that bracket name the same nvdriver commit, so the row set above
belongs to exactly that source identity.

The merged-tip run at `2c3c4fa981306daa6a1056847a60bfa396f58c7a` used the same
invocation in the procedure lane's own worktree, with the run-start identity
`PASS nvdriver master 5a4be19dc062c9cf974b09ce052a1e357562ca4f advanced from 2ba8066d52c5c607ceb4e8fbd61542c29fb3e7ce`
and `PASS rust stable 1.101.0 4fe83d837d4fb63f0c49e9bf5c74ea07cb8ced25`; the
wrapper re-verified both after the battery and printed
`PASS rebuild verified nvdriver 5a4be19dc062c9cf974b09ce052a1e357562ca4f rust 1.101.0 4fe83d837d4fb63f0c49e9bf5c74ea07cb8ced25`.
The advance is the canonical tip moving between lanes, not a mid-run drift: the
battery compares the run-start and run-end identity and fails closed on a
mismatch, so the rows below belong to exactly that source identity.

The request-id join merge run at `e30e16dbe8249955b8d7c3ebec4eaca15b2474d5`
used the same invocation in this lane's own worktree, with the run-start
identity `PASS nvdriver master a1362dd3b1d1441e18067e888fc29bdef2c2ba1a up to date`
and `PASS rust stable 1.101.0 4fe83d837d4fb63f0c49e9bf5c74ea07cb8ced25`; the
wrapper re-verified both after the battery and printed
`PASS rebuild verified nvdriver a1362dd3b1d1441e18067e888fc29bdef2c2ba1a rust 1.101.0 4fe83d837d4fb63f0c49e9bf5c74ea07cb8ced25`.
Both ends of the bracket name the same nvdriver commit, so the row set above
belongs to exactly that source identity.

## GPU tests executed

| Row | 173c307 | 893366c | 2c3c4fa | 5db8740 | e30e16d |
| --- | --- | --- | --- | --- | --- |
| `readiness.device-node` | PASS | PASS | PASS | PASS | PASS |
| `readiness.watchdog` | PASS | PASS | PASS | PASS | PASS |
| `readiness.model-server-ports` | PASS | PASS | PASS | PASS | PASS |
| `readiness.clean-tree` | PASS | PASS | PASS | PASS | PASS |
| `readiness.page-cache` | NOT_RUN | NOT_RUN | NOT_RUN | NOT_RUN | NOT_RUN |
| `build.cuda-binary` (the binary builds with `--features cuda`) | PASS | PASS | PASS | PASS | PASS |
| `fixtures.cuda.bigram` | PASS | PASS | PASS | PASS | PASS |
| `fixtures.cuda.residual` | PASS | PASS | PASS | PASS | PASS |
| `fixtures.cuda.contextual` | PASS | PASS | PASS | PASS | PASS |
| `device.identity` | PASS | PASS | PASS | PASS | PASS |
| `check-cuda` (stock fixture gate, exact parity line) | PASS | PASS | PASS | PASS | PASS |
| `live-lane.LQ-009` (packed Q6_K rows match the CPU reference) | PASS | PASS | PASS | PASS | PASS |
| `live-lane.LQ-010` (split Q6_K reduction is bitwise repeatable) | PASS | PASS | PASS | PASS | PASS |
| `rows.residency-format` | PASS | PASS | PASS | PASS | PASS |
| `rows.request-id-join` | PASS | NOT_RUN | NOT_RUN | NOT_RUN | PASS |
| `live-lane.LQ-016` | NOT_RUN | NOT_RUN | NOT_RUN | NOT_RUN | NOT_RUN |
| `live-lane.LQ-018` | NOT_RUN | NOT_RUN | NOT_RUN | NOT_RUN | NOT_RUN |
| `served.device-request` | NOT_RUN | NOT_RUN | NOT_RUN | NOT_RUN | NOT_RUN |
| `model-workload.gpu` | NOT_RUN | NOT_RUN | NOT_RUN | NOT_RUN | NOT_RUN |

The `2c3c4fa` column repeats the `893366c` column row for row: the merge brought
in release-gate tooling only, and `work/2026-12-31-reqid-join` is not an ancestor
of the merged tip, so `rows.request-id-join` stays NOT_RUN there by the same
contract rather than a blanket failure. The `5db8740` column repeats it again:
that merge brought the AIGGP pin bump and a release record, no code path the
battery executes.

The `e30e16d` column is the request-id join lane's own merged tip, and it is the
first merge column whose history contains `173c307b45bb6731679f9eb3595bfab60f0c3323`:
the merge brought the release-gate fix, the AIGGP pin bump, `v0.1.0-alpha.81` and
the GPU procedure, and `rows.request-id-join` reports PASS here for the same
reason it does in the `173c307` column — the join is in the ancestry, not
inferred from a neighbouring cell.

All rows are `measured` on the device the battery selected, except
`rows.residency-format` and `rows.request-id-join`, which are a **row-format**
check in the CUDA build and dispatch no device work (stated below, not upgraded).
The four PASS readiness rows are the block the battery writes before the build,
and `readiness.page-cache` is the fifth, `NOT_RUN` in the table and in the
NOT_RUN list below.

The three integer fixtures, executed through the invocation the acceptance
finding names and compared with the CPU oracle's payload [measured]:

```
backend=cuda model=bigram     tokens=[1, 2] stop=Eos   == CPU oracle
backend=cuda model=residual   tokens=[2, 1] stop=Eos   == CPU oracle
backend=cuda model=contextual tokens=[1]    stop=Eos   == CPU oracle
```

`check-cuda` ended with exactly `CUDA parity PASS (atol=0.00001, rtol=0.00001)`
and exit 0 on all four revisions: every prepared fixture's logits and generation,
the FP32 and resident matvecs, the resident activation widths and the two
contextual prompts matched the in-process CPU oracle [measured].

## The request-id row in the CUDA run

At `173c307`, with `RUSTILIO_PROFILE=1`, the served reporter's request row
carried the id the listener admitted, not the placeholder [measured; the id is
redacted to its shape]:

```
residency-request: scope=request req=chatcmpl-rustilio-<pid>-<clock>-<seq> hits=2 misses=2 hit_bytes=0 miss_bytes=0 bytes_read=8192 fills=0 evictions=0 ssd_hits=0 ssd_hit_bytes=0 demoted_ranges=0 demoted_bytes=0 promoted_ranges=0 promoted_bytes=0 discarded_ranges=0 discarded_bytes=0 ssd_spilled_bytes=0 ssd_reread_bytes=0 ssd_spill_events=0 ssd_reread_events=0 window_bytes=0 read_ahead_bytes=0
```

The cumulative row carried no `req=` key and the pair kept the declared key
order, `read_ahead_bytes` last. At `893366c` the same check reports
`rows.request-id-join` NOT_RUN: the `n1-merge` lane branches from `a9763a6` and
predates the join, so its served row prints the placeholder by design and the
battery asserts the matching contract instead of a blanket failure. The merged
tip `2c3c4fa` reports the same NOT_RUN for the same reason: the join branch is
not in its ancestry.

At `e30e16d`, the joined lane's merged tip, the same run measured the join on the
Messages surface [measured; id redacted to its shape]:

```
residency-request: scope=request req=msg_rustilio-<pid>-<clock>-<seq> hits=2 misses=2 hit_bytes=0 miss_bytes=0 bytes_read=8192 fills=0 evictions=0 ssd_hits=0 ssd_hit_bytes=0 demoted_ranges=0 demoted_bytes=0 promoted_ranges=0 promoted_bytes=0 discarded_ranges=0 discarded_bytes=0 ssd_spilled_bytes=0 ssd_reread_bytes=0 ssd_spill_events=0 ssd_reread_events=0 window_bytes=0 read_ahead_bytes=0
```

so `rows.request-id-join` is PASS there: `173c307b45bb6731679f9eb3595bfab60f0c3323`
is an ancestor of the merged tip and the row carries the admitted id.

**Scope of this row.** It is a row-format check in the CUDA build: the served
path ran with the `local-chat-api` and `cuda` features in the same binary the
battery built for the device, and it dispatched no device work. A served request
*on* the device is `served.device-request`, and it stays NOT_RUN.

## NOT_RUN rows and blockers

| Row | Blocker |
| --- | --- |
| `live-lane.LQ-016`, `live-lane.LQ-018` | Both name `RUSTILIO_Q35_MODEL` and need the pinned Qwen3.8 2B Q6_K artifact; a model-workload run is a separate class and no such run is authorized here |
| `served.device-request` | Same pinned-artifact requirement; a served device request is a model-workload run |
| `model-workload.gpu` | No real-weight GPU run executes on this host: the pinned open GGUF artifact is not staged for the engine, and the battery downloads nothing |
| `readiness.page-cache` | Dropping the page cache needs root and changes host state outside this class; the battery measures no timing, so cache warmth cannot bias a bitwise parity result |

Every row above is recorded, none is a silent skip, and none counts as a pass.

## What this does not establish

No real-weight GPU run, no model-level parity, quality, throughput, memory or
sustained-run claim, and no qualification row. The fixture parity here is the
test-phase control; the CPU side is the oracle, never a product backend or
fallback. Nothing ran in a container, VM or guest, no driver was installed,
loaded, unloaded or reset, no power state changed and no model server was
started or stopped. A result in this cell is not transferred or cross-credited
to any other cell or lane (D-REV-3).
