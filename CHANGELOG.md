# Changelog

All notable changes to RUSTILIO Engine are recorded here. Versions follow
strict semver. The alpha cadence tags (`v0.1.0-alpha.N`) are development
labels on the same history; the README `## Latest alpha:` note carries the
cadence record.

## [0.1.0] - 2026-12-25

First release. Closes alpha release window #1. The cadence label for this
same commit is `v0.1.0-alpha.1`.

### Added

- Contributor documentation: CPU quickstart, architecture guide, and the
  small-alpha release contract (`docs/RELEASING.md`, `scripts/check-release.py`,
  `scripts/release-notes.py`, `scripts/release-policy.json`).
- GPU-first plan with live nvdriver provenance checking
  (`scripts/check-nvdriver.py`); nvdriver is the primary GPU path and is
  never version-pinned — every task records a run-start commit identity.
- Evidence-governance addenda (OpenSpec change #5 of the window):
  D-REV-1..7 rulings recorded (sensitive-data envelope, fail-closed-only
  test doubles, dual GPU cells with separate gates, hard same-cell nvdriver
  PASS for P5, SHA provenance, gates wired locally and in CI, BSD-3-Clause).
- The 30-gate AIGGP suite wired locally (`scripts/run-aiggp-gates.sh`), with
  a uniform `gate-report:` contract and named-reason NOT_RUN for unrunnable
  gates.
- `openspec/SHA-PROVENANCE.md`: pinned full-SHA provenance manifest for every
  openspec package.
- Independent post-commit audit: the audit owns every task tick, with
  re-run evidence and refutation adjudications recorded in the package.
- Wave 2 findings-ledger remediation: per-package contradiction fixes,
  SPRINTS registrations, disposition owners, tracked-input corrections and
  decision bindings across the OpenSpec packages and docs.

### Fixed

- The alpha cadence limit is a required positive integer with no silent
  default; an absent or malformed `max_changes` blocks the gate.
- The evidence vocabulary is exactly measured / inspected / inferred /
  unverified; NOT_RUN is a gate disposition only, never an evidence class.
- Baseline citations pin full 40-hex commit SHAs; the baseline tree and the
  snapshot-only commit are named distinctly.

### Known gaps (tracked, never papered over)

- 32 of 46 proof-ledger requirements remain unproven (tracked debt with an
  explicit gap record).
- Completion-audit rows, the CI fleet image and the operator secret-scan
  install remain open work.
- All hardware qualification rows are NOT_RUN: no in-envelope device run
  exists; the 2026-12-24 bare-metal records are labelled history and
  support no acceptance claim.
