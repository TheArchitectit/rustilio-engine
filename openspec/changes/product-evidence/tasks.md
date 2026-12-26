# Tasks — product evidence (P0)

## P0.1a — pin and provenance

- [ ] 1.1 Create the baseline ledger record with the full `188dfde` identity, the `582794f` docs-only distinction, the excluded working-tree drift, one controlled evidence class per row (measured, inspected, inferred or unverified; not `NOT_RUN`), and repo-relative paths only with operational detail held in infra-info.
- [ ] 1.2 Record reference provenance for Strata v0.2.38, Basalt v0.11.0 and the llama.cpp and Ollama references, and index every `docs/review-2026/snapshots/*` file as non-baseline evidence with supersession.

## P0.1b — portfolio manifest and workload contracts

- [ ] 1.3 Create manifest rows for Qwen4, Muse, Inkling, Ling, compact Qwen3 and Qwen3.8 2B Q6_K, Flash-Next and DeepSeek with the identity tuple, coverage state, aliases, duplicates, unknown fields and rejected sets, including the DeepSeek 2/5 partial set and the absent historical 35B.
- [ ] 1.4 Create workload contract rows for primary daily, second graph, calibration and beyond-memory classes, declaring quality, performance and minimum sample count before results; label a single sample as smoke, record the numeric sample floor as an open `NOT_RUN` with owner `rustilio maintainers`, expiry `2027-01-25` (D-8 settlement), and add a check that no header-only, partial, aliased or absent asset is described as complete, fit, paired or usable.

## P0.2a — tri-state gate schema

- [ ] 2.1 Define the tri-state gate record and rejection cases for blank, `SKIP`, `PASS` without output, stale head and retry-to-green; scope blocker, owner role and expiry to `NOT_RUN` rows, and define command output and reviewer attestation as the two `PASS` shapes.
- [ ] 2.2 Record the head, command and environment binding, the no-weakening rule, the double boundary (negative evidence only) and the tracked-input definition of done in the gate contract.

## P0.2b — gate inventory, safety and review

- [ ] 2.3 Seed the P0 gate inventory with every current result as `NOT_RUN` and a named blocker, owner role and expiry, never inventing any of them.
- [ ] 2.4 Record safety bounds and the support-claim matrix: LLMs off, no device or driver action, no negative test on a device, no model read or run, no download, and rows for metadata, snapshot, prototype and measured cell.
- [ ] 2.5 Have an independent reviewer audit every spec scenario, then update traceability with exact requirement names, tasks, evidence and open gaps.
