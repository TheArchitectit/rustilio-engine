# PT-0026 — Batched prefill for the served dense graph

Requirement: `product-accelerator:product-accelerator-18` (home: `specs/accelerated-inference/spec.md`).
Partition PT-0026, slice SL-0025, tasks TK-0124..TK-0128 (tasks.md P5.2b batched-prefill rows).

Status note: this record delivers the harness, the batched implementation and
the parity runs — root cause, fix and measured rows below. The profiling
baseline (4.1) and the served before/after
measurement (4.4) are the lead's runs and are recorded NOT_RUN here until run.
No throughput or output-quality claim is made beyond what is measured.

## Root cause (inspected in code)

- `src/packed_generate.rs` `Qwen35GenerationSession::prefill` (before this change)
  ran `for &id in prefix { candidate.step_token(&mut self.source, id)?; }`: one full
  decoder forward per prompt token, so a prompt of `N` tokens is `N` full graph
  passes.
- The same token-at-a-time loop is present in `src/qwen36_generate.rs` and
  `src/graph_state/session.rs` `run_prefill`; neither is touched by this slice.
- With the file-backed residency path, each pass re-streams every projection tile
  through the 4 KiB residency windows, so weight traffic scales with the token
  count. That matches the lead's observation that a ~450-token prompt produced no
  first token in 700 s while a 17-token prompt answered in ~1 s
  [unverified — the lead's unrecorded observation; no command or revision was
  retained for it].
- No batched matmul exists anywhere in the backend contract (`Backend::matvec`,
  `PreparedMatvec::apply` are single-vector), which is why the win is expressed at
  the projection level: read each weight tile once per layer and reduce it against
  every position in the prompt block.

## Design (delivered)

The base graph is processed layer-major over the whole prompt block instead of
token-major. Layers form a DAG over positions; each layer's mutable state (gated
delta recurrence, KV cache) still advances one position at a time in prompt
order, so the result is the token-at-a-time result position by position.

- `src/packed_operators.rs`
  - `Projection::apply_batch`: one pass over the weight tiles; each FileBacked
    tile is read once and reduced against every input vector (`dense` and the
    Q6_K x Q8_K device path both reuse the single read).
  - `GatedDeltaSession::step_batch`: batched qkv/gate/alpha/beta projections, then
    the convolution, delta recurrence and norm per position, then one batched
    `ssm_out` projection.
  - `AttentionSession::step_batch`: batched q/k/v projections, then per position
    the RoPE/normalization, causal attention against the cache built so far, and
    one batched `attn_output` projection.
- `src/packed_decoder.rs`
  - `DenseFfn::forward_batch`, `DecoderBlockSession::prefill_batch` (norm, batched
    mixer, batched dense), and `BaseDecoderSession::prefill_batch` (layer-major
    over the prompt block, returns the final hidden row).
- `src/packed_generate.rs`
  - `Qwen35GenerationSession::prefill_reference` is the token-at-a-time path,
    retained unchanged as the parity reference.
  - `Qwen35GenerationSession::prefill_batched` is the batched path.
  - `ModelSession::prefill` now delegates to `prefill_batched`.

The CPU reference preserves prompt order. Do not infer that device reductions
have the same association: split partial sums can reach the output in different
orders. Keep the predeclared gate unchanged.

Historical candidate (5a7387b5864b3f6d6e5c669bbe16040cdc0062f5, separate development line): the recorded device
comparison failed even at one prompt token. Both paths then bypass the prefix
batch and score the same final token. The cause is now identified and fixed
(measured, below): the split Q6_K reduction met through `atomicAdd`, so identical
runs differed in the last bits and no cross-path comparison could stand. The
candidate's relaxed kernel threshold is not accepted here. Its timing is
diagnostic only, not a served latency result. See the PT-0026 sprint for the
required controls.

## Root cause: nondeterministic split reduction (measured, 2026-12-30)

The investigation started from the same-path control TK-0126 requires — it is
the first control designed and run here, though ordering inside one test
binary is parallel and not guaranteed by the command line. On the device
cell, two identical `prefill_reference` runs at one prompt token disagreed
bitwise:

    thread 'device_prefill_is_repeatable_within_each_path' (225378) panicked at tests/prefill_batched_parity.rs:235:29:
    reference path is not repeatable: parity failed at index 0: CPU 3.4204812, backend 3.4247596, tolerance 0
    note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
    test device_prefill_is_repeatable_within_each_path ... FAILED

(Retained transcript, quoted verbatim; the failing run is
46ba189f01f4c6b78dfb97083d98019da6e9090a at prompt_tokens=1. The transcript is
retained; only its command/revision header was lost — the command was
`cargo test --locked --release --features "cuda gguf
qwen36-tokenizer" --test prefill_batched_parity
device_prefill_is_repeatable_within_each_path -- --ignored --exact
--nocapture` with `RUSTILIO_PARITY_PROMPT_LEN=1` (reconstructed from the
session record), and that header loss is recorded as a gap against TK-0128's
raw-sample retention rule.)

Labels: the pair is two runs of one device path, compared at zero tolerance.
[measured] The divergence sits inside one path, so it is upstream of any
reference-versus-batched difference.

[inspected] `cuda/matvec.cu` split the Q6_K super-block range across `chunks`
(grid.y) slices that met on the output through `atomicAdd`: floating-point
partial sums reached the output in run-dependent order, so identical runs were
not bitwise identical. A diagnostic run with one chunk
(43ee8f628c438963487344b544c81d6031273076, reverted per
plan) removed the divergence, tying it to the chunked reduction rather than to
batching or state.

Fix (f9b5d7836f1a6804ab6fbe5145078a2d76a972d2: `cuda/matvec.cu`, `src/cuda.rs`, `src/cuda/tests.rs`): the split
reduction is now two ordered stages. Stage one stores one partial per
(position, slice, row); `reduce_q6k_partials` adds the slice partials in
ascending slice order into the output. The order is fixed by construction, the
chunk parallelism (up to 32 slices) is kept, and no atomic add remains in
either kernel. [inspected: code] The single and the batched path run the same
per-position computation and the same ordered reduction; that a batched
position equals its token-at-a-time result is [measured] by the exactness row
recorded below.

Control (device-gated unit test `packed_q6k_split_reduction_is_repeatable`):
two identical applications of one prepared packed matrix are bitwise equal.
[measured, f9b5d7836f1a6804ab6fbe5145078a2d76a972d2] This is the deterministic reduction control for split
reductions the design requires.

Scratch cost [inferred — arithmetic on rows × chunks × batch, from the
constants in `src/cuda.rs`] (flagged in review 2026-12-30): the split reduction
allocates one partial per (position, slice, row) — `rows * chunks * batch`
floats with `chunks = min(blocks, 32)` — and zeroes it per projection call. At
a 512-position prefill chunk that is roughly 33 MB (2048 rows) to 100 MB
(6144 rows) per call, against the previous single output buffer of 4-12 MB.
The element count now uses checked arithmetic and fails closed; a pooled
scratch buffer is follow-up work under TK-0125.

## Tests (run on the pinned artifact, 2026-12-30)

Artifact identity [measured, command `sha256sum`]: the pinned Q6_K GGUF hashes
to `0c9fc69b74d8be52ee28c388518f31787b65be35d3db882a66a0d548eba8d4df`,
computed before the runs over the copies used.

Revisions [measured]: the device-cell parity and kernel-control runs are at
f9b5d7836f1a6804ab6fbe5145078a2d76a972d2; the tile/tail matrix is at
6bbbc2069692524be5ea3b1d35224c8547cb56ef; the fresh/reused control is a
release build of the working tree at
84ff196897101467c9f895f8e1ee893cd01cbea9 (its code is identical to that
commit; only the README release edit was uncommitted and it does not affect
the build; its test code is the matrix test
after the feature rename in
1639fe5d74ee1c97d13a12795de62a85e6ee1351); and the zero-tolerance exactness
probe is at c0c88094a10b4f38c577908ebaf624531c52ac41. Each run's commands
below carry the feature name that existed at its revision.

Run at f9b5d7836f1a6804ab6fbe5145078a2d76a972d2, release build, features `cuda
gguf qwen36-tokenizer`, `RUSTILIO_Q35_MODEL` naming the pinned Q6_K artifact
(sanitized command). The binary selects its backend per test: the two kernel
controls and `device_prefill_is_repeatable_within_each_path` run on the device
cell, while `batched_prefill_matches_the_token_at_a_time_reference`,
`batched_prefill_crosses_the_chunk_boundary` and
`batched_prefill_refuses_the_same_guards_as_the_reference` select the CPU
oracle (`let cpu = Cpu` in the test source):

    cargo test --locked --release --features "cuda gguf qwen36-tokenizer" \
      --lib packed_q6k -- --ignored --nocapture
    cargo test --locked --release --features "cuda gguf qwen36-tokenizer" \
      --test prefill_batched_parity -- --ignored --nocapture

Results — the PASS/FAIL states and printed rows are [measured] from the run
output; parenthetical detail the tests assert rather than print is
[inspected: test code]:

- `packed_q6k_rows_match_the_cpu_reference` — PASS (the test asserts the
  device result against the CPU reference within 1e-4 per element).
- `packed_q6k_split_reduction_is_repeatable` — PASS (the test asserts exact
  equality of two identical applications, zero tolerance).
- `device_prefill_is_repeatable_within_each_path` — PASS (the test asserts
  exact equality, zero tolerance, both paths, at the 28-token pinned prompt
  the test selects by default).
- `batched_prefill_matches_the_token_at_a_time_reference` — PASS (CPU
  oracle),
  `PREFILL_PARITY outcome=pass prompt_tokens=28 greedy_tokens=1 max_abs=0.000e0
  atol=1.0e-5 rtol=1.0e-5 stop=Eos`: the measured maximum absolute logit
  difference is 0.000e0, well inside the predeclared gate; greedy stream and
  stop agree.
- `batched_prefill_crosses_the_chunk_boundary` — PASS (CPU oracle),
  `PREFILL_PARITY_CROSS_CHUNK outcome=pass prompt_tokens=700 greedy_tokens=1
  max_abs=0.000e0`: the measured difference is 0.000e0 across the PREFILL_CHUNK
  boundary.
- `batched_prefill_refuses_the_same_guards_as_the_reference` — PASS (CPU
  oracle),
  `PREFILL_GUARDS outcome=pass cases=3` (empty, over-context and
  out-of-vocabulary prompts refused identically by both paths).

Device cell, the same two pinned cases [measured]: the 28-token and 700-token rows
above are the CPU oracle's at f9b5d7836f1a6804ab6fbe5145078a2d76a972d2. Whether
the device backend returns the same rows at these two lengths had not been
measured when they were recorded, because the test then selected its backend per
case with no way to ask for the device one. The rows below are the patched tests:
base 12d90e127f92a42074d329065313c3f938d64991 with `0002-device-28-700.patch`
(one file, `tests/prefill_batched_parity.rs`: a `RUSTILIO_Q35_BACKEND` selector
shared with the matrix test, plus the same zero-tolerance exactness probe in both
pinned cases) applied in a scratch checkout. That patch is not landed, so this
row belongs to the patched tree and to no commit in this history, and it is final
only while that stays true: this row must land before the selector patch does. The
tests quoted are the patched ones, not the binary that printed the rows above.
Release build, features `cuda gguf qwen-tokenizer`, the pinned artifact above:

    PREFILL_PARITY outcome=pass prompt_tokens=28 greedy_tokens=1 max_abs=0.000e0 atol=1.0e-5 rtol=1.0e-5 stop=Eos
    PREFILL_PARITY_EXACT backend=cuda inexact_lengths=[]

for `batched_prefill_matches_the_token_at_a_time_reference`, and

    PREFILL_PARITY_CROSS_CHUNK outcome=pass prompt_tokens=700 greedy_tokens=1 max_abs=0.000e0
    PREFILL_PARITY_EXACT backend=cuda inexact_lengths=[]

for `batched_prefill_crosses_the_chunk_boundary`. On the device cell both pinned
lengths are inside the declared gate and exactly equal cross-path at zero
tolerance, the 700-token case evaluating two chunks. The bytes are retained as
that run's own session stdout, which the sanitizer pack below predates and is
therefore not one of its seven transcripts; folding it in belongs to that row.
Transcript 01 carries the same two `outcome=pass` lines from the earlier run,
where the unpatched test selects the CPU oracle, so it does not back these rows.

Second cell (the research-control GPU cell, release build, features `cuda
gguf`, no artifact needed) [measured — the run log carries the two PASS lines;
its command/revision header was not retained, so the cell and feature label is
[unverified] against that log]: the two device-gated kernel controls
`packed_q6k_rows_match_the_cpu_reference` and
`packed_q6k_split_reduction_is_repeatable` both PASS on this cell as well.
Per the cell-separation rule this row stands alone: the research-control cell
and the product cell are separate gates and neither discharges or
cross-credits the other, and these supervised fixture-parity checks feed no
P5 row.

Tile and tail matrix (TK-0126: prompt lengths 1, 8/9/10 and 512/513/514 — the
one-token control where no prefix batch executes, the 8-wide tiles and their
tails, and the PREFILL_CHUNK boundary with the separately scored last token),
run at 6bbbc2069692524be5ea3b1d35224c8547cb56ef through `batched_prefill_matches_at_tiles_and_tails` with
`RUSTILIO_Q35_BACKEND` selecting the cell (release build, features `cuda gguf
qwen36-tokenizer`). The rows below are the log's lines verbatim [measured]:

    PREFILL_PARITY_TILE backend=cuda prompt_tokens=1 greedy_tokens=16 max_abs=0.000e0 atol=1.0e-5 rtol=1.0e-5 stop=TokenLimit
    PREFILL_PARITY_TILE backend=cuda prompt_tokens=8 greedy_tokens=16 max_abs=0.000e0 atol=1.0e-5 rtol=1.0e-5 stop=TokenLimit
    PREFILL_PARITY_TILE backend=cuda prompt_tokens=9 greedy_tokens=16 max_abs=0.000e0 atol=1.0e-5 rtol=1.0e-5 stop=TokenLimit
    PREFILL_PARITY_TILE backend=cuda prompt_tokens=10 greedy_tokens=16 max_abs=0.000e0 atol=1.0e-5 rtol=1.0e-5 stop=TokenLimit
    PREFILL_PARITY_TILE backend=cuda prompt_tokens=512 greedy_tokens=6 max_abs=0.000e0 atol=1.0e-5 rtol=1.0e-5 stop=Eos
    PREFILL_PARITY_TILE backend=cuda prompt_tokens=513 greedy_tokens=5 max_abs=0.000e0 atol=1.0e-5 rtol=1.0e-5 stop=Eos
    PREFILL_PARITY_TILE backend=cuda prompt_tokens=514 greedy_tokens=4 max_abs=0.000e0 atol=1.0e-5 rtol=1.0e-5 stop=Eos
    PREFILL_PARITY_TILE backend=cpu prompt_tokens=1 greedy_tokens=16 max_abs=0.000e0 atol=1.0e-5 rtol=1.0e-5 stop=TokenLimit
    PREFILL_PARITY_TILE backend=cpu prompt_tokens=8 greedy_tokens=16 max_abs=0.000e0 atol=1.0e-5 rtol=1.0e-5 stop=TokenLimit
    PREFILL_PARITY_TILE backend=cpu prompt_tokens=9 greedy_tokens=16 max_abs=0.000e0 atol=1.0e-5 rtol=1.0e-5 stop=TokenLimit
    PREFILL_PARITY_TILE backend=cpu prompt_tokens=10 greedy_tokens=16 max_abs=0.000e0 atol=1.0e-5 rtol=1.0e-5 stop=TokenLimit
    PREFILL_PARITY_TILE backend=cpu prompt_tokens=512 greedy_tokens=6 max_abs=0.000e0 atol=1.0e-5 rtol=1.0e-5 stop=Eos
    PREFILL_PARITY_TILE backend=cpu prompt_tokens=513 greedy_tokens=5 max_abs=0.000e0 atol=1.0e-5 rtol=1.0e-5 stop=Eos
    PREFILL_PARITY_TILE backend=cpu prompt_tokens=514 greedy_tokens=4 max_abs=0.000e0 atol=1.0e-5 rtol=1.0e-5 stop=Eos

Every row prints `max_abs=0.000e0`: the harness rounds this field to three
decimals, so the print bounds the difference below 5e-4 and is not by itself
an exact-equality proof. Greedy streams and stop
reasons are identical in every row; the runs stop at EOS and never require
every generated token to be EOS. The matrix is complete at
6bbbc2069692524be5ea3b1d35224c8547cb56ef: all fourteen rows above.

Exactness [measured, at c0c88094a10b4f38c577908ebaf624531c52ac41]: the same
matrix test also compares each length's cross-path logits at zero tolerance, on
the device cell and on the CPU oracle in the same run, and reports

    PREFILL_PARITY_EXACT backend=cuda inexact_lengths=[]

for the device arm and

    PREFILL_PARITY_EXACT backend=cpu inexact_lengths=[]

for the CPU arm, so the reference and batched logits are exactly equal at every
matrix length on both arms. The device row is retained twice at this revision
(the device-matrix transcript, which lost its header, and the HEAD both-arms
transcript, which carries it); the CPU row is retained only in the both-arms
transcript. These rows are the exact-equality proof; the rounded `max_abs` prints
above are consistent with them but do not prove them.

Fresh and reused sessions on the same path in both orders — TK-0126's first
control — `session_reuse_and_order_leave_each_path_unchanged` on the CPU
oracle backend at the 28-token pinned prompt [measured]:

    PREFILL_REUSE outcome=pass runs_per_path=4

The test design — two independent preparations of the artifact, and on each
one four sessions sharing the single prepared handle (both paths, both run
orders), every run of one path asserted exactly equal to the others — is
[inspected: test code]. What it establishes is that preparation order,
session creation order and OS page-cache warmth do not change either path;
the residency cache is deliberately inert in these runs, so this is not a
device-cache reuse claim.

## Predeclared tolerance

`ATOL = 1e-5`, `RTOL = 1e-5` (absolute + relative, via `check_parity`), declared
in `tests/prefill_batched_parity.rs` before any run, plus the hard requirements
that the greedy token stream, the stop reason and EOS are identical and every
logit finite. A larger disagreement is a defect, not rounding.

## Test inventory (delivered)

- `tests/prefill_batched_parity.rs`
  - `batched_prefill_matches_the_token_at_a_time_reference` — 28-token pinned
    prompt, max_context 1024: prefill logits within the declared tolerance,
    identical layer position counts, identical greedy stream/stop/EOS over up to
    16 decoded tokens.
  - `batched_prefill_crosses_the_chunk_boundary` — a 700-token cycled prompt
    (more than PREFILL_CHUNK = 512, so the batched path evaluates two chunks):
    the same tolerance, finite logits and an identical greedy prefix against the
    token-at-a-time reference, closing the boundary the short case never reaches.
  - `batched_prefill_refuses_the_same_guards_as_the_reference` — empty prompt,
    over-context prompt and out-of-vocabulary token are refused identically by
    both paths.
- `tests/prefill_scaling.rs`
  - `prefill_first_token_scaling` — first-token seconds at 512, 1024 and 2048
    prompt tokens through both paths, one machine-readable `PREFILL` row per
    (path, length); residency cache sized by `RangeCache::from_env()` as the
    served path does.

The tests are `#[ignore]` and gated on `RUSTILIO_Q35_MODEL`; without the
artifact they fail loudly rather than pass. The parity and control tests are
run and recorded above (2026-12-30); `prefill_first_token_scaling` remains the
4.1 profiling baseline and is NOT_RUN.

## Lead-run commands (exact)

The commands below are the ones as run (historical: they carry the feature
name `qwen36-tokenizer` that existed at the revisions above). At HEAD the
feature is `qwen-tokenizer`; the rerun form is the same command with
`--features "gguf qwen-tokenizer"` (or `"cuda gguf qwen-tokenizer"`).

Parity (CPU oracle backend, pinned artifact):

    RUSTILIO_Q35_MODEL=/path/to/pinned-qwen35-2b-q6_k.gguf \
      cargo test --features "gguf qwen36-tokenizer" --test prefill_batched_parity -- --ignored --nocapture

Scaling harness (CPU oracle backend):

    RUSTILIO_Q35_MODEL=/path/to/pinned-qwen35-2b-q6_k.gguf RUSTILIO_PREFILL_SCALING=1 \
      cargo test --features "gguf qwen36-tokenizer" --test prefill_scaling -- --ignored --nocapture

Scaling harness against the device backend (add the `cuda` feature and select it):

    RUSTILIO_Q35_MODEL=/path/to/pinned-qwen35-2b-q6_k.gguf RUSTILIO_PREFILL_SCALING=1 \
    RUSTILIO_Q35_BACKEND=cuda \
      cargo test --features "cuda gguf qwen36-tokenizer" --test prefill_scaling -- --ignored --nocapture

Note: the reference path at 2048 tokens is expected to be slow when the streaming
defect is present; run the harness on a schedule the host can carry. The batched
rows are the after-scaling; the reference rows are the before-scaling.

## Open gaps

- TK-0124 profiling baseline (per-token CPU/GPU split, weight traffic, launch counts,
  first-token latency at 0.5k/1k/2k): NOT_RUN — needs a compiled build and device
  run; the lead owns it.
- TK-0126 parity: RUN and measured PASS (2026-12-30) at the rows recorded above —
  max_abs=0.000e0 at 28 and 700 prompt tokens and at all fourteen tile/tail
  matrix lengths (the matrix is complete), with the fresh/reused both-orders
  control passing independently at two builds.
- TK-0127 serve-qwen35 wiring: the runtime now routes `ModelSession::prefill` through
  `prefill_batched`, so a served request uses the batched path after the next
  build; the before/after served measurement is NOT_RUN — the lead owns it, and no
  throughput claim is made.
- TK-0128 evidence rows and open gaps: this record; closure-row cells updated where
  honest (State stays NOT_RUN until the lead's runs exist).
- Requirement identity: the marker was first registered as `-15`, collided with
  the pre-existing `-14` it had been renumbered from, and is now the free id
  `product-accelerator-18` on the re-claimed branch. The `// spec:
  product-accelerator-18` markers on `tests/prefill_batched_parity.rs`,
  `tests/prefill_scaling.rs`, `src/packed_generate.rs` and `src/qwen35_head.rs`
  and this record's
  references all carry `-18`. The `-14` in `specs/device-qualification/spec.md`
  is that separate requirement's own home and is not this slice's to touch.
- The `openspec/slices/requirement-tasks.jsonl` row for PT-0026 pins
  `spec_sha256` `7b3da41b5dca8cdfa8640b8439b4c946cbff2604383225dbd7894aac1e75bec6`.
  That pin is the intended historical binding of the requirement text at
  registration time, not a hash of this head; it is deliberately not
  regenerated by this slice.
- TK-0126 state-level comparison (quantized codes, scales, projection outputs,
  recurrent and KV state at the first differing block): NOT_RUN — it was not
  needed to attribute this window's cause, because the same-path control and a
  one-chunk diagnostic identified it, so it is recorded NOT_RUN here rather
  than silently skipped. The tile and tail lengths TK-0126 also names did run
  in the matrix above; this row is the state walk only.
- TK-0125 operator-level counts (launches, synchronizations, scratch
  allocations, packed bytes read and transfers, per operator): NOT_RUN — they
  belong with the TK-0124 profiling baseline, which the lead owns.
- Raw-sample retention (TK-0128): the failing same-path run at
  46ba189f01f4c6b78dfb97083d98019da6e9090a retains its transcript but lost its
  command/revision header — a retention gap recorded here rather than hidden;
  the verbatim transcript and the reconstructed command are in the root-cause
  section above. The seven sanitized transcripts behind these rows are committed
  at `0667117941f104c90ea13381ac2c367cf5859834` under `docs/qa/automated-runs/2026-12-30-pt0026-prefill-parity/`,
  with the manifest that tabulates all seven and the two scripts that reproduce
  the redaction and the quote check. Three of the seven carry a measured
  full-40-hex revision header; the other four lost it in the run, in the three
  header-gap classes the manifest records, and the failing transcript named above
  is one of them. The device rows at 28 and 700 prompt tokens are backed by a
  later session stdout that the pack predates and that is not among the seven.
