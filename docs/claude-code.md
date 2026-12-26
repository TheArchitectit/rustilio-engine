# Verify a change with Claude Code

This is the maintainer's pass over a change before handoff. The default path
uses Linux x86-64; the current toolchain is Rust `1.101.0` (latest stable; the
full engine gate set is measured green on it — `qa/2026-12-26-stable-1101-matrix.md`
— and the earlier `1.100.1` runs remain recorded), which is not an
enforced minimum. No GPU, CUDA libraries or downloaded weights are needed.
Dependencies are fetched on the first build; after that the path needs no
network. Device and pinned-model steps are not part of this pass.

## Default check, no hardware

Use a clean checkout of the commit under review, with full Git history, tags
and Python 3.11+. For a pending tag, follow the [candidate procedure](RELEASING.md).
From the repository root:

```sh
bash scripts/check-local.sh
```

That script runs the release gate, formatting, both test suites, Clippy with
warnings denied, an optimized all-feature build, and the three CPU fixtures. It
is broader than the CPU fixtures but runs no device command. If you need the
pieces apart:

```sh
cargo test --locked
cargo run --locked -- run cpu bigram
cargo run --locked -- run cpu residual
cargo run --locked -- run cpu contextual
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

A green local gate is a statement about this commit on this toolchain. It is not
hardware acceptance and not a support claim. Run the gate at the head you hand
off: a pass from an earlier commit is stale. Label every nontrivial claim in the
change as inspected, measured, inferred or unverified, with the command or path
that produced it.

## Device and model evidence

Device acceptance is a separate sprint decision, run only on an approved host;
it is not part of this pass. The device-parity record from 2026-12-24 in
[`qa/`](qa/) states what was measured, but it was produced on a bare-metal host
outside the device envelope: it is labelled out-of-envelope history, supports no
acceptance claim, and is not device acceptance. No in-envelope device run exists.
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

A red gate is a result to record, not a reason to weaken, retry or skip a check.
Keep hostnames, usernames, serials and private paths out of diffs, logs and
evidence, and keep third-party weights out of the repository.
