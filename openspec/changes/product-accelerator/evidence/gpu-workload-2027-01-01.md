# GPU workload battery — measured on the device cell (2027-01-01)

[measured] The model-workload battery `scripts/run-gpu-workload.sh` ran on the
approved GPU host ([`GPU-HOSTS.md`](../../../../docs/GPU-HOSTS.md),
`[gpu-host-a]`) at revision `a12b56d3c670853c4f26fbbc70ccb18a817c1201`, one
device (public label `gpu-0`, cell `cuda-device-q35`). Run class:
**supervised model-workload** — no qualification claim, no fixture-parity row,
no unattended row. The battery's own summary is recorded on the cell outside
this repository (it carries host paths); the row table below is the recorded
result.

## Identity checks (the battery's own, before any model work)

| row | result | detail |
| --- | --- | --- |
| workload.headroom | PASS | 15,654 MiB free on gpu-0, at or above the 6,144 MiB floor; no service stopped or reconfigured |
| workload.artifact-identity | PASS | model=qwen3.8-2b quant=Q6_K matches the pinned identity (1,606,323,584 bytes, sha256 `0c9fc69b74d8be52ee28c388518f31787b65be35d3db882a66a0d548eba8d4df`, recomputed on the host before the run) |
| workload.tokenizer | PASS | the pinned family tokenizer loads from the artifact's own store |

## GPU tests executed

| row | result | what it reports |
| --- | --- | --- |
| live-lane.LQ-016 | PASS | `device_prefill_is_repeatable_within_each_path` reports ok on gpu-0 (batched prefill repeats within each declared path) |
| live-lane.LQ-018 | PASS | `the_quantized_path_tracks_the_reference_within_the_engine_parity_class` reports ok on gpu-0 |
| live-lane.LQ-023 | PASS | `the_exact_f32_path_reproduces_the_reference_within_the_strict_tolerance` reports ok on gpu-0 |
| workload.served.device-request | PASS | two real requests answered 200 on gpu-0 through the engine with `RUSTILIO_PROFILE=1` |
| workload.rows.pair | PASS | each request printed exactly two rows: its own under the admitted id and the cumulative row |
| workload.rows.head-resident | PASS | each served row carries `head_resident=-`; the dash is a build without the counter set, not a device fact |

Battery result: `failed: 0`; every executed row passed.

## Served rows measured in this run

The request id is recorded by shape only (`chatcmpl-rustilio-<pid>-<clock>-<seq>`),
the battery's own redaction.

- `residency-request: scope=request` row: hits=17 misses=7 hit_bytes=28,560
  miss_bytes=11,760 bytes_read=29,360,128 fills=7 evictions=0, SSD counters
  zero, window_bytes=4,194,304.
- `residency: scope=cumulative` row beside it: hits=4,688 misses=454
  used_bytes=230,686,720 budget_bytes=53,687,091,200, SSD counters zero.
- `PROFILE` row: cell=cuda-device-q35 lane=model-workload backend=cuda
  path=batched prompt_tokens=17 prompt_ms=1984.354 total_ms=2909 stop=eos
  generated_tokens=7 session_init_ms=0.685 prepare_ms=0.693 queue_ms=0.008.

## What this row set supports, and what it does not

- It is the measured basis the engine-parity class judgment asks for: the
  quantized path inside the declared class and the exact-F32 path inside its
  strict tolerance, on the cell, at the revision named above.
- It is a supervised workload run: it claims no P5 qualification, no
  acceptance and no support. The strict-failure history on the shared
  workstation is superseded by these cell numbers for THIS revision and this
  artifact only.
- The build was the ordinary debug profile of the battery (the parity tests
  select their own profiles); `head_resident` is uninstrumented in this build
  and reads `-` by design.
