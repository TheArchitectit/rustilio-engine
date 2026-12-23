## Why

The sampled Inkling head proves row arithmetic and bounds. The engine also needs a complete unpadded score vector before a real decoder could select a token.

## What Changes

- Score every unpadded row with bounded weight tiles and reuse the shared greedy selector.
- Compare the entire real CPU-layout vocabulary on two independently controlled inputs and verify late failures return no partial result.

## Capabilities

### New Capabilities

- `inkling2-full-output-head`: isolated complete unpadded scores and greedy selection for a caller-supplied normalized Inkling-2-Mini vector.

## Impact

Does not add a model session, alter recurrence or its held gate, or run coda, serving or device code.
