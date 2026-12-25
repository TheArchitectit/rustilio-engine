# Traceability

This package carries no requirement delta. Two existing requirements gain
implementation and test strength here; both keep their ids and source markers
where `orev-ruling-bindings` bound them.

| Finding | Requirement (owning package) | Task rows | Evidence class needed | Disposition |
| --- | --- | --- | --- | --- |
| D4 recovered-overrun boundary | `alpha-rel-03` the cadence limit fails closed at the threshold (`orev-ruling-bindings` delta; markers `tests/test_release.py`) | strict comparison; boundary test; positive-case check | measured (`python3 -B tests/test_release.py`) | bound; boundary test measures the at-limit case |
| D5 budget acceptance | `chat-api-02` token budget precedence is rejection, not override (`orev-ruling-bindings` delta; marker `tests/local_chat_api.rs`) | acceptance-scenario requests | measured (`cargo test --locked --features cuda`) | open — the Rust test is `NOT_RUN` until compiled |
| D1 planned-print anchors | none (prose) | two doc corrections | inspected (code at HEAD) | documentation corrected |
| D2 window #6 description | none (prose) | correction record | inspected (first-parent history) | documentation corrected; tagged README untouched |
| D3 CI-runner citation | none (prose) | one Location correction | inspected | documentation corrected |

## Requirement bindings after this package

- `alpha-rel-03` gains one more source marker
  (`# spec: alpha-rel-03` in `test_closed_window_at_limit_is_not_recovered`)
  and its measured evidence now covers both the at-limit pass and the
  over-limit notice; the requirement text and its existing marker are
  unchanged.
- `chat-api-02` keeps its single marker; its bound test now covers both
  scenarios of the requirement.
- No id is created, moved or restated here; the proof ledger's requirement set
  is unchanged by this package (the ledger is rebuilt only to re-bind the
  touched files).

## Evidence vocabulary

Every row in `tasks.md` names its evidence as measured, inspected, inferred or
unverified; a row may delegate its measured claim to the next row. `NOT_RUN` is
a gate disposition, never a pass.
