## Why

The accepted typed Inkling prompt can frame text but the shared Rust engine has no typed Inkling output boundary. A direct engine consumer needs to distinguish reasoning from visible text, parse genuine control IDs without confusing literal spellings for structure, and recognize the pinned model's stop IDs.

## What Changes

- Add a token-aware, per-reply text adapter on the existing exact Inkling codec, returning typed reasoning and visible-text deltas.
- Cover the tested no-tools subset of the v0.2.38 token-aware dialect, its incremental UTF-8 decoder, and the two exact stop IDs.
- Fail closed on real tool invocation channels in this text-only API. Define explicit behavior for malformed UTF-8 at a structural boundary, excessive pending whitespace, invalid IDs, and use after close.

## Capabilities

### New Capabilities

- `inkling2-text-output-dialect`: Separate token-aware text and reasoning in an Inkling reply without serving or executing it.

### Modified Capabilities

None.

## Impact

Opt-in through `inkling2-tokenizer` and the existing `Token` type, with no new runtime dependency. No change to serving routes, generation scheduling, tool execution, or numerical acceptance.
