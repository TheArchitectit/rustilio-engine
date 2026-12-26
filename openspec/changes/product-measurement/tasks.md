# Tasks — product measurement

## 1. Benchmark contract (P3.1)
- [ ] 1.1 Pin the P0 baseline ledger and fix the pre-run manifest template.
- [ ] 1.2 Define the cell key across model/quant, graph, context, feature state, page state and quality gate.
- [ ] 1.3 Define prefill, TTFT, actual decode, percentile, minimum-sample and observed stop-reason rules; record the numeric sample floor as an open `NOT_RUN` with owner `rustilio maintainers`, expiry `2027-01-25` (D-8 settlement); separate cold/warm cells and record the page-cache drop method.
- [ ] 1.4 Publish the per-model quality gate, the reproduced same-cell baseline rule with the `reproduced upstream` label, and the non-comparable rule.
- [ ] 1.5 Record a cell for each available path, or an explicit NOT_RUN.

## 2. Resource contract (P3.2)
- [ ] 2.1 Define GPU, RAM and SSD usable budgets with observed reserves for real cells and labelled nameplate-plus-margin inputs for the docs-only exercise.
- [ ] 2.2 Define weights (physical resident bytes per pool), KV/recurrent/SWA/repeat/engram, scratch, read-ahead and output terms.
- [ ] 2.3 Define the long-context step schedule, closure check and limiting-term report.
- [ ] 2.4 Define fail-before-allocation on peak physical resident demand and the partial-set reject.
- [ ] 2.5 Define physical versus logical bytes and hardlink dedupe.
- [ ] 2.6 Define IO, bank/page hit-miss, peak/steady and observation-point counters.
- [ ] 2.7 Work the Qwen4 38.58 GB / three-hardlink case and one beyond-memory reject.
- [ ] 2.8 Record a resource snapshot and ambiguity note per available path, or an explicit NOT_RUN.

## 3. Review
- [ ] 3.1 Check every spec scenario against a concrete artifact or a named NOT_RUN.
- [ ] 3.2 Confirm no result is called a support, quality or performance claim.
