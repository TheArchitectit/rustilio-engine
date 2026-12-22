# Design

Each of the global Q, K and V queries independently mixes the retained embedding, saved prelude output and current residual. Keep separate global causal K/V and dynamic short-convolution history for the visit. Add the attention branch to the incoming residual, then run the separate three-entry MLP depth query. Stage all twelve layers before committing the token. Distinguish full chained checks from controlled same-input operator checks if reduced-precision history changes a raw intermediate.
