# Automated OpenSpec work queue

**State:** on-demand. One item per invocation. No scheduler.
**Branch for this file:** `work/queue-wave2` off `research/alternate-driver-support`
(`94789b7`).
**Waves:** Wave 1 (items 1–14) is complete. Wave 2 is the remaining safe CPU
work. Hardware items are listed separately and are never automation candidates.

## Hard rules

- Wave 2 may run unattended on a CPU host. One item per run, write a run log,
  commit, push, stop.
- **No driver install, module load, service restart, device reset, or GPU
  weight download** in any automated item.
- Hardware items (H-series) require an explicit owner instruction for that run
  and a named host; never select them from the queue automatically.
- A red gate is recorded, not retried into green.
- DevGate scanners are `NOT_RUN` where `.devgate/` is absent; Rust and OpenSpec
  gates must pass.
- Do not rewrite shared branches. Each item runs on its own branch or the
  current queue branch with owner approval.

## Wave 1 — complete (history)

Items 1–14 (inventory, ID map, gate wrapper, sprint harnesses, evidence
template, dispositions, apply/bind IDs) are recorded on
`work/openspec-automated-run` with run logs under
`docs/qa/automated-runs/`. Do not rerun them.

## Wave 2 — safe automated items

| # | Item | Output | Gate |
| --- | --- | --- | --- |
| 15 | NVRTC candidate inventory on a host without a GPU: versioned libraries, ordering, selected override | `docs/qa/<date>-nvrtc-candidates.md` + small report script | unit tests; no device work |
| 16 | CUDA device description/version matrix from the current selector (one host) | `docs/qa/<date>-cuda-version-matrix.md` | `check-cuda` only if GPU owner already scheduled it; otherwise NOT_RUN |
| 17 | Speculative verifier implementation on SmolLM2: block verify, KV rollback, prompt lookup | `src/smollm2/*` + ignored gate | exact IDs/text/stop vs baseline and oracle |
| 18 | Batched SmolLM2 decode experiment with `B in {1,2,4,8,16}` | ignored test + `docs/qa/<date>-smollm2-batching.md` | exact per-session IDs; separate memory/timing |
| 19 | Packed-codec CPU design + one supported-codec row decode path (Q4_K first) | design note + decoder test | independent bytes/values; no GPU |
| 20 | Dense target metadata report: exact Qwen 27B/Glimmer revisions, codecs, FFN sizes, licenses | `docs/research/dense-targets.md` | sourced facts only; no weights |
| 21 | IQ*/Q2_0/Q2_K/Q3_K decoder implementation plan and scalar prototypes | design + bounded decoder tests | spec/GGML semantics; no model reads |
| 22 | Bank-ceiling harness generalized to a supplied pack + prompt set | script + run log | harness runs on SmolLM2; target run marked NOT_RUN without weights |
| 23 | Async-ring scheduler skeleton over an in-memory source (no CUDA) | module/test | deterministic output, no device |
| 24 | Benchmark harness v2: raw samples, peak RSS, batch dimension, cache caveat | script/doc update | oracle IDs first; timing separate |
| 25 | Repeated-L6 capture gate wiring against a supplied root/archive | script only | fail closed; pass only with real captures |
| 26 | Bring the build-host lane workflow onto this branch (CI, guardrails, specs) | workflows/docs | openspec strict; workflow lint |

**Suggested order:** 20 -> 19 -> 21 -> 17 -> 18 -> 22 -> 24 -> 23 -> 15 -> 16 ->
25 -> 26. Item 16 and any device step require the GPU owner even if the item is
listed here.

### Wave 2 status

- [x] 20 dense target metadata
- [ ] 19 packed-codec design + Q4_K row proof
- [ ] 21 IQ*/Q2 decoder plan and scalar prototypes
- [ ] 17 speculative verifier on SmolLM2
- [ ] 18 batched SmolLM2 experiment
- [ ] 22 generalized bank-ceiling harness
- [ ] 24 benchmark harness v2
- [ ] 23 async-ring scheduler skeleton
- [ ] 15 NVRTC candidate inventory
- [ ] 16 CUDA version matrix (owner-scheduled device step)
- [ ] 25 repeated-L6 capture gate wiring
- [ ] 26 build-host workflow on this branch

## H-series — hardware, owner-gated only

These are deliberately outside automation. Each names the host and the rollback.

| # | Item | Host | Gate |
| --- | --- | --- | --- |
| H1 | nvdriver Ada compatibility probe on a non-production card/VFIO | dedicated guest | identity + `cuInit`; no host swap |
| H2 | nvdriver VFIO CUDA parity | dedicated guest | full `check-cuda` parity + dmesg |
| H3 | Host nvdriver swap with rollback window | build-host, owner present | parity twice, restore stock, fresh boot |
| H4 | Packed quantized row kernel on device | build-host | row parity vs CPU; no FP32 expansion |
| H5 | Pinned async ring + copy/compute overlap | build-host | identical hashes, measured overlap |
| H6 | Target dense FFN bank ceiling on real activations | build-host + target pack | oracle residual budget before router |

## Run recipe

```sh
git switch work/queue-wave2
# claim the next Wave 2 item, write docs/qa/automated-runs/<date>-item-NN.md
cargo fmt --all -- --check
cargo test --locked
cargo test --locked --all-features
cargo clippy --locked --all-targets --all-features -- -D warnings \
  -A clippy::needless_range_loop
cargo build --locked --release --all-features
openspec validate --all --strict
git add <item paths>
git commit -m "queue(item NN): <title>"
git push origin work/queue-wave2
```

## Stop conditions

- A gate fails for a reason this item introduced: fix it in the same run or
  leave the item unchecked with the blocker.
- A gate fails for pre-existing reasons: record it; suppress only the known
  local lint.
- Any hardware, driver, service or weight-download temptation: stop and hand it
  to the owner.
