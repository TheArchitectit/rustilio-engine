# Alpha priorities

Alpha starts from the merge commit `461c9ca`. Its parents are the native main
line `f077294` and the research line `1425ee1`; `f077294` is not the merged
head. This page is a starting guide, not a release notice and not a scope
expansion. It approves no sprint, task or decision.

Product inference is GPU-only on open GGUF weights, with RAM and SSD as staging
tiers inside a run. Every CPU result on this page is test-phase evidence
(fixtures, prototypes or the independent oracle), not a product backend,
serving mode or fallback.

## Where the work starts

The first milestone is to define and review the P0 evidence in the proposed
[`local-inference-2026`](../openspec/changes/local-inference-2026/sprint-plan.md)
plan: the `baseline-ledger` and `gate-integrity` briefs. Their job is to pin the
target, oracle, artifact identity and gate before anyone collects a result, and
to review the gate tri-state and safety envelope.

The deliverable is a reviewed evidence definition: what is pinned, what counts
as PASS, FAIL or NOT_RUN, who owns an undecided row, and where the raw artifact
lives. A document is not a completion claim. Starting alpha does not ratify
P0–P6; `local-inference-2026` remains a proposal and is not in the active queue.
An undecided gate keeps its conservative default. The writer, auditor and lead
roles are in [`SPRINTS.md`](../openspec/SPRINTS.md).

## What the accepted baseline proves

At `461c9ca` the accepted native evidence is a set of controlled scalar CPU
cases on the pinned SQ10 Inkling carrier, checked against tagged C++
references and indexed in [`inkling2-native-index.md`](inkling2-native-index.md).
Two short samples keep it concrete: the raw prompt `!` yields IDs
`[31274, 151056]`, which decode to `pip install`, and input IDs `[0, 10]` yield
`[16]`. These scalar samples are not generation. The separate SmolLM2 and
Qwen3.6 paths did controlled short generation on pinned CPU ranges at
`461c9ca`; neither loads a full pack.

The other evidence is bounded in similar ways:

- **CPU fixtures.** Three integer models that exercise the pipeline, skip-add
  and prefix sensitivity. Deterministic tokens and stops.
- **SmolLM2 135M.** Raw CPU bring-up checked token-by-token against an
  independent FP32 oracle. Bring-up only, not a product target.
- **Qwen3.6.** Raw greedy continuation, chat template and a live answer-only
  loopback stream on pinned CPU ranges, plus official Python and JS SDK
  fixtures. A loopback client proof, not a deployment or parity claim.

## What is missing

- **The full SQ10 pack.** Tests assert the `10,471,526,400`-byte extent and
  compare separately acquired metadata and exact ranges, but the whole file was
  not read or hashed end to end, and no generation has been run on this pack.
  Full-model loading, long-context and full-pack generation remain unverified.
- **Qwen3.6 at scale.** Full-file install, sustained chat, reasoning and tool
  dialects, cancellation during compute and real EOS handling are open.
- **Native device parity.** No native Inkling model run exists on any device.
  The alternate kernel-driver track has no in-envelope hardware run and its
  workflow is inert (below). A 2026-12-24 fixture-parity record in [`qa/`](qa/)
  documents a real Ada device run, but it was produced on a bare-metal host
  outside the project's device envelope: it is labelled out-of-envelope history,
  covers the fixture kernels only, and supports no acceptance or qualification
  claim.
  Requirement id: ev-env-03 (registered 2026-12-27).
- **The engine's own roadmap.** Vulkan, automatic tiering, read-ahead, offload
  and multi-device splitting are planned. None is shipped.

Keep these separate from accepted work. One internal pre-alpha slice is not
accepted; do not cite it, build on it, or present it as evidence. The Qwen3.6
and SmolLM2 limits do not transfer to the native pack. The
[pinned Strata parity inventory](parity/strata-v0.2.38.md) remains the
product-scope ledger, and full parity is open.

## Carrying forward the PR work

Two pinned PR snapshots from 2026-12-25 hold reusable work that was reviewed,
not built or merged. [The PR recovery map](review-2026/pr-recovery.md) records
what each measured and where the value lands: verifier semantics, negative
controls and the bank ceiling in
[`recover-cpu-verification`](../openspec/changes/recover-cpu-verification/proposal.md);
packed-dense FFN replay and the dense shard surfaces in
[`recover-packed-dense`](../openspec/changes/recover-packed-dense/proposal.md).
Cite the snapshots by SHA from those proposals rather than copying code, and
state which measurements a future change actually re-ran.

## Run the default checks

The default path is Linux x86-64. The recorded runs used Rust `1.100.1`; it is
not a pin or an enforced minimum — every rebuild takes the live identities
through the wrapper. No GPU or downloaded model is needed, and `--locked` uses
the committed `Cargo.lock`. From the repository root, after the
[per-session setup](../CONTRIBUTING.md#before-every-rebuild):

```sh
python3 -B scripts/rebuild.py -- cargo test --locked
python3 -B scripts/rebuild.py -- cargo run --locked -- run cpu bigram
python3 -B scripts/rebuild.py -- cargo run --locked -- run cpu residual
python3 -B scripts/rebuild.py -- cargo run --locked -- run cpu contextual
```

Expected fixture tokens: `bigram` -> `[1, 2]`, `residual` -> `[2, 1]`,
`contextual` -> `[1]` from BOS. The full local gate and the opt-in model paths
are described in [`claude-code.md`](claude-code.md); device acceptance is a
separate sprint decision. Dependencies are fetched on the first build, after
which the default path needs no network.

## Boundaries that do not bend

- Label every nontrivial claim inspected, measured, inferred or unverified,
  with the command or path. A green gate at an earlier commit is stale.
- Fail closed. An explicit CUDA request never falls back to CPU. Never weaken,
  retry or skip a gate to get green.
- Respect the privacy and no-download rules in
  [`CONTRIBUTING.md`](../CONTRIBUTING.md): no hostnames, usernames, serials or
  private paths in docs or evidence, and no third-party weights in the tree.
- Keep the engine's boundary intact when describing it. Read
  [`architecture.md`](architecture.md) first, and keep roadmap goals distinct
  from shipped behavior.

## CI lane status

The GPU workflow was relocated to
[`ops/ci/nvdriver-lane/cuda-nvdriver.yml.disabled`](../ops/ci/nvdriver-lane/cuda-nvdriver.yml.disabled).
It is an inert template: it cannot be dispatched from this tree, it is not safe
to dispatch, and it is not a product dependency. Do not enable, schedule or
re-enable it as part of alpha work. The prevention gate blocks any matching
workflow under `.github/workflows/` regardless of its trigger; only a relocated
`.yml.disabled` template outside that directory is allowed. Promotion is a
separate reviewed decision owned by the sprint registry; see the lane note in
[`ops/ci/nvdriver-lane/README.md`](../ops/ci/nvdriver-lane/README.md).

CI is wired but unenrolled and unproven: it runs the exact current toolchain
preinstalled in the image (`RUST_VERSION`, rustc `RUST_COMMIT`, Cargo
`CARGO_COMMIT`) and installs nothing.
A green workflow is not evidence until a real run's report lines are recorded.

## Historical harness safety

The `scripts/nvdriver/` entry points in the current tree are inert stubs: each
prints one fixed `NOT_RUN HOLD` line to stderr and exits 3. That was not always
so. The copies carried by the `v0.1.0-alpha.18` tag and its research parent run
real probes — even a dry run can touch the host and the GPU — and at that tag
P0.1b was claimed, not submitted or accepted. Do not check those copies out to
obtain the harnesses and do not dispatch them. Use current `main`, and take a
harness revision only from a reviewed landing.
