# Safety and support-claim bounds — product evidence (P0.2b)

**Recorded before any P0 execution:** 2026-12-26, following the package's
immutable pin `188dfdea0f5a984d3d601fccac968eb017c4ef3e` and later separately
dated evidence records. **No P0 model, device or driver experiment is
authorized by this record.** The owner retains that separate authorization;
no cadence tag, reviewed document or task tick supplies it. This is a candidate
for independent review and ticks no box itself.

## 1. Binding P0 safety record

| Boundary | P0 rule | Evidence / consequence |
| --- | --- | --- |
| LLMs | Remain off. | No live service is started or resumed for P0. An abandoned or separately existing service is not imported as project evidence. |
| Model access | No model read, header read, weight read, hashing or execution is newly performed for this package. | Only existing tracked reviewed prose is read. Private tuple fields stay withheld rather than reconstructed. P1's separately scoped identity/read stage is not silently performed here. |
| Device / driver | No device action, driver action or driver transition. | No `/dev/nvidia*` access, install, load, unload, bind, reset, firmware or power action. Past recorded hardware windows are outside P0 and never substitute for its model gates. |
| Negative device tests | Prohibited. | No refusal or error is provoked on a device for P0. Bounded off-device negative validation concerns document decision rules, not a real device success or failure. |
| Downloads / remote evidence | No download or model acquisition. | The existing on-disk inventory is represented through sanitized reviewed provenance. An absent model is not fetched to fill a row. External reference labels do not create functional-doc pin facts. |
| Future hardware or live-model experiment | Requires separately recorded authorization. | Exact identity, driver/device cell, verification procedure, safety envelope and run head must be recorded before that experiment. `gate-inventory.md` stays `NOT_RUN` until those conditions exist. |
| Sensitive operational data | Held only in appropriately gitignored private storage. | Detailed failure narratives go to `infra-info/failure-registry.md`, never a recreated tracked ledger or publication text. Sanitized regression-gate patterns stay tracked. |

These bounds do not deny separately measured historical hardware fixtures;
they prevent those fixture results being relabelled as model acceptance,
product support or P0 execution. No result is imported by proximity.

## 2. Support-claim matrix

The matrix records the **maximum permitted inference**, not an assertion of
support. Every would-be positive support claim must satisfy
`gate-contract.md` §2–§4 and identify its exact tested cell. A source that
identifies work is not the measured work itself.

| Source class | Present evidence | Evidence class | May establish | Cannot establish | Gate implication / open gap |
| --- | --- | --- | --- | --- | --- |
| Metadata / bounded headers | `portfolio-manifest.md` binds the inspected `local-models.md` blob, geometry, apparent lengths, aliases and coverage states. No new P0 read. | inspected | Documented format/shape, apparent sizes, candidate identities and precisely labelled unknowns. | Whole-file completeness, fit, usable context, tensor integrity, complete sidecar pairing, quality or model execution. | All identity/model/model-fit gates stay `NOT_RUN`; private tuple and whole-file verification remain open. |
| External reference | `baseline-ledger.md` release tags plus correctly labelled moving functional-document sources. | inspected | What the recorded source says at its recorded date, and which revision/source was actually read. | Release-tag verification of an unpinned `master`/`main` document, behavior on this host, product parity or engine acceptance. | Citation corrections preserve provenance; no reference execution was performed. |
| Historical snapshot | Nine post-pin snapshots indexed as non-baseline, plus their own branch labels and supersession rule. | inspected | What the reviewed snapshot says an off-branch tree then contained. | Current state at the pinned baseline, current dispatch approval, loader support or a qualified run. | Later tracked packages govern; any claim must be re-read at its actual revision. |
| Prototype slice | Existing bounded integer/raw-text/packed operator demonstrations named in the pinned README/docs; nothing is re-run as P0 evidence. | inspected | Only an exact prior input/artifact/code slice, as recorded by its own evidence. | Family/model support, live service, production API, full-model GGUF execution, device parity, quality or usable context. | P0 model gates remain `NOT_RUN`; a slice cannot substantiate a portfolio or workload claim. |
| Structurally validated plan | Product-plan tests, OpenSpec validation, checksums, spec-index/version truth and traceability at an exact source head. | measured for actual tool output; inspected for reviewer adjudication | The named structural properties on that source head, bounded by each tool's inputs. | Model/runtime behavior, hardware support, generation/quality/performance and market readiness. | Gate evidence must use its actual output and head; missing or red checks are never excluded from claims. |
| Doubles | P0's documentation-only invalid cases; no real model/device is simulated for a success claim. | inspected | Only how a fail-closed/refusal decision is meant to be judged, after independent validation of an actual negative test where applicable. | Successful model, driver, server, session, token, parity, quality, performance or acceptance evidence. | Double-backed support is rejected; any permitted double result is explicitly negative evidence only. |
| Measured exact cell | **No P0 model cell populated.** External 2026-12-26 CUDA/nvdriver fixture reports are retained separately. | unverified for any P0 model claim; external fixture evidence is not relabelled here | A future measured cell may support only its exact verified identity, backend, driver, OS, settings, input and observed behavior. | Automatic transfer to another model, quant, input, depth, graph, hardware or driver class; broader quality or performance conclusions from a single smoke sample. | Every cell remains `NOT_RUN` as inventoried. Minimum samples, real EOS-qualified comparisons and complete environmental identity are mandatory. |

No table row is a support claim. In particular, the Qwen4 manifest entry
declares a design target rather than an admitted runnable model; the
Qwen3.8 calibration entry is the first planned thin slice, not a running model.

## 3. No numerical or capability transfer

1. A declared context is not measured usable context. A token cap, denial,
   partial output or OOM cannot be rewritten as a successful context rung.
2. Exact token parity is meaningful only against an independent reference
   using the exact same artifact and settings, with reserved output rows named.
   Cross-quant or cross-container divergence is not automatically a defect;
   cross-artifact exact equality is not claimed.
3. One sample is smoke only. A percentile or target from one run is invalid,
   and an imported throughput from another system is not a RUSTILIO result.
4. Speculative/drafter acceptance rate is not output quality. Adding a drafter
   requires separately proved unchanged output and exact sidecar pairing.
5. Header-derived packed spans are not resident bytes, bandwidth or proof of
   capacity. Physical and logical IO are measured separately with cache state
   named, including zero-denominator handling.
6. A same-cell nvdriver model result cannot be inferred from a stock-driver or
   generic CUDA-fixture result, and vice versa. Each driver/environment pairing
   receives its own evidence, with no silent CPU fallback.

## 4. Independent audit handoff

The reviewer should check the five specification requirements and all their
scenarios against the two P0.2a artifacts, `gate-inventory.md` and this file,
recording exact artifact paths and reviewed full head. Successful independent
sub-sprint acceptance is the audit's own record, not this document. If any
claim still rests on metadata, a snapshot, a partial asset, a fixture or an
unexecuted target, the reviewer rejects the support claim and leaves its gate
`NOT_RUN` with the named blocker and D-8 ownership. If an owner, blocker or
expiry is missing, the schema is incomplete; it is not silently written from
the writer's judgment.
