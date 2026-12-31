# PT-0038 independent review: licence and use decision

Reviewer session: `ses_d350bf071ffeL5ljoGe1zlAjvE` (independent; did not
write the implementation). The accepted commit is the submitted tip recorded
in the claim ledger.

## Review history

- `b62a76e` — first review. Two live statements still said the Bienenelfe
  model was research-only and never ships, and the docs index called the
  register's licence a restriction. Rejected.
- `10237b6` — re-review. `scripts/bienenelfe-layer-oracle.py` now states
  Apache 2.0, this project's research use and the end user's licence
  agreement with the model's creator; `docs/README.md` calls it a
  research-only request. A tree-wide search found no other live statement of
  the retired wording. Passed.
- `4994536` — merge review. The merge is a real merge of the reviewed tip and
  `origin/main`; generated tables were regenerated, the licence statements
  are byte-identical, and no conflict-resolution edit reached the record.
  Passed.

## Verification at the reviewed tips

- Tracker and gate-wiring suites: 20 passed, 118 subtests at `10237b6`;
  119 subtests at the merge after the incoming partition.
- `openspec validate --all --strict`: 64 passed, 0 failed;
  `check-openspec-sync`: OK; checksums verify; `gen_floors`: 0 FAIL.
- `cargo fmt --check` and `cargo clippy --locked --all-targets --all-features
  -- -D warnings`: exit 0.
- Submitter-recorded `cargo test --locked`: 969 passed, 0 failed (writer's gate log, not a reviewer run).
- `check-release.py`: PASS at the reviewed tips.
- AIGGP and `check-local` show the same standing baseline as the base: the
  secret-scan finding in `product-loopback` and the seven suite failures; no
  new red result is attributable to this record. `spec-state` is NOT_RUN.

The writer's nvdriver handoff gate passed:
`PASS nvdriver master d05b9d6568613659ba3a583770bd31899fe95989 matches expected d05b9d6568613659ba3a583770bd31899fe95989`.
The reviewer's independent source gate was NOT_RUN because its environment
had no per-session clone; that is not a waiver. The gate names the source
tree only and supports no claim about an installed or running module.

REVIEW PASS — fit to land at the submitted tip.
