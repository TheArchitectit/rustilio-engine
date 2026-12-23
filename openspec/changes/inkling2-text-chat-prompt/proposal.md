## Why

INF-02 needs an Inkling text prompt contract as well as a tokenizer. The accepted raw tokenizer does not define message order, reasoning effort, template framing, or how untrusted text is kept separate from control IDs. This slice does not need the held numerical work or a generation backend.

## What Changes

- Add typed, no-tools text prompt construction and exact token IDs through the existing Inkling tokenizer on the shared Rust engine.
- Match the pinned Inkling text template and default Strata no-tools, no-tail preparation for tested ordinary inputs. Treat literal control spellings and Strata's private-use empty-thinking marker as ordinary message data.
- Keep structured tools, reasoning history parsing, image/audio inputs, arbitrary effort values, tail checkpointing, generation, and serving outside this change.

## Capabilities

### New Capabilities

- `inkling2-text-chat-prompt`: Construct deterministic text-only Inkling conversation prompts and generation framing.

### Modified Capabilities

None.

## Impact

Existing callers of raw tokenization, Qwen prompting, model engines and API transports remain unchanged. The new API is opt-in through the existing `inkling2-tokenizer` feature, with no new runtime dependency.
