## Why

Two more sliding-attention visits are needed before the final global-attention coda layer.

## What Changes

Add an explicitly bound layer-21 and layer-22 Rust pair. Keep its two histories independent and make each pair update all-or-nothing.

## Capabilities

### New Capabilities

- `inkling2-coda-tail-static`: controlled static tail with unscaled Q8_0 experts.

## Impact

Public Rust operator only. The final global coda layer, head connection and earlier recurrence remain outside this change.
