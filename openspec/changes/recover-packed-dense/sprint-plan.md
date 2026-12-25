# Sprint plan — dense-slice-replay (proposed)

**State:** proposed companion to the seven-track `local-inference-2026` plan, not a child of it. No sprint started, authorized or scheduled. The queue is [tasks.md](tasks.md). All work is CPU replay of recovered sources; no weights, device, driver, network or downloads.

## Substeps and dependencies

| Sub-sprint | Depends on | Observable pass |
| --- | --- | --- |
| S1 codec replay | Revised SHA and source paths | Every pinned vector and geometry matches; negatives refuse short, overlong (including extra whole blocks), partial-block and table-drift rows; exact declared row length is enforced before decode; `Q2_0` never takes NVFP4 geometry |
| S2 closed manifest replay | S1 codec constants | Closed set binds; malformed, not-closed, corrupt and fallback groups all refuse with no partial plan |
| S3 FFN and ring replay | S2 binding, S1 decode | `gate`/`up` bitwise at 1/2/4 ways; `down` within the historical synthetic `5e-6` relative-L2 bound (`1e-5` for the full FFN pass); ring emits source order under every schedule |
| S4 text boundary replay | S1 target metadata | Config, tokenizer and head negatives hold; the head takes exactly one finite hidden vector of the configured width and returns exactly `vocab` finite logits from `[vocab, hidden]` weights; lowest-id tie-break retained |
| S5 real-slice gate | S1–S3; owner-supplied ranges | `NOT_RUN` without exact pack length, per-range SHA-256, activation and external oracle; PASS only when the pinned test actually passes |

S1 before S2 because shard bytes derive from codec geometry. S3 may split into operator and ring after S2. S5 is last and artifact-specific; it does not gate S1–S4.

## Gates, roles and stop conditions

Writer executes and a separate reviewer re-runs the same commands and reads the evidence; the writer is never the only validator. Stop on: a missing pinned reference, a required real artifact, a device or driver action, or a demand to suppress a genuine lint. Keep the package `proposed`; no runtime acceptance, speed, fit or support claim is made. Reuse order is design.md's list; do not reorder codec geometry ahead of its oracle.
