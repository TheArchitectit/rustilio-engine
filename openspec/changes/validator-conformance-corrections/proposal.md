# Proposal: validator-conformance corrections

## Why

The pinned openspec CLI (`1.14.3`, `CONTRIBUTING.md:52,146`; the fleet image
ships exactly that) validates this tree at **41 passed / 21 failed** under
`--strict`, and the `regression` gate reports **3 files over the hard line
limit** ("blocks commit" class). The failures are warning-class findings that
`--strict` promotes, in four named classes with remedies the validator itself
prints:

1. `## Closure` sections in change deltas — 39 warnings: *"Section \"## Closure\"
   is not carried into the main spec by archive. Move it into a requirement, or
   into proposal.md or design.md."*
2. Requirement text over 500 characters — 34 warnings: *"Move examples and edge
   cases into scenarios, or split it into separate requirements that each state
   one behavior."*
3. Three files over the hard line limit: `src/local_chat_api.rs` (1153/1150),
   `scripts/slice_ledger.py` (521/500), `tests/preflight.rs` (506/500).
4. Four deltas that archiving would refuse (`target spec does not exist; only
   ADDED requirements are allowed for new specs` while carrying MODIFIED
   operations).

A process finding sits underneath all of it: local verification ran against
openspec `1.13.2` while the contract pins `1.14.3`, so "62/62" readings taken
locally were measured on the wrong validator. Validation of record is the
pinned version.

Measured baseline on the pinned `1.14.3` at the commit that introduced this
package: **20 passed / 43 failed (63 items)**. The count grew from the CI's
`41 / 21` at `ac91354` because the 2026-12-27 registration pass added `##
Closure` sections to 22 previously-undocumented packages — the same convention
violation, honestly counted where it was invisible before.

## Follow-up: P0.3c

The original findings below predate the two statements assigned to PT-0028.
The follow-up adds one structural requirement to this package, without
adding or transferring behavioral requirements in either target package.

## What changes

Structural conformance only. No requirement's behavior claim is weakened, no
id is renamed, no task box is ticked (the audit owns ticks), and no gate is
weakened. Specifically:

- Closure rows move **into their owning requirement blocks** in the same delta
  files, keeping the exact `| id | STATE | Implementation | Verification |` row
  shape so `implementation_audit.py`'s row parser keeps reading them (verified
  against the parser). `openspec/STATE-VOCABULARY.md` records the new home.
  Each edited delta carries a one-line attribution note, as the wave-3
  corrections did.
- Over-long requirement text moves examples and edge cases into `#### Scenario:`
  blocks. Splitting a requirement into multiple requirements is deliberately NOT
  done where it would mint new ids (id naming is a pending owner decision,
  review issue 18); the few cases that genuinely need splitting are named in
  `design.md` and left open.
- The three size findings: `scripts/slice_ledger.py` is the porting spec's
  one-file tool (its identity is the appendix hash) — it gets a reasoned
  per-file size override, the mechanism the size policy provides. The two Rust
  files are split or trimmed below their limits, behavior unchanged.
- The five archive-refused deltas are dispositioned per package (convert to
  ADDED where the target never existed, or record the refusal) — no invented
  requirements.

## What does not change

- The closure **vocabulary** and its meaning (`STATE-VOCABULARY.md`).
- Any requirement's SHALL text, any id, any recorded measurement.
- The tracked proof debt (22 unproven requirements), the 64 TEST-MISSING rows
  and the 20 genuine gap absences stay exactly as recorded: this package buys
  conformance, not coverage.

## Acceptance

- `openspec validate --all --strict` on the pinned `1.14.3`: **63 passed,
  0 failed** (from 20/43).
- The `regression` size summary: **0 over hard limit**; the soft-limit warnings
  shrink where the same edits cover them.
- The AIGGP suite shows no FAIL beyond the tracked `completion-audit` and
  `openspec-proof`; `implementation_audit.py` before/after counts recorded and
  unchanged in substance (the closure move must not lose a binding).
- All validation runs name the pinned CLI version in their evidence.
