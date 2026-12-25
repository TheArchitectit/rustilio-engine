# Proposal: bind the three remaining O-REV rulings to requirement ids

## Why

The `Requirement-delta bindings` table in
`evidence-governance-addenda/design.md` previously recorded the engineering-owner
rulings O-REV-2, O-REV-5 and O-REV-6 as **none — named gap**, each owed a delta. The
substance is already in the tree; what the addenda under-report is the
requirement id and the proof binding:

- O-REV-2 (tracked-only definition of done) is the fifth requirement of
  `product-evidence/specs/gate-integrity/spec.md`, "The definition of done
  counts tracked gate inputs only" (`:55`), with no id.
- O-REV-5 (cadence fails closed in every mode) is the third requirement of
  `alpha-release-discipline/specs/alpha-releases/spec.md`, "The cadence limit
  fails closed at the threshold" (`:39`), with no id.
- O-REV-6 (token budgets are code-as-truth) is the second requirement of
  `qwen36-local-chat-api/specs/local-chat-api/spec.md`, "Token budget precedence
  is rejection, not override" (`:19`), with no id.

A requirement with no id is invisible to the proof ledger and the traceability
gate: it cannot carry a source marker and cannot be proven or recorded absent.
The owed work is therefore an id assignment plus a proof binding for each of
the three, not three invented deltas.

## What changes

- Add three MODIFIED requirement deltas that restate the existing requirement
  and every scenario **verbatim**, adding only the id marker line, in this
  package's spec files under the owning capability directories:
  `gate-int-05` (definition of done counts tracked inputs only),
  `alpha-rel-03` (the cadence limit fails closed at the threshold) and
  `chat-api-02` (token budget precedence is rejection, not override).
- Bind two of the three to executable tests with a source marker:
  `# spec: alpha-rel-03` in `tests/test_release.py`
  `test_threshold_refused_in_default_and_candidate_modes` (it asserts the
  refusal in both default and candidate mode), and `// spec: chat-api-02` above
  the `tests/local_chat_api.rs` test that supplies a conflicting
  `max_completion_tokens`/`max_tokens` pair. `gate-int-05` has no executable
  surface and takes no source marker.
- Correct every stale `evidence-governance-addenda` record so nothing
  contradicts: the three design table rows name the bound id and package, its
  traceability rows and closing paragraph point at the bound ids, its
  `tasks.md` post-wave reconciliation and `findings-ledger.md` row no longer
  call O-REV-2/5/6 named gaps, and `openspec/SPRINTS.md` both registers this
  package and updates the line that still calls them named gaps.
- Record one `new-this-wave` row in `openspec/SHA-PROVENANCE.md` with the base
  it was cut from.
- Rebuild the proof ledger and regenerate `openspec/INDEX.md`.

## What does not change

- Not one word of requirement or scenario substance for any of the three
  requirements; this package assigns ids and adds proof bindings only.
- No engine behaviour, runtime code, device path, driver, model, download or
  release action. `gate-int-05` remains a procedural requirement with no coded
  work and stays unproven with its named reason.
- No checkbox is ticked: the independent post-commit audit owns every tick.

## Decision references

- **O-REV-2 — tracked-only definition of done.** Bound by `gate-int-05`; the
  substance is the existing `product-evidence` gate-integrity requirement.
- **O-REV-5 — cadence blocks in every mode.** Bound by `alpha-rel-03`; the
  source marker is the release test that refuses in default and candidate mode.
- **O-REV-6 — token budgets are code-as-truth.** Bound by `chat-api-02`; the
  source marker is the conflicting-pair test that returns a client error and
  performs no model work.
- **O-REV-4 evidence vocabulary.** Every row in `tasks.md` carries exactly one
  of measured, inspected, inferred or unverified; `NOT_RUN` stays a gate
  disposition.
- **D-REV-5 SHA provenance.** This package registers its own `new-this-wave`
  row and cites no full SHA until its authored-at commit exists.

## Capabilities

### Modified Capabilities

- `gate-integrity` (id `gate-int-05`): the definition-of-done-counts-tracked-inputs
  requirement, restated verbatim with its id, unproven and procedural.
- `alpha-releases` (id `alpha-rel-03`): the cadence-limit-fails-closed
  requirement, restated verbatim with its id and a source binding.
- `local-chat-api` (id `chat-api-02`): the token-budget-precedence requirement,
  restated verbatim with its id and a source binding.

## Impact

The changes are in three change-package spec deltas, two source marker lines
(`tests/test_release.py`, `tests/local_chat_api.rs`), the
`evidence-governance-addenda` design and traceability records, `openspec/SPRINTS.md`,
`openspec/SHA-PROVENANCE.md`, the regenerated `openspec/INDEX.md` and the
rebuilt proof ledger (`.guardrails/openspec-proof-ledger.json`). Heavy Rust
builds are paused on this host (page-cache investigation), so no cargo test or
build row is executed and every cargo-driven row is `NOT_RUN(builds paused)`.
The `alpha-rel-03` and `chat-api-02` bindings are static markers over tests that
have not been compiled in this wave: proving the binding is not a passing test.
