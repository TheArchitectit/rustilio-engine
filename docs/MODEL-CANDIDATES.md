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
- **One graph at a time.** The active test is the staged Qwen3.8 2B Q6_K path.
  A second model is not started before the first endpoint returns generated
  text.

## Register

| Candidate | Publisher | Total / active | Routing | Context | Publisher GGUF sizes | License |
| --- | --- | --- | --- | --- | --- | --- |
| Bienenelfe-Mini | Aleph Alpha | 11.9B / 0.65B | 6 of 384 experts + 1 shared, 50 all-MoE layers | 262K | IQ3_XXS 5.37 GB, IQ4_XS 6.57 GB, Q4_K_M about 8 GB, Q6_K 10.8 GB | Apache 2.0 **with a research-only restriction in the model card — do not ship it in anything** |
| MiniCPM5-15B-A2.5B | OpenBMB | 15B / 2.5B | 16 of 160 experts + 1 shared | 524K | Q4_K_M 9.12 GB, Q8_0 16 GB, BF16 30 GB | See the publisher's model card before any use |

### Bienenelfe-Mini (Aleph Alpha)

Primary candidate on the shortlist. Architecture notes that matter for an
adapter: llama.cpp names the architecture `bienenelfe1`; attention is GQA with a
512-token sliding window and a full-attention layer every 5th layer; the
template is ChatML-style; vocabulary is 128K. On the publisher's own evals the
Q4_K_M build loses 2.0 points and the IQ3_XXS build loses 13.4, so the cheaper
quant is not free.

**The license is the gating fact.** Apache 2.0 on the repository, but the model
card restricts use to research. It must not be shipped in anything — not a
release, not a bundle, not a redistributed weight. It can inform adapter work.
It cannot be a shipped model.

### MiniCPM5-15B-A2.5B (OpenBMB)

Alternate candidate, and the better one for early speculative decoding: the
publisher ships an 862 MB DSpark drafter as a separate sidecar GGUF, which is
the shape the engine's second-graph work would want to exercise.

**Conversion-fidelity warning.** Atomic Chat, a third-party quantizer, reports
that its BF16 GGUF matched the native checkpoint at only 387 of 589 sampled
positions (65.70%). This was not a measurement of the publisher's GGUF files.
Treat any GGUF conversion, official ones included, as needing its own identity
and parity check before any result is believed; do not take a GGUF filename as evidence that the weights are
the weights.

## Excluded from the register

| Model | Reason |
| --- | --- |
| Mini-Qwen4-MoE-160M | Ships safetensors only. Violates the open-GGUF-only rule. Not a plumbing exception. |
| Bienenelfe 1.1 (75B / 3.44B active) | Not a tiny model. Out of scope for bring-up; revisit only under a later envelope decision. |

## Relationship to the plan

[`D-LI-02`](../openspec/changes/local-inference-2026/sprint-plan.md) — "Ratify
Qwen4 as primary daily target and Muse or Inkling as second graph" — is the
single decision gate for the second graph. Its standing default is "Qwen4
primary, Muse preferred second; no substitution without record." **This file is
that record.** It is not a substitution and not a ratification.

The shortlist's own caveat is adopted as written: either top pick inserts a
second graph, ahead of where the roadmap puts one. The roadmap still puts the
second graph at P6.2a, after the one-model P6.1 release. Picking either candidate
earlier is a plan change and needs an owner decision, not a line in a register.

What is *not* claimed here: that either model loads, that either fits a target
device, that either produces correct output in this engine, that either is
faster or better than the current target, or that the engine supports their
architectures. No adapter, no graph contract, no measurement and no gate exists
for either.

## Related

- [Local inference plan](../openspec/changes/local-inference-2026/sprint-plan.md)
  — the dependency-ordered roadmap and its decision gates.
- [GPU plan](GPU-PLAN.md) — device sequencing, separate from model choice.
- [Documentation map](README.md)
