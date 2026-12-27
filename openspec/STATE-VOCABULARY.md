# Requirement-state vocabulary

Every series closure table (`openspec/changes/*/specs/*/spec.md`) lives in a
`#### Closure` mini-table directly under the `### Requirement:` block it
describes — inside that block, after its scenarios — and carries one row per
requirement id with the columns
`Requirement | State | Implementation | Verification`. The `## Closure`
section is retired: the validator does not carry it into a main spec by
archive, so the rows live where they are carried (2026-12-27, change
`validator-conformance-corrections` D1). This document defines the
three state words, what each cell may contain per state, and what `DONE` does
not mean. It is the reference the `implementation_audit.py` completion gate and
the post-commit independent audit adjudicate against.

## States

- `DONE` - the implementation is landed AND a named verification test file
  collects tests that cite the requirement id as a whole token (a
  `// spec: <id>` marker on the annotated line, e.g.
  `#[test] // spec: drv-pf-02, drv-pf-03`). The Verification cell names the
  collecting test file(s) in backticks. A marker on behaviour with no test
  behind it is not coverage, and a marker whose test does not collect is not a
  verification.
- `PARTIAL` - the implementation landed (fully or partially) but the
  verification is `NOT_RUN`, or the requirement is not fully met as written.
  The Verification cell opens with `NOT_RUN - ` and names exactly what is
  missing in prose. A `NOT_RUN` cell carries no backticked path: the gate
  parses backticked paths as named verifications, so a path there would bind a
  verification the row does not have.
- `RECORD` - the deliverable is a document or record, not code. The
  Implementation cell names that document, and the Verification cell states the
  record's review status (`NOT_RUN - ` in prose unless an executable surface
  exists).

## What DONE does not mean

`DONE` is a binding-level word: implementation paths, whole-token markers and a
collecting test file exist at the source sha256 the proof ledger binds. It does
not mean the test executed. Executed evidence is stated separately, labelled
`measured`, where it exists. Do not cite `DONE` rows or the proof ledger's
`proven` count as passing tests.

## Ticks

A change commit never ticks a task checkbox. The independent post-commit audit
owns every tick, adjudicating the row states and the measured evidence. A
requirement may be `DONE` while its task checkbox stays open (and the reverse):
states are per requirement, ticks are per task.

## Related

- `openspec/SHA-PROVENANCE.md` - the pinned-SHA provenance manifest the closure
  rows cite.
- `ops/ci/GATES.md` - the completion-audit (gate 29) and proof-gate (gate 21)
  dispositions.
