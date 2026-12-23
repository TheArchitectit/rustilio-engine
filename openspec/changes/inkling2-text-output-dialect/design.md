## Context

Strata v0.2.38 feeds token bytes through its incremental UTF-8 decoder, classifies a small subset of actual special IDs as channel controls, and checks stop IDs before forwarding them. The raw dialect then separates visible content from explicit thinking and holds a possible end-of-message until it can confirm the transition. This is separate from the full server parser, tool recovery and reasoning budget controller.

## Goals / Non-Goals

Cover token-aware reasoning and content events in the no-tools subset. Prove token-by-token events against pinned Strata source on controlled token streams drawn from the actual packed vocabulary. No model sampling, serving, client protocol, tool-call parser, action execution, textual stop strings or compatibility with another family.

## Decisions

- One `TextOutput` parser per reply, borrowing the existing hash-pinned `Inkling2Tokenizer`. An event has a typed lane and UTF-8 text. No renderer, new tokenizer, or separate runtime.
- Only a known genuine token ID can be a control. Within supported phases, follow the upstream token-aware allowlist, including quoted lookalikes and repeated end markers. Text already emitted in one lane is never moved to another. A short header without a content marker falls back to visible text when framing ends, as in the source. The header falls back early on a newline or past 128 characters.
- Join ordinary token byte fragments incrementally, replacing complete malformed sequences and holding incomplete UTF-8. Finishing a reply drops a dangling incomplete scalar as in the tested source path. If a genuine nonterminal framing token eligible in the current phase arrives with pending UTF-8, emit the pending replacement in the previous lane independently and apply the marker by its ID. This deliberate invariant prevents a malformed byte prefix from masking a control. Test it separately from parity.
- Real JSON/text/XML invocation controls stop with an unsupported error even when misplaced; the same ordinary spellings remain literal. No buffered tool payload is released. Invalid token IDs are rejected before mutating parser state. Exceeding the documented 64 KiB end-lookahead whitespace cap terminates this parser and discards its held data. These limits are RUSTILIO invariants, not upstream equivalence claims.
- The pinned model-end and end-of-text tokens close the reply without being exposed as text. Preserve a short unframed header at explicit finish like Strata. Explicit finish is idempotent; a closed parser will not accept more tokens. `stop_id()` differentiates a genuine model stop from caller finish or an error.

## Risks / Trade-offs

- The real Strata server also runs application output parsing and may retry output or apply budget controls. This change does not promise such behavior.
- Holding the possible end marker briefly preserves source quirks but can buffer whitespace. Cap that hold, never release it to the wrong lane, and expose no uncapped tool-argument buffer.
- Code rollback stops at this feature gate. Do not change previous tokenizer or Inkling numerical proof thresholds.
