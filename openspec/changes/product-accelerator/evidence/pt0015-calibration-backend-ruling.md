# Owner ruling — SL-0016 calibration-backend blocker (PT-0015)

- **Date:** 2026-12-29
- **Decision:** the `calibration-backend` blocker on SL-0016 is RESOLVED by
  definition. PT-0015 brings up the minimal packed calibration path
  (Qwen3.8 2B Q6_K) from the landed P4.1 parts (the PT-0009/PT-0010 packed
  operators and ranges); there is no external calibration backend to wait
  for. The partition's own first deliverable is the path.
- **Registry effect:** the stale `blocked_on: ["calibration-backend"]` entry
  was removed from the SL-0016 row of `openspec/slices/registry.jsonl` on
  main by the process commit that cleared the ratified blocker, following
  the D-LI-05 precedent; `openspec/slices/tracking.md` was updated in the
  same commit. The precedent is commit `c6d7457b5f8059b792aa78ddbbb9ee245226e087`,
  which cleared the ratified D-LI-05 blocker from SL-0015.
- **Scope guard:** a claim on PT-0015 authorizes no device step beyond the
  partition's declared scope. The calibration path is CPU-first; any GPU
  step remains behind the pre-GPU checklist and the partition's own gates.
- **Where this note lands:** it rides PT-0015's branch through independent
  review, per the records-are-partition-work rule.
