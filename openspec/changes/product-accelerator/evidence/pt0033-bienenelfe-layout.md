# PT-0033 evidence: the Bienenelfe layout on the research-only file

Recorded 2027-01-01 on the GPU host that holds the file (CPU path only for
this record; no device work). This record supports requirement
`product-accelerator-21`. Host names, account names and personal paths are
withheld. The model is research-only: it informs adapter work and never ships.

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

At commit `678f32546561` (full SHA recorded at check-in):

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

## NOT_RUN: reference comparison

| Check | State | Blocker | Owner |
| --- | --- | --- | --- |
| Compare one prompt against an independent decoder | NOT_RUN | no reference engine for this architecture is built on either GPU host; the host's llama.cpp tree predates this model file | PT-0033 holder |
| Run the layout on the device | NOT_RUN | the device path for this layout is not written | PT-0033 holder |

Everything above shows that the layer **runs** and that its rules match the
reference's source. Nothing yet shows the output is **correct**: that needs
the reference run. No speed, fit, quality or device claim is made.
