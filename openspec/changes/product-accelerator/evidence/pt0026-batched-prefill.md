# PT-0026 — Batched prefill for the served dense graph

Requirement: `product-accelerator:product-accelerator-18` (home: `specs/accelerated-inference/spec.md`).
Partition PT-0026, slice SL-0025, tasks TK-0124..TK-0128 (tasks.md P5.2b batched-prefill rows).

Status note: this record delivers the harness, the batched implementation and the
parity scaffolding. The profiling baseline (4.1) and the served before/after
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
  first token in 700 s while a 17-token prompt answered in ~1 s.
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

Historical candidate (5a7387b, separate development line): the recorded device
comparison failed even at one prompt token. Both paths then bypass the prefix
batch and score the same final token. The cause is unresolved; synthetic kernel
checks cannot exclude a kernel or state defect. The candidate's relaxed kernel
threshold is not accepted here. Its timing is diagnostic only, not a served
latency result. See the PT-0026 sprint for the required controls.

Parity is not asserted here: it is unverified until the lead compiles and runs
`tests/prefill_batched_parity.rs` on the pinned artifact.

## Predeclared tolerance

`ATOL = 1e-5`, `RTOL = 1e-5` (absolute + relative, via `check_parity`), declared
in `tests/prefill_batched_parity.rs` before any run, plus the hard requirements
that the greedy token stream, the stop reason and EOS are identical and every
logit finite. A larger disagreement is a defect, not rounding.

## Tests (delivered, not yet run here)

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

Both are `#[ignore]` and gated on `RUSTILIO_Q35_MODEL`; without the artifact they
fail loudly rather than pass.

## Lead-run commands (exact)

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

- 4.1 profiling baseline (per-token CPU/GPU split, weight traffic, launch counts,
  first-token latency at 0.5k/1k/2k): NOT_RUN — needs a compiled build and device
  run; the lead owns it.
- 4.3 parity: test written and tolerance declared; NOT_RUN until the lead runs it.
- 4.4 serve-qwen35 wiring: the runtime now routes `ModelSession::prefill` through
  `prefill_batched`, so a served request uses the batched path after the next
  build; the before/after served measurement is NOT_RUN — the lead owns it, and no
  throughput claim is made.
- 4.5 evidence rows and open gaps: this record; closure-row cells updated where
  honest (State stays NOT_RUN until the lead's runs exist).
- Requirement identity: the marker was first registered as `-15`, collided with
  the pre-existing `-14` it had been renumbered from, and is now the free id
  `product-accelerator-18` on the re-claimed branch. The `// spec:
  product-accelerator-18` markers on `tests/prefill_batched_parity.rs`,
  `tests/prefill_scaling.rs` and `src/packed_generate.rs` and this record's
  references all carry `-18`. The `-14` in `specs/device-qualification/spec.md`
  is that separate requirement's own home and is not this slice's to touch.
- The `openspec/slices/requirement-tasks.jsonl` row for PT-0026 pins
  `spec_sha256` `7b3da41b5dca8cdfa8640b8439b4c946cbff2604383225dbd7894aac1e75bec6`.
  That pin is the intended historical binding of the requirement text at
  registration time, not a hash of this head; it is deliberately not
  regenerated by this slice.
