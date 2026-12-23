## Decision

Reuse the existing packed causal attention, MLP and generalized depth mix. Keep normal attention binding bounded to its already supported layers and add an explicit internal entry point for this visit. The attention branch mixes four states. At the boundary, snapshot the prior current state and use the attention output as the new residual. The MLP then mixes five states. Stage both causal histories and commit them only when every operation succeeds.

The independent oracle uses earlier real first-pass values as controlled substitutes for the final-pass states. Do not treat them as proof of an actual repeated-to-coda transition.
