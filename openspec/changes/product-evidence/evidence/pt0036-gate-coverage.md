# PT-0036 evidence: gate coverage and dependency rules

Recorded 2026-12-31 (CPU path only; no device work). This record supports
requirement `product-evidence-19`.

## Gate coverage

`.guardrails/gate-coverage.json` has one entry for each of the 32 gates the
runner can select: 31 from the pinned suite and the repository-local
`rust-warnings`. One gate cannot run here and names its blocker and owner:
`spec-state`, because no published specs exist at this revision. A second
row, `semantic-scan`, runs and reports FAIL because the TypeScript compiler
API is not on this host; that is a failure with a reason, not a NOT_RUN.
The `regression` row runs too: the runner passes it `--all`, so it scans
committed content, and on a clean tree its input is the last change. The
number of files it scans varies by commit; that is not a not-run.

Two corrections to this record's first version, both found in review: it
named three gates that cannot run, including `semantic-scan`, which runs and
reports FAIL; and it named `regression` as a second not-run, which it is not.
An earlier release note repeated the first version. That note is immutable
with its tag and is not rewritten; this record carries the correction.

`scripts/check-gate-coverage.py` compares the table with the suite manifest
and the runner's local additions, and `scripts/check-local.sh` runs it after
the push gate:

| Input | Exit | Meaning |
| --- | --- | --- |
| the table and the gate list match | 0 | every gate that cannot run is explained |
| a gate has no entry, or an entry names a gate the runner cannot select | 1 | FAIL |
| a gate id repeats, or an entry lacks a field | 1 | FAIL |
| the table file is missing or is not JSON | 1 | FAIL |
| the suite manifest is not available | 2 | NOT_RUN, never a pass |

Eleven tests cover those cases, including the proof that a table entry for a
non-running gate needs both a blocker and an owner. The table was also
measured against the runner: every suite gate is covered and the only
non-suite entry is the local gate.

## Dependency rules

`deny.toml` reads the whole tree with every feature on: 175 packages are in
scope, where the default feature set sees 35. The licence allow list is the
set the tree carries (MIT, Apache-2.0, the LLVM exception, BSD-3-Clause,
Unlicense, Unicode-3.0, ISC and Zlib). Copyleft is denied by being absent
from the list. A mutation check confirmed the rule: removing ISC from the
allow list made the licence check refuse the crate that carries it, and
restoring it passed. No clarify entry is used.

The advisory list is empty: no advisory is ignored. Running the check
surfaces, and keeps visible:

| Advisory | Crate | Fix | State |
| --- | --- | --- | --- |
| RUSTSEC-2026-0649 | serde_json 1.0.150 | >= 1.0.157 | open |
| RUSTSEC-2026-0650 | serde_json 1.0.150 | >= 1.0.157 | open |
| RUSTSEC-2026-0659 | serde_json 1.0.150 | >= 1.0.156 | open |
| RUSTSEC-2026-0729 | tiny_http 0.12.0 | >= 0.12.2 | open |
| RUSTSEC-2026-0730 | tiny_http 0.12.0 | >= 0.12.2 | open |
| RUSTSEC-2024-0436 | paste (unmaintained) | none available | open, no safe upgrade |

The upgrades change pinned dependencies and land in their own reviewed
change; this record does not close them.

## What this record does not show

No device, speed, fit or quality claim is made. Earlier versions of this
record and of the coverage table said the `regression` gate could not run
because it scans uncommitted work. That was wrong: the runner passes it
`--all` and it scans committed content, so it runs here. The earlier
`NOT_RUN` result on a clean tree was an empty input, not a gate that cannot
run. The table and this record now carry that correction.
