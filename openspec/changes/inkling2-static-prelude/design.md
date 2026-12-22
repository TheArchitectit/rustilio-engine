# Design

Reuse the existing scoped physical-layer math and state. During this block the bank contains the normalized-embedding source captured at layer zero. In layers one through four, perform the learned depth mixture before attention, add the attention branch to the incoming residual, then form a separate learned depth mixture for the routed MLP. The rolling K/V and convolution states are independent per layer. Stage all the layers for one token before committing any persistent state. Preserve the single-layer diagnostic API and its prior proof.
