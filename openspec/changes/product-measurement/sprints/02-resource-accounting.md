# Sprint P3.2 — resource accounting

**Entry/dependencies:** P0 accepted. P3.2a runs parallel with P3.1a. P3.2b needs accepted P3.2a, P1.1 stable identity, P1.2 graph state and a P4.1 allocation; without one it records NOT_RUN.
**Owner role:** resource writer (role, not an assignment). **Reviewer role:** independent accounting auditor, a separate session, never the writer.
**Effort:** P3.2a 2 days; P3.2b 2 days.
**Pass:** every tier and state term has an observed or explicitly unknown source; worked fit, boundary and overcommit cases reproduce; every counter has a named observation point.
**Stop:** a term rests on an unmeasured assumption, hardlink identity is unavailable, or logical bytes are offered as physical capacity; stop.
**Rollback:** remove these planning artifacts; no allocator or runtime state changes.
**Evidence:** budget worksheet per tier, demand worksheet per workload, counter schema and an audit note.

## P3.2a — algebra and closure
Deliverables: GPU/RAM/SSD budgets with observed reserves for real cells and labelled nameplate-plus-margin inputs for the docs-only exercise; weights (physical resident bytes per pool), KV/recurrent/SWA/repeat/engram, scratch, read-ahead and output terms; long-context step schedule; closure on peak physical resident demand with the limiting term; partial-set reject.
Tests: fit, exact boundary, overcommit, unknown-term and partial 2/5 reject; Qwen4 38.58 GB three-hardlink dedupe; every paper input carries its margin; logical bytes are not used as demand.

## P3.2b — counters and traces
Deliverables: physical/logical counter schema, bytes read, bank/page hit-miss, peak/steady observation points, ambiguity flag, mapping to P1.1 identity and P4 residency, and one snapshot or NOT_RUN per available path.
Tests: same inode on two paths; shared page cache; long-context step re-evaluation; a missing counter rejects instead of reading zero.
