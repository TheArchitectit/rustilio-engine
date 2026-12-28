# P1.2b oracle and family seam — evidence record

**Slice:** PT-0002 (slice SL-0006, tasks 1.2b.1, 1.2b.2, 1.2b.3), change
`product-core`.
**State:** DRAFT. This record is started by the records pass and is
completed by the lead. It states what exists on branch
`work/2026-12-28-pt-0002-1ccddf80bf71` at
`082adceb03b4bda35da4e68cdef5a27cab600001`. It states no result that is not
in a file or a commit message on that branch.
**Safety:** CPU only. One owned artifact is read, the Phase 1 artifact M-13,
and only by the CPU oracle in a gated test that runs only when the local file
is named. No GPU, driver, device or service is involved. No performance,
device, fit, quality or support claim is made.

## What each stage delivered

`git log --oneline main..HEAD` lists 36 commits in four groups. The group
boundaries are the stage names in the commit titles.

| Stage | Commits, first to last | Count | What it delivered |
| --- | --- | --- | --- |
| 0 | `85e7f58` to `458fc1c` | 10 | The comparison contract in `src/oracle/contract.rs`: the tolerance pair of WC-03, the pin file format and its loader, and `compare_logits`. The pin generator `scripts/gen-graph-oracle-pins.py`, the pin file `tests/fixtures/graph_oracle/q35_pins.bin`, the test `tests/graph_oracle_contract.rs` and the declarations record `00-declarations.md` in this directory. |
| 1 | `fe2de69` to `64cb6f9` | 3 | The family seam in `src/graph_state/family.rs`: `FamilyId`, `FamilyFactory`, `FamilyExecutor`, `StepLengths`, `FamilyTerms` and `FamilyError`. The bigram family in `src/graph_state/executors/bigram.rs`, the test file `tests/graph_state_family.rs` and a third kernel, `Kernel::F32Vector`. |
| 2 | `298ad23` to `03d60d4` | 22 | The CPU oracle under `src/oracle/`, with its own Q6_K decoder. The gated test `tests/oracle_qwen35.rs`. The pin generator's `--fill` and `--hold` options, and a pin file that holds the oracle's logit digests for S-1 to S-6. |
| records | `082adce` | 1 | The cost figures in the declarations record, stated as the range of three runs. |

The records pass that adds this file is the commit after `082adce`. It
changes records only.

## Oracle result

This is the result as the dated entry of 2026-12-28 in `00-declarations.md`
states it. `inspected` in that file.

- **S-1 to S-6.** The token stream of the oracle equals the recorded reference
  stream at every teacher-forced position, with the pinned stop token and stop
  reason.
- **T-20.** A failed case of the oracle. At 2 of its 57 positions, position 7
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
| `bf7a2cc` | `78c5a63` | S-1 to S-6 match. T-20 differs at 2 of its 57 positions. |

The run that filled the pin file is the one at `bf7a2cc`; a second, separate
run printed the same digests (message of `03d60d4`).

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
  in the section dated 2026-12-28. It is not corrected on this branch.

## Not yet measured

Nothing in this section is a result.

- **The runtime against the oracle.** `NOT_RUN`. No logit of the graph-state
  runtime for the Phase 1 artifact exists, so no runtime logit has been
  compared with an oracle logit. Requirement `product-core-08` stays open and
  task 1.2b.2 stays unticked.
- **LC-4096 on the oracle path.** `NOT_RUN`.
- **The cause of the two T-20 positions.** Open.
- **The text-to-token-ids path.** Not qualified.
- **Any other model.** `NOT_RUN`. Task 1.2b.3 qualifies later models as their
  own phases start.
- **Gate capture of this phase.** No `01-gates.txt` exists in this directory
  at the time of this draft. The one battery result stated in a commit message
  of this branch is for stage 0: at `f4ee9ca` the battery passed formatting,
  both test builds and both test runs, and stopped at the lint gate with one
  warning, which `458fc1c` then removed (message of `458fc1c`). The battery
  results for the later stages are not recorded in this tree.
- **Independent review of this phase.** No review record for P1.2b exists.

## What the lead completes in this record

- The battery result and the gate capture at the head that is submitted.
- The result of the runtime-against-oracle comparison, when it is run, with
  the tolerance pair of the declarations record.
- The commit that corrects the dimension reading, when it lands.
- The review record of this phase.
