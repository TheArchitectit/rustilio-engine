> Historical only: `70a7a78a3629cf75b69acdbb1d83a9d4b1caa8da` (`docs/qa/2026-12-24-smollm2-bank-ceiling.md`). Not current evidence, instructions or authorization.

# SmolLM2 FFN bank-routing oracle ceiling

**Date:** 2026-12-24
**Script:** `scripts/poc-ffn-bank-ceiling.py`
**Model:** pinned SmolLM2-135M-Instruct, revision `12fd25f7…`
**Data:** 4 fixed prompts, 60 real token positions (360 layer-positions), all 30 layers

## What was measured

For every layer and real token position, the exact SwiGLU FFN was computed. The
1536 intermediate neurons were split into six contiguous 256-neuron banks; the
down projection of each bank was computed separately. An **oracle** selector
then kept the top-R banks by true output norm. No router was involved, so this
is the best any bank selector could do on these states.

Metrics:

- `ratio = ||y - y_kept|| / ||y||` — fraction of FFN output norm lost.
- `kappa = ||residual|| / Σ ||bank output||` — measured cancellation. A value
  near 1 means bank outputs add without cancelling; near 0 means they cancel.

## Result

| Budget | Banks kept | Mean residual ratio | Max residual ratio | Mean kappa |
| --- | ---: | ---: | ---: | ---: |
| 1/8 | 1 of 6 | **0.803** | 1.018 | 0.371 |
| 1/4 | 2 of 6 | **0.667** | 0.901 | 0.305 |
| 1/2 | 3 of 6 | **0.545** | 0.738 | 0.248 |

Best layer at the 1/8 budget is 0.641; worst is 0.872. Bank outputs cancel
substantially: the residual is only ~25–37% of the summed dropped norms.

## Interpretation

- Naive contiguous-bank routing is **dead on this model at this shape**: even
  the oracle drops most of the FFN signal at every useful budget. A learned
  router cannot beat the oracle.
- This is a kill-side result for the method as tested, not a universal claim.
  SmolLM2 is 135M parameters; the target 27B/30B FFNs may concentrate
  differently. The target still needs its own oracle-ceiling run on real
  activations before any router work.
- The small bank count (6) is a limitation: 256-neuron quantization blocks force
  coarse banks at this width. At 17–20k intermediates the targets have 68–78
  banks and a finer selection grid.

## What would falsify the negative

Run the same oracle ceiling on the exact dense target pack, with enough banks
to make the budget meaningful, before implementing a router. If the target also
loses >50% of FFN norm at a 4x traffic reduction, bank routing should be killed
for that model. If it retains most of the norm, proceed to a frozen linear
router and the quality ladder.

## Limits

No logits/token comparison, no downstream propagation, no training, no target
model. Four prompts are a smoke set, not a distribution. All values are
measured on CPU FP32 SmolLM2, not the quantized target.
