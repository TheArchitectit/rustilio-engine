## Why

The Inkling coda starts at a depth-block boundary. Its local operators can be checked independently without waiting for the held chained repeated pass.

## What Changes

- Bind only the first physical coda visit and accept explicit controlled states.
- Check the boundary snapshot, static attention, routed MLP and commit behavior against independent real packed ranges.

## Capabilities

### New Capabilities

- `inkling2-coda-entry`: one controlled physical layer-18 visit using the shared Rust operators.

## Impact

No change to held repeated execution, BF16 policy, later coda, token selection, API or release behavior.
