# Tasks — product evidence (P0)

The four checked rows below reproduce only the independent approvals at
`1c138bc84bfbcafa3a6ccc56f1bfb440c55cd2ee`. The stronger requirements on
`main` remain mandatory; verify them in the still-open P0 exit review.

## P0.1a — pin and provenance

- [x] 1.1 Create the baseline ledger record with the full `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5` identity, the `258b785db9ba3a2cedd95996c3157655021e5675` docs-only distinction, and the excluded working-tree drift. Evidence: [ledger.md](ledger.md) Sec. 1–2; independent audit PASS, [review note](reviews/2026-12-27-p01a.md).
- [x] 1.2 Record reference provenance for Strata v0.2.38, Basalt v0.11.0 and the llama.cpp and Ollama references, and index every `docs/review-2026/snapshots/*` file as non-baseline evidence with supersession. Evidence: [ledger.md](ledger.md) Sec. 3–4; independent audit PASS, [review note](reviews/2026-12-27-p01a.md).

## P0.1b — portfolio manifest and workload contracts

- [ ] 1.3 Create manifest rows for Qwen4, Muse, Inkling, Ling, compact Qwen3 and Qwen3.8 2B Q6_K, Flash-Next and DeepSeek with the identity tuple, coverage state, aliases, duplicates, unknown fields and rejected sets, including the DeepSeek 2/5 partial set and the absent historical 35B.
- [ ] 1.4 Create workload contract rows for primary daily, second graph, calibration and beyond-memory classes, declaring quality, performance and minimum sample count before results; label a single sample as smoke, record the numeric sample floor as BLOCKED: architect input (see evidence-governance-addenda), and add a check that no header-only, partial, aliased or absent asset is described as complete, fit, paired or usable.

## P0.2a — tri-state gate schema

- [x] 2.1 Define the tri-state gate record and rejection cases for blank, `SKIP`, `PASS` without output, stale head and retry-to-green. Evidence: [gate-contract.md](gate-contract.md) Sec. 1 and Sec. 4; independent audit PASS, [review note](reviews/2026-12-27-p02a.md).
- [x] 2.2 Record the head, command and environment binding and the no-weakening rule in the gate contract. Evidence: [gate-contract.md](gate-contract.md) Sec. 2 and Sec. 3; independent audit PASS, [review note](reviews/2026-12-27-p02a.md).

## P0.2b — gate inventory, safety and review

- [ ] 2.3 Seed the P0 gate inventory with every current result as `NOT_RUN` and a named blocker, owner role and expiry, never inventing any of them.
- [ ] 2.4 Record safety bounds and the support-claim matrix: LLMs off, no device or driver action, no negative test on a device, no model read or run, no download, and rows for metadata, snapshot, prototype and measured cell.
- [ ] 2.5 Before P0 exit, reconcile the historical contracts with the current specs:
  enforce one controlled evidence class per row (measured, inspected, inferred or unverified; not `NOT_RUN`), repo-relative paths only and operational detail in infra-info;
  scope blocker, owner role and expiry to `NOT_RUN` rows, define command output and reviewer attestation as the two `PASS` shapes, and enforce the double boundary (negative evidence only) and tracked-input definition of done.
  Have an independent reviewer audit every spec scenario, then update traceability with exact requirement names, tasks, evidence and open gaps.

## P0.4a — Live-lane test governance (row product-evidence-16)

- [ ] 6.1 Land the live-lane policy core: the manifest, the fail-closed plan and the trigger fixture.
- [ ] 6.2 Label every live test with one marker and one manifest row, including the rows added after the snapshot.
- [ ] 6.3 Record the policy state and open gaps: every row opt-in and HOLD, no live row qualified.

## P0.4b — Repeated-L6 capture runner (row product-evidence-17)

- [ ] 7.1 Land the repeated-L6 capture runner with its pin table and a pass assertion that requires one running and one passed test.
- [ ] 7.2 Record that the gate PASS stays NOT_RUN without an external capture tree.

## P0.5 — Push before checks (row product-evidence-18)

- [ ] 10.1 Add scripts/check-pushed.py, the gate that refuses local changes, a branch ahead of its remote, or a commit on no remote branch.
- [ ] 10.2 Run the gate first from scripts/check-local.sh, from scripts/check-before-run.sh and from the gates workflow; state the work order in CONTRIBUTING.md.
- [ ] 10.3 Test the four refusals and the pass against a private bare remote.

## P0.6 — Gate coverage and dependency rules (row product-evidence-19)

- [ ] 11.1 Write the gate coverage manifest with one entry per gate in the suite, a blocker and owner for each gate that cannot run, and a check that refuses a mismatch with the suite.
- [ ] 11.2 Add the dependency rules: deny copyleft, known vulnerabilities and unsound crates, with a written reason for every ignored advisory.

## P0.7 — Dependency advisory upgrades (row product-evidence-20)

- [ ] 12.1 Upgrade the pinned serde_json to at least 1.0.157 and tiny_http to at least 0.12.2, with the lockfile, and keep the advisory ignore list empty.
- [ ] 12.2 Replace the unmaintained paste crate on every dependency path with the maintained pastey package, prove it is absent from the lockfile, and record the advisory check with an empty ignore list.

## P0.8 — Licence and use decision records (row product-evidence-21)

- [ ] 13.1 Correct every Bienenelfe licence statement to Apache 2.0 and record that this project is research, any internal use is for research, and all use of the model is subject to the end user's licence agreement with the model's creator.

## P0.9 — Claim leases and lead override (row product-evidence-22)

- [ ] 14.1 Set the stale-claim threshold to 24 hours and add an explicit lead override to release, with the override and reason recorded in the ledger; update the collaboration contract and tests.
- [ ] 14.2 Prove stale release at 24 hours and override before 24 hours in the two-clone protocol suite, and record the PT-0016 override that clears the abandoned claude-lead claim.

## P0.10 — Dependency-free claim eligibility (row product-evidence-23)

- [ ] 15.1 Remove depends_on from claim eligibility while keeping blocked_on and unknown-dependency validation; update the collaboration contract and tests.
- [ ] 15.2 Prove dependent partitions can be claimed in either order, an unknown dependency does not block a claim but fails the metadata check, and an explicit blocker still holds.
