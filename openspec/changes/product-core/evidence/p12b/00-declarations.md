# P1.2b declarations, written before any result

This record is written before the oracle reads a weight of the Phase 1
artifact and before any comparison exists. It fixes what the comparison
accepts, so that no bound is chosen after a result is seen. It is the
pre-registration that requirement `product-core-08` and design decision D8
call for. The results, when there are any, go in `00-summary.md`. A number
in this file is not changed after a result exists; a change is a new dated
entry at the end of this file that says what changed and why.

## The artifact

The Phase 1 owned artifact is portfolio manifest row M-13: Qwen3.8 2B in
Q6_K, an open GGUF file. Its identity is its length and its whole-file
SHA-256, both taken from the manifest row. A test that reads it checks the
length and the digest before it reads any tensor byte. The file is never
committed; a test that needs it is ignored by default and runs only when the
local file is named.

## The inputs

Pinned inputs are token ids. They are:

- the `rendered_ids` of the six rows S-1 to S-6 of the frozen corpus
  `C-CAL-1`, and
- the prompt ids of T-20 and LC-4096, from the recorded reference runs under
  `openspec/changes/product-evidence/evidence/wc03`.

The expected token stream, stop token and stop reason of each case are the
ones recorded from the external CPU reference (llama.cpp) on 2026-12-27.
They are in the tree already. Nothing in this partition regenerates them.

## The logit tolerance

Declared before the run:

| Term | Value |
| --- | --- |
| absolute tolerance | `1e-3` |
| relative tolerance | `1e-3` |
| positions compared | every teacher-forced position of a pinned case: the last prompt position, then one per expected token |
| values compared | the full vocabulary at each position |
| pass condition | every value finite, and for every value the absolute difference is at most `1e-3 + 1e-3 * abs(oracle)`, and the largest logit is at the same token |

The two numbers are the ones that workload contract WC-03 declares for
this artifact (Sec. 1.2 and Appendix B, declared 2026-12-27). No number is
invented for this partition. The basis is the arithmetic: a Q6_K weight is
an exact small integer with an F16 scale, so both paths hold the same
weights; the runtime quantizes each activation block to Q8_K before its
integer product and the oracle does not. That step moves an element by at
most 1/254 of its block's largest element.

A comparison outside this bound is a failed qualification. It is recorded
as one. The tolerance is not widened, a mismatch is not retried under
another setting, and a failed case is not relabelled.

The narrower pair that `tests/qwen35_oracle.rs` uses (`5e-4`, `5e-5`) is
reported next to the result as information. It gates nothing.

## What the oracle is pinned to

The oracle in this repository is itself checked before it qualifies
anything:

1. Its token stream, stop token and stop reason must equal the recorded
   external reference for each pinned case it runs. A difference is a failure
   of the oracle, and the runtime is not compared against a failed oracle.
2. Its logits at each compared position are digested, and the digest is
   recorded, before the runtime produces a logit for that position.

## The separate path

The oracle and the graph-state runtime share four things and nothing else:
the held file and its container reader, the bit-exact F16 to F32 conversion,
the digest library and the comparison contract. They share no kernel, no
operator, no model arithmetic and no way of choosing the largest logit. The
oracle is a scalar F32 pass that dequantizes each Q6_K tile and multiplies;
the runtime is the graph-state path through `prepare` and a session. The
writer of the oracle is not the writer of the runtime's model adapter, and
the reviewer of the oracle is neither.

## The authorization for the run

Task 1.2b.2 qualifies the graph "when authorized". The lead gives that
authorization here, on 2026-12-28, on the user's instruction of the same
day to start partition PT-0002 and to run all testing on the laptop. The
authorization covers one CPU process on the test laptop reading the held
M-13 file, through the gated test only. It authorizes no device, no driver,
no service, no other artifact and no performance or quality claim. A header
read through the container reader is inside this authorization.

## Declared limits, written before the run

- The text-to-token-ids path is not qualified here. The engine's tokenizer
  loader refuses the tokenizer file of this model's family and its template
  path renders an empty system block differently from the frozen corpus.
  Every comparison starts from token ids.
- The reference holds no logits. The oracle is anchored to the reference on
  token ids, the stop token and the stop reason.
- Cells T-20 and LC-4096 take thousands of steps on each path. Whether they
  run in this partition is decided from the measured cost of S-6; a cell
  that does not run is recorded as not run, with the measurement.
- Task 1.2b.3 qualifies later models as their own phases start. This
  partition delivers the contract, the pin format, the family seam and the
  oracle module that they will use, and no comparison for any other model.
- A pass here is CPU evidence of agreement between two paths on one
  artifact. It is not a device result, a performance result or a quality
  result, and it does not change workload contract WC-03's recorded result.

## Entry of 2026-12-28, after the oracle result

This entry is written after a result was seen, and it changes no number above.
It records one limit of this partition and the decision taken about it.

The oracle's token stream equals the recorded reference on the six cases S-1 to
S-6 at every teacher-forced position, with the pinned stop token and stop
reason. It fails case T-20 at 2 of its 57 positions: at position 7 and at
position 53 the largest logit of the oracle names another token than the
pinned one. At both positions the pinned token is the oracle's second choice,
behind by a lead of 0.048 and of 0.222 logits. The explanation offered is an
inference from reading the reference: the reference rounds each activation
block to an 8-bit type before a quantized product and the oracle multiplies
exact F32 values. The reference holds no logits, so the inference is not
tested here, and the oracle's arithmetic is not changed to test it.

The decision, taken by the lead on 2026-12-28:

- T-20 is recorded as a failed case of the oracle. It is not relabelled and it
  is not retried under another setting.
- The pin file holds the oracle's logit digests for S-1 to S-6 only. No logit
  of the T-20 stream is recorded as the oracle's, and the runtime is compared
  on S-1 to S-6 only.
- The gated oracle test reports T-20 as failed at every run and leaves its
  slots empty.
- LC-4096 is recorded as not run. The measured cost is between 0.41 and 0.45
  seconds per evaluated token over three runs; the estimated cost of one run
  of LC-4096 is between 57 and 61 minutes, which is an estimate from the other
  cases and not a measurement.

What this means for the partition: the oracle is anchored to the reference on
six of the seven runnable cases. A pass of the runtime against the oracle is
agreement on those six. Whether the two T-20 positions come from activation
rounding in the reference or from a defect in the oracle is open, and it is
a limit of this partition's evidence, not a property of the model.

The cost figures were corrected in the entry's follow-up commit of the same
day: the first version named one run's cost (0.415 seconds per token, about
57 minutes) where three runs had given 0.41 to 0.45 seconds. The range is the
measured one; no other number in this file changed.

## Entry of 2026-12-29, after the runtime result

This entry is written after the declared comparison ran, and it changes no
number above.

The graph-state runtime fails every compared position of the six cases whose
oracle digests the pin file holds. The largest logit is at the same token in
the runtime and the oracle at all 36 positions; the maximum absolute
difference is between `0.3624076` and `0.7747664` logits. The numbers, the
per-case table and the command are in `00-summary.md`.

The basis stated above for the tolerance pair does not hold. It says an
activation element moves by at most `1/254` of its block's largest element;
that is a statement about one block, and this result shows it does not bound
what 24 layers of that step accumulate. The pair itself is not widened, the
six cases are not retried under another setting, and none of them is
relabelled; the partition records a failed qualification of task 1.2b.2.

The remaining difference is `inspected` in code to come from the `q6k-q8k`
operator quantizing its activation to Q8_K where the oracle multiplies exact
F32 values. That the quantization is the whole of it is `inferred`: a
one-pass per-layer diagnostic agreed with this reading on case S-1, and the
diagnostic was not kept, so it is not evidence in this tree.

The open question this leaves is not a defect to repair inside the current
declaration. An operator that projects Q6_K rows against an exact F32
activation would need its own record written before it is run; testing it
under this declaration after this result would be exactly the retry the
rules forbid. Whether the graph's qualification standard admits activation
quantization at all is a decision for the architect, and until it is taken,
`product-core-08` reports what the declared pair measured.
