# P1.2a review record: graph state and operator matching

Record of the independent reviews of the work of partition PT-0001 (slice
SL-0006, tasks 1.2a.1, 1.2a.2 and 1.2a.3), written by the writer from the
reviewers' reported verdicts. The reviewers wrote none of the code under
review and did not write this note. Every fact below is `inspected` by the
reviewer named beside it.

## Reviews

| Round | Reviewed revision | Verdict | Open findings after the fixes |
| --- | --- | --- | --- |
| 1 | `4124b8d0b2fbb57e670b7146d96c7f849980568c` | PASS WITH FINDINGS: one MEDIUM, two LOW/MEDIUM, two LOW | none |
| 2 | `e432713423fbb68581f95b0a5299f18206a29eaa` | PASS WITH FINDINGS: two LOW, on the record only | none after `4890094` |

The code under review in round 2 is at
`3dfd110c859374e2f5bd9039beac39677266d065`. The commit `e432713` above it
changes the evidence record, the gate capture, one sentence of the design
text and one traceability row. The base is `main` at
`79c1e2d1bb51b57a06695c0cf0f0f71374770a34`.

### Round 1, at `4124b8d`

1. **MEDIUM.** A declaration could name a quantized dtype and bind the kernel
   that consumes F32, and nothing refused it.
2. **LOW/MEDIUM.** The state plan had no field for the contract's
   sliding-window, engram, nextn and safety terms, so each was admitted as if
   it were zero.
3. **LOW.** The record said the backend-kind test covered a host backend under
   a host plan. That case is refused at operator matching instead.
4. **LOW.** No test had an unknown demand term and an over-budget load
   together, so the order of the two refusals was not held by a test.
5. **LOW.** Closure was not described as a per-step primitive.

The writer closed all five in `9e63759`, `4e77a7c` and
`3dfd110c859374e2f5bd9039beac39677266d065`. The battery passed at `3dfd110`;
the two runs before it failed and stay in the record
(`evidence/p12/00-summary.md`).

### Round 2, at `e432713`

The reviewer confirmed each of the five fixes and re-ran the graph-state tests
in a fresh clone: 13 pass in both the default and the all-features build, and
the 144 result lines of the capture match two 72-line runs. It reported two
findings, both LOW and both on the record:

- **A.** The record said the commit after `3dfd110` changes the record and one
  design sentence. It changes four files: the record, the gate capture, one
  design sentence and one traceability row.
- **B.** Three honest-gap bullets stood inside the section on gates that do
  not pass.

Both are closed at
`48900947239f7d678ba451eb3dc543f445c977d3`. That commit changes the record
only. No source or test file changes after `3dfd110`.

## What the reviews do not cover

- The reviews cover CPU test-phase evidence on a synthetic graph. They are not
  a model run, a device result, a fit claim or a quality result.
- The toy plan declares the sliding-window, engram, nextn and safety terms as
  zero bytes. No real byte figure for those terms is reviewed.
- Acceptance on the claim ledger and the post-commit audit are separate
  records. This note is neither.
