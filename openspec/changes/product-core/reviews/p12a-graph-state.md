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
| 3 | `cb014b42f2ee9fb077b4aafda7de45b55e64084d` | PASS WITH FINDINGS: thirteen | five LOW on the record after the second look; none after the record's next commit |
| 4 | `e8e2621fdb2f960e6ab10ce5b3ded7f93ec80f2b` | PASS WITH FINDINGS: five LOW, on the record only | none after `a6bdee1` |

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
only. No source or test file changed between `3dfd110` and `cb014b4`.

### Round 3, at `cb014b4`

The code under review is unchanged since round 2. The reviewer reported
thirteen findings:

- **Code.** A step held two logit buffers against an output term that admitted
  one. The step's activation input was never checked against the admitted
  scratch term. Generation always ran one step more than the tokens it
  returned. A token past the primary tensor's column count was scored as an
  all-zero input. A quantized tensor was read before its kernel refused it at
  execution. Adjacent fields of the weights digest could run together. The
  refusal of a backend of another kind named no operator that accepts the
  backend.
- **Record.** `Budget.step_tokens` derived no term and the record did not say
  so. The limiting term reported is the largest term, which the contract does
  not define. No test held the inclusive budget boundary. The gate capture
  said later commits change one design sentence only. The record placed two
  declarations in a module that only re-exports them. The design text listed a
  `dtypes` field that the operator declaration does not have.

The reviewer refused the partition on the claim ledger and returned it to the
holder. The battery passes at
`df51e174ce1bbe578c65eaf19ba6210b9b5215cf`: 17 graph-state tests in each of
the two builds, and 144 result lines in the capture. That head changes the
code and the tests; the four battery runs before it failed and stay in the
record. The record, the gate capture, the design text and the traceability map
are corrected at
`a920b6704ca06c7d57db73390ad7d02db993fccd`, which changes no source or test
file. Two findings are closed as stated limits, not as changes: `step_tokens`
still derives no term, and the limiting term is still the largest term. The
record says both, and the record lists five further limits that the review
brought to light.

### Round 4, the second look, at `e8e2621`

The reviewer answered each of the thirteen findings: eleven are closed and two
are stated as limits. It found no defect that the code changes introduced. It
reported five findings, all LOW and all on the record:

- **A.** This note wrote the second look's result before there was one.
- **B.** The record named four code commits where there were five.
- **C.** This note said the record lists four further limits. It lists five.
- **D.** The record said two reviews where this note records more.
- **E.** The traceability map still called the independent review pending.

It also made one observation and did not count it as a finding: a plan whose
output or scratch term is too small for its primary tensor passed `prepare`
and its weight bytes were read, and every session then failed at its first
step. Both checks now run in `prepare`, after closure and before the first
read, with a typed refusal.

The battery passes at
`aeed26eec49d06a6b6eb960138da5a7f6d3ff67f`. The five findings are closed at
`d09993d2b210278c1a524fbe46482ca181110ec8` and in this note; neither commit
changes a source or test file. The reviewer's verdict on them is recorded
with the acceptance on the claim ledger.

### The third look, at `a6bdee1`

The reviewer passed the five record fixes and the moved step-buffer checks with
no findings. It made two remarks that it did not count as findings: this
table had no row for round 4 until the release record added one, and the
step-buffer check refuses a primary tensor with fewer than two dimensions but
not one with more. The evidence record states the second as a limit. The
reviewer accepted the partition on the claim ledger at
`a6bdee1ee5d16a5cb1274481e6ba28ba5e91a8cf`; the ledger's tip after the
acceptance is `4ac8276b9f9765aab8fc847a3f640d52540a6e5f`.

## What the reviews do not cover

- The reviews cover CPU test-phase evidence on a synthetic graph. They are not
  a model run, a device result, a fit claim or a quality result.
- The toy plan declares the sliding-window, engram, nextn and safety terms as
  zero bytes. No real byte figure for those terms is reviewed.
- Acceptance on the claim ledger and the post-commit audit are separate
  records. This note is neither.

## Later note of 2026-12-28: a finding against the accepted work, not a review

This note is added by the records pass of partition PT-0002. No reviewer took
part in it, no verdict above changes, and no round above reports this finding.

While the records were brought into line with the code, a reading of
`src/graph_state/dispatch.rs` found that `matrix_shape` names the two
dimensions of a projection in the other order from the one the container
declares. The reading is the same at `a6bdee1`, so the partition was accepted
with this code. The function, the lines, the effect on a non-square matrix
and the tests that do not hold the container's order are recorded in
`openspec/changes/product-core/evidence/p12/00-summary.md`, in the section
"Finding against the accepted work". The effect is `inferred` from reading
and was not run.

The finding is not corrected on the branch that holds this note. The
correction belongs to partition PT-0002 and lands on a second branch; the
evidence record names that commit when it lands.
