## Research and wiring

Prove that the engine can observe the kernel driver identity without changing
its fail-closed backend contract, and wire the research into the existing
OpenSpec, guardrails and CI surfaces.

Exit criterion (run at the head to push):

```sh
wc -w docs/research/alternate-driver-support/0*.md   # each ≥8,000; total ≥40,000
cargo test --locked --test driver --test driver_lane_policy
node .devgate/scripts/guardrails-scan.mjs            # "pattern scan clean"
openspec validate --all --strict                     # all items pass
```

Do not claim GPU execution, nvdriver support, or a provisioned lane. Those stay
in tasks 5 and 6 with an owner decision.
