# PT-0034 evidence: per-layer quantization types on the pinned publisher file

Recorded 2027-01-01 on the GPU-host laptop (CPU path only for this record; no
device work). This record supports requirement `minicpm5-packed-moe-04`. Host
names, account names and personal paths are withheld; the file is identified
by its byte count and SHA-256 only.

## Pinned artifact identity

Unchanged from the PT-0022 and PT-0024 records and re-measured on this host:

- File: `MiniCPM5-15B-A2.5B-Q4_K_M.gguf`
- Byte count: 9,115,883,936
- SHA-256: `658e7b698a9ad0a7bd061b9a676a48c5c6acc0cf8bb98e327d6b3c8b306cf523`

The engine's identity check passed in the run below and printed the same
byte count and digest.

## The defect (task 3.1)

The adapter pinned every layer's routed-expert down-projection
(`blk.N.ffn_down_exps.weight`) and the shared expert's down-projection
(`blk.N.ffn_down_shexp.weight`) to Q6_K. The publisher file stores those
tensors at two types in blocks across its 28 layers: most layers at Q4_K and
the rest at Q6_K. The split was read from the file's own index on this host;
the shared expert carries the same type as the routed experts on each layer.

With the old pin the full-graph test refused to bind after 67 seconds with
`invalid or missing blk.3.ffn_down_exps.weight`. Layer 3 is stored at Q4_K
and was the first layer the pin refused. The refusal came from the bind
step, before any tensor byte was read.

## The change (task 3.1, unit-tested)

`src/minicpm5.rs` now reads each layer's down-projection type from its own
tensor, accepts Q4_K or Q6_K, and refuses any other type by name before any
tensor byte is read. The shared expert's down-projection follows the same
rule. No other tensor's pin changed.

## The run (task 3.2)

Command (default features plus `gguf`, test target `minicpm5_graph`):

```
cargo test --locked --features gguf --test minicpm5_graph \
  real_minicpm5_graph_greedy_is_deterministic_and_matches_reference \
  -- --ignored --exact --nocapture
```

Result at commit `e941213` (full SHA recorded at check-in): `1 passed; 0
failed` in 1140 seconds on the CPU path.

- The graph bound through all 28 layers, including every Q4_K layer.
- Greedy stream: first id `106`, then `130073` seven times, stopping at the
  token limit. Two runs produced the same stream.
- The teacher-forced logits matched the independent reference within the
  declared tolerance.

## What this record does not show

- No device run. The GPU path for this model is not yet written.
- No speed, fit or quality claim. The 1140 seconds are the CPU path on a
  laptop for eight tokens and are not comparable to a device run.
- The repeated token is expected: the test uses a fixed four-token numeric
  prompt with no tokenizer or chat template, and checks the graph and its
  determinism, not the readability of the output.
