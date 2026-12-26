# Traceability — product measurement

| Requirement | Sprint | Tasks | Evidence / test | Open gap |
| --- | --- | --- | --- | --- |
| Measurement cells are declared before execution | P3.1a | 1.1–1.4 | manifest review; key-mismatch reject case | no path yet; template only |
| Reported performance and quality are distribution-aware and honest | P3.1b | 1.3–1.5 | per-cell raw samples; percentile recompute; quality outcome; stop reason | measurement NOT_RUN until a path exists; minimum sample floor undeclared (an open `NOT_RUN` with owner `rustilio maintainers`, expiry `2027-01-25` (D-8 settlement)) |
| Tier budgets close before allocation | P3.2a | 2.1–2.4, 2.7 | worked fit, boundary, overcommit and partial-set reject cases; paper inputs labelled nameplate-plus-margin | P1.1 identity and a P4.1 plan needed for real bytes |
| Accounting separates physical occupancy from logical demand | P3.2b | 2.5–2.8 | same-inode two-path case; shared-page ambiguity; long-context step | counter implementation owned by later path work |

Requirement names match the headings in [`specs/matched-benchmark/spec.md`](specs/matched-benchmark/spec.md) and [`specs/resource-accounting/spec.md`](specs/resource-accounting/spec.md). This change adds no implementation, marker coverage or signoff. P3.1b stays `NOT_RUN` until P1.2 supplies graph state and P1.1 supplies stable identity; P3.2b stays `NOT_RUN` until P1.2 graph state, P1.1 identity and a P4.1 allocation exist.
