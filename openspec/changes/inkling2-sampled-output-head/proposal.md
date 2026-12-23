## Why

Inkling generation needs final depth mixing, normalization and vocabulary projection. These operators can be verified independently while full repeated-pass and coda execution remain open.

## What Changes

- Bind the pinned external Inkling-2-Mini head and expose a checked output-depth mix and bounded row scorer through the shared backend.
- Add independent real-range evidence and rejection tests without claiming vocabulary-wide or model-run parity.

## Capabilities

### New Capabilities

- `inkling2-sampled-output-head`: isolated output-depth and bounded CPU-layout logits on the exact packed artifact.

## Impact

No session, shared runtime lifecycle, GPU conversion, held precision gate or delivery behavior changes.
