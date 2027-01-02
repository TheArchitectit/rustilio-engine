# Sprint plan — product measurement

**State:** proposed; documentation only, no path exists here. **Queue:** [`tasks.md`](tasks.md). **Briefs:** [`sprints/`](sprints/). **Specs:** [`specs/matched-benchmark/spec.md`](specs/matched-benchmark/spec.md), [`specs/resource-accounting/spec.md`](specs/resource-accounting/spec.md).

## Order
P3.1a and P3.2a run in parallel after P0. Their outputs are the benchmark contract and the resource contract. P3.1b records a cell only after both contracts are accepted — P3.1a and P3.2a — plus P1.2 graph state and an available qualified path; P3.2b follows P3.2a, P1.1, P1.2 and P4.1; P3 measurements repeat for each available path.

| Sub-sprint | Goal | Depends on | Exit |
| --- | --- | --- | --- |
| P3.1a | Declare baseline, cell key, manifest, metrics and quality gates | P0 | contract reviewed; every field observable; minimum sample count declared or recorded BLOCKED: architect input |
| P3.2a | Declare tier algebra, state terms, step closure and reject rule | P0 | fit and overcommit cases reproduce on paper with labelled nameplate-plus-margin inputs |
| P3.1b | Record comparable cells and honest NOT_RUNs | P3.1a, P3.2a, P1.2, an available path | raw samples, percentiles and quality outcome per cell |
| P3.2b | Record physical/logical counters and long-context steps | P3.2a, P1.1, P1.2, P4.1 | counters and ambiguity flags reproduced |

## Downstream
- P1.2 and P4.1 run in parallel after P1.1 and the accepted P3.2a contract; P4.1 also needs P3.1a. P4.2 also needs the P3.2a contract.
- P6.1 needs P0–P4 results, including actual P3 records, and measured P5 including the same-cell P5.2 primary qualification (GPU-only product inference; D-LI-06 resolved for the GPU requirement); it may not infer.
- P2 follows P1.2 and the admission contract. Only the P5.1a stock fixture is independent after P0 and D-LI-05 on a named GPU host, and a missing or nonpassing fixture always stops. P5.1b (real Qwen3.8 2B Q6_K calibration) requires P5.1a PASS, P1.1 verified identity, a P1.2 CPU reference for that calibration graph, P3.2a admission and a minimal packed device operator path (P4.1 plus the calibration backend brought up in P5.1b, not depending on P5.2). P5.2 adds general backend coverage, transfer, split plan and primary. Every P5 qualification also requires a same-cell nvdriver PASS beside the stock P5.1a/b controls (D-REV-4); Execution proceeds as self-authorized work: the AI sets up its own safeguards and executes on the named cell, and H1 is a separate self-authorized track.
- A benchmark cell is repeated per path, backend and device cell; no result transfers.

## Audit
The writer of a sub-sprint is not its reviewer. A separate reviewer checks the artifacts, recomputes one percentile or budget, and returns PASS, PASS WITH FINDINGS or FAIL. No sub-sprint is complete on a document alone.
