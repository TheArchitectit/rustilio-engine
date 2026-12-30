# AIGGP gates: named debt and owners (2026-12-30)

[inspected] This note records the red AIGGP rows at the PT-0026 window
(work branch `work/2026-12-30-perf-resume`), each with its owning package and
the remedy its gate names. The completion audit is [measured, command
`python3 -B .devgate/scripts/implementation_audit.py --report`, full form from
the same run with `--json`, revision
c0c88094a10b4f38c577908ebaf624531c52ac41] not clear of this package: it reports
27 finding rows over 18 `product-accelerator` requirements — 18 `TEST-MISSING`
and 9 `EVIDENCE-ONLY` — and one of those rows is PT-0026's own
`product-accelerator-18`, which sits in `TEST-MISSING` because its closure row
names no verification (the Verification cell is prose `NOT_RUN` text, not a
test, gate command or evidence row); that binding is fixed in this same
window. An earlier draft of this note claimed zero completion-audit rows named
`product-accelerator` requirements; the measurement above contradicts it and
the claim is retired. The remaining cross-package rows are reported here
instead of edited from another partition's claim, per the record-ownership
rule.

Measured state of the fleet at the diagnostic run [measured, command
`DEVGATE_ROOT=$PWD/.devgate bash scripts/run-aiggp-gates.sh`, revision
6bbbc2069692524be5ea3b1d35224c8547cb56ef]:
`totals: 23 OK, 7 FAIL, 2 NOT_RUN` with the unwrapped local toolchain. One of
those seven (`rust-warnings`) is green in the wrapped pinned-toolchain run
[measured, command `DEVGATE_ROOT=$PWD/.devgate bash
scripts/run-aiggp-gates.sh`, revision
8794ab9765a98970b70bdcf553b9883649c7778b], which reported `totals: 24 OK,
6 FAIL, 2 NOT_RUN`: the reading is [inferred] a toolchain difference on that
gate's clippy pair, and it covers the clippy pair only — the head adds two
rustdoc diagnostics this window introduces, recorded under "What this means
for the PT-0026 window". The six other red rows are the standing baseline
carried since at least
8794ab9765a98970b70bdcf553b9883649c7778b.

Correction (2026-12-30, independent review): the two rustdoc diagnostics this
window introduced were removed inside the same window by
b1dd4fd9b2588414f21cc95d929aefe3ac51b52b (the tokenizer doc links became
plain backticks), and the tip carries none of them. The toolchain reading for
the clippy pair stands as written.

## completion-audit (267 requirements, 511 scenarios) [measured, command
`python3 -B .devgate/scripts/implementation_audit.py --report`, revision
c0c88094a10b4f38c577908ebaf624531c52ac41]

- `IMPL-MISSING` (1) [measured, command
  `python3 -B .devgate/scripts/implementation_audit.py --report --json`,
  revision c0c88094a10b4f38c577908ebaf624531c52ac41]:
  `qwen36-chat/qwen36-packed-text-chat-02` names
  `src/qwen36_chat.rs`, which was never created. [inspected] The requirement's
  behavior — typed text-only chat for the Qwen3.6 model, rendered through the
  pinned packed template — is implemented by `src/qwen36_generate.rs` with
  `src/chat_template.rs`. Remedy: the owning package rebinds the closure row to
  the real files or records the adapter as absent. Owner: the
  `qwen36-packed-text-chat` package (no open partition names it).
- `TEST-MISSING` (221 at c0c88094a10b4f38c577908ebaf624531c52ac41; 220 after
  this window's closure rebinding) [measured, command
  `python3 -B .devgate/scripts/implementation_audit.py --report --json`,
  revisions c0c88094a10b4f38c577908ebaf624531c52ac41 and the working tree]:
  requirements that carry scenarios but name no verification, mostly
  `alpha-releases/*` (12 listed) plus 209 more across
  `evidence-envelope`, `gpu-cell-separation`, `request-lifecycle`,
  `driver-offline-preflight`, `device-qualification` and others. Remedy: each
  requirement names its verification (test, gate command or evidence row).
  Owner: each requirement's own package.
- `UNCITED-BINDING` (4) and `SCENARIO-UNBOUND` (6) [measured, command
  `python3 -B .devgate/scripts/implementation_audit.py --report --json`,
  revision c0c88094a10b4f38c577908ebaf624531c52ac41]:
  `aiggp-gate-wiring/gate-wire-06`
  (branch-policy and slice-ledger tests do not name the requirement; two
  scenarios unbound), `minicpm5-packed-moe/minicpm5-packed-moe-01`
  (`tests/minicpm5.rs`, `tests/gguf.rs`; the invalid/truncated-layout scenario
  unbound), `request-lifecycle/product-loopback-03` and `-08`
  (`tests/local_chat_api_admission.rs`, `tests/local_chat_api_exposure.rs`;
  the loopback start and exposure scenarios unbound). Remedy: cite the
  requirement id in the named tests and bind each scenario to one.
- `EVIDENCE-ONLY` (99) [measured, command
  `python3 -B .devgate/scripts/implementation_audit.py --report --json`,
  revision c0c88094a10b4f38c577908ebaf624531c52ac41]: implementations
  recorded as prose/record
  (`docs/GPU-PLAN.md`, `docs/BENCH.md`, `docs/ALPHA.md`, `ops/ci/GATES.md` and
  similar). These are honest record implementations; the gate lists them
  separately and they need no code.

## Other red gates

- `semantic-scan`: tooling error, not a scan result — "cannot load the
  typescript compiler API. The gate evaluated NOTHING." Remedy named by the
  gate itself: `npm install --no-save typescript@5` (v7 dropped the root
  compiler API), or an explicit `DEVGATE_SEMANTIC_REQUIRED=0` decision.
  Owner: repository maintainer (host tooling).
- `secret-scan` (2 findings at the diagnostic run, 1 after the fix commit)
  [measured, command `DEVGATE_ROOT=$PWD/.devgate bash
  scripts/run-aiggp-gates.sh`, revisions
  6bbbc2069692524be5ea3b1d35224c8547cb56ef and
  fa723f5a3a3132916b915b3b13ec32dde11ffdd6]:
  `src/packed_decoder.rs` was the same `QWEN35_VOCAB` false positive as the
  `src/qwen35_block.rs` precedent and is now dispositioned. Remaining:
  `openspec/changes/product-loopback/contracts/pack-M-13.json:22` — a pinned
  SHA-256 of tokenizer/template files, not a credential, matching the
  already-dispositioned oracle-script family. Owner: `product-loopback`
  (PT-0004's contract file).
- `charset` (2) [measured, command `DEVGATE_ROOT=$PWD/.devgate bash
  scripts/run-aiggp-gates.sh`, revision
  6bbbc2069692524be5ea3b1d35224c8547cb56ef]: doubled-ellipsis substitution
  artifacts in `openspec/changes/product-loopback/evidence/p21b/02-suite.txt`.
  Owner: `product-loopback` (PT-0004's evidence).
- `manifest-join` (1) [measured, command `DEVGATE_ROOT=$PWD/.devgate bash
  scripts/run-aiggp-gates.sh`, revision
  6bbbc2069692524be5ea3b1d35224c8547cb56ef]: `test-suite-floor` declares
  `test_text_contract` and `test_transport_contract` but does not wire them.
  Owner: the test-suite-floor manifest's package (`product-loopback` tests).
- `proof-gate` (134 proof failures at the diagnostic) [measured, command
  `DEVGATE_ROOT=$PWD/.devgate bash scripts/run-aiggp-gates.sh`, revision
  6bbbc2069692524be5ea3b1d35224c8547cb56ef]: 14 hash-drift, 1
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

## CI fleet (measured 2026-12-30, after the runner repair)

The full AIGGP suite runs on the fleet runner pool (two project-scoped
runners) and completed end to end for the first time after
the runner repair [measured, run 52693843924 at
1d987a3fae60a909931ac8ef756318f5b881c2d3]: `totals: 25 OK, 6 FAIL, 1
NOT_RUN`, with a closed identity bracket (`PASS nvdriver master a91d49e4…
matches expected`, `PASS rebuild verified nvdriver a91d49e4… rust 1.101.0`).
Against the local baseline the deltas are: topology-hygiene now OK in-suite
(the denylist secret is present on CI and the tree's findings are fixed), one
NOT_RUN row retired with it, and one new red — `openspec-validate` — that is
toolchain skew, not content: the fleet's openspec CLI treats the >500-character
requirement warnings as failures (`Totals: 62 passed, 2 failed (64 items)`)
where the local 1.13.0 reports `64 passed, 0 failed` on the same tree. The two
failures are pre-existing long requirement texts in `product-loopback`
(request-lifecycle "Host exposure is explicit, authenticated and bounded") and
`qwen36-local-chat-api` (local-chat-api "Token budget precedence is rejection,
not override"); `change/product-accelerator` validates clean on both. Split
proposals are prepared for those packages' owners; the version skew itself is
an image question for the fleet owner (the CI image ships its own openspec).

Runner repair [measured]: the fleet lane's container writes to a 2.9 T ext4
volume that carried a 5 % root-reserved pool (39,070,310 × 4 KiB ≈ 160 GB)
against 108 GB shown free — to an unprivileged writer the usable space was
negative, and `ld`'s mmap'd test-binary output took SIGBUS (the earlier
`collect2: fatal error: ld terminated with signal 7 [Bus error]`). Reducing
the reservation to 1 % (`tune2fs -m 1`) leaves 227 GB usable and the lane's
write probe passes at 1.5 GB/s; both runners report online and idle.

## Blocking notes for other owners (2026-12-30)

Two splits are prepared for the fleet CLI's stricter requirement-text rule and
routed here because neither requirement belongs to PT-0026 (the
record-ownership rule: no cross-partition landing from this branch).

- `product-loopback:product-loopback-08` ("Host exposure is explicit,
  authenticated and bounded", 998 characters against the 500 limit) — split
  proposal prepared (998 → 482, scenarios carry the moved detail, behavior
  unchanged, validators green on 1.13.0 and the fleet's versions). Owner: the
  PT-0006 partition ("P2.2 Bounded admission", accepted, no live claim) must
  re-claim the requirement and land it through check-in and independent
  review. Blocked on that owner; not landable from PT-0026.
- `qwen36-local-chat-api:qwen36-local-chat-api-02` ("Token budget precedence
  is rejection, not override", 595 characters) — split proposal prepared
  (595 → 302, the dated-correction paragraph becomes a scenario keeping the
  96-token ceiling and its pointer). No partition names this requirement
  (PT-0023 owns `-04`, PT-0025 owns `-05`/`-06`); blocked as a package-level
  note against the live qwen36 partition owner (PT-0025), who must take `-02`
  into scope by claim before landing it.

Until both land, the fleet's openspec-validate stays red on those two rows —
a measured, owned state, not a regression from this window.

## What this means for the PT-0026 window

The pre-push rule runs both gates and their red rows are results, recorded
here. No row is retried into green and no gate is weakened, but the earlier
"none of the rows is introduced by this window" form is retired: it holds for
the gate status set and fails for two row contents, both measured below.

The status set is unchanged [measured, command
`DEVGATE_ROOT=$PWD/.devgate bash scripts/run-aiggp-gates.sh`, revisions
8794ab9765a98970b70bdcf553b9883649c7778b and
c0c88094a10b4f38c577908ebaf624531c52ac41]: 23 OK, 7 FAIL, 2 NOT_RUN at both
revisions, the same seven red gates, secret-scan with 2 findings at the
baseline (`pack-M-13.json:22` and `src/packed_decoder.rs:210`, the second now
dispositioned), charset 2, manifest-join 1 and the same completion-audit
counts. The `rust-warnings` row is red in both of these unwrapped runs and
green only in the wrapped baseline run, a pinned-toolchain difference on its
clippy pair [inferred].

Two row contents moved, and both are this window's:

- `proof-gate` [measured, its `openspec-proof` gate in the same two runs]:
  147/265 proven at both revisions, no-acceptance (1), not-in-ledger (4) and
  unproven (115) unchanged, hash-drift up from 14 to 25 and hard failures from
  134 to 145, and the same 25/145 at the window head
  b064a26614319c8e887bedb8642eb905072a11d3 [measured, same command]. The
  eleven new drift rows are this window's: commit 1639fe5
  renamed `src/qwen36_tokenizer.rs` to `src/qwen_tokenizer.rs` and edited the
  sources those markers bind (`src/local_chat_api.rs`, `src/qwen36_generate.rs`,
  `src/lib.rs`, `src/chat_template.rs`), drifting
  `local-chat-api/qwen36-local-chat-api-01`, `-02` and `-04`,
  `local-chat-stream/qwen36-local-chat-stream-01`,
  `qwen36-chat-generation/qwen36-chat-continuation-01`,
  `qwen36-chat/qwen36-packed-text-chat-02`,
  `qwen36-generation/qwen36-greedy-generation-01`,
  `qwen36-vocab/qwen36-vocabulary-head-01`,
  `request-lifecycle/product-loopback-01`,
  `standard-sdk-interop/qwen36-standard-sdk-interop-01` and
  `text-contract/product-loopback-04`. They clear only through the reviewed
  `--build` the `proof-gate` row above describes; this window does not clear
  them and does not rebuild the ledger.
- `rust-warnings` [measured, the same two runs]: two diagnostics at both
  revisions, both `clippy::needless_range_loop`
  (`src/strata_native_index/gqa.rs:148`, `src/local_chat_api/admission.rs:547`,
  neither file touched by this window), and two more at the head only,
  `rustdoc::private_intra_doc_links` at `src/qwen_tokenizer.rs:7` and `:8` in
  the renamed file this window added. The toolchain reading above covers the
  clippy pair; it does not cover the rustdoc pair, which is this window's.
  Correction (2026-12-30, independent review): the rustdoc pair was fixed in
  the same window (b1dd4fd9b2588414f21cc95d929aefe3ac51b52b) and does not
  exist at the tip; the sentence above records the state at the diagnostic
  runs, which is what it claims to be.

PT-0026's own requirement is not green, and it is recorded that way rather
than argued away. At c0c88094a10b4f38c577908ebaf624531c52ac41 the audit
command named above lists
`product-accelerator-18` in `TEST-MISSING` — "the requirement has scenarios but
names no verification" — because its closure row in
`openspec/changes/product-accelerator/specs/accelerated-inference/spec.md`
carries a prose `NOT_RUN` verification cell. The named tests exist
(`tests/prefill_batched_parity.rs`, `tests/prefill_scaling.rs`) and binding that
cell to them is the fix carried in this same window; until it lands, the row
is the honest state. That rebinding discharges no other row: the audit's
other 17 `TEST-MISSING` and 9 `EVIDENCE-ONLY` rows over the package's
requirements [measured, command
`python3 -B .devgate/scripts/implementation_audit.py --report --json`,
revision c0c88094a10b4f38c577908ebaf624531c52ac41] are their own
requirements' debt. PT-0026's evidence is
`openspec/changes/product-accelerator/evidence/pt0026-batched-prefill.md`.
