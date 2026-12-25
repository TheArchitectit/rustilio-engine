# PR recovery map

Read-only review of two pinned PR snapshots in an isolated clone, 2026-12-25. Nothing was built, run, merged or cherry-picked, and no measurement below was re-run. Every number is quoted from the PRs' own documents and marked reported; runtime acceptance is out of scope. The purpose is to keep the reusable work as documentation and as future OpenSpec changes, with the defects and conflicts named plainly.

## Where the lines sit

- `main` at `461c9ca` is the merge that landed the research plan `1425ee1`. PR2 is a separate line and does not contain that research work.
- PR1 (`3614cc4`) and PR2 (`5ae33ac`) are independent lines with common base `fed1fd5`; PR2 is cut from the driver line at `94789b7`, not from main, and neither is merged. These are pinned audit snapshots, not the current tips of either branch. `5ae33ac` is 93 commits ahead of main `461c9ca`. A later audit ref, `1137ad1b236f6eadc1aefa3da663ee3b0799f811` (`refs/audit/pr2-check`), adds only queue logs 18-21 over `5ae33ac`, no source.
- PR1 has 10 commits: a proposal plus evidence, no implementation. PR2's 93 commits carry CPU source for review; nothing in this tree was built or run here.

## PR1 — lossless block-verifier proposal

The pinned snapshot adds a four-file OpenSpec change for multi-token verification, KV snapshot/rollback and zero-weight prompt-lookup drafting on pinned SmolLM2 CPU. The change is [proposal](https://github.com/TheArchitectit/rustilio-engine/blob/3614cc4b973120b9315d75fd5e964e48d39eb78e/openspec/changes/speculative-cpu-verifier/proposal.md), [design](https://github.com/TheArchitectit/rustilio-engine/blob/3614cc4b973120b9315d75fd5e964e48d39eb78e/openspec/changes/speculative-cpu-verifier/design.md), [spec](https://github.com/TheArchitectit/rustilio-engine/blob/3614cc4b973120b9315d75fd5e964e48d39eb78e/openspec/changes/speculative-cpu-verifier/specs/speculative-cpu-verifier/spec.md) and [tasks](https://github.com/TheArchitectit/rustilio-engine/blob/3614cc4b973120b9315d75fd5e964e48d39eb78e/openspec/changes/speculative-cpu-verifier/tasks.md); no source or test implements it.

Rules worth reusing in a later change: emit only verifier-confirmed tokens; handle the bonus token; commit KV only through accepted tokens; cover forced-wrong, all-rejected, EOS-in-draft and cap controls; report `E[N]` and bytes per emitted token separately from wall time; record a flat or negative result instead of tuning it away.

Two pieces of evidence are attached, both reported:

- **CPU benchmark.** One full-process invocation per sample: process start, checkpoint digest, load, prefill, six greedy decodes, detokenization and teardown. There is no phase split, and the page cache is not dropped, so "cold" means first invocation only. Warm n=3 medians are 571.56 ms at 1 thread and 556.27 ms at 4 threads; the thread sets overlap, so this is not a speed-up claim. Data in [bench QA](https://github.com/TheArchitectit/rustilio-engine/blob/3614cc4b973120b9315d75fd5e964e48d39eb78e/docs/qa/2026-12-24-smollm2-cpu-benchmark.md), harness in [bench script](https://github.com/TheArchitectit/rustilio-engine/blob/3614cc4b973120b9315d75fd5e964e48d39eb78e/scripts/bench-smollm2-cpu.sh), summary in [benchmark doc](https://github.com/TheArchitectit/rustilio-engine/blob/3614cc4b973120b9315d75fd5e964e48d39eb78e/docs/benchmark.md).
- **FFN bank-routing ceiling.** An oracle keeps the top-norm banks of six contiguous 256-neuron banks (1,536 intermediate values) across all 30 layers, over four fixed prompts. Mean residual ratio against FFN output norm is 0.803 at 1 of 6 banks, 0.667 at 2 of 6 and 0.545 at 3 of 6, with max 1.018 / 0.901 / 0.738 and kappa 0.371 / 0.305 / 0.248. This is a kill-side result for this model shape, not a universal optimum: the target 27B/30B FFNs need their own ceiling run, and the six-bank grid is coarse. See [bank QA](https://github.com/TheArchitectit/rustilio-engine/blob/3614cc4b973120b9315d75fd5e964e48d39eb78e/docs/qa/2026-12-24-smollm2-bank-ceiling.md), [bank PoC](https://github.com/TheArchitectit/rustilio-engine/blob/3614cc4b973120b9315d75fd5e964e48d39eb78e/scripts/poc-ffn-bank-ceiling.py), [levers](https://github.com/TheArchitectit/rustilio-engine/blob/3614cc4b973120b9315d75fd5e964e48d39eb78e/docs/research/dense-ffn-efficiency-levers.md) and [splitting](https://github.com/TheArchitectit/rustilio-engine/blob/3614cc4b973120b9315d75fd5e964e48d39eb78e/docs/research/dense-ffn-splitting.md).

## PR2 — CPU implementation tree

The tree implements the verifier seam independently and adds the packed-dense replay surfaces. Code is pinned at `5ae33ac`; the later `refs/audit/pr2-check` snapshot `1137ad1` changes only queue logs 18-21.

### Speculative verifier (item 17)

[src/smollm2/speculative.rs](https://github.com/TheArchitectit/rustilio-engine/blob/5ae33acae0270b97c8da6d4e6f441541a709b685/src/smollm2/speculative.rs) and [tests/smollm2_speculative.rs](https://github.com/TheArchitectit/rustilio-engine/blob/5ae33acae0270b97c8da6d4e6f441541a709b685/tests/smollm2_speculative.rs) add block verify, KV rollback and prompt lookup behind the pinned checkpoint. Reported on real weights: scripted plan 5/5 accepted; wrong drafts 8 drafted, 0 accepted, 3 rollbacks; counted repetition 3/3; both oracle prompts drafted nothing; ids, text and stop equal plain greedy. Two parity hazards were fixed there: the draft cap could overrun context by one, and a draft-confirmed EOS was emitted before the stop check. A remaining bonus-target ordering fault is recorded under Defects. Details in the [item-17 log](https://github.com/TheArchitectit/rustilio-engine/blob/5ae33acae0270b97c8da6d4e6f441541a709b685/docs/qa/automated-runs/2026-12-24-item-17.md).

### Bank quantization ceiling (item 22)

[src/bank_ceiling.rs](https://github.com/TheArchitectit/rustilio-engine/blob/5ae33acae0270b97c8da6d4e6f441541a709b685/src/bank_ceiling.rs) and [tests/bank_ceiling.rs](https://github.com/TheArchitectit/rustilio-engine/blob/5ae33acae0270b97c8da6d4e6f441541a709b685/tests/bank_ceiling.rs) measure a symmetric absmax probe, not a codec: per 256-value bank, at widths {2, 3, 4, 5, 6, 8}, against the residual row the FFN output is added to. Reported max ratio over 30 layers: 0.2601 at 8 bits and 8.8027 at 2 bits. The default 0.02 budget is unmet; 0.3 is met at 8 bits. The first layer sets the model budget because layer 0's exact ratio is 15.81 while its 8-bit ratio is 0.2601. Ratios are not monotone in width, so every candidate is kept. See the [item-22 log](https://github.com/TheArchitectit/rustilio-engine/blob/5ae33acae0270b97c8da6d4e6f441541a709b685/docs/qa/automated-runs/2026-12-24-item-22.md).

### Exact-ID batching (item 18)

[src/smollm2/batch.rs](https://github.com/TheArchitectit/rustilio-engine/blob/5ae33acae0270b97c8da6d4e6f441541a709b685/src/smollm2/batch.rs) and [tests/smollm2_batching.rs](https://github.com/TheArchitectit/rustilio-engine/blob/5ae33acae0270b97c8da6d4e6f441541a709b685/tests/smollm2_batching.rs) carry independent requests through one forward pass. Reported: B=16 gives exact ids in 6 forwards per row, with padding cost reported separately (144 padding positions at B=16). Rows are left-padded, rotary positions count real tokens only, and padded columns are masked. See [batching QA](https://github.com/TheArchitectit/rustilio-engine/blob/5ae33acae0270b97c8da6d4e6f441541a709b685/docs/qa/2026-12-24-smollm2-batching.md).

### Packed-dense replay surfaces

The reusable CPU pieces from items 15-37, each pinned at `5ae33ac`:

| Surface | Code | Tests |
| --- | --- | --- |
| GGML codec decoders | [quant_codecs.rs](https://github.com/TheArchitectit/rustilio-engine/blob/5ae33acae0270b97c8da6d4e6f441541a709b685/src/quant_codecs.rs) | [quant_codecs.rs](https://github.com/TheArchitectit/rustilio-engine/blob/5ae33acae0270b97c8da6d4e6f441541a709b685/tests/quant_codecs.rs), plus q4_k, iq2_xs, q2_0, iq1_s and iq1_m decoder tests |
| Dense FFN row shard | [ffn_shard.rs](https://github.com/TheArchitectit/rustilio-engine/blob/5ae33acae0270b97c8da6d4e6f441541a709b685/src/ffn_shard.rs) | [ffn_row_shard.rs](https://github.com/TheArchitectit/rustilio-engine/blob/5ae33acae0270b97c8da6d4e6f441541a709b685/tests/ffn_row_shard.rs) |
| Closed shard manifest | [shard_manifest.rs](https://github.com/TheArchitectit/rustilio-engine/blob/5ae33acae0270b97c8da6d4e6f441541a709b685/src/shard_manifest.rs) | [shard_manifest.rs](https://github.com/TheArchitectit/rustilio-engine/blob/5ae33acae0270b97c8da6d4e6f441541a709b685/tests/shard_manifest.rs) |
| Text/head boundary | [dense_text.rs](https://github.com/TheArchitectit/rustilio-engine/blob/5ae33acae0270b97c8da6d4e6f441541a709b685/src/dense_text.rs) | [dense_text.rs](https://github.com/TheArchitectit/rustilio-engine/blob/5ae33acae0270b97c8da6d4e6f441541a709b685/tests/dense_text.rs) |
| Bounded async ring | [async_ring.rs](https://github.com/TheArchitectit/rustilio-engine/blob/5ae33acae0270b97c8da6d4e6f441541a709b685/src/async_ring.rs) | [async_ring.rs](https://github.com/TheArchitectit/rustilio-engine/blob/5ae33acae0270b97c8da6d4e6f441541a709b685/tests/async_ring.rs) |
| Packed dense slice | test harness | [dense_ffn_slice.rs](https://github.com/TheArchitectit/rustilio-engine/blob/5ae33acae0270b97c8da6d4e6f441541a709b685/tests/dense_ffn_slice.rs), [dense_slice support](https://github.com/TheArchitectit/rustilio-engine/blob/5ae33acae0270b97c8da6d4e6f441541a709b685/tests/support/dense_slice.rs) |

## Conflicts

Both merge simulations below were checked with `git merge-tree` against the exact snapshots named in each heading; neither merge was performed. The tables are the checked results, preserved as measured.

### PR1 vs PR2 (same base `fed1fd5`)

Six paths conflict. Five are add/add: the four workflows and `docs/ci.md`, all created independently on both lines from a base without them. `.gitignore` is the content conflict.

| Path | Kind |
| --- | --- |
| `.github/workflows/ci.yml` | add/add |
| `.github/workflows/guardrails-compliance.yml` | add/add |
| `.github/workflows/secret-validation.yml` | add/add |
| `.github/workflows/specs.yml` | add/add |
| `.gitignore` | content |
| `docs/ci.md` | add/add |

The reconciliation note that measured this is PR2's [ci-driver-reconciliation.md](https://github.com/TheArchitectit/rustilio-engine/blob/5ae33acae0270b97c8da6d4e6f441541a709b685/docs/research/ci-driver-reconciliation.md).

### PR2 vs main (`461c9ca`, merge base `94789b7`, includes the research merge)

Main no longer has a `.github/` tree and keeps the driver workflow under `ops/ci/nvdriver-lane/` as `.disabled`, so the four workflow adds surface as file-location conflicts rather than text conflicts. The rest are content conflicts plus one modify/delete.

| Path | Kind |
| --- | --- |
| `.gitignore` | content |
| four workflows under `.github/workflows/` | file-location; main has no `.github/` and keeps the driver workflow under `ops/ci/nvdriver-lane/` |
| `scripts/qwen36-answer-oracle.py` | content |
| `scripts/qwen36-chat-continuation-oracle.py` | content |
| `src/lib.rs` | content |
| `src/main.rs` | content |
| `src/nvrtc_compat.rs` | modify/delete; main split it into `src/nvrtc_compat/{mod,discovery}.rs` at `83d4cd9`, PR2 extends the flat file at `09725de` |

## Defects to settle before merge

- **L6 selector (PR1).** [check-inkling2-first-repeat.sh](https://github.com/TheArchitectit/rustilio-engine/blob/3614cc4b973120b9315d75fd5e964e48d39eb78e/scripts/check-inkling2-first-repeat.sh) runs `cargo test --test strata_native_index ... first_repeated_native_l6_matches_tagged_conditioned_visit`. That test is a unit test under `--lib` in `src/strata_native_index/first_local_visit.rs`, not in the integration target, so a filter that matches nothing in the selected target exits 0 and prints a pass. PR2's [check-repeat-l6-capture.sh](https://github.com/TheArchitectit/rustilio-engine/blob/5ae33acae0270b97c8da6d4e6f441541a709b685/scripts/check-repeat-l6-capture.sh) runs `cargo test --lib -- --ignored repeat` and requires exactly 11 passed; it asserts the count but does not name the 11 tests.
- **PR1 bench script.** [bench-smollm2-cpu.sh](https://github.com/TheArchitectit/rustilio-engine/blob/3614cc4b973120b9315d75fd5e964e48d39eb78e/scripts/bench-smollm2-cpu.sh) runs under `set -euo pipefail` and uses `"$PYTHON"`, but the variable has no default assignment (only a comment names python3). An invocation without `PYTHON` set aborts as an unbound variable. That is the concrete Python bug in PR1, not the bank PoC's slice arithmetic.
- **Verifier port.** PR1 is proposal plus evidence; PR2 carries source for the same seam, not built or run in this review. Carry PR1's exactness and negative-control gates onto item-17 semantics, or state why the implementation differs.
- **Bonus EOS ordering (PR2).** In [speculative.rs](https://github.com/TheArchitectit/rustilio-engine/blob/5ae33acae0270b97c8da6d4e6f441541a709b685/src/smollm2/speculative.rs), after accepted drafts are appended, `generate_speculative` tests the verifier (bonus) target for EOS before the token cap. When accepted non-EOS drafts fill `max_new` and the bonus argmax is EOS, it returns `Eos`, while `Runtime::generate_prepared` returns `TokenLimit` without inspecting a bonus. The accepted-draft EOS branch has the same precedence fault when the non-EOS prefix already fills the cap. That is a concrete reason not to merge PR2 unchanged: the port must decide token cap, context room, then EOS, and carry the `speculative_token_cap_precedes_bonus_eos` and `speculative_token_cap_precedes_accepted_eos` regressions.
- **Historical Clippy.** The only recorded Clippy run is `51683259435` at `headSha 46a2fa9`, a historical lint-run head on PR2's line, not the branch base and not the pinned snapshot. It failed on `chunks_exact_to_as_chunks` at `src/quant_codecs.rs:135` under CI clippy 0.1.100; a local clippy 0.1.97 cannot reproduce it, so a green local run does not clear the row. Item 26 is the workflow-import item (CI policy), not a CPU item.

## Holds and what is not adopted

- **Automation.** The queue is exhausted: 26 rows ticked, 0 unchecked and 3 on hold (items 16, 38, 39) across 17 consecutive `NOT_RUN` passes at `5ae33ac`, plus passes 18-21, which add only queue logs in `refs/audit/pr2-check` at `1137ad1`. Nothing in the logs shows automation paused or resumed; this is a process record, not a merged feature. The 17th pass is [here](https://github.com/TheArchitectit/rustilio-engine/blob/5ae33acae0270b97c8da6d4e6f441541a709b685/docs/qa/automated-runs/2026-12-25-run-no-selectable-item-17th-pass.md) and the 21st [here](https://github.com/TheArchitectit/rustilio-engine/blob/1137ad1b236f6eadc1aefa3da663ee3b0799f811/docs/qa/automated-runs/2026-12-25-run-no-selectable-item-21st-pass.md).
- **Safety holds vs administrative holds.** Device holds (item 16 and the H-series) need a named host and an owner-confirmed window; automation must not select them. Administrative holds are item 38 (branch divergence needs a content or merge decision) and item 39 (toolchain and Clippy: pin the CI toolchain, declare `rust-version`, or fix the lint). A green local gate re-run clears neither.
- **Not adopted.** The workflows, guardrail allowlists and pattern suppressions are configuration, not accepted policy. PR1 records a `.devgate` submodule pointer; PR2 and main do not track it, it is not checked out in the integration tree, and no workflow is active, so the allowlist and suppression entries are inert. They must not be reported as scan results or as CI evidence. `drift-scan` is not imported and its scanner submodule is not present.

## Where the value lands

| Artifact | Destination |
| --- | --- |
| Verifier semantics, exactness gate, negative controls | [recover-cpu-verification](../../openspec/changes/recover-cpu-verification/proposal.md) |
| FFN splitting, bank negative result, codec blocker, residual caveat | [recover-packed-dense](../../openspec/changes/recover-packed-dense/proposal.md) |
| Item-17 semantics, run-count assertion, quantization metric, benchmark QA | both changes and documentation history |

Cite the two PRs by SHA from those proposals rather than copying them, so a later change can say which design it followed and which measurements it actually re-ran.
