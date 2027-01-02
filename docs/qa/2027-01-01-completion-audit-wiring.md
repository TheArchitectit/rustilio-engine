# Completion audit: closure-table wiring (2027-01-01)

[measured] The claim-vs-tree audit, run from the gate-debt completion worktree:

```sh
python3 .devgate/scripts/implementation_audit.py --root . --report --json /tmp/audit.json
```

Exit 1 at this head with 97 requirement rows still open, and zero rows in
`IMPL-MISSING`, `UNCITED-BINDING` or `SCENARIO-UNBOUND`. The starting point of
this lane was 296 requirements and 357 findings:

| class | before | after |
| --- | --- | --- |
| IMPL-MISSING | 1 | 0 |
| TEST-MISSING | 249 | 97 |
| UNCITED-BINDING | 4 | 0 |
| SCENARIO-UNBOUND | 5 | 0 |
| EVIDENCE-ONLY | 98 | 64 |

199 of 296 requirement rows now name a source path that exists and a test file
that exists, collects tests and cites the requirement id. Named test collection
rose from 621 to 3,435 test functions over the same tree. Every remaining row
is listed under "Open items" with its reason; none of them was made green by
naming a test that does not assert the behavior or a path that does not carry
it.

## What was wired, and how

A closure row is bound only when its Implementation cell names a real code path
and its Verification cell names a real test file that carries the requirement
id as a whole token. The work falls into five classes.

1. **Implementation rebound to the real code.** Rows whose implementation cell
   named only a design document now name the modules and scripts that carry the
   behavior: `qwen36-packed-text-chat-02` names `src/qwen36_generate.rs` and
   `src/chat_template.rs` instead of the non-existent `src/qwen36_chat.rs`, and
   the `product-core-02..05` rows name `src/artifact/` beside the design
   document.
2. **Verification rebound to the real test.** 235 rows carried a prose NOT_RUN
   sentence that named no test. Each now names the test file and the test
   functions that assert the requirement, and the honest limitation that
   sentence carried (an opt-in `#[ignore]` artifact case, a device-gated leg, a
   review-enforced half) stays beside the binding.
3. **Citations in the verifying test files.** 73 test files carry a `spec:`
   marker line naming every requirement they prove, with one line per id
   stating what the file proves. An id was added only where the named test
   functions assert that requirement's scenarios.
4. **Process-shaped rows bound to the enforcing code.** Requirements about
   release records, acceptance legs, gate coverage, pushed-before-check,
   live-lane governance and claim leases name their checker
   (`scripts/check-release.py`, `scripts/slice_partitions.py`,
   `scripts/check-gate-coverage.py`, `scripts/check-pushed.py`,
   `tests/live_lane_policy.rs`, `scripts/collaboration.py`) and that checker's
   own tests, rather than the document that describes the rule.
5. **A missing closure table.** 24 requirements had no closure row at all.
   Each got a `#### Closure` table under its requirement, matching the layout
   the 2026-12-27 validator change established for the rest of the tree.

One small test was added: `tests/test_gate_wiring.py`
`test_local_check_runs_the_release_gate_first` asserts the ordering and the
`--candidate N` forwarding `alpha-release-discipline-05` requires of
`scripts/check-local.sh`. It is a text-order assertion over the wired script,
which is the behavior the requirement names. It was not executed here.

## Open items (97 rows, left unbound on purpose)

- **Record or contract document with no code (59).** The implementation cell
  names a document and no code carries the behavior: `local-inference-2026-01`
  to `-11`, `product-measurement-01`, `-02`, `-03`, `-05`, `-06`, `-07`, `-08`,
  `-09`, `-10`, `-11`, `-12`, `product-evidence-01`, `-02`, `-03`, `-04`,
  `-08`, `-09`, `-11`, `-12`, `-13`, `gpu-cell-01`, `-02`, `-03`, `-04`,
  `p5-nv-01`, `-02`, `-03`, `-04`, `-05`, `product-accelerator-09`, `-11`,
  `-12`, `-13`, `product-release-01`, `-02`, `-03`, `-04`, `-05`, `-06`, `-07`,
  `ev-env-03`, `-04`, `-05`, `ops-sha-01`, `-05`,
  `strata-parity-baseline-01`, `-02`, `gate-int-05`, `td-05`,
  `qwen36-gguf-foundation-04`, `recover-cpu-verification-05`, `drv-pf-12`.
  Writing a test for these means implementing the behavior first; for the
  governance subset the document is the deliverable and the gap-manifest seam
  is the honest route (entries suggested to the lead, below).
- **Device or qualification execution with no run (16).**
  `device-parity-window-2026-12-26-01`, `product-accelerator-05`, `-07`, `-08`,
  `-14`, `-15`, `-16`, `-17`, `-19`, `-22`, `drv-lane-01`, `-03`, `-05`,
  `minicpm5-packed-moe-05`, `session-resident-activations-02`, `-03`. The named
  verification is a device or runner execution the policy excludes here.
- **Verification that would have to cite from a crate source file (7).**
  `cuda-loader-interposer-bound-01`, `-02`, `drv-sel-01`, `-02`, `-04`, `-05`,
  `-06`. The interposer exercise exists beside the module under
  `crates/rustilio-cuda/` and does not cite its two ids; that file belongs to
  the lane that adds source markers. The driver-selection paths have no test at
  all.
- **Boundary declaration owned by the untracked framework overlay (3).**
  `gate-wire-05`, `evidence-governance-addenda-01`, `-02`.
- **Registered follow-up with a named partition (4).** `product-core-09`,
  `product-evidence-17`, `-20`, `-21`.
- **Other unbacked (8).** `product-accelerator-01`,
  `product-evidence-01..04` (ledger rows with no in-tree ledger artifact),
  `ops-sha-03`, `-04`, `test-evidence-discipline-03`.

The exact set is the finding set of the command above; a row that is not in it
is bound.

## Proof-lane bindings checked (coordination addendum)

Ten bindings were proposed from the proof lane. Four are true and already cited
by the `spec:` markers this lane wrote; six are not, and were not marked:

| id | proposed file | verdict |
| --- | --- | --- |
| alpha-release-discipline-01 | tests/test_prevention.py | true, cited |
| alpha-release-discipline-03 | tests/test_prevention.py | true, cited |
| alpha-release-discipline-04 | tests/test_prevention.py | true for the regression half only, cited with that limit |
| alpha-release-discipline-22 | tests/test_prevention.py | true, cited |
| alpha-release-discipline-23 | tests/test_prevention.py | not true: that file asserts the process rules text, not that tooling adds no release. Bound instead to tests/test_release.py `test_refuses_cross_repo_script` |
| product-evidence-14 | tests/claim_double_policy.rs, tests/double_scope_policy.rs | true, cited in both |
| test-evidence-discipline-03 | tests/driver_lane_policy.rs | not true: the driver-lane policy asserts no install or load step, nothing about the scope of the GPU-test authorization |
| drv-lane-01 | tests/driver_lane_policy.rs | not true: the requirement is the lane's driver-version and device preflight; the policy test asserts the absence of install steps, which is drv-lane-02 |
| inkling2-global-prelude-02 | tests/inkling2_prelude.rs | not true: the prelude test compares inside the bound and does not report the raw key-convolution deviation |

Every citation this lane wrote is a `spec:` marker line, so it serves both
gates. The proof ledger still needs its owner to rebuild it.

## Gaps that only the lead can apply (gap-manifest suggestions)

For the governance rows where the honest implementation is a record plus its
enforcing text, a `gap-features.json` entry of a record class that names the
record as the implementation, with the record also named in the Verification
cell, is the designed seam. Suggested entries, in the shape the auditor reads
(`id`, `implementation.path`, why the artifact is the honest binding):

- gpu-cell-01..04 -> docs/GPU-PLAN.md: the two cell definitions, the
  no-cross-credit rule, the cell-naming rule and the no-inheritance rule are
  the operational text of the plan; execution is a human-run qualification.
- p5-nv-01..05 -> docs/GPU-PLAN.md: the P5 sequencing and no-waiver rules.
- ev-env-03 -> ops/ci/GATES.md: the out-of-envelope labelling rule.
- ev-env-05 -> CONTRIBUTING.md: the one-evidence-class-per-claim rule.
- ops-sha-01 -> openspec/SHA-PROVENANCE.md: the provenance-record contract.
- gate-int-05 -> openspec/SPRINTS.md: the definition of done.
- qwen36-gguf-foundation-04 -> openspec/changes/qwen36-gguf-foundation/tolerances.md:
  the tracked tolerance table is the deliverable until an architect value lands.
- drv-pf-12 -> openspec/changes/driver-offline-preflight/tasks.md: the static
  inventory and inspected removal are the deliverable.
- inkling2-global-prelude-02 -> docs/inkling2-global-prelude.md: the deviation
  clause is the deliverable.

No entry is suggested for the measurement rows (`local-inference-2026-*`,
`product-measurement-*`, `product-release-0[1-7]`,
`strata-parity-baseline-*`, `product-evidence-08`, `-09`, `-11..13`): those
demand a measured cell or a captured gate result, and a document standing in
for one would be the lie the requirement is written against.

## What this record does not claim

- No test was executed here. The gate reports existence, collection and
  citation, never a pass. `Tests executed:` evidence for these rows comes from
  CI, not from this note.
- The proof ledger `.guardrails/openspec-proof-ledger.json` is owned by another
  lane and was not edited. The new `spec:` markers in `tests/` change those
  files' sha256, so `openspec_proof_gate.py --check` reports fresh hash drift
  over them until its owner rebuilds. [measured] it already failed at this head
  before the change: `openspec-proof: 165/294 requirements proven`,
  `hash-drift (96)`, `HARD GATE FAILURE - 237 proof failure(s)`.
- No requirement state was promoted on the strength of this wiring. Rows that
  were PARTIAL or RECORD keep their state; that is an acceptance judgement and
  this lane did not make one.

## Addendum (2027-01-01, sealed gap manifest)

The gap manifest is sealed and independently accepted, so the document seam is
live. Fourteen record-shaped rows now name the gap-bound artifact as their
verification: `gpu-cell-01..04`, `p5-nv-01..05`, `ev-env-03`, `ev-env-05`,
`qwen36-gguf-foundation-04` and `inkling2-global-prelude-02`, each against the
document whose bytes the entry pins and that states the rule and the id.
[measured] `python3 .devgate/scripts/implementation_audit.py --root .` at this
head: `TEST-MISSING` 97 before the cell edits, 83 after; 64 `EVIDENCE-ONLY`
rows are unchanged, because L4 fires on any prose implementation, and those
rows now read as the records they are.

Left open on purpose, with the reason:

- `gate-int-05` and `drv-pf-12`: no gap-manifest entry exists for either id.
  Their artifacts (`openspec/SPRINTS.md`, the package tasks) do state the rule
  and name the id, but without a sealed entry the audit binds nothing, and the
  cell is not the place to manufacture the missing half.
- `ops-sha-01` and `ops-sha-03`: the entry binds a code path
  (`scripts/run-aiggp-gates.sh`), which the audit's document seam does not
  accept, and the runner collects no tests, so naming it alone reports
  "collects no tests". The runner does carry both ids. No test asserts the
  provenance record or the ledger binding itself.
- `cuda-loader-interposer-bound-01` and `-02`: the genuinely asserting tests
  exist in `crates/rustilio-cuda/src/cuda_soname_tests.rs` and are now named,
  so the rows report the precise gap: that file does not carry the two ids and
  belongs to the lane that adds source markers.
- `drv-sel-01`, `-02`, `-04`, `-05`, `-06`: no test exists for the selection,
  no-substitution, probe-report, probe-distinguishability or no-mutation paths;
  the crate sources carry no unit test for them.
