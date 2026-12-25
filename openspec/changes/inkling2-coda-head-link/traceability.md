# Traceability

The coda-to-head transaction is this package's sole requirement, "Atomic
controlled coda and head" (`specs/inkling2-coda-head-link/spec.md`). At parity
level it belongs to INF-01 (deterministic outputs and full logits on feasible
reference inputs); INF-06 is lossless speculative drafting and has no relation
to this package.

| Scope | Reference | Check |
| --- | --- | --- |
| Requirement "Atomic controlled coda and head" (parity INF-01) | Pinned CPU coda schedule, pinned provider head bytes and the earlier layer-23 oracle | Controlled coda final hidden and four-bank output depth; all unpadded CPU logits on two actual Rust controlled coda results, with exact greedy winners. |
| Lifecycle | Denied final norm and last requested output tile | No coda causal state advances, no partial state is published and no unsolicited scoring occurs; retry matches uninterrupted checked outputs bitwise. |
| Excluded | Actual repeated-pass predecessor, generation, devices | No change to strict repeated-K acceptance or delivery state. |

Correction record (INK2-DOC-07, 2026-12-25). Old wrong row: `INF-06: all
unpadded CPU logits on two actual Rust controlled coda results.` INF-06 is the
parity row for lossless speculative drafting and structured/pattern fast paths
(`docs/parity/strata-v0.2.38.md`), which this package does not touch. Corrected
row: the same logits transaction now maps to the requirement "Atomic controlled
coda and head" in this package's spec, i.e. parity INF-01, whose acceptance
text names full logits on feasible reference inputs. The `INF-01: controlled
coda final hidden and four-bank output depth` clause is unchanged.
