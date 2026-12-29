# P1.2b oracle and family seam - evidence record

**Slice:** PT-0002 (slice SL-0006, tasks 1.2b.1, 1.2b.2, 1.2b.3), change
`product-core`.
**State:** complete. The records pass started this file; the lead completed
it on 2026-12-29 at the submission head of branch
`work/2026-12-28-pt-0002-1ccddf80bf71`. The gate battery ran at `2d61f43`
and is captured in `02-gates.txt`; the runtime-against-oracle comparison ran
at `a89b452` and is captured in `01-oracle-run.txt`; the two commits after
`2d61f43` add only those captures. The record states no result that is not
in a file or a commit message on that branch.
**Safety:** CPU only. One owned artifact is read, the Phase 1 artifact M-13,
and only by the CPU oracle in a gated test that runs only when the local file
is named. No GPU, driver, device or service is involved. No performance,
device, fit, quality or support claim is made.

## What each stage delivered

`git log --oneline main..HEAD` listed 36 commits when this record was
opened. Correction, 2026-12-29: at the submitted head `9ce90b6` the range
`origin/main..HEAD` holds 50 commits, because the branch merged the release
line and the index regeneration landed after this draft. The group
boundaries are the stage names in the commit titles.

| Stage | Commits, first to last | Count | What it delivered |
| --- | --- | --- | --- |
| 0 | `85e7f58` to `458fc1c` | 10 | The comparison contract in `src/oracle/contract.rs`: the tolerance pair of WC-03, the pin file format and its loader, and `compare_logits`. The pin generator `scripts/gen-graph-oracle-pins.py`, the pin file `tests/fixtures/graph_oracle/q35_pins.bin`, the test `tests/graph_oracle_contract.rs` and the declarations record `00-declarations.md` in this directory. |
| 1 | `fe2de69` to `64cb6f9` | 3 | The family seam in `src/graph_state/family.rs`: `FamilyId`, `FamilyFactory`, `FamilyExecutor`, `StepLengths`, `FamilyTerms` and `FamilyError`. The bigram family in `src/graph_state/executors/bigram.rs`, the test file `tests/graph_state_family.rs` and a third kernel, `Kernel::F32Vector`. |
| 2 | `298ad23` to `03d60d4` | 22 | The CPU oracle under `src/oracle/`, with its own Q6_K decoder. The gated test `tests/oracle_qwen35.rs`. The pin generator's `--fill` and `--hold` options, and a pin file that holds the oracle's logit digests for S-1 to S-6. |
| records | `082adce` | 1 | The cost figures in the declarations record, stated as the range of three runs. |

The records pass that added this file was `3ed245f` (2026-12-28T22:32), the
commit after `6ad2c53`. Correction, 2026-12-29: the earlier sentence here
said `082adce`; the code commit that follows it is `6ad2c53` and the records
pass is `3ed245f`.

## Oracle result

This is the result as the dated entry of 2026-12-28 in `00-declarations.md`
states it. `inspected` in that file.

- **S-1 to S-6.** The token stream of the oracle equals the recorded reference
  stream at every teacher-forced position, with the pinned stop token and stop
  reason.
- **T-20.** A failed case of the oracle. At 2 of its 57 teacher-forced
  positions, position 7
  and position 53, the largest logit of the oracle names another token than
  the pinned one. At both positions the pinned token is the oracle's second
  choice, behind by 0.048 and by 0.222 logits.
- **LC-4096.** Not run.
- **Pin file.** It holds the oracle's logit digests for S-1 to S-6 and none
  for T-20 and LC-4096. The message of `03d60d4` counts 36 filled positions.

The cause of the two T-20 positions is open. The declarations record offers
one explanation as an `inferred` statement and tests nothing by it.

## Measured cost per evaluated token

`measured`, as the same entry states it: between 0.41 and 0.45 seconds per
evaluated token, over three runs. The
entry gives one more figure, labelled as an estimate and not as a
measurement: one run of LC-4096 would cost between 57 and 61 minutes.

## Gated runs over the artifact

The history of the gated test is in the commit messages of stage 2. No
captured output of any of these runs is in the tree. Each row is `inspected`
in the message of the commit named in its second column.

| Code under test | Recorded in the message of | Result |
| --- | --- | --- |
| `3109653` | `2ec79f4` | Identity matched. The oracle refused the configuration: `qwen35.attention.head_count: 8 is not a multiple of 16`. |
| `2ec79f4` | `4236bd0` | The oracle refused `tensor blk.24.attn_qkv.weight is absent`. |
| `4236bd0` | `0170b42` | Header printed: 335 tensors, 195 Q6_K and 140 F32, in 25 blocks. The first prompt failed: `product shape: 4096x2048 matrix, input 2048, output 2048`. |
| `0170b42` | `d7adc4b` | First complete run. No pinned case matched; each case's first mismatch was at position 0. |
| `6dda1af` | `5393585` | No pinned case matched. After the prompt the largest logit named token 271 in all seven cases that ran. |
| `04e944e` | `bf7a2cc` | The same result as the run before it. |
| `bf7a2cc` | `78c5a63` | S-1 to S-6 match. T-20 differs at 2 of its 57 teacher-forced positions. |

The run that filled the pin file is the one at `bf7a2cc`; a second, separate
run printed the same digests (message of `03d60d4`).

## Runtime against the oracle

`measured`, 2026-12-29. The declared comparison of
`tests/graph_oracle_qwen35.rs` ran at `488a516` on the test laptop, CPU only,
in the release profile with every feature, through
`pt0002-cycle.sh --check-gated graph_oracle_qwen35`. The comparison is the one
`00-declarations.md` pre-registers: the full vocabulary at every teacher-forced
position of each pinned case, `atol` and `rtol` `1e-3`, pass when every value is
finite, within the bound and the largest logit is at the same token.

**Result: all six compared cases fail.** No case passes, at any position, under
the declared pair.

| Case | Positions | Passed | Worst absolute difference | Case seconds |
| --- | --- | --- | --- | --- |
| S-1 | 2 | 0 | `5.901465e-1` at position 0 | 28.887 |
| S-2 | 4 | 0 | `5.954342e-1` | 37.795 |
| S-3 | 4 | 0 | `6.464405e-1` | 35.126 |
| S-4 | 6 | 0 | `6.051270e-1` | 37.611 |
| S-5 | 17 | 0 | `7.747664e-1` at position 12 | 52.386 |
| S-6 | 3 | 0 | `5.891157e-1` | 33.069 |
| T-20 | 0 of 58 | not compared | pin holds no digest | |
| LC-4096 | 0 of 4 | not compared | pin holds no digest | |

The largest logit agrees with the oracle at all 36 compared positions: the
runtime and the oracle name the same token everywhere. The difference is in the
size of the logits, not in the choice.

The history that leads to this result is two states of the runtime: at `2c28316`
the comparison failed at all 36 positions with maximum differences between 24 and
35 logits and different tokens; `488a516` fixed three defects (Q6_K group scales
read as unsigned rather than signed, the delta mixer normalizing the whole
projection rather than once per key head, grouped attention mapping query heads
to key heads round-robin rather than in consecutive groups) and brought every
position to agreement in the largest logit and the differences into the `0.36` to
`0.77` band.

## What the difference is made of

`inspected` in code: the graph projects every quantized matrix through the
`q6k-q8k` operator, which quantizes its activation to Q8_K before the integer
product (`src/graph_state/executors/qwen35.rs` module note and the operator's
own documentation). The oracle multiplies exact F32 activations.

`inferred`, not measured: that activation quantization is the whole of the
remaining difference. A one-pass diagnostic of the last session compared the
token embedding row, the Q6_K decode and the per-layer hidden values of the two
paths and found every one of them at or below about `1e-3` relative on case S-1;
that diagnostic was not kept, so this record does not claim it as evidence. The
declared basis for the tolerance - one activation element moves by at most
`1/254` of its block's largest element - did not bound what 24 layers accumulate.

No tolerance number is changed by this result and no case is relabelled. A
failed qualification is recorded as one, and the graph requirement
`product-core-08` stays open.

## Declared limits

- The comparison starts from token ids. The engine's tokenizer loader refuses
  the tokenizer file of this model's family, and the engine's template path
  renders an empty system block differently from the frozen corpus. Both
  statements are checked against code in
  `openspec/changes/product-core/addendum-oracle-pre-registration.md`, which
  names the lines.
- The reference holds no logits. The oracle is anchored to the reference on
  token ids, the stop token and the stop reason.
- A finding against the accepted work of P1.2a is open: the two dimensions of
  a projection are read in the other order from the one the container
  declares. It is recorded in `openspec/changes/product-core/evidence/p12/00-summary.md`
  in the section dated 2026-12-28. It is not corrected by the reviewed P1.2b work as first recorded.
  Correction, 2026-12-29: the correction is in this branch at `6ad2c53`
  ("Run the Qwen3.8 2B family through a graph-state session"), which flips
  the reading in `src/graph_state/dispatch.rs` and
  `src/graph_state/executors/bigram.rs` and adds the non-square projection
  test `a_matrix_that_is_not_square_projects_by_its_stored_rows_in_each_direction`
  in `tests/graph_state.rs`. The earlier statement above is kept as written
  and is superseded by this entry.

## Not yet measured

Nothing in this section is a result.

- **The runtime against the oracle.** `FAIL` at `488a516`, as the section
  above records it: 36 of 36 compared positions outside the declared pair, the
  largest logit at the same token everywhere. Requirement `product-core-08`
  stays open and task 1.2b.2 stays unticked.
- **LC-4096 on the oracle path.** `NOT_RUN`.
- **The cause of the two T-20 positions.** Open.
- **The text-to-token-ids path.** Not qualified.
- **Any other model.** `NOT_RUN`. Task 1.2b.3 qualifies later models as their
  own phases start.
- **Independent review of this phase.** Run on 2026-12-29: the first
  submission was rejected on five records findings, all resolved by dated
  entries at `6f8ac96`; the re-review returned ACCEPT. The review record is
  the ledger note of this slice.

## What the lead completed in this record

- **The battery at the submitted head.** Run at `2d61f43`, 23 gates OK, the
  two tracked debt FAILs (`proof-gate`, `completion-audit`), the
  `product-loopback` strict warning, the documented NOT_RUNs, and
  `id-inventory` stopped and then passed standalone; table and
  classification in `02-gates.txt`.
- **The comparison with its capture.** The measured FAIL of the section
  above, re-run to capture the run: `01-oracle-run.txt`, 36 positions at six
  cases, the largest logit naming the same token everywhere.
- **The dimension reading.** Corrected in this branch at `6ad2c53`, named in
  dated entries here and in the p12 record.
- **The review.** Independent review on 2026-12-29; the first submission was
  rejected on five records findings, all applied as dated entries at
  `6f8ac96`; the re-review returned ACCEPT. The review record is the ledger
  note of this slice.
