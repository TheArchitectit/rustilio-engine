## Why

The third coda visit changes from scaled NVFP4 to unscaled Q8_0 expert weights.

## What Changes

Add an explicit layer-20 Rust operator and verify it on isolated input and on the controlled 18-to-20 link.

## Capabilities

### New Capabilities

- `inkling2-coda-q8`: first interior coda with unscaled Q8_0 routed experts.

## Impact

Public Rust operator only. No CLI, serving, device or delivery change.
