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

**Suggested order:** 20 -> 19 -> 21 -> 17 -> 18 -> 22 -> 24 -> 23 -> 15 -> 25 ->
26 (16 is owner-gated and skipped by automation). Item 16 and any device step require the GPU owner even if the item is
listed here.

### Wave 2 status

- [x] 20 dense target metadata
- [x] 19 packed-codec design + Q4_K row proof
- [x] 21 IQ*/Q2 decoder plan and scalar prototypes
- [x] 17 speculative verifier on SmolLM2
- [x] 18 batched SmolLM2 experiment
- [x] 22 generalized bank-ceiling harness
- [x] 24 benchmark harness v2
- [x] 23 async-ring scheduler skeleton
- [x] 15 NVRTC candidate inventory
- [~] 16 CUDA version matrix — ON HOLD: needs owner-scheduled build-host access; automation must skip
- [x] 25 repeated-L6 capture gate wiring
- [x] 26 build-host workflow on this branch

## Wave 3 — driver readiness (safe, no hardware change)

| # | Item | Output | Gate |
| --- | --- | --- | --- |
| 27 | Audit pinned nvdriver source for Ada/GB20x CUDA path coverage | `docs/research/nvdriver-ada.md` | source citations; no load |
| 28 | build-host VFIO passthrough runbook: IOMMU group, guest, rollback | `docs/research/vfio-nvdriver-runbook.md` | commands inspect-only |
| 29 | nvdriver lane preflight script and image template (no install) | `ops/ci/nvdriver-lane/` | dry-run + no-install test |
| 30 | Harden `cuda-nvdriver` workflow: manual-only, no-install assertions | workflow + policy test | schedule absent; preflight fails closed |
| 31 | Driver/userspace/NVRTC compatibility matrix | `docs/research/driver-matrix.md` | sourced cells; NOT_RUN named |

### Wave 3 status

- [x] 27 nvdriver Ada source audit
- [x] 28 VFIO runbook
- [x] 29 lane preflight/image (no install)
- [x] 30 workflow hardening
- [x] 31 compatibility matrix

## Wave 4 — dense engine buildout (safe CPU)

| # | Item | Output | Gate |
| --- | --- | --- | --- |
| 32 | Q4_K packed-row decode proof against independent GGML values | decoder test | exact decoded bits; no GPU |
| 33 | IQ2_XS/IQ1_S/IQ1_M/Q2_0 scalar decoders, one codec per item | decoder modules/tests | GGML reference vectors |
| 34 | Dense FFN row-shard operator, synthetic 1/2/4-way | module/test | gate/up bitwise; down tolerance vs FP64 |
| 35 | Closed shard manifest + loader validation | parser/tests | malformed/corrupt/fallback negatives |
| 36 | Dense text adapter scaffold: config, tokenizer, head boundary | adapter/tests | no weights; exact tokenizer/head contract |
| 37 | Layer-0 real FFN slice gate, data-gated | opt-in test/script | NOT_RUN without exact ranges |

### Wave 4 status

- [x] 32 Q4_K row proof
- [x] 33a IQ2_XS decoder
- [x] 33b IQ1_S decoder
- [x] 33c IQ1_M decoder
- [x] 33d Q2_0 decoder
- [x] 34 dense FFN shard operator
- [x] 35 shard manifest validation
- [x] 36 dense text scaffold
- [x] 37 real FFN slice (data-gated)

## Wave 5 — integration and audit

| # | Item | Output | Gate |
| --- | --- | --- | --- |
| 38 | Reconcile CI/gates branch with driver branch | merge/rebase note | all four CI checks |
| 39 | Run the build-host lane on this line | workflow/docs | green run recorded |
| 40 | Evidence index and open-decisions ledger | `docs/research/INDEX.md` | links + statuses only |

### Wave 5 status

- [~] 38 branch reconciliation — ON HOLD: needs an owner merge/policy decision plus the item-39 Clippy fix and a four-workflow dispatch; automation must skip
- [~] 39 build-host on driver line — ON HOLD: needs the item-33d Clippy fix (`src/quant_codecs.rs:135`, clippy 0.1.100) plus one owner dispatch of `ci.yml`; automation must skip
- [x] 40 evidence index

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
