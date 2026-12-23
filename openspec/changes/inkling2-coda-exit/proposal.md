## Why

The last coda layer uses global instead of sliding attention. Its three independent depth mixtures and dynamic K/V convolution must be checked before linking the output head.

## What Changes

Add the explicit global layer-23 Rust visit and verify the final hidden state from both fixed input and a controlled actual Rust coda link.

## Capabilities

### New Capabilities

- `inkling2-coda-exit`: controlled final global coda layer with Q8_0 experts.

## Impact

Public Rust operator only; no head integration, actual repeated predecessor, serving API, CLI, device or release change.
