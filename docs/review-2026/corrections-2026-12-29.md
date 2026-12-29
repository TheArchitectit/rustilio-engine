# Review corrections — 2026-12-29

Record contradictions found while the PT-0004 partition pinned the local
transport limits. Each is stated here with the evidence that confirmed it and
the records it corrected. No release tag or README release block is rewritten.

## D1 — Eight lines across seven records still said the completion ceiling was 32

`ec04189` raised the shared completion ceiling from 32 to 96 in one place,
`src/local_chat_api.rs:27` (`MAX_NEW: usize = 96`), with the range check at
`:555-558` and the conflicting-spelling check at `:569-576`. Eight lines were not
updated by that commit and still stated the old value: `docs/qwen36-local-api.md`
("an integer budget from 1 to 32"), `docs/qwen36-local-anthropic.md`
("`max_tokens` in `1..=32`"), two lines of the local chat requirement
`qwen36-local-chat-api-02` ("1 to 32 range" and "a valid budget from 1 to 32"),
and the two GAP-003 and GAP-009 location lines in `docs/review-2026/gaps.md`
that cited `src/local_chat_api.rs:22` for a ceiling of 32 (line 22 was already
wrong when written; it is a `pub use`), and the two lines of the
`orev-ruling-bindings` requirement `chat-api-02`, which is the id home for the
same requirement and restates it. The source is authoritative; the records
contradicted it.

Corrected 2026-12-29 at the records themselves: both documents state the 1 to 96
range, both requirement copies state 1 to 96 and carry a dated correction note,
the two gap lines cite `:27` and state 96 with the observation dated to the old
ceiling, and the PT-0004 limits manifest's `conflicts` entry, which existed only
to report the first four stale records, is cleared. The contract test keeps the
property that made the contradiction visible: a recorded conflict whose stale
value is gone fails, and the source-value checks bind `bounds.output_tokens` to
`MAX_NEW` at the cited line.

## D2 — Four manifest rows cited lines that do not carry the value

Found in independent review of the PT-0004 submission. Under the manifest's own
rule that each row carries the line its value was read from, four source pins
named the wrong line: `bounds.messages` cited `:588`, which is the `return Err(`
statement (the `128` range literal is on `:587`); and the `http.bind`,
`http.host` and `http.origin` rows cited `:432-434`, which carry
nothing, the start of `read_body` and the loopback clause respectively (the three rules are
at `:348`, `:435` and `:436`). The partition's evidence also said the suite
checked the messages bound against the messages rule line; the suite's only
messages assertion read the shared `MAX_MESSAGES` constant in `src/qwen36_chat.rs`
instead, and no assertion read the bind, Host or Origin lines at all.

Corrected 2026-12-29: the four pins name the lines the values are on, the suite
binds all four cited lines to their tokens, the evidence names the lines the
suite actually reads, and the constant pin stays separately asserted.

Three more pins were one line off in the same way — `http.method` cited the
`return Err(` (the condition is at `src/local_chat_api.rs:453`),
`http.request_framing` cited the return (the condition is at `:475`), and the
`?beta=true` routing form cited the block's opening line (the comparison is at
`src/local_chat_api/anthropic.rs:127`) — and the routing-form test only checked
the cited line was non-blank. All three now name the condition line and the
routing-form test binds each form's line to its token. The captured gate and
suite files also carry the head they were captured at.
