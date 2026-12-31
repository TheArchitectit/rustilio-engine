# PT-0033 evidence: the Bienenelfe layout on the Apache 2.0 file

Recorded 2027-01-01 on the GPU host that holds the file. This record
supports requirement `product-accelerator-21`. It carries one CPU-path
measurement and one device measurement, each labelled below. Host names,
account names and personal paths are withheld. The model is Apache 2.0. The
publisher asks for research-only use and adds no licence condition. This
project is research, any internal use is for research, and all use of the
model is subject to the end user's licence agreement with the model's creator.
The model is not included in this repository or its releases.

## Pinned artifact identity

- File: `Bienenelfe-Mini-Q4_K_M.gguf` from the publisher's GGUF repository
- Byte count: 7,999,028,928
- SHA-256: `3a78395348400a418bcd308401c8092ece5f352810a46087382c6b4057feb25c`

## What the file declares (task 10.1)

Read from the file's own header: architecture `bienenelfe1`, 50 layers,
hidden size 1024, 20 query and 2 key/value heads of width 128, 384 routed
experts of width 192 with 6 used per token plus 1 shared, an unnormalized
router, a sliding window of 513 on four of every five layers with full
attention on the fifth, a 128000-token vocabulary.

Two facts were corrected against the real file after a first reading:

- The sliding-window pattern marks where the window is **on**. The
  full-attention layers are 4, 9, 14 and so on, ten in all.
- The value projection and the expert down-projection are each stored at one
  of two types, in blocks across the layers. They are **not** tied to the
  attention pattern. The layout reads each layer's types from its own tensors.

## What ran (tasks 10.1 to 10.4, CPU path)

At the tip submitted for review (the commit this record is read back at):

1. **Layout bind.** `Layout::bind` accepted the real file's index: every one
   of the 903 tensor names, shapes and types matched, and the ten
   full-attention layers were 4, 9, 14, 19, 24, 29, 34, 39, 44, 49.
2. **One expert layer.** Six layers (0, 4, 6, 12, 25, 49), covering both type
   combinations, each scored one token in about 70 milliseconds. Every layer
   chose exactly six experts, every output was finite, and the chosen weights
   summed to well under one, which is what unnormalized softmax weights do.
3. **All fifty layers.** One token's embedding row was run through every
   layer in order. All 50 produced finite output. One pass took 8.1 seconds.

## Where the layer rules come from

The first version of this layer guessed its rules and got three wrong. The
current rules were read from the reference implementation of this
architecture in the upstream llama.cpp source (`src/models/bienenelfe1.cpp`):

- The router takes a softmax over the **unbiased** logits; the routing bias
  is added only to choose the six experts, so a chosen expert contributes its
  unbiased probability.
- RoPE applies on the sliding layers only; the full-attention layers use no
  positional encoding.
- Each sub-block is output, then its post-norm, then the add; the expert
  block reads the normalized sum of the attention residual.

## The independent oracle

`scripts/bienenelfe-layer-oracle.py` is the reference: stdlib-only Python
that reads the raw GGUF, dequantizes each block layout, and computes one
expert layer from first principles. No external engine is involved.

One layer was scored through the engine and through the oracle on the same
generated input. On its first run the oracle caught a real defect in itself:
its Q5_0 high-bit ordering was wrong, so layer 6 (Q5_0) appeared to diverge
while layer 0 (Q8_0) matched. Decoding one 22-byte block in both
implementations showed the same values in a different order; the oracle's
layout was corrected to the one the engine and GGML use.

After the correction, on the CPU path:

| Layer | Down-projection type | Largest difference | Relative |
| --- | --- | --- | --- |
| 0 | Q8_0 | 7.9e-9 | 5.5e-6 |
| 6 | Q5_0 | 9.3e-9 | 5.9e-6 |

## The device run (task 10.5, partial)

On the single-GPU host, with the stock CUDA backend and no CPU fallback:

| Layer | Down-projection type | Experts chosen | Output finite | Largest difference from the oracle | Relative |
| --- | --- | --- | --- | --- | --- |
| 0 | Q8_0 | 155, 232, 293, 180, 153, 188 | yes | 7.9e-9 | 5.5e-6 |
| 6 | Q5_0 | 250, 132, 196, 87, 295, 348 | yes | 9.3e-9 | 5.9e-6 |

The device chose the same six experts as the CPU path for each layer. Its
largest differences from the oracle, 7.9e-9 and 9.3e-9, are the same digits
the CPU path produced against the same oracle: both paths run the same
adapter code against the same backend contract, so agreement to that level is
expected and is not by itself evidence that the two paths differ or agree
with each other. The device observation is that the layer runs on the stock
CUDA backend with no CPU fallback and reproduces the oracle within 9.3e-9.
This covers the expert block only, one layer at a time, not the full graph.

## NOT_RUN

| Check | State | Blocker | Owner |
| --- | --- | --- | --- |
| Attention block against a reference | NOT_RUN | no oracle written for the attention block | PT-0033 holder |
| Full fifty-layer graph on the device | NOT_RUN | the attention block and the stack are not yet checked against a reference | PT-0033 holder |

No speed, fit, quality or throughput claim is made. The timings above are
single runs on one card and are not a measurement.
