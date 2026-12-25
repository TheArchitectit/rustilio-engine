# Tasks

No box is checked. This package assigns three requirement ids and two source
markers in this wave; the post-commit independent audit owns every tick. Heavy
Rust builds are paused on this host (page-cache investigation), so no
cargo-driven proof was executed and no row may be closed by plan text.

## Assign ids in verbatim MODIFIED deltas

- [ ] Restate "The definition of done counts tracked gate inputs only" and its one scenario verbatim in `specs/gate-integrity/spec.md`, adding only `<!-- id: gate-int-05 -->` after the body paragraph. Evidence: inspected (requirement block matches the source `product-evidence` delta requirement-block-against-requirement-block); no cargo involved.
- [ ] Restate "The cadence limit fails closed at the threshold" and all five scenarios verbatim in `specs/alpha-releases/spec.md`, adding only `<!-- id: alpha-rel-03 -->`. Evidence: inspected (verbatim requirement-block match against the `alpha-release-discipline` delta).
- [ ] Restate "Token budget precedence is rejection, not override" and both scenarios verbatim in `specs/local-chat-api/spec.md`, adding only `<!-- id: chat-api-02 -->`. Evidence: inspected (verbatim requirement-block match against the `qwen36-local-chat-api` delta).

## Bind two requirements to source markers

- [ ] Add `# spec: alpha-rel-03` (`tests/test_release.py:273`, the first line of `test_threshold_refused_in_default_and_candidate_modes`) binding the cadence refusal in default and candidate mode. Evidence: measured (`python3 -B tests/test_release.py` -> 33 tests OK, 2026-12-25, including the bound test's refusal asserts in both modes); the marker is the only line added.
- [ ] Add `// spec: chat-api-02` (`tests/local_chat_api.rs:72`, directly above the `#[test]` of `loopback_chat_has_structured_stops_usage_and_errors`) binding the conflicting `max_completion_tokens`/`max_tokens` pair the test rejects. Evidence: inspected (marker is the only line added); the bound test is `NOT_RUN` until compiled (Rust builds are paused; the Python suite needs no compilation).
- [ ] Leave `gate-int-05` with no source marker and record the named reason "no executable surface; enforced by the tracked-input rule and the SPRINTS definition of done". Evidence: inspected (procedural requirement has no executable surface).

## Reconcile the addenda, SPRINTS and provenance

- [ ] Update the three O-REV-2/5/6 rows in `evidence-governance-addenda/design.md` to name the bound id and this package, replacing the "none — named gap ... Owed: ..." cells, dated 2026-12-25. Evidence: inspected (prose is consistent with the deltas).
- [ ] Update the three "owed a delta" rows and the closing paragraph in `evidence-governance-addenda/traceability.md` to point at the bound ids. Evidence: inspected.
- [ ] Update the two stale named-gap records outside the design table: the task 1.8 bullet in `evidence-governance-addenda/tasks.md` (post-wave reconciliation) and the `O-REV-2, O-REV-5, O-REV-6` row in `evidence-governance-addenda/findings-ledger.md`, so no file still calls the three rulings named gaps. Evidence: inspected.
- [ ] Register `orev-ruling-bindings` in the `openspec/SPRINTS.md` active-changes table and update the line that still calls O-REV-2/5/6 named gaps to point here. Evidence: inspected.
- [ ] Add one `new-this-wave` row for `orev-ruling-bindings` to `openspec/SHA-PROVENANCE.md` (base only, no citations yet). Evidence: inspected.

## Ledger and index rebuild

- [ ] Regenerate `openspec/INDEX.md` with the sanctioned writer (`python3 .devgate/scripts/spec_index.py --repo . --write`). Evidence: inspected (Python, not a Rust build); regenerated this pass.
- [ ] Rebuild the proof ledger (`python3 .devgate/scripts/openspec_proof_gate.py --root . --build`) after the openspec content changes. The three requirements enter the ledger; `alpha-rel-03` and `chat-api-02` carry source markers, `gate-int-05` stays unproven. Evidence: inspected (Python, not a Rust build); proving a binding is not a passing test — the Python bound test ran OK this wave, the Rust one is `NOT_RUN` until compiled.

## Validation

- [ ] `cargo test --locked --features cuda` for the two bound tests. Evidence needed: measured -- NOT_RUN(builds paused: page-cache investigation).
- [ ] `cargo clippy --locked --features cuda` clean. Evidence needed: measured -- NOT_RUN(builds paused: page-cache investigation).

## Notes

The post-commit independent audit owns every tick; the author checks nothing.
No device, driver, model, download or release runs in this change: the two
source markers are static bindings over existing tests, and every cargo-driven
result stays `NOT_RUN`.
