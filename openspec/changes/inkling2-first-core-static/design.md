# Design

Each physical layer 7 to 10 has a static attention path and scaled NVFP4 experts. Preserve the embedding and prelude-output bank entries, use the current state as the third input of the attention depth query, add the attention branch to that current residual, and use the resulting state as the third input of the separate MLP depth query. Treat the entire first eleven layers of one token as an atomic state update. The evidence reader streams verified compact range stores rather than loading the full set into memory.
