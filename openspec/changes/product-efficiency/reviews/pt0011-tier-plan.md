# Independent review — PT-0011 tier plan and route counters

- **Reviewer:** independent session, no writer context.
- **Reviewed revision:** `9844e6ad86ad4fff97d1887dc3acd9278699f012` (branch `work/2026-12-29-pt-0011-5fd70ab6514f`).
- **Verdict:** PASS.
- **Scope:** `src/residency/mod.rs` and `src/residency/reader.rs` (post-split
  names; reviewed at the cited revision as `src/residency.rs`), the wiring in `src/qwen35_generate.rs` and
  `src/local_chat_api/qwen35.rs`, `tests/qwen35_oracle.rs`, and
  `openspec/changes/product-efficiency/evidence/p42a-ram-tier.md`.
- **Requirements touched:** product-efficiency-04 and product-efficiency-05,
  partially: the per-tier ledger, the Qwen4 lead cell, per-route attribution and
  threshold enforcement stay NOT_RUN in the evidence; task rows 4.2a.2 through
  4.2a.4.
- **Rounds:** round 1 REJECT at `2e47088` (four findings against the code,
  carried forward; the remaining six were record notes inferred from the
  reviewer's round-1 report and no tree file enumerates them); round 2 REJECT (narrow)
  at `ad64042` (N-01..N-07); round 3 PASS at `9844e6a`, where every finding is
  fixed and the record matches the code.

## Gates

| Gate | Result |
| --- | --- |
| `check-openspec-sync.py` | OK — 22 checked. |
| `check-product-plan.py` | 4 errors, all pre-existing on `main`: two `REQ_FEW_SCENARIOS` and two `TRACE_MISSING_REQ` in `residency-policy`; the spec and traceability are byte-identical across the branch. |
| `slice_partitions.py --registry-ref HEAD check` | OK — 20 parents, 21 partitions, 0 findings. |

Cargo, rustc and the proof gate were not run by this review; the suite, clippy
and release-build results are the author's laptop record.

## Notes

| id | severity | note |
| --- | --- | --- |
| P-01 | NOTE | The evidence row for `the_reported_window_never_exceeds_the_budget` called `min(window, budget)` the effective fill bound; it is the effective read-ahead bound. Reworded where the table was touched. |
| P-02 | NOTE | Acceptance needs the review file present at the accepted commit; this note is landed unchanged with the acceptance. |

This note is documentation evidence, not a gate execution, measurement or
support claim. No task box is ticked by it.
