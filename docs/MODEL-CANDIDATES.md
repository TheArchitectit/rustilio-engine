# Model candidates

*Recorded 2026-12-28. Candidates only. Nothing here is a support claim, a fit
claim, a quality claim or a work authorization.*

This is a register of open-GGUF models that have been prepped as possible future
graphs for the engine. It exists so a later decision is made against written
facts instead of memory. Recording a model here does not ratify it, does not
substitute it for anything the plan already names, does not create a slice or a
task, and does not authorize a download, a run or a release.

## Intake rules

- **Open GGUF only.** Product inference runs open GGUF weights. A model that
  ships only in another container format is excluded from this register no
  matter how convenient it is.
- **Weights stay out of the tree.** Third-party weights, benchmark dumps and
  private inventories are never committed here. This file records identity and
  publisher figures only.
- **Licenses are binding.** Each row's license note is part of the entry. A
  restriction is not a footnote.
- **Small models first, then cumulative support.** The active first path is the
  staged Qwen3.8 2B Q6_K. New models are supported one at a time after the
  engine works, each with its own graph, adapter and gate; the owned portfolio
  and this register together are the forward queue, not permission to start
  several graphs at once.

## Register

| Candidate | Publisher | Total / active | Routing | Context | Publisher GGUF sizes | License |
| --- | --- | --- | --- | --- | --- | --- |
| Bienenelfe-Mini | Aleph Alpha | 11.9B / 0.65B | 6 of 384 experts + 1 shared, 50 all-MoE layers | 262K | IQ3_XXS 5.37 GB, IQ4_XS 6.57 GB, Q4_K_M about 8 GB, Q6_K 10.8 GB | Apache 2.0; all use is subject to the end user's licence agreement with the model's creator |
| MiniCPM5-15B-A2.5B | OpenBMB | 15B / 2.5B | 16 of 160 experts + 1 shared | 524K | Q4_K_M 9.12 GB, Q8_0 16 GB, BF16 30 GB | Apache 2.0 per the model card; any GGUF conversion needs its own identity and parity check (see the note below) |

### Bienenelfe-Mini (Aleph Alpha)

Primary candidate on the shortlist. Architecture notes that matter for an
adapter: llama.cpp names the architecture `bienenelfe1`; attention is GQA with a
512-token sliding window and a full-attention layer every 5th layer; the
template is ChatML-style; vocabulary is 128K. On the publisher's own evals the
Q4_K_M build loses 2.0 points and the IQ3_XXS build loses 13.4, so the cheaper
quant is not free.

**The licence and the request are different facts.** The quantisations are
Apache 2.0, and the model card says the publisher imposes no condition beyond
that licence; it separately asks for research-only use. This project is
research, any internal use is for research, and all use of the model is
subject to the end user's licence agreement with the model's creator. The
model is not included in this repository or its releases.

### MiniCPM5-15B-A2.5B (OpenBMB)

Alternate candidate, and the better one for early speculative decoding: the
publisher ships an 862 MB DSpark drafter as a separate sidecar GGUF, which is
the shape the engine's second-graph work would want to exercise.

**Conversion-fidelity warning.** Atomic Chat, a third-party quantizer, reports
that its BF16 GGUF matched the native checkpoint at only 387 of 589 sampled
positions (65.70%). This was not a measurement of the publisher's GGUF files.
Treat any GGUF conversion, official ones included, as needing its own identity
and parity check before any result is believed; do not take a GGUF filename
as evidence that the weights are the weights.

## Excluded from the register

| Model | Reason |
| --- | --- |
| Mini-Qwen4-MoE-160M | Ships safetensors only; no official open GGUF was found. Violates the open-GGUF-only rule and is not a plumbing exception. If a verified open GGUF appears later it can be a cheap plumbing fixture for the Qwen4 graph, never a quality model. |
| Bienenelfe 1.1 (75B / 3.44B active) | Not a tiny model. Out of scope for bring-up; revisit only under a later envelope decision. |

## Model-support slice queue

These are **future goal slices**, not active work and not new ledger entries.
They are ordered by readiness, not by model quality. An owner may promote a row
to a real slice only after the preceding engine gate has passed and the exact
model identity is available; promotion follows the normal OpenSpec + slice
registry process. Every row remains `NOT_RUN` until then.

| Goal slice | Model | Registry | Graph class | Fit / size class | Entry dependency | Evidence gate |
| --- | --- | --- | --- | --- | --- | --- |
| M-small-1 | Qwen3.8 2B Q6_K | M-13 | first engine graph | 1.61 GB; current Phase 1 artifact | P5.1b engine gate passes | P1.2 CPU oracle, then P5.1b device parity |
| M-small-2 | Bienenelfe-Mini (GGUF) | future | MoE 11.9B/0.65B, 50 all-MoE layers | 5.37-10.8 GB publisher quants | Phase 1 engine gate passes; identity, license and open-GGUF proof | Small-MoE graph + oracle; Apache 2.0, research use |
| M-small-3 | MiniCPM5-15B-A2.5B (GGUF) | future | MoE 15B/2.5B, 16/160 + shared | 9.12 GB Q4_K_M publisher quant | Phase 1 engine gate passes; conversion identity and parity check | Small-MoE graph + oracle; optional DSpark draft check |
| M-small-4 | LFM2.5-8B-A1B | future | MoE 8B/1B, 32 experts, 4 active | lower quants fit target cards per research note | owned open GGUF identity + engine gate | Small-MoE bring-up |
| M-small-5 | Velvet2-12B-A2.7B | future | MoE 12.6B/2.7B, 2 dense + 28 MoE | small enough for bring-up per note | owned GGUF + llama.cpp/support verified | Small-MoE graph + oracle |
| M-medium-1 | Qwen4-35B-A3B | M-01 | MoE 256 experts/8 active, SSM+attention, nextn | 38.58 GB; expert streaming on 16 GiB | Phase 1 engine gate; P4 placement and P5 qualification | Daily primary candidate: measured GPU release gate |
| M-medium-2 | Muse 1.5 30B | M-02..M-06 | dense/windowed attention; mixed quants | 8.7-16.9 GB variants; exact fit unmeasured | P6.1 complete; choose one variant by identity | Second graph: P6.2a release envelope |
| M-medium-3 | Inkling-2-Mini (GGUF) | M-07 | MoE 128 experts/8 active, loop/SWA | 16.53 GB; fit unmeasured | P6.1 complete; identity and graph support | Second-graph alternative: P6.2a |
| M-medium-4 | Nemotron-Labs-Cascade-3-30B-A3B | future | Mamba + MoE + attention hybrid | likely beyond 16 GB at Q4, estimate | owned GGUF, license and envelope decision | State-space kernel coverage |
| M-medium-5 | ZAYA1.5-8B-Diffusion | future | MoE 8.8B/1.3B, top-1 + diffusion drafting | see model card | owned GGUF and support verification | Speculative verifier-only differential |
| M-medium-6 | Maxwell-V1-Flash | future | MoE 35B/3B, 256 experts/12 active | about 20.8 GB Q4 mix | owned GGUF and envelope decision | Heavy routing + placement |
| M-large-1 | Qwen3.8-Flash-Next | M-14/M-15 | MoE 512 experts/10 active; SSM | 94 GB class; beyond memory | placement and envelope decision; no download | Beyond-memory admission test |
| M-large-2 | DeepSeek-V4.1-Flash | M-16 | MoE 384 experts/6 active; engram tables | 116.84 GB; engram_embd absent; partial 2/5 set rejected | complete component manifest and envelope decision | Beyond-memory admission test |
| M-large-3 | GLM-5.4 | future | Loop Transformer, 256 experts/8 active; custom license | server class | license and envelope decision | Architecture watch only |
| M-large-4 | Hy4.1-flash | future | MoE 220B/12B with Engram lookup | 133 GB combined build | component manifest and envelope decision | Lookup-table + beyond-memory planning |
| M-large-5 | Ling-3.1 / 3.3-flash | future | MoE 560B/25B; MIT | 226-354 GB published builds / no finished files for 3.3 | availability, identity and envelope decision | Long-term architecture watch |
| M-large-6 | INTELLECT-4 | future | MoE 284B/13B; DeepSeek-family graph; MIT | see model card | owned GGUF and envelope decision | Reuses DeepSeek-family graph work |

The queue intentionally includes both dense and MoE models, from small bring-up
graphs through the daily primary and beyond-memory tests. The owned portfolio
manifest is the identity source for `M-*` rows; the research register is the
source for `future` rows. No fit, quality, support or download claim is made.

## Future MoE and architecture queue

*Transcribed from the owner's 2026-12-27 research note "Tiny MoE candidates for
rustilio" (Google Docs; research only, nothing downloaded or run). These are
additional candidates for the cumulative-support queue, not commitments and
not a change to the D-LI-02 phase order. File sizes are publisher or third-party
figures, not measurements by this project; engine support is unverified unless
the note says otherwise.*

| Candidate | Total / active | Routing / architecture | Context | GGUF and size notes | Why it matters later |
| --- | --- | --- | --- | --- | --- |
| LFM2.5-8B-A1B | 8B / 1B | 32 experts, 4 active | See model card | Lower quants fit both target cards per the note | Cheap second bring-up MoE |
| Velvet2-12B-A2.7B | 12.6B / 2.7B | 2 dense + 28 MoE layers; Apache 2.0 | See model card | GGUF and llama.cpp support not checked | Small early MoE candidate; verify conversion and support first |
| Nemotron-Labs-Cascade-3-30B-A3B | 30B / 3B | 23 Mamba, 23 MoE, 6 attention layers; OpenMDW-1.1 | See model card | Q4 likely beyond 16 GB by estimate | Exercises state-space kernels |
| ZAYA1.5-8B-Diffusion | 8.8B / 1.3B | Top-1 MoE; built-in diffusion drafting | See model card | See model card | Speculative-decoding interest |
| Maxwell-V1-Flash | 35B / 3B | 256 experts, 12 active | See model card | About 20.8 GB at Q4 mix | Heavy routing test |
| Qwen3.8-Flash-Next | 125B / 6B | Hybrid MoE | See model card | About 56 GB memory + 38 GB SSD estimate for Q4 | Architecture to track; beyond-memory class |
| GLM-5.4 | 754B stored | Loop Transformer; 256 experts, 8 active; custom license | See model card | Server-class | Long-term architecture watch |
| DeepSeek-V4.1-Flash | 763B stored | 384 experts, 6 active | See model card | Smallest builds far beyond the target cards | Long-term MoE architecture watch |
| Hy4.1-flash | 220B / 12B | 64B Engram lookup | See model card | Atomic combined build 133 GB | Lookup-table and beyond-memory planning |
| Ling-3.3-flash | 560B / 25B | MIT | See model card | No finished files in the checked repo | Long-term candidate; availability unverified |
| INTELLECT-4 | 284B / 13B | MIT; DeepSeek-V4-Flash-derived | See model card | See model card | Reuses DeepSeek-family graph work |

The same note's larger trending tables also name GLM-5.3-Flash (320B / 18B),
MiniMax-M3.1-Flash (428B / 23B), Ling-3.1-flash (560B / 25B),
Ling-3.1-flash-1019, GLM-5.3 (753B stored) and Mistral-Large-4 (uncensored only,
about 1T / 49B). Their published quant sizes are recorded in the research note
rather than copied here because they are far outside the current envelope. They
are watch-list entries, not near-term support.

## Relationship to the plan

[`D-LI-02`](../openspec/changes/local-inference-2026/sprint-plan.md) is the
single decision gate for the model order. Its 2026-12-28 phased record puts the
small owned Qwen3.8 2B Q6_K path first, then cumulative model support as the
engine is proven, with Qwen4 as the later daily-primary candidate and Muse
preferred for the later second graph. **This file is the future-candidate
record; it is not a support claim or a ratification.**

The shortlist's own caveat is adopted as written: either top pick is a future
graph. The roadmap still puts the second graph at P6.2a, after the one-model
P6.1 release. Picking either candidate earlier is a plan change and needs an
owner decision, not a line in a register.

What is *not* claimed here: that either model loads, that either fits a target
device, that either produces correct output in this engine, that either is
faster or better than the current target, or that the engine supports their
architectures. No adapter, no graph contract, no measurement and no gate exists
for either.

## Ordering decision, 2026-12-29

Owner ordering for the prepped, shippable models: smallest active parameters
first — Qwen3.8 2B (M-13, serving), then MiniCPM5-15B-A2.5B (2.5B active,
Q4_K_M 9.12 GB; routed experts verified on CPU under PT-0022), then
Inkling-2-Mini. Qwen4-35B-A3B keeps the Phase 2 daily-primary jump: that
order is goal-driven (the product target), not size-driven. Bienenelfe-Mini
is used for research under the end user's licence agreement with the model's creator and is not redistributed here. MiniCPM5's remaining gate before a
served graph is the publisher-GGUF identity and parity check; the named
vehicle is the P6.2a second-graph release envelope (PT-0020), which the
registry sequences after the P6.1 release candidate.

## Related

- [Local inference plan](../openspec/changes/local-inference-2026/sprint-plan.md)
  — the dependency-ordered roadmap and its decision gates.
- [GPU plan](GPU-PLAN.md) — device sequencing, separate from model choice.
- [Owned portfolio manifest](../openspec/changes/product-evidence/portfolio-manifest.md)
  — every currently owned candidate, including the Qwen4 MoE, Muse, Inkling
  MoE, Ling MoE, compact dense calibration models and the beyond-memory
  Qwen4exp / DeepSeek MoE sets. This register is the additional future
  candidate list; neither is a support claim.
- [Documentation map](README.md)
