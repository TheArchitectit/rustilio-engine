## Context

The first-party Inkling template, pinned Strata Inkling fixture, and exact packed `tokenizer.chat_template` bytes all agree. The pinned Strata policy adds the active effort and, for no-thinking/no-tools, appends a model text opener. The default runtime setting for this dedicated Rust API is fixed at Strata's clean-environment `low`, not inherited from a host variable.

## Goals / Non-Goals

**Goals:** Match the sourced template and frontend behavior for plain single-string system/user/assistant histories using named efforts. Require independent rendered byte and token ID evidence. Keep content and control token identity separate.

**Non-goals:** Tools, arbitrary effort numbers or aliases, named roles, parts, assistant reasoning histories, image inputs, output parsers, model execution or power/user policy claims.

## Decisions

- Use a typed role and effort enum. Retain the byte-for-byte message bodies as text; omit only nonfinal whitespace-only assistant examples per the pinned frontend, including its Python whitespace semantics.
- The renderer inserts effort before the first non-system message or after an all-system/empty history. Every rendered message gets a role, content-text and end-message frame; assistant history also terminates sampling. In the default no-tools/no-tail path, only named `None` (effort zero) appends the visible model opener.
- Emit trusted frame IDs by exact independent control vocabulary. Pass contiguous plain text spans through the already-pinned ordinary tokenizer. Delimiters in ordinary content never become control IDs. The text output is diagnostic; do not re-encode it through a control-aware tokenizer when bodies are untrusted.
- The independent test compiles checksum-verified Strata frontend and helper sources into fresh modules, renders the pin-matched first-party template, invokes the pinned no-tools/no-tail finishing helper, and uses the independent Strata codec for expected IDs. This checks Strata `render_prompt` plus the independent codec, not `encode_prompt` with literal-span preprocessing. Test literal-control separation and the deliberate preservation of Strata's private-use empty-thinking marker as typed-content invariants, not equivalence.

## Risks / Trade-offs

- Text rendering might look the same even when literal controls differ in IDs. The API returns both with their different trust properties, and tests compare IDs directly.
- No claim about arbitrary numeric efforts, mutable settings, alternate tokenizer assets, tool turns, checkpoint reuse or model output.
- Keep rollback limited to this candidate. Do not change earlier tokenizer or held engine gates.
