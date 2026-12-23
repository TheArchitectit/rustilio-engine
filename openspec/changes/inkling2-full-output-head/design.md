## Context

The sampled scorer already validates one bounded contiguous span, rounds Q8_0 weights to the CPU import BF16 representation and applies the output cap.

## Decisions

Iterate in unpadded vocabulary order using the existing scorer and decoder-derived tile size. Keep one weight tile and the final score vector, not the full dense matrix. The final greedy choice uses the existing Rust runtime helper, only after all rows succeed. The independent oracle has different accumulation and is allowed a fixed checked bound. A test carrier contains just the exact provider region, and a forced last-tile read failure proves the API cannot return partial success.
