# Evidence index and open-decisions ledger

**Date:** 2026-12-24
**Queue item:** Wave 5 / 40 — "Evidence index and open-decisions ledger".
**Gate column:** "links + statuses only".
**Branch:** `work/queue-wave2`.

Every row below is a relative link to a committed file plus one status word, and
nothing else: no new measurement, number, run or compatibility claim is
introduced by this file. Where a row needs a fact, the fact lives in the linked
file and the link is the whole claim. If a status here ever disagrees with the
outcome line in the linked file, **the linked file wins** and this table is the
thing to fix.

## Status vocabulary

| Status | Meaning |
| --- | --- |
| **DONE** | Queue item executed, deliverable committed, item gate met, checkbox ticked. |
| **RECORDED** | A run or inspection report exists at the link. This index did not re-read, re-run or upgrade it. |
| **NOT_RUN** | The step the row names did not happen. The exact blocker is in the linked file. |
| **BLOCKED** | Deliverable exists, but the row's own gate cannot be satisfied from this line. |
| **OPEN** | An owner decision, supply or authorisation is required. No automated run can close it. |

H-series items (`H1`–`H6` in [the queue](../../openspec/AUTOMATED-RUN-QUEUE.md#h-series--hardware-owner-gated-only))
are owner-gated and are listed in the queue only; they are not rows here.

---

## 1. Queue position at this commit

Source: [openspec/AUTOMATED-RUN-QUEUE.md](../../openspec/AUTOMATED-RUN-QUEUE.md)
and [RUNNER-CONTRACT.md](../qa/automated-runs/RUNNER-CONTRACT.md).

| Wave | Rows | State |
| --- | --- | --- |
| 2 | 15, 17–26 | All ticked except **16** |
| 2 | **16** CUDA device matrix | **NOT_RUN** — device step, no owner confirmation ([log](../qa/automated-runs/2026-12-24-item-16.md#why-not-run)) |
| 3 | 27–31 | All ticked |
| 4 | 32, 33a–33d, 34–37 | All ticked |
| 5 | **38** branch reconciliation | **BLOCKED** — note written, four checks unrun ([note](./ci-driver-reconciliation.md#item-gate--all-four-ci-checks-not_run-on-the-driver-line)) |
| 5 | **39** build-host lane run | **OPEN** — needs a PR/trigger route ([note](./ci-driver-reconciliation.md#what-would-turn-the-gate-green)) |
| 5 | **40** evidence index | **DONE** — this file |

---

## 2. Research notes (`docs/research/`)

| Document | What it holds | Status | Item |
| --- | --- | --- | --- |
| [dense-targets.md](./dense-targets.md) | Pinned Glimmer 30B / Qwen 27B revisions, codecs, FFN sizes, licences | **RECORDED** | 20 |
| [q4k-packed-row.md](./q4k-packed-row.md) | Q4_K block contract for an on-device row kernel (design only) | **RECORDED** | 19 |
| [iq-q2-decoder-plan.md](./iq-q2-decoder-plan.md) | IQ\*/Q2_0/Q2_K/Q3_K plan, proven scalar prototypes, remaining codecs | **RECORDED** | 21 |
| [nvdriver-ada.md](./nvdriver-ada.md) | Pinned nvdriver source audit for Ada/GB20x CUDA path coverage | **RECORDED** | 27 |
| [vfio-nvdriver-runbook.md](./vfio-nvdriver-runbook.md) | build-host VFIO passthrough runbook, inspect-only preflight, rollback | **RECORDED** | 28 |
| [driver-matrix.md](./driver-matrix.md) | Driver / userspace / NVRTC compatibility cells and NOT_RUN register | **RECORDED** | 31 |
| [ci-driver-reconciliation.md](./ci-driver-reconciliation.md) | Measured merge base, conflict set, per-path resolution rule, CI gate blocker | **BLOCKED** | 38 |
| [alternate-driver-support/README.md](./alternate-driver-support/README.md) | Inert overlay: what the lane is and what stays inert until wiring | **RECORDED** | Wave 1 |
| [01-nvdriver-platform.md](./alternate-driver-support/01-nvdriver-platform.md) | nvdriver platform and bring-up research | **RECORDED** | Wave 1 |
| [02-cuda-path-compatibility.md](./alternate-driver-support/02-cuda-path-compatibility.md) | CUDA path compatibility research | **RECORDED** | Wave 1 |
| [03-engine-integration-design.md](./alternate-driver-support/03-engine-integration-design.md) | Engine integration design and evidence ledger | **RECORDED** | Wave 1 |
| [04-ci-runner-infra.md](./alternate-driver-support/04-ci-runner-infra.md) | CI runner infrastructure and lane host decision | **RECORDED** | Wave 1 |
| [05-spec-guardrails-aiggp.md](./alternate-driver-support/05-spec-guardrails-aiggp.md) | Spec, guardrails and AI-governance research | **RECORDED** | Wave 1 |

Vendor lane kit and workflows referenced by items 29–31:
[ops/ci/nvdriver-lane/README.md](../../ops/ci/nvdriver-lane/README.md),
[ops/ci/nvdriver-lane/preflight.sh](../../ops/ci/nvdriver-lane/preflight.sh),
[.github/workflows/cuda-nvdriver.yml](../../.github/workflows/cuda-nvdriver.yml).

---

## 3. Host and device measurements (`docs/qa/`)

| Document | Host / scope | Status |
| --- | --- | --- |
| [2026-12-24-cuda-device-parity-build-host.md](../qa/2026-12-24-cuda-device-parity-build-host.md) | build-host, RTX 4080 SUPER, stock 580.196.07, `check-cuda` exit 0 | **RECORDED** (measured) |
| [2026-12-24-nvrtc-generation-selection-build-host.md](../qa/2026-12-24-nvrtc-generation-selection-build-host.md) | build-host, CUDA 13.1.1 vs 12.4 PTX generation failure and fix | **RECORDED** (measured) |
| [2026-12-24-nvrtc-candidates.md](../qa/2026-12-24-nvrtc-candidates.md) | build-host, NVRTC candidate inventory, no context opened | **RECORDED** |
| [2026-12-24-smollm2-batching.md](../qa/2026-12-24-smollm2-batching.md) | CPU, SmolLM2-135M, `B in {1,2,4,8,16}`, exact per-session IDs | **RECORDED** |
| [2026-12-24-smollm2-bench-v2.md](../qa/2026-12-24-smollm2-bench-v2.md) | build-host, CPU, raw samples / peak RSS, warm-cache only | **RECORDED** |

Qwen3.6 and SmolLM2 build-out runs, 2026-12-22 (linked, not re-read here):
[base](../qa/2026-12-22-qwen36-base.md), [block](../qa/2026-12-22-qwen36-block.md),
[chat](../qa/2026-12-22-qwen36-chat.md),
[chat-continuation](../qa/2026-12-22-qwen36-chat-continuation.md),
[gguf](../qa/2026-12-22-qwen36-gguf.md), [greedy](../qa/2026-12-22-qwen36-greedy.md),
[head](../qa/2026-12-22-qwen36-head.md), [local-api](../qa/2026-12-22-qwen36-local-api.md),
[memory](../qa/2026-12-22-qwen36-memory.md), [operators](../qa/2026-12-22-qwen36-operators.md),
[stack](../qa/2026-12-22-qwen36-stack.md),
[resident-activations](../qa/2026-12-22-resident-activations.md),
[smollm2-cpu](../qa/2026-12-22-smollm2-cpu.md) — status for all thirteen:
**RECORDED**.

---

## 4. Automated run logs (`docs/qa/automated-runs/`)

One row per queue item. Commit is the item's `queue(item NN)` commit on this
branch; the log is the row's own record.

| Item | Commit | Log | Status | Deliverable |
| ---: | --- | --- | --- | --- |
| 15 | `09725de` | [log](../qa/automated-runs/2026-12-24-item-15.md) | **DONE** | `src/nvrtc_compat.rs`, `scripts/check-nvrtc-candidates.sh` |
| 16 | `9643419` | [log](../qa/automated-runs/2026-12-24-item-16.md) | **NOT_RUN** | none (log only) |
| 17 | `1ee096d` | [log](../qa/automated-runs/2026-12-24-item-17.md) | **DONE** | `src/smollm2/speculative.rs` |
| 18 | `12b7352` | [log](../qa/automated-runs/2026-12-24-item-18.md) | **DONE** | `src/smollm2/batch.rs` |
| 19 | `81a50dc` | [log](../qa/automated-runs/2026-12-24-item-19.md) | **DONE** | `tests/q4_k_codec.rs` |
| 20 | `1794149` | [log](../qa/automated-runs/2026-12-24-item-20.md) | **DONE** | [dense-targets.md](./dense-targets.md) |
| 21 | `c7bb1b3` | [log](../qa/automated-runs/2026-12-24-item-21.md) | **DONE** | `src/quant_codecs.rs` |
| 22 | `77ba89a` | [log](../qa/automated-runs/2026-12-24-item-22.md) | **DONE** | `src/bank_ceiling.rs`, `scripts/check-bank-ceiling.sh` |
| 23 | `f82f5b5` | [log](../qa/automated-runs/2026-12-24-item-23.md) | **DONE** | `src/async_ring.rs` |
| 24 | `06deabb` | [log](../qa/automated-runs/2026-12-24-item-24.md) | **DONE** | `tests/smollm2_bench.rs` |
| 25 | `7948885` | [log](../qa/automated-runs/2026-12-24-item-25.md) | **DONE** | `scripts/check-repeat-l6-capture.sh` |
| 26 | `9ca86a7` | [log](../qa/automated-runs/2026-12-24-item-26.md) | **DONE** | four workflows, `scripts/lint-workflows.py` |
| 27 | `fdbef2b` | [log](../qa/automated-runs/2026-12-24-item-27.md) | **DONE** | [nvdriver-ada.md](./nvdriver-ada.md) |
| 28 | `4318f41` | [log](../qa/automated-runs/2026-12-24-item-28.md) | **DONE** | [vfio-nvdriver-runbook.md](./vfio-nvdriver-runbook.md) |
| 29 | `2231c02` | [log](../qa/automated-runs/2026-12-24-item-29.md) | **DONE** | `ops/ci/nvdriver-lane/` |
| 30 | `9d7b4b7` | [log](../qa/automated-runs/2026-12-24-item-30.md) | **DONE** | `cuda-nvdriver.yml` + policy test |
| 31 | `e43d112` | [log](../qa/automated-runs/2026-12-24-item-31.md) | **DONE** | [driver-matrix.md](./driver-matrix.md) |
| 32 | `df5f9f4` | [log](../qa/automated-runs/2026-12-24-item-32.md) | **DONE** | `tests/q4_k_row_proof.rs` |
| 33a | `a77b7fe` | [log](../qa/automated-runs/2026-12-24-item-33a.md) | **DONE** | `tests/iq2_xs_decoder.rs` |
| 33b | `c12616a` | [log](../qa/automated-runs/2026-12-24-item-33b.md) | **DONE** | `tests/iq1_s_decoder.rs` |
| 33c | `6d15e57` | [log](../qa/automated-runs/2026-12-24-item-33c.md) | **DONE** | `tests/iq1_m_decoder.rs` |
| 33d | `f6d06e1` | [log](../qa/automated-runs/2026-12-24-item-33d.md) | **DONE** | `tests/q2_0_decoder.rs` |
| 34 | `a9a8d72` | [log](../qa/automated-runs/2026-12-24-item-34.md) | **DONE** | `src/ffn_shard.rs` |
| 35 | `0d30aab` | [log](../qa/automated-runs/2026-12-24-item-35.md) | **DONE** | `src/shard_manifest.rs` |
| 36 | `a64d2e6` | [log](../qa/automated-runs/2026-12-24-item-36.md) | **DONE** | `src/dense_text.rs` |
| 37 | `f46f0bb` | [log](../qa/automated-runs/2026-12-24-item-37.md) | **DONE** (real-data half **NOT_RUN**) | `tests/dense_ffn_slice.rs`, `tests/support/dense_slice.rs` |
| 38 | `62aa4cd` | [log](../qa/automated-runs/2026-12-24-item-38.md) | **BLOCKED** (unticked) | [ci-driver-reconciliation.md](./ci-driver-reconciliation.md) |
| 40 | this commit | [log](../qa/automated-runs/2026-12-24-item-40.md) | **DONE** | this file |

Runner contract for every row: [RUNNER-CONTRACT.md](../qa/automated-runs/RUNNER-CONTRACT.md).
Item 39 has no log: it is still **OPEN**, see G-07 below.

## 5. Parity baseline

| Document | What it holds | Status |
| --- | --- | --- |
| [parity/strata-v0.2.38.md](../parity/strata-v0.2.38.md) | Pinned Strata v0.2.38 release identity and product-acceptance inventory | **RECORDED** (full parity open, per its own text) |
| [parity/upstream-packages-v0.2.38.tsv](../parity/upstream-packages-v0.2.38.tsv) | Feed-entry inventory accompanying the baseline | **RECORDED** |

---

## 6. Open-decisions ledger

Nothing in this section is closed by an automated run. Each row names the file
that holds the substance and the smallest thing that would settle it.

### 6.1 Owner decisions (**OPEN**)

| ID | Decision | Evidence | Settled by |
| --- | --- | --- | --- |
| D-01 | Which 27B is the dense target: `Qwen3.8-27B` (pack exists) or `Qwen3.6-27B` (same shape, no pack) | [dense-targets.md](./dense-targets.md#qwen38-27b-assumed-qwen-27b) | owner, in writing |
| D-02 | Dense strategy: implement the remaining codecs (`IQ2_XXS`, `IQ2_S`, `IQ3_XXS`, `IQ3_S`, `IQ4_XS`, `Q2_K`/`Q3_K` row readers) or choose a supported-codec pack | [dense-targets.md](./dense-targets.md#engine-blocker), [iq-q2-decoder-plan.md](./iq-q2-decoder-plan.md#not-claimed) | owner selects; each codec then needs its own item |
| D-03 | Execute the gates-line → driver-line merge (six path resolutions) | [ci-driver-reconciliation.md](./ci-driver-reconciliation.md#resolution-rule-per-conflicted-path) | owner-visible unit of work, not a queue item |
| D-04 | CI trigger route: PR base `main`, broaden trigger lists, or land `.github/` on `main` | [ci-driver-reconciliation.md](./ci-driver-reconciliation.md#what-would-turn-the-gate-green) | owner |
| D-05 | Correct the three drift statements in `docs/ci.md` | [ci-driver-reconciliation.md](./ci-driver-reconciliation.md#drift-found-in-docscimd-not-edited-by-this-run) | owner, then a docs item |
| D-06 | Adopt OpenSpec CLI 1.14.3 and re-run the strict negative control | [item 26 log](../qa/automated-runs/2026-12-24-item-26.md#not_run-and-blockers) | owner; needs `.devgate` |
| D-07 | Assert an exact `rustc 1.100.1` pin (host here is `1.97.1`) | [item 26 log](../qa/automated-runs/2026-12-24-item-26.md#not_run-and-blockers) | owner; needs the pinned image |
| D-08 | Reconcile the oracle venv: torch `2.9.0+cpu` local vs `2.8.0+cpu` pinned | [item 24 log](../qa/automated-runs/2026-12-24-item-24.md#not_run-and-blockers) | owner |
| D-09 | Rewrite `src/strata_native_index/gqa.rs:148` and drop the Clippy suppression in `ci.yml` | [item 26 log](../qa/automated-runs/2026-12-24-item-26.md#pre-existing-red-not-caused-by-this-item) | a Rust item, owner-approved |
| D-10 | Supply the build-host lane image / container runtime the lane needs | [item 26 log](../qa/automated-runs/2026-12-24-item-26.md#not_run-and-blockers) | owner; host rules gate container runtimes |
| D-11 | Supply the Ada/GB20x GSP firmware set for the chosen release | [nvdriver-ada.md](./nvdriver-ada.md#7-gaps-that-survive-this-audit) (gap 3) | owner action, outside every automated item |
| D-12 | Resolve the ADA/GB20x bring-up caveats: GMCAPI is AD10x-only, ReBAR/BAR1 guidance is inconsistent, no engine toolkit floor is asserted | [nvdriver-ada.md](./nvdriver-ada.md#7-gaps-that-survive-this-audit) (gaps 4–6) | owner decision, then a bring-up probe |
| D-13 | Re-affirm a build-host VFIO window, and answer O1–O7 (IOMMU group, console path, pin build, ROM, accepted NVRTC generation, attribute 115 / primary context, window itself) | [vfio-nvdriver-runbook.md](./vfio-nvdriver-runbook.md#11-open-questions) | owner, in writing |

### 6.2 Device-gated verifications (**NOT_RUN**)

| ID | Verification | Evidence | Exact blocker |
| --- | --- | --- | --- |
| V-01 | Item 16 CUDA device description/version matrix | [item 16 log](../qa/automated-runs/2026-12-24-item-16.md#why-not-run) | device work; no owner-scheduled host for this run |
| V-02 | Driver-matrix open cells C3, C4, C5, C7/C8, C9/C10, Rule-3 `803`, 580.x point-release spread | [driver-matrix.md](./driver-matrix.md#7-not_run-register) | each row carries its own; none closable by an automated run |
| V-03 | Attribute 115 and GB20x primary-context retain | [nvdriver-ada.md](./nvdriver-ada.md#7-gaps-that-survive-this-audit) (gaps 1–2) | needs the engine's probe on the target card |
| V-04 | On-device packed Q4_K row kernel | [q4k-packed-row.md](./q4k-packed-row.md) | design + host proof only; device kernel is H4 |
| V-05 | Bank ceiling on target activations | [item 22 log](../qa/automated-runs/2026-12-24-item-22.md#target-packs--not_run) | no local target pack; weight download prohibited (H6) |

### 6.3 Data- and infrastructure-gated gates

| ID | Gate | Evidence | Status | Exact blocker |
| --- | --- | --- | --- | --- |
| G-01 | Repeated-L6 native capture gates | [item 25 log](../qa/automated-runs/2026-12-24-item-25.md#not_run-and-blockers) | **NOT_RUN** | no capture set supplied; wrapper fails closed |
| G-02 | Layer-0 real dense FFN slice | [item 37 log](../qa/automated-runs/2026-12-24-item-37.md#why-the-ranges-are-supplied-not-derived) | **NOT_RUN** | no exact ranges/oracle supplied; both packs fail at index time |
| G-03 | Cold-page-cache load and timing | [item 24 log](../qa/automated-runs/2026-12-24-item-24.md#not_run-and-blockers) | **NOT_RUN** | needs host cache state the contract excludes |
| G-04 | Target-model benchmark (Qwen 27B, Glimmer) | [item 24 log](../qa/automated-runs/2026-12-24-item-24.md#not_run-and-blockers) | **NOT_RUN** | no local pack; no weight download |
| G-05 | DevGate scanners (traceability, gap scan, secret scan, negative control) | [item 26 log](../qa/automated-runs/2026-12-24-item-26.md#not_run-and-blockers) | **NOT_RUN** | `.devgate/` absent on this branch |
| G-06 | All four CI checks on this line (item 38) | [ci-driver-reconciliation.md](./ci-driver-reconciliation.md#item-gate--all-four-ci-checks-not_run-on-the-driver-line) | **BLOCKED** | workflows trigger on `main` only; PR base is the research branch; `main`'s `.github` is empty |
| G-07 | build-host lane run on this line (item 39) | [ci-driver-reconciliation.md](./ci-driver-reconciliation.md#what-would-turn-the-gate-green) | **OPEN** | needs D-04 and D-10 first; reserved for the owner |

---

## 7. Not claimed

This file measures nothing. It does not re-read the 2026-12-22 build-out runs,
does not re-run any gate listed above, does not promote a `NOT_RUN` to green,
and does not upgrade a **RECORDED** row to **DONE**. It does not read
`.devgate/` (absent), does not touch a device, driver, module, service or weight
file, and does not change `main` or `research/alternate-driver-support`.

Statuses were copied from each linked file's own outcome. Where a row is
**RECORDED**, the linked file is the evidence and this line is only a pointer.
