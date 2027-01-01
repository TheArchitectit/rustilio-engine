# Verify a change with Claude Code

This is the maintainer's pass over a change before handoff. The default path
uses Linux x86-64; the recorded runs used Rust `1.100.1`, which is not a pin or
an enforced minimum — every rebuild takes the current official stable Rust and
latest canonical nvdriver identities through the wrapper. No GPU, CUDA
libraries or downloaded weights are needed. Dependencies are fetched on the
first build; after that the path needs no network. Device and pinned-model
steps are not part of this pass. The CPU path is the test phase only; product
inference is GPU-only on open GGUF.

## Default check, no hardware

Use a clean checkout of the commit under review, with full Git history, tags
and Python 3.11+, plus the [per-session clone, writable toolchain and
`NVDRIVER_SOURCE` setup](../CONTRIBUTING.md#before-every-rebuild). For a pending
tag, follow the [candidate procedure](RELEASING.md). From the repository root:

```sh
python3 -B scripts/rebuild.py -- bash scripts/check-local.sh
```

That script runs the release gate, formatting, both test suites, Clippy with
warnings denied, an optimized all-feature build, and the three CPU fixtures;
it wraps that cargo sequence itself, so the wrapper is invoked once around the
script. It is broader than the CPU fixtures but runs no device command. If you
need the pieces apart, wrap each run:

```sh
python3 -B scripts/rebuild.py -- cargo test --locked
python3 -B scripts/rebuild.py -- cargo run --locked -- run cpu bigram
python3 -B scripts/rebuild.py -- cargo run --locked -- run cpu residual
python3 -B scripts/rebuild.py -- cargo run --locked -- run cpu contextual
```

`--locked` uses the committed `Cargo.lock`. The fixtures should print
`tokens=[1, 2]`, `tokens=[2, 1]` and `tokens=[1]`, all with `stop=Eos`; these
are fixture integers, not text. Nothing here pulls a model or touches a device.

When a change touches the proposed sprint plan, also run the offline structural
validators:

```sh
python3 -B scripts/check-product-plan.py
python3 -B tests/test_product_plan.py
```

## What each result means

A green local gate is a statement about this commit on the identities the
wrapper recorded at run start and re-verified after the command. It is not
hardware acceptance and not a support claim. Run the gate at the head you hand
off: a pass from an earlier commit is stale. The nvdriver check names the source
tree only; the source, an installed module and the running module are distinct.
Label every nontrivial claim in the change as inspected, measured, inferred or
unverified, with the command or path that produced it. CI is wired but
unproven; a green workflow is not evidence until its report lines exist.

## Device and model evidence

Device acceptance is a separate sprint decision, run only on an approved host;
it is not part of this pass. The device-parity record from 2026-12-24 in
[`qa/`](qa/) states what was measured, but it was produced on a bare-metal host
outside the device envelope: it is labelled out-of-envelope history, supports no
acceptance claim, and is not device acceptance. In-envelope device rows now exist: the MiniCPM5 device lane (LQ-026/LQ-027) and a real served request ran on the approved cell under the GPU-host policy on 2027-01-01 (the record is in the minicpm5-packed-moe evidence); P5 qualification windows remain their own approval.
[`ops/ci/nvdriver-lane/README.md`](../ops/ci/nvdriver-lane/README.md) explains
why the alternate-driver workflow stays inactive.

The SmolLM2, Qwen3.6 and native Inkling paths are feature-gated and need
separately acquired pinned artifacts. Their environment variables point at
directories you already have; they are not a download step. Follow
[`smollm2.md`](smollm2.md), [`qwen36-gguf.md`](qwen36-gguf.md) and
[`inkling2-native-index.md`](inkling2-native-index.md) for the exact gates. Keep
that evidence distinct from fixture coverage and from product parity.

## Where the rules live

Contribution mechanics and the review expectations are in
[`CONTRIBUTING.md`](../CONTRIBUTING.md). The sprint lifecycle, writer/auditor
split and definition of done are in [`openspec/SPRINTS.md`](../openspec/SPRINTS.md);
[`docs/README.md`](README.md) maps the rest.

The project uses three external methods: the
[Agent Guardrails Template](https://github.com/TheArchitectit/agent-guardrails-template)
for safety practices, the
[AIGGP Agentic Framework](https://github.com/TheArchitectit/AIGGP-Agentic-Framework)
for DevGate tooling, and [OpenSpec](https://github.com/Fission-AI/OpenSpec) as
the spec-first method. In this tree the gate inputs are tracked:
`.guardrails/scope.json`, `openspec/gate-config.json` and
`.guardrails/spec-dispositions.json`. `.devgate/` is an untracked local tool
checkout; it is not a required input. A missing tool makes its gate `NOT_RUN`
with a named blocker. It never turns into a pass or a waiver, and it does not
replace the OpenSpec CLI or the Rust gates above.

The slice protocol itself now lives upstream: the RUSTILIO evolution (the
non-branch claim ref, PT-only derived slice state, generated work branch
names, and compare-and-delete landing and retirement) was amended into
AIGGP's `add-collaborative-slices` change and released as v1.11.0/v1.11.1;
the local `.devgate/` clone tracks AIGGP `main` at
`6616fd9045cf7603915d11befe3c22e72a1ee14b` — framework `VERSION` 1.11.2 plus
unreleased changes. The protocol copies here carry framework-side requirement
pragmas only, except the branch-retirement scripts (`retire-work.sh`,
`finish-work.sh`, `check-work-branches.py`) and the slice board's route column,
which are byte-identical to the framework copies at
`0dc093d4565f02f584d2a5a3b114cf9775c82026`, three upstream commits behind the
tip [record](qa/2026-12-31-aiggp-pin-bump.md).

A red gate is a result to record, not a reason to weaken, retry or skip a check.
Keep hostnames, usernames, serials and private paths out of diffs, logs and
evidence, and keep third-party weights out of the repository.
