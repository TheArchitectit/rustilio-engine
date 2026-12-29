# Addendum: pre-registration of the oracle comparison for `product-core-08`

Date: 2026-12-28. Package: product-core. Affects: requirement `product-core-08`
in `openspec/changes/product-core/specs/graph-state/spec.md`, decision D8 in
`openspec/changes/product-core/design.md`, and row 1.2b.2 in
`openspec/changes/product-core/tasks.md`.

## Issue

Requirement `product-core-08` requires that teacher-forced logits agree within
a tolerance declared before the run, and decision D8 says the same. Until
this partition no record of this change fixed that tolerance, the positions
compared or the pass condition. This addendum records where each is declared
and what the declaration fixes. It restates no requirement text, widens no
bound and changes no closure row. The requirement's own file is not edited.

Every statement below is `inspected` in the file named beside it. Nothing was
run for this addendum.

## Ruling

### Where the pre-registration is

`openspec/changes/product-core/evidence/p12b/00-declarations.md`. It was
committed in `85e7f5887b4c55e39c4e83b0da8c8c98984709f1`, stage 0 of partition
PT-0002, before the oracle read a weight of the Phase 1 artifact. The file
says in its own text that a number in it is not changed after a result
exists.

### What the contract fixes

| Item | Declared value | Where the code holds it |
| --- | --- | --- |
| Tolerance pair | absolute `1e-3`, relative `1e-3` | `WC03_TOLERANCE` in `src/oracle/contract.rs`, lines 19 to 21 |
| Positions compared | the last prompt position, then one position per expected token, of each pinned case | `PinnedCase::compared_positions` in the same file, line 48, which is 1 plus the length of the expected tokens |
| Values compared | the full vocabulary at each position | the gated test `tests/oracle_qwen35.rs` digests and compares the whole logit vector |
| Pass condition | every value finite; for every value the absolute difference at most `1e-3 + 1e-3 * abs(oracle)`; the largest logit at the same token | `compare_logits` in `src/oracle/contract.rs`, lines 121 to 171 |

The largest-logit rule takes the lowest token id on a tie (`argmax` in the
same file). The declaration does not state the tie rule; the code adds it, and
it is the same rule for both sides of a comparison.

### The tolerance is the one WC-03 declares

The two numbers are the pair that workload contract WC-03 declares for this
artifact: `openspec/changes/product-evidence/workload-contracts.md`, line 26
and Appendix B, line 320. No number was chosen for this partition.

### A number is not changed after a result

This is the rule the declaration record states, and it is the rule of this
requirement. The dated entry at the end of the record is the only text added
after a result. It changed no tolerance, no position, no pass condition and no
pinned input. It recorded a decision of the lead: T-20 is a failed case of the
oracle, the pin file holds the oracle's logit digests for S-1 to S-6 only, and
LC-4096 is recorded as not run. A later change to any number in the table
above is a new dated entry in the record that says what changed and why. It
is not an edit of the existing text.

### State of the requirement on 2026-12-28

- The oracle against the recorded reference: S-1 to S-6 match at every
  teacher-forced position. T-20 fails at 2 of its 57 positions.
- The graph-state runtime against the oracle: not yet measured. No logit of the
  runtime exists in this tree. Correction, 2026-12-29: the comparison was run
  at `488a516` and fails at all 36 compared positions; the captured run is
  `openspec/changes/product-core/evidence/p12b/01-oracle-run.txt`, and
  product-core-08 stays open on the measured failure.
- The requirement is therefore open, and its closure row is unchanged. The
  recorded result of workload contract WC-03 is unchanged as well.

### Declared limit: the comparison starts from token ids

The declaration record states that the text-to-token-ids path is not
qualified, for two reasons. Each was checked against code in this records
pass.

- **The tokenizer loader.** `Qwen36Tokenizer::load` accepts one file of
  12,807,982 bytes with the digest it pins and refuses any other with
  "tokenizer.json does not match the pinned official artifact"
  (`src/qwen36_tokenizer.rs`, lines 6 to 7 and 22 to 33). The tokenizer file
  of this model's family is 12,809,320 bytes
  (`openspec/changes/product-evidence/evidence/wc03/commands.md`, "Template
  and tokenizer equality"). So the engine's loader refuses it.
- **The template path.** The engine's chat template writes no `system` block
  when the merged system and developer text is empty (`src/qwen36_chat.rs`,
  lines 136 to 148). The frozen corpus renders a system message with empty
  content as one `system` block with no text
  (`openspec/changes/product-evidence/corpora/c-cal-1/README.md`, "System
  prompt", and `scripts/wc03-calibration-corpus.py`, line 98). So the two
  paths render the corpus prompts differently.

Both checks were made by reading the files named. Neither refusal was
executed in this pass. The consequence is the one the declaration states:
every comparison starts from token ids. The pin file is built from the
rendered ids of the frozen corpus and from the recorded reference runs
(`scripts/gen-graph-oracle-pins.py`), and no comparison in this partition
tokenizes text.
