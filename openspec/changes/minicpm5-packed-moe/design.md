# Design

The [current delivery scope](findings.md) separates layer parity, served behavior,
placement and release qualification. The initial transform below is not a full
graph proof. Down projections can be Q4_K or Q6_K, selected by tensor type.
The served graph currently decodes projections on the host before device
matvec; the packed routed-layer experiment does not make serving packed.

The shared GGUF reader already decodes the kinds this pack uses (F32 router and
norms, Q4_K gate/up experts, Q6_K down experts), so the new work is the binding
and the transform, not a new block codec. The MiniCPM5 adapter checks the
architecture string, every routed metadata key, the physical kind and shape of
every tensor it touches, and the probe before reading a payload.

The boundary is one finite hidden vector to one summed routed output plus the
shared expert, times `expert_weights_scale`, before the residual. Routing
follows the sigmoid gating this pack declares (`expert_gating_func` 2): the
selection score is `sigmoid(router logit) + exp_probs_b.bias`, the top-16 are
taken in descending score with ties toward the lower id, and the mixture
weights are the raw sigmoids normalized over the selection. Only the routed sum
is multiplied by `expert_weights_scale`; the shared expert is added after that
scale. Experts store gate, up and down separately (no folded gate/up), each as
a contiguous per-expert span of `hidden x inner`, and the activation is
`silu(gate) * up`.

Reference uses a stdlib-only reader that decodes the same tensor ranges from
raw bytes with its own Q4_K/Q6_K block decode and computes the transform again
with FP64 accumulation, so agreement is evidence rather than a tautology. The
probe is deterministic (splitmix64, scaled so the router logits land inside
+-8); the reference, its probe and its output digest are pinned in the
evidence record. Neither the partial model nor this adapter is offered as a
serving entry point.
