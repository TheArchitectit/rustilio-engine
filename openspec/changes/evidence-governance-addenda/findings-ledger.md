# Findings ledger — 2026-12-25 full-tree review

One row per finding in the review digest. Locations are repo-relative and
sanitized: where the reviewed record is named after a host, a glob stands in its
place so this ledger does not itself carry a hostname (`ev-env-01`). Issue text
is a short restatement, not a replacement for the review record.

Severity is the review's: 7 critical, 61 major, 31 minor. The six
question-type rows carry no disposition other than architect input.

## Disposition vocabulary

- `spec-ev-env` — bound by `specs/evidence-envelope/spec.md`.
- `spec-td` — bound by `specs/test-double-scope/spec.md`.
- `spec-gpu-cell` — bound by `specs/gpu-cell-separation/spec.md`.
- `spec-p5-nv` — bound by `specs/p5-nvdriver-gate/spec.md`.
- `O-REV-n` — answered by that engineering-owner ruling in `design.md`.
- `re-doc-this-wave` — corrected by this package's own text.
- `re-doc-second-wave` — corrected in the Wave 2 documentation sweep in
  `tasks.md`.
- `blocked-architect` — needs an owner, expiry, tolerance, minimum, authority or
  ratification this wave must not invent.

## Ledger

| Finding | Severity | Location | Issue | Disposition | Coverage |
| --- | --- | --- | --- | --- | --- |
| GOV-01 | CRITICAL | docs/ALPHA.md; docs/architecture.md; docs/claude-code.md; docs/qa/2026-12-24-cuda-device-parity-*.md | Root evidence ledger accepts a CUDA device result produced outside the device envelope | spec-ev-env | ev-env-03 |
| GOV-02 | MAJOR | openspec/changes/alternate-driver-support/tasks.md; docs/qa/2026-12-24-nvrtc-generation-selection-*.md | QA record lists a host forced-driver negative that the track's own tasks forbid | spec-ev-env | ev-env-02, ev-env-03 |
| GOV-03 | MAJOR | openspec/SPRINTS.md; openspec/OVERNIGHT-QUEUE.md | Definition of done requires a traceability tool that exists only in the untracked overlay | O-REV | O-REV-2 |
| GOV-04 | MAJOR | openspec/changes/alternate-driver-support/tasks.md; openspec/SPRINTS.md; CLAUDE.md | Sprint marked DONE while its current-head gates are NOT_RUN; DoD has no NOT_RUN rule | O-REV | O-REV-2 |
| GOV-05 | MAJOR | .guardrails/spec-dispositions.json | NOT_RUN dispositions name undecided decisions D-4/D-5 as the owner | blocked-architect | architect input (owner and expiry) |
| GOV-06 | MAJOR | .guardrails/scope.json | Size overrides sit at or below current file size; one is already exceeded | re-doc-second-wave | Wave 2.6 |
| GOV-07 | MAJOR | openspec/OVERNIGHT-QUEUE.md | Tracked governance document hardcodes an absolute private checkout path and CLI path | spec-ev-env | ev-env-01, ev-env-02; Wave 2.1 |
| GOV-08 | MAJOR | openspec/OVERNIGHT-QUEUE.md | Queue asserts gate targets that are false at HEAD (package counts) | re-doc-second-wave | Wave 2.6 |
| GOV-09 | MAJOR | docs/DIGEST-FOLLOWUPS.md | Tracked document carries another programme's backlog and private codenames | spec-ev-env | ev-env-01; Wave 2.6 |
| GOV-10 | MINOR | openspec/sprints/capabilities/alternate-driver-support.md | Capability plan claims drv-lane-01..06 with 3/6 coverage; the spec defines 07 | re-doc-second-wave | Wave 2.3 |
| GOV-11 | MAJOR | openspec/changes/nvrtc-generation-selection/ | Implemented and device-proven change missing from both SPRINTS tables | re-doc-second-wave | Wave 2.4 |
| GOV-12 | MAJOR | CLAUDE.md; CONTRIBUTING.md; docs/GPU-PLAN.md; openspec/changes/alternate-driver-support/ | Governance instructs proving refusals with fakes, colliding with the no-fake rule | spec-td | td-01, td-02, td-04 |
| GOV-13 | QUESTION | CLAUDE.md; CONTRIBUTING.md; docs/GPU-PLAN.md | Mandatory nvdriver-gate wording leaves offline review-only audits unrecordable | blocked-architect | question row; closure not claimed |
| GOV-14 | MINOR | openspec/gate-config.json; openspec/SPRINTS.md; README.md; .guardrails/scope.json | Advisory DevGate config with an empty specs map beside a "no waivers" rule | re-doc-this-wave | design Definition of done; O-REV-2 |
| GOV-15 | MINOR | docs/RELEASING.md; .guardrails/failure-registry.jsonl | Documented failure-registry schema omits `file_glob`, which the row carries | re-doc-second-wave | Wave 2.3 |
| GPU-01 | CRITICAL | docs/GPU-PLAN.md; openspec/changes/alternate-driver-support/design.md; tests/driver.rs | G0 instructs an offline-fakes preflight and a stale pinned fixture, against the no-fake rule | spec-td | td-01, td-02, td-04 |
| GPU-02 | MAJOR | docs/research/alternate-driver-support/04-ci-runner-infra.md | Research doc still designs the lane's Phase 1 as bare-metal with nvidia_rs at boot | re-doc-second-wave | Wave 2.3 |
| GPU-03 | MAJOR | docs/research/alternate-driver-support/03-engine-integration-design.md; 04-ci-runner-infra.md | Four incompatible owner-decision numbering schemes coexist | blocked-architect | architect input (authoritative registry) |
| GPU-04 | MAJOR | docs/GPU-PLAN.md; docs/research/alternate-driver-support/04-ci-runner-infra.md | Two different G0-G7 ladders share labels for unrelated gates | re-doc-second-wave | Wave 2.3 |
| GPU-05 | MAJOR | docs/GPU-PLAN.md; openspec/changes/local-inference-2026/sprint-plan.md | G4 both depends on P4.1 and delivers the design P4.1 implements | blocked-architect | architect input (upstream or downstream) |
| GPU-06 | MAJOR | docs/GPU-PLAN.md; docs/research/alternate-driver-support/README.md | Two reference nvdriver snapshots cited; one is a shallow clone the gate rejects | blocked-architect | architect input (provenance ruling) |
| GPU-07 | MAJOR | docs/GPU-PLAN.md; docs/research/alternate-driver-support/README.md | GPU-PLAN calls nvdriver the lead target; the research index keeps it a research track | re-doc-second-wave | Wave 2.3 |
| GPU-08 | QUESTION | docs/GPU-PLAN.md | Every planned device cell is Pascal; no step evaluates nvdriver on the Ada target | blocked-architect | gpu-cell-01, gpu-cell-02 (D-REV-3 ruling recorded; closure not claimed) |
| GPU-09 | MINOR | openspec/changes/nvrtc-generation-selection/ | Device-proven change has every task box still open | re-doc-second-wave | Wave 2.4 |
| GPU-10 | MINOR | docs/research/alternate-driver-support/README.md | H1 experiment pins a frozen SHA, conflicting with the live-source contract | re-doc-second-wave | Wave 2.3 |
| GPU-11 | MINOR | openspec/changes/alternate-driver-support/traceability.md | Traceability says no device run while a committed device-parity QA record exists | re-doc-second-wave | Wave 2.3 |
| PC-01 | MAJOR | openspec/changes/product-core/proposal.md | Proposal asserts absent contracts that now exist at this head | re-doc-second-wave | Wave 2.3 |
| PC-02 | MAJOR | openspec/changes/product-evidence/specs/baseline-ledger/spec.md; product-core/specs/artifact-lifecycle/spec.md | P0 and P1 define the artifact identity tuple differently (whole-file SHA) | blocked-architect | architect input (D-LI-03 exception) |
| PC-03 | MAJOR | openspec/changes/product-core/sprints/01-artifact-lifecycle.md | P1.1a identity gate conflicts between metadata-only tests and its stop rule | blocked-architect | architect input (D-LI-03 ratification) |
| PC-04 | MAJOR | openspec/changes/product-core/specs/artifact-lifecycle/spec.md; design.md | Shard-join requirement binds no per-shard byte length or digest | blocked-architect | architect input (composite digest scheme) |
| PC-05 | MAJOR | openspec/changes/product-core/sprint-plan.md; product-efficiency/sprint-plan.md | Parent decision D-LI-02 blocks P1.2 and P4.2; neither child plan names it | re-doc-second-wave | Wave 2.3 |
| PC-06 | MAJOR | openspec/changes/product-core/specs/graph-state/spec.md; product-release/specs/expansion-qualification/spec.md | P1.2b and P6.2a each require a second graph under different evidence rules | O-REV | O-REV-1 |
| PE-01 | MAJOR | openspec/changes/product-efficiency/specs/packed-operators/spec.md; recover-packed-dense/ | P4.1 accepts tolerance-matched decode; the recovered replay requires bitwise equality | blocked-architect | architect input (bitwise ratification) |
| PE-02 | MAJOR | openspec/changes/product-efficiency/specs/packed-operators/spec.md | Packed-operator hash validation never states where the expected hash comes from | blocked-architect | architect input (manifest or ingest-only) |
| REC-01 | MAJOR | openspec/changes/recover-cpu-verification/design.md; traceability.md | Recovery packages cite evidence files absent at this head | re-doc-second-wave | Wave 2.3 |
| SRA-01 | MAJOR | openspec/changes/session-resident-activations/tasks.md; sprints/ | All tasks checked while the hardware exit gate is NOT_RUN | blocked-architect | architect input (owner and expiry) |
| PE-03 | MINOR | openspec/changes/product-efficiency/design.md | Design sentence is arithmetically off and confuses envelope with per-model fit | re-doc-second-wave | Wave 2.3 |
| PE-04 | MINOR | openspec/changes/product-efficiency/proposal.md | Proposal asserts tensor-level quant facts instead of mixed labels | re-doc-second-wave | Wave 2.3 |
| PE-05 | MINOR | openspec/changes/product-efficiency/design.md; recover-packed-dense/tasks.md | Operator contract does not reference the recovered concrete replay surfaces | re-doc-second-wave | Wave 2.3 |
| X-01 | QUESTION | openspec/changes/product-efficiency/traceability.md; openspec/SPRINTS.md | Five packages carry no requirement IDs, which the DoD traceability gate requires | blocked-architect | question row; closure not claimed |
| X-02 | QUESTION | openspec/changes/recover-cpu-verification/tasks.md | Recovery task instructs a scripted in-memory session and drafter, a test double | blocked-architect | question row; D-REV-2 sets the double policy, scope closure not claimed |
| P0-01 | CRITICAL | openspec/changes/product-evidence/proposal.md | Baseline documents cited by unpinned relative links that resolve to HEAD | re-doc-second-wave | Wave 2.3 |
| P3.2-01 | CRITICAL | openspec/changes/product-measurement/design.md; proposal.md | Resource contract requires observed capacity; P3 is docs-only | O-REV | O-REV-3 |
| P0-02 | MAJOR | openspec/changes/product-evidence/design.md; proposal.md; docs/review-2026/README.md | Package says 582794f is not a baseline; the review index calls it the baseline | re-doc-second-wave | Wave 2.3 |
| P0-03 | MAJOR | openspec/changes/product-evidence/specs/baseline-ledger/spec.md; design.md | Ledger evidence-label vocabulary is unspecified; three taxonomies are mixed | O-REV | O-REV-4; ev-env-05 |
| P0-04 | MAJOR | openspec/changes/product-evidence/specs/gate-integrity/spec.md; design.md | Gate spec requires owner and expiry on every record; design scopes them to NOT_RUN | re-doc-second-wave | Wave 2.3 |
| P0-05 | MAJOR | openspec/changes/product-evidence/specs/gate-integrity/spec.md; sprints/ | Gate spec requires PASS captured output; P0 gates are documentation reviews | re-doc-second-wave | Wave 2.3 |
| P3.1-01 | MAJOR | openspec/changes/product-measurement/specs/matched-benchmark/spec.md; design.md | Minimum sample count is self-declared with no floor; n=1 can still pass | blocked-architect | architect input (minimum n) |
| P3.1-02 | MAJOR | openspec/changes/product-measurement/specs/matched-benchmark/spec.md; design.md | Cold and warm page states are required but never operationally defined | re-doc-second-wave | Wave 2.3 |
| P3.1-03 | MAJOR | openspec/changes/product-measurement/specs/matched-benchmark/spec.md; design.md | Cell key includes a baseline reference not required to be same-cell reproduced | blocked-architect | architect input (in-house or upstream baseline) |
| P3.1-04 | MAJOR | openspec/changes/product-measurement/specs/matched-benchmark/spec.md | No required stop reason, so a token-cap stop can post as decode throughput | re-doc-second-wave | Wave 2.3 |
| P3.2-02 | MAJOR | openspec/changes/product-measurement/specs/resource-accounting/spec.md | Fail-before-allocation closure compares unpinned demand to a tier budget | blocked-architect | architect input (physical or logical demand) |
| P3-ORDER-01 | MINOR | openspec/changes/product-measurement/sprint-plan.md; sprints/01-matched-benchmark.md | Child plan makes P3.1b depend on P3.2a; the parent plan does not | re-doc-second-wave | Wave 2.3 |
| P3-NAMING-01 | MINOR | openspec/changes/product-evidence/design.md; product-measurement/design.md | Second-graph candidate named inconsistently across authoritative documents | re-doc-second-wave | Wave 2.3 |
| P2-SCOPE-01 | MAJOR | openspec/changes/product-loopback/proposal.md | Proposal says the sub-sprints do not run a model; P2.2 requires live inference | re-doc-second-wave | Wave 2.3 |
| P5-SAFETY-02 | MAJOR | openspec/changes/product-accelerator/specs/device-qualification/spec.md | Safety-approval list omits the hard single-GPU VFIO-only requirement | re-doc-second-wave | Wave 2.3 |
| P5-DECISION-03 | MAJOR | openspec/changes/product-accelerator/sprint-plan.md | Accelerator introduces D-ACC decision IDs outside the parent registry | blocked-architect | architect input (registry authority) |
| P5-STATUS-04 | MAJOR | openspec/changes/product-accelerator/specs/accelerated-inference/spec.md | BEHAVIOR-PENDING used as a status despite the tri-state rule | spec-p5-nv | p5-nv-03 |
| P2-ADMIT-05 | MAJOR | openspec/changes/product-loopback/design.md | Declared-budget reject assigns a retryable status to a permanently beyond-memory pack | re-doc-second-wave | Wave 2.3 |
| P2-CANCEL-06 | MAJOR | openspec/changes/product-loopback/design.md | Cancellation bound covers CPU decode only; prefill scope is undefined | re-doc-second-wave | Wave 2.3 |
| P2-ENUM-07 | MINOR | openspec/changes/product-loopback/design.md | StopReason enum does not align with the lifecycle terminal outcomes | re-doc-second-wave | Wave 2.3 |
| XPKG-LING-08 | MINOR | openspec/changes/product-release/proposal.md; product-accelerator/proposal.md | One Ling asset carries two different role labels across packages | re-doc-second-wave | Wave 2.3 |
| P6-RUNSCOPE-09 | MAJOR | openspec/changes/product-release/sprint-plan.md | Plan says no live model run while P6.1b and P6.2a require sustained runs | re-doc-second-wave | Wave 2.3 |
| P5-LABEL-10 | MINOR | openspec/changes/product-accelerator/proposal.md | Present-tense measured accelerator claim without a fresh same-cell PASS | spec-p5-nv | p5-nv-01 |
| P5-PARITY-11 | QUESTION | openspec/changes/product-accelerator/specs/accelerated-inference/spec.md | Parity gate mixes exact token parity with a logit tolerance | blocked-architect | question row; closure not claimed |
| LI-01 | CRITICAL | openspec/changes/product-accelerator/design.md; proposal.md; sprint-plan.md; tasks.md | Second-graph gate assigned to both P5.2 and P6.2a | O-REV | O-REV-1 |
| LI-02 | CRITICAL | docs/GPU-PLAN.md; openspec/changes/product-accelerator/specs/device-qualification/spec.md | Text makes the alternate driver never a P5 dependency while the plan amendment requires it | spec-p5-nv | p5-nv-01, p5-nv-02; D-REV-4 |
| LI-03 | CRITICAL | docs/GPU-PLAN.md; docs/review-2026/gaps.md | Plan instructs offline fakes for driver-identity refusal proofs | spec-td | td-01, td-04 |
| LI-04 | MAJOR | openspec/changes/alpha-release-discipline/specs/alpha-releases/spec.md; design.md | Candidate mode only warns at the cadence limit while the requirement fails | O-REV | O-REV-5 |
| LI-05 | MAJOR | openspec/changes/alpha-release-discipline/traceability.md; tasks.md | Change state claims are contradicted by the reviewed checkout | re-doc-second-wave | Wave 2.3 |
| LI-06 | MAJOR | openspec/changes/local-inference-2026/sprint-plan.md | Decision gate Blocks column and the dependency table disagree for D-LI-04 | re-doc-second-wave | Wave 2.3 |
| LI-07 | MAJOR | openspec/changes/local-inference-2026/traceability.md; design.md | DeepSeek is excluded from the parity inventory yet added as a family row | blocked-architect | architect input (scope) |
| LI-08 | MAJOR | openspec/changes/local-inference-2026/proposal.md; sprint-plan.md | Dependency node model is inconsistent between proposal and sprint plan | re-doc-second-wave | Wave 2.3 |
| LI-09 | MAJOR | openspec/changes/strata-parity-baseline/ | Strata parity programme has no sprint plan or SPRINTS registration; tasks are checked | re-doc-second-wave | Wave 2.4 |
| LI-10 | MINOR | openspec/changes/local-inference-2026/specs/release-evidence/spec.md | Release-cell digest conditionally required, allowing an accepted cell without one | blocked-architect | architect input (artifact classes) |
| LI-11 | MINOR | openspec/changes/product-accelerator/sprint-plan.md; local-inference-2026/sprint-plan.md | Duplicated accelerator decision namespace (D-ACC against D-LI) | blocked-architect | architect input (registry authority) |
| LI-12 | MINOR | openspec/changes/local-inference-2026/traceability.md; specs/release-evidence/spec.md | NOT_RUN recorded as a fifth evidence class | O-REV | O-REV-4 |
| LI-13 | MINOR | openspec/changes/alpha-release-discipline/specs/alpha-releases/spec.md; design.md; tasks.md | Limit described as defaulting to 5 while design says an absent value blocks | re-doc-second-wave | Wave 2.3 |
| LI-14 | MINOR | openspec/changes/local-inference-2026/design.md; sprint-plan.md | Benchmark outline orders P3.1a before P3.2a; the schedule runs them in parallel | re-doc-second-wave | Wave 2.3 |
| QWEN36-DOC-01 | MAJOR | docs/qwen36-local-api.md; src/local_chat_api.rs; qwen36-local-chat-api/specs/ | Doc resolves conflicting token budgets by newer-spelling-wins; the code rejects | O-REV | O-REV-6 |
| QWEN36-SPEC-02 | MAJOR | openspec/changes/qwen36-attention-recurrence/specs/; qwen36-four-block-stack/ | Numerical acceptance requires a match with no defined tolerance | blocked-architect | architect input (tolerance table) |
| QWEN36-SPEC-03 | MAJOR | openspec/changes/qwen36-packed-text-chat/specs/; qwen36-greedy-generation/ | Tokenizer oracle is the same upstream implementation on both sides | blocked-architect | architect input (oracle independence) |
| QWEN36-SPEC-04 | MAJOR | openspec/changes/qwen36-local-chat-stream/specs/; qwen36-greedy-generation/ | EOS termination gated only by fixtures; no real EOS has ever been emitted | blocked-architect | architect input (fixture-only acceptance) |
| QWEN36-SPEC-05 | MAJOR | openspec/changes/qwen36-standard-sdk-interop/specs/standard-sdk-interop/spec.md | Interop requirement implies real-model proof; the JS client has no packed case | blocked-architect | architect input (per-SDK proof) |
| QWEN36-GOV-06 | MAJOR | openspec/SPRINTS.md; openspec/changes/qwen36-*/tasks.md | Fourteen qwen36 packages are absent from the dispatch guide | re-doc-second-wave | Wave 2.4 |
| QWEN36-STRUCT-07 | MINOR | openspec/changes/qwen36-attention-recurrence/ and 8 packages | Packages missing sprints or traceability break requirement-to-evidence binding | re-doc-second-wave | Wave 2.4 |
| QWEN36-STALE-08 | MINOR | docs/qwen36-gguf.md; docs/qwen36-base.md; docs/qwen36-operators.md | Present-tense statements are false at HEAD and drop labelling is inconsistent | re-doc-second-wave | Wave 2.3 |
| QWEN36-DOC-09 | MINOR | docs/qwen36-memory.md; docs/qwen36-base.md | Four-block limit statement collides with a documented 40-layer base | re-doc-second-wave | Wave 2.3 |
| QWEN36-EXT-10 | MINOR | docs/qwen36-local-anthropic.md | External facts asserted with no evidence label | spec-ev-env | ev-env-05 |
| QWEN36-DOC-11 | MINOR | docs/qwen36-local-api.md; qwen36-local-chat-api/specs/ | Documented whole-file CLI startup is not exercised by any test | re-doc-second-wave | Wave 2.3 |
| QWEN36-POLICY-12 | QUESTION | openspec/changes/qwen36-local-chat-api/design.md; qwen36-standard-sdk-interop/design.md | Designs rely on shared-session and fault-stop test doubles without a clause | blocked-architect | question row; D-REV-2 sets the double policy, scope closure not claimed |
| INK2-DOC-01 | MAJOR | openspec/changes/inkling2-raw-tokenizer/tasks.md | Task boxes contradict the docs that claim the work is done | re-doc-second-wave | Wave 2.3 |
| INK2-DOC-02 | MAJOR | docs/inkling2-coda-exit.md | Doc claims the layer-23 adapter ignores a contradictory sliding-window pattern; the code checks it | re-doc-second-wave | Wave 2.3 |
| INK2-DOC-03 | MAJOR | docs/parity/strata-v0.2.38.md | Parity ledger still lists coda and text generation as open while six coda docs exist | re-doc-second-wave | Wave 2.3 |
| INK2-DOC-04 | MAJOR | docs/inkling2-native-index.md | A ~45 KB evidence document is not reconciled with the package set | re-doc-second-wave | Wave 2.3 |
| INK2-DOC-05 | MAJOR | openspec/changes/inkling2-coda-continuation/specs/inkling2-coda-continuation/spec.md | Coda specs state acceptance non-normatively (within the stated bounds) | blocked-architect | architect input (bounds and tolerances) |
| INK2-DOC-06 | MAJOR | openspec/changes/inkling2-global-prelude/specs/inkling2-global-prelude/spec.md | Raw-K convolution deviation folded into a compound AND requirement | re-doc-second-wave | Wave 2.3 |
| INK2-DOC-07 | MAJOR | openspec/changes/inkling2-coda-head-link/traceability.md | Traceability maps the coda-to-head logits transaction to an unrelated INF-06 | re-doc-second-wave | Wave 2.3 |
| INK2-DOC-08 | MINOR | docs/GPU-PLAN.md | Three decision-ID namespaces are mixed with no crosswalk | re-doc-second-wave | Wave 2.3 |
| INK2-DOC-09 | MINOR | docs/review-2026/README.md; docs/review-2026/gaps.md | Review README says no GPU runs; gaps.md records a newer GPU outcome | re-doc-second-wave | Wave 2.3 |
| INK2-DOC-10 | MINOR | openspec/changes/alternate-driver-support/sprints/02-proprietary-baseline.md | Sprint gate greps a PASS literal the engine never prints (atol format) | re-doc-second-wave | Wave 2.3 |
| INK2-DOC-11 | MINOR | docs/inkling2-coda-entry.md | Golden SHA-256s and provider-match claims published without oracle artifacts | re-doc-second-wave | Wave 2.3 |
| INK2-DOC-12 | MINOR | docs/inkling2-packed-moe.md | Undefined drop labels (Drop 19, Drop 26-based) | re-doc-second-wave | Wave 2.3 |
| INK2-DOC-13 | MINOR | docs/inkling2-cpu-visit-schedule.md | The 48-visit CPU schedule is load-bearing but has no owning package | re-doc-second-wave | Wave 2.3 |
| INK2-DOC-14 | MINOR | docs/inkling2-coda-q8.md | Slice-scoped statements read as current and are superseded | re-doc-second-wave | Wave 2.3 |

## Totals

By disposition: `spec-ev-env` 5, `spec-td` 3, `spec-gpu-cell` 0, `spec-p5-nv` 3,
`O-REV` 9, `re-doc-this-wave` 1, `re-doc-second-wave` 56, `blocked-architect`
28 (6 question-type rows and 22 rows needing an owner-supplied value). Total
105. No row records a disposition for the 2026-12-24 bare-metal device records;
they remain labelled history under `ev-env-03`.

## Post-review gate-validation findings (2026-12-25)

The table below was originally captured from the lead's run-1 defect discovery
against this work checkout (a full 30-gate AIGGP suite run). Each row is a defect
that run found, with its gate number, the run-1 result line, a disposition and
the coverage that closes it. It is a run-1 snapshot, not current state: the
close-out run-2 reconciliation follows the table and restates every row that
moved. These rows are separate from the 105 review findings above; they do not
renumber it.

Disposition additions:

- `spec-gate-wire` — bound by `specs/aiggp-gate-wiring/spec.md`.
- `spec-ops-sha` — bound by `specs/openspec-sha-provenance/spec.md`.

The boundary gate (row PRG-05) is no longer a `NOT_RUN` ruling: under D-REV-7 the
license is BSD-3-Clause and the product-tiers boundary is declared empty at
`fleet-manager/manifest.json`, so the gate runs green ("boundary OK — 682
checked", 2026-12-25). The version-truth gate (row PRG-02) stays a named blocker
until the first release tag, which is the user's word, not this wave's.

| Finding | Severity | Gate | Location | Issue | Disposition | Coverage |
| --- | --- | --- | --- | --- | --- | --- |
| PRG-01 | CRITICAL | 21 proof-gate | .guardrails/openspec-proof-ledger.json | Proof gate fails: "no ledger at .guardrails/openspec-proof-ledger.json — build it with --build (a project without a proof ledger does not pass the hard gate)". The package claims coverage while the hard proof gate has no ledger. | spec-ops-sha | ops-sha-03, ops-sha-05; Wave 5.6 |
| PRG-02 | CRITICAL | 14 version-truth | VERSION | Gate fails: "VERSION is missing; doc-version-01 owns it and it must exist". The gate requires VERSION == newest v* tag == CHANGELOG sections; no tag is authorized, so any green claim is unsupported. | blocked-architect | First release tag = user's word; Wave 5.7 (named blocked row) |
| PRG-03 | MAJOR | 3 secret-scan | .devgate toolchain | NOT_RUN rc=2: "scanner unusable: not on PATH: gitleaks — install the pinned release; do not skip the scan". | spec-gate-wire | gate-wire-04; Wave 5.8 (blocked on gitleaks install) |
| PRG-04 | MAJOR | 6 artifact-hygiene | .github/workflows/ | FAIL: "no .github/workflows/ directory -- nothing was scanned" — an empty scan, not a green pass. | spec-gate-wire | gate-wire-01, gate-wire-02; Wave 5.2 |
| PRG-05 | MAJOR | 8 boundary | fleet-manager/manifest.json | Resolved by D-REV-7: BSD 3-Clause is authorized and applied project-wide, and the product-tiers boundary is declared EMPTY at `fleet-manager/manifest.json` (no enterprise/commercial/proprietary tier, separate_grant false, license.file LICENSE). The gate now runs green: "[boundary] OK: 2 file(s) under fleet-manager/, all declared; no open-core reference to the boundary" / "gate-report: boundary OK — 682 checked" (2026-12-25) — no longer NOT_RUN. | spec-gate-wire | gate-wire-05; D-REV-7 |
| PRG-06 | MAJOR | 9 charset | .guardrails/charset-allowlist.json | rc=2 FAIL: "allowlist missing at .guardrails/charset-allowlist.json". | spec-gate-wire | gate-wire-01; Wave 5.3 |
| PRG-07 | MAJOR | 10 corruption | src/inkling2_tokenizer.rs; src/local_chat_api.rs | FAIL: U+FFFD x9 (tokenizer test vectors, lines 288-293) and U+FFFD x2 (local_chat_api line 260 trim_end_matches, line 963 gate.send payload). Intentional literals; fix is a behavior-identical re-encode as `\u{FFFD}` escapes. | spec-gate-wire | gate-wire-01; Wave 5.5 |
| PRG-08 | MAJOR | 12 exec-bits | repository tree | FAIL: 82 shebang'd file(s) committed without the exec bit; fix by the lead via git index mode. | spec-gate-wire | gate-wire-01; Wave 5.5 |
| PRG-09 | MAJOR | 13 manifest-join | .guardrails/manifest-joins.json | rc=2 FAIL: ".guardrails/manifest-joins.json missing. A join gate with no declared joins checks nothing" (an empty joins list also fails). | spec-gate-wire | gate-wire-01; Wave 5.3 |
| PRG-10 | MAJOR | 15 failure-registry | .guardrails/failure-registry.jsonl; bundled .devgate rows | NOT_RUN rel-fixcommit-02: bundled .devgate rows' fix_commits are unverifiable in a shallow framework clone ("the owner (.devgate) must repair it"); the project overlay registry must be evaluated at the right root. | spec-gate-wire | gate-wire-01, gate-wire-03; Wave 5.3 |
| PRG-11 | MAJOR | 19 allowlist-health | .guardrails/silent-success-allowlist.json | FAIL: ".guardrails/silent-success-allowlist.json missing". | spec-gate-wire | gate-wire-01; Wave 5.3 |
| PRG-12 | MAJOR | 24 spec-state | spec dispositions / .openspec.yaml | NOT_RUN: "evaluated zero inputs" — the spec-state gate had nothing to evaluate. | spec-gate-wire | gate-wire-02, gate-wire-03; Wave 5.3 |
| PRG-13 | MAJOR | 25 spec-index | openspec/INDEX.md | rc=2: "openspec/INDEX.md does not exist"; the tool also needs `--repo` for root resolution, without which it inspects the .devgate host repo. | spec-gate-wire | gate-wire-01; Wave 5.4 |
| PRG-14 | MAJOR | 26 gap-scan | .guardrails/scope.json | rc=2: "unknown scope (no anchors found)" — scope.json lacks extra_source_dirs/inventory_dirs/anchor_exts/inventory_note. | spec-gate-wire | gate-wire-01; Wave 5.3 |
| PRG-15 | MAJOR | 29 completion-audit | openspec change packages | FAIL: "36 requirement(s), 56 scenario(s) — 0 named test(s), 0 evidence-only implementation(s), 0 NOT_RUN verification(s)" — unnamed verifications. | spec-gate-wire | gate-wire-01, gate-wire-02; Wave 5.11 |
| PRG-16 | MAJOR | 30 openspec-validate | .devgate/scripts/openspec-validate.sh | rc=127: "openspec-validate.sh: No such file or directory" — the wrapper is not shipped in the overlay; the openspec CLI must be run directly. | spec-gate-wire | gate-wire-01; Wave 5.2 |
| PRG-17 | MAJOR | 28 checksums | CHECKSUMS.sha256 | FAIL: "CHECKSUMS.sha256 missing"; the lead generates it at the end of the wave. | spec-gate-wire | gate-wire-01; Wave 5.5 |
| PRG-18 | MINOR | 16 not-run-monitor | gate-fleet.tsv | NOT_RUN: needs the input report gate-fleet.tsv, which the runner produces; absent until the CI run exists. | spec-gate-wire | gate-wire-01, gate-wire-03; Wave 5.2 |
| PRG-19 | MINOR | 5 regression | .guardrails/failure-registry.jsonl | OK with 4 inert multi-line regression_pattern warnings in registry rows. | re-doc-second-wave | Wave 2 registry hygiene |
| PRG-20 | MINOR | 23 traceability | openspec change packages | OK advisory: 22 uncovered requirement(s) — closed by the disposition sweep. | re-doc-second-wave | Wave 2.5 |
| PRG-21 | MAJOR | 9 charset | repository tree (26 tracked files) | Charset gate found 279 deny-listed non-ASCII occurrences across 26 tracked files: U+00A7 section signs mostly, plus U+00B1 micro sign, superscripts (U+00B2/B3/B9), and emoji/CJK/Thai/Arabic test-vector literals in `src/` and `scripts/`. Re-encoded in the same-day sweep to ASCII prose (U+00A7 -> "Sec." with doubled markers collapsed, U+00B1 -> "+/-", U+00B5 -> "u", superscripts -> "^2/^3/^1") or unicode escapes preserving runtime values. Zero tolerance: NO charset-baseline grandfather file. | spec-gate-wire | gate-wire-01; Wave 5.12 (charset zero-tolerance sweep) |
| PRG-22 | MINOR | — (ruling) | LICENSE; Cargo.toml; CONTRIBUTING.md; fleet-manager/ | D-REV-7 applied: BSD 3-Clause authorized ("bsd 3 yes apply it") and applied project-wide — LICENSE at repo root, `license = "BSD-3-Clause"` in Cargo.toml, the CONTRIBUTING license paragraph, and the empty product-tiers boundary declaration in fleet-manager/. This supersedes the earlier no-license ruling. | re-doc-this-wave | D-REV-7; gate-wire-05 |

### Run-2 (close-out) reconciliation (2026-12-25)

The rows above are the run-1 capture and are kept verbatim as history. Run 2 (the
2026-12-25 close-out suite: 23 OK / 4 FAIL / 3 NOT_RUN, recorded in
`ops/ci/GATES.md`) re-ran the same gates; the rows that moved are restated here.
Rows not named below kept their run-1 disposition. CI status for every gate
remains `wired-unenrolled` — no gate is green on CI until the fleet runner is
enrolled and emits report lines.

- PRG-01 (gate 21 proof-gate): the ledger now EXISTS at
  `.guardrails/openspec-proof-ledger.json` (built at close-out: 14/46 proven,
  32 unproven). The gate is FAIL on 33 proof failures (32 unproven requirements
  + the unaccepted `__gap-manifest__`) — honestly red, never green.
- PRG-04 (gate 6 artifact-hygiene): now OK 688; `.github/workflows/gates.yml`
  exists, so the run-1 empty-scan failure is cleared.
- PRG-06 (gate 9 charset): `.guardrails/charset-allowlist.json` now exists and the
  gate is OK (charset OK, 688 checked) in run 2.
- PRG-07 (gate 10 corruption): now OK 688; the U+FFFD literals were re-encoded as
  `\u{FFFD}` escapes (behavior-identical) before run 2.
- PRG-08 (gate 12 exec-bits): the lead applied the exec bit to all 83 shebang'd
  files (index 100755); the gate now reports "check-exec-bits: OK — 83 shebang'd
  file(s), all 100755".
- PRG-09 (gate 13 manifest-join): `.guardrails/manifest-joins.json` now exists and
  the gate is OK (manifest-join OK, 688 checked) in run 2.
- PRG-11 (gate 19 allowlist-health): `.guardrails/silent-success-allowlist.json`
  now exists and the gate is OK (allowlist-health OK 1) in run 2.
- PRG-13 (gate 25 spec-index): `openspec/INDEX.md` now exists (53 change
  packages); the spec-index gate is OK in run 2.
- PRG-14 (gate 26 gap-scan): now OK 688 in run 2.
- PRG-15 (gate 29 completion-audit): still FAIL, but the authoritative run-2
  numbers are 46 requirement(s), 83 scenario(s), 0 named test(s) — not the run-1
  "36 requirement(s), 56 scenario(s)".
- PRG-16 (gate 30 openspec-validate): now OK 53, run through the openspec CLI
  directly rather than the unshipped `openspec-validate.sh` wrapper.
- PRG-17 (gate 28 checksums): `CHECKSUMS.sha256` now exists (77 digests) and the
  checksums gate is OK — generated at end-of-diff after staging, then verified
  (`gen-checksums VERIFY OK`). Run 2 itself first reported FAIL (missing) before
  that generation.
- PRG-18 (gate 16 not-run-monitor): now OK 3 ("3/3 NOT_RUN rows carry the required
  reason"), reading the run's fresh fleet report instead of the absent run-1 input.
- PRG-21 (gate 9 charset, repository tree): resolved by the same-day zero-tolerance
  charset sweep; the charset gate is OK 688 in run 2 with no grandfather baseline.
- PRG-05 (gate 8 boundary): already reconciled in-row above; run 2 re-ran it as
  "boundary OK — 688 checked" (the in-row "682 checked" is the run-1 quote — both
  are real report lines from runs the same day).
- Unchanged from run 1: PRG-02 (gate 14 version-truth, still FAIL on the missing
  VERSION with no authorized tag), PRG-03 (gate 3 secret-scan, still NOT_RUN with
  the gitleaks pinned release not installed), PRG-10 (gate 15 failure-registry,
  still NOT_RUN rel-fixcommit-02), PRG-12 (gate 24 spec-state, still NOT_RUN, its
  reason restated as "no published specs found at HEAD"), PRG-19 (gate 5
  regression, still OK with inert warnings), PRG-20 (gate 23 traceability, still
  OK advisory), and PRG-22 (a D-REV-7 ruling, not a gate row).

Post-review totals: 22 rows — 2 CRITICAL (PRG-01, PRG-02), 16 MAJOR (PRG-03
through PRG-17, plus PRG-21), 4 MINOR (PRG-18, PRG-19, PRG-20, PRG-22).
By disposition: `spec-gate-wire` 17 (PRG-03..PRG-18, PRG-21), `spec-ops-sha` 1
(PRG-01), `blocked-architect` 1 (PRG-02), `re-doc-this-wave` 1 (PRG-22),
`re-doc-second-wave` 2 (PRG-19, PRG-20). These are separate from the 105 review
findings; no row above renumbers or supersedes a review row.
