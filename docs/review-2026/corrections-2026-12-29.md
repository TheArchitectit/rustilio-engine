# Review corrections — 2026-12-29

One record contradiction was found while the PT-0004 partition pinned the local
transport limits. It is stated here with the evidence that confirmed it and the
records it corrected. No release tag or README release block is rewritten.

## D1 — Four records still said the completion ceiling was 32

`ec04189` raised the shared completion ceiling from 32 to 96 in one place,
`src/local_chat_api.rs:27` (`MAX_NEW: usize = 96`), with the range check at
`:555-558` and the conflicting-spelling check at `:569-576`. Four records were not
updated by that commit and still stated the old value: `docs/qwen36-local-api.md`
("an integer budget from 1 to 32"), `docs/qwen36-local-anthropic.md`
("`max_tokens` in `1..=32`"), and two lines of the local chat requirement
`qwen36-local-chat-api-02` ("1 to 32 range" and "a valid budget from 1 to 32").
The source is authoritative; the records contradicted it.

Corrected 2026-12-29 at the records themselves: both documents state the 1 to 96
range, the requirement states 1 to 96 and carries a dated correction note, and
the PT-0004 limits manifest's `conflicts` entry, which existed only to report the
four stale records, is cleared. The contract test keeps the property that made
the contradiction visible: a recorded conflict whose stale value is gone fails,
and the source-value checks bind `bounds.output_tokens` to `MAX_NEW` at the
cited line.
