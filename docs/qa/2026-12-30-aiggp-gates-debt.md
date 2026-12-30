# AIGGP gates: named debt and owners (2026-12-30)

[inspected] This note records the red AIGGP rows at the PT-0026 window
(work branch `work/2026-12-30-perf-resume`), each with its owning package and
the remedy its gate names. Nothing here is PT-0026's to fix: zero completion-audit
rows name `product-accelerator` requirements. Per the record-ownership rule the
cross-package rows are reported here instead of edited from another partition's
claim.

Measured state of the fleet at the diagnostic run [measured, command
`DEVGATE_ROOT=$PWD/.devgate bash scripts/run-aiggp-gates.sh` at 6bbbc20]:
`totals: 23 OK, 7 FAIL, 2 NOT_RUN` with the unwrapped local toolchain. One of
those seven (`rust-warnings`) is [inferred] a toolchain artifact of that
unwrapped run: the wrapped pinned-toolchain run at 8794ab9 reported
`totals: 24 OK, 6 FAIL, 2 NOT_RUN` without it. The six red rows below
are the standing baseline carried since at least `8794ab9`.

## completion-audit (267 requirements, 511 scenarios)

- `IMPL-MISSING` (1): `qwen36-chat/qwen36-packed-text-chat-02` names
  `src/qwen36_chat.rs`, which was never created. [inspected] The requirement's
  behavior — typed text-only chat for the Qwen3.6 model, rendered through the
  pinned packed template — is implemented by `src/qwen36_generate.rs` with
  `src/chat_template.rs`. Remedy: the owning package rebinds the closure row to
  the real files or records the adapter as absent. Owner: the
  `qwen36-packed-text-chat` package (no open partition names it).
- `TEST-MISSING` (221): requirements that carry scenarios but name no
  verification, mostly `alpha-releases/*` (12 listed) plus 209 more across
  `evidence-envelope`, `gpu-cell-separation`, `request-lifecycle`,
  `driver-offline-preflight`, `device-qualification` and others. Remedy: each
  requirement names its verification (test, gate command or evidence row).
  Owner: each requirement's own package.
- `UNCITED-BINDING` (4) and `SCENARIO-UNBOUND` (6): `aiggp-gate-wiring/gate-wire-06`
  (branch-policy and slice-ledger tests do not name the requirement; two
  scenarios unbound), `minicpm5-packed-moe/minicpm5-packed-moe-01`
  (`tests/minicpm5.rs`, `tests/gguf.rs`; the invalid/truncated-layout scenario
  unbound), `request-lifecycle/product-loopback-03` and `-08`
  (`tests/local_chat_api_admission.rs`, `tests/local_chat_api_exposure.rs`;
  the loopback start and exposure scenarios unbound). Remedy: cite the
  requirement id in the named tests and bind each scenario to one.
- `EVIDENCE-ONLY` (99): implementations recorded as prose/record
  (`docs/GPU-PLAN.md`, `docs/BENCH.md`, `docs/ALPHA.md`, `ops/ci/GATES.md` and
  similar). These are honest record implementations; the gate lists them
  separately and they need no code.

## Other red gates

- `semantic-scan`: tooling error, not a scan result — "cannot load the
  typescript compiler API. The gate evaluated NOTHING." Remedy named by the
  gate itself: `npm install --no-save typescript@5` (v7 dropped the root
  compiler API), or an explicit `DEVGATE_SEMANTIC_REQUIRED=0` decision.
  Owner: repository maintainer (host tooling).
- `secret-scan` (2 findings at the diagnostic; 1 after `fa723f5`):
  `src/packed_decoder.rs` was the same `QWEN35_VOCAB` false positive as the
  `src/qwen35_block.rs` precedent and is now dispositioned. Remaining:
  `openspec/changes/product-loopback/contracts/pack-M-13.json:22` — a pinned
  SHA-256 of tokenizer/template files, not a credential, matching the
  already-dispositioned oracle-script family. Owner: `product-loopback`
  (PT-0004's contract file).
- `charset` (2): doubled-ellipsis substitution artifacts in
  `openspec/changes/product-loopback/evidence/p21b/02-suite.txt`. Owner:
  `product-loopback` (PT-0004's evidence).
- `manifest-join` (1): `test-suite-floor` declares `test_text_contract` and
  `test_transport_contract` but does not wire them. Owner: the test-suite-floor
  manifest's package (`product-loopback` tests).
- `proof-gate` (134 proof failures at the diagnostic): 14 hash-drift, 1
  no-acceptance, 4 not-in-ledger (including
  `accelerated-inference/product-accelerator-18`), 115 unproven. [inspected]
  The gate rebuilds `.guardrails/openspec-proof-ledger.json` with `--build`
  only after the drift is reviewed; a rebuild would re-stamp drifted proofs
  without review, so it is not run from this partition. PT-0026's
  `product-accelerator-18` enters the ledger as unproven with that rebuild,
  which is its honest state until the partition is accepted. Owner: the audit
  role for the drift review; the packages for their proofs.

`topology-hygiene` and `spec-state` are NOT_RUN rows with named reasons, not
failures.

## What this means for the PT-0026 window

The pre-push rule runs both gates and their red rows are results, recorded
here. None is introduced by this window (fleet deltas against the `8794ab9`
baseline are empty except the toolchain artifact), none is retried into green,
and no gate is weakened. PT-0026's own requirement `product-accelerator-18`
has named tests (`tests/prefill_batched_parity.rs`,
`tests/prefill_scaling.rs`) and its evidence is
`openspec/changes/product-accelerator/evidence/pt0026-batched-prefill.md`.
