## Why

The controlled coda visits and vocabulary head each have operator proofs. A joint test must confirm the transition and keep causal state unchanged on a failed head read.

## What Changes

Stage the six pinned coda visits and an optional full head in one Rust transaction from explicit controlled predecessor states.

## Capabilities

### New Capabilities

- `inkling2-coda-head-link`: controlled six-visit coda-to-head transaction.

## Impact

Public Rust operator only. No actual repeated-core binding, generation, CLI, serving, device or release change.
