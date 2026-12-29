# PT-0005 evidence — request lifecycle and isolation (P2.2)

- Work: request lifecycle and per-session isolation for the local chat API, landed on
  this branch as `07bcfd13f41533590c51fa618d819c6c03320713..1f2cf9b9534ddb9bfc7ef023948871e9100b0f8f` (round-2 head; round-1 rejected on the `Stop` derive
  blocker, closed at `1f2cf9b9534ddb9bfc7ef023948871e9100b0f8f` by `#[derive(Clone, Copy, Debug, PartialEq, Eq)]` on
  `src/lib.rs:354`).
- Independent review: `openspec/changes/product-loopback/reviews/pt0005-request-lifecycle.md`
  (PASS at `1f2cf9b9534ddb9bfc7ef023948871e9100b0f8f`; record landed at `8d711ee21244762ece7b56f03cb27d85637772f2`).
- First battery (merge tip `780ef143b64c54ff88e6397dde359ce2bb3ccd2a`, `~/battery-logs/battery-p5.log`):
  gate/test-floor green (claim-ledger OK 51 checked; work-branches OK; test-floor all ok);
  suite red on `the_second_graph_interleaves_a_b_a_without_crossing_state` — the
  `assert_ne!` non-vacuity guard caught degenerate oracle prompts (`[1, 2, 3]` and
  `[9, 8, 7]` both produced `[2]`).
- Holder fix (two test defects the battery caught): prompts changed to
  `[2, 8, 2]` / `[8, 2, 8]` (oracles `[2, 2, 2, 2]` and `[8, 8, 8, 8]`), and the
  held-token asserts corrected to the real contract (`prompt + generated - 1`:
  cap-terminated generation does not feed its last sampled token back). Documented
  in the review record's holder follow-up section.
- Follow-up battery at the fixed tip is the suite record for the landed head (log:
  `~/battery-logs/battery-p5fix.log` on the development host).
