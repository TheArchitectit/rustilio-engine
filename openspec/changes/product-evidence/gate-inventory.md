# P0 gate inventory — product evidence (P0.2b)

**Candidate for independent review:** 2026-12-26. Source state inspected at
`b6f05a0f43a13888ab966a508265063c2886dc46` (the lifecycle-repair head);
later evidence edits are a new review head, not a runtime result. **No P0 gate
was executed by authoring this table.** P0 remains documentation-only. The
inventory follows `gate-contract.md`; its rows are dispositions, not evidence
classes.

Every runtime/model cell has a full artifact identity, exact environment,
captured raw evidence and independent review before it can produce a runtime
`PASS` or `FAIL`; none has that here. A `NOT_RUN` is explicitly not success.
Every row uses the D-8 settled owner **`rustilio maintainers`** and expiry
**2027-01-25** rather than inventing assignees. Documentation-only task
acceptance is separate and does not affect this inventory. The existing
honest-red tracked proof baseline is not counted as a P0 model success.

## Inventory

Common environment for all rows: **P0 planning checkout, no model/device
execution, no downloaded artifact, no live service.** Hardware/backend fields
will be bound per actual future cell; no field is inferred from a different
host, driver or asset. The common evidence path is this row's own blocker
record; detailed operational evidence remains in gitignored `infra-info/` as
appropriate. All commands below are prospective checks bound to their eventual
run head, not commands executed for P0.

| `gate_id` | `head` | `command_or_check` | `result` | `blocker` | `owner_role` | `expiry` | Evidence path |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `P0-WORKLOAD-SAMPLE-FLOOR` | `b6f05a0f43a13888ab966a508265063c2886dc46` | Inspect the declared minimum sample floor per performance-cell class before any performance run. A single sample is smoke only. | `NOT_RUN` | Numeric minimum sample floor per cell class is undeclared; no performance gate can be satisfied without it. | `rustilio maintainers` | 2027-01-25 | `workload-contracts.md` §3; this inventory. |
| `P0-IDENTITY-CALIBRATION` | `b6f05a0f43a13888ab966a508265063c2886dc46` | Verify exact Qwen3.8 2B Q6_K `(dev, ino, len, mtime/ctime, whole-file SHA-256, header coverage)` and byte geometry against the same object, without model execution. | `NOT_RUN` | P0 forbids the required new model read/hash; tracked prose intentionally withholds private tuple values and has no whole-file digest. | `rustilio maintainers` | 2027-01-25 | `portfolio-manifest.md` §1 and calibration row; `docs/review-2026/local-models.md` §4. |
| `P0-QUALITY-CALIBRATION-HYBRID` | `b6f05a0f43a13888ab966a508265063c2886dc46` | Run the exact Qwen3.8 artifact through the declared token/EOS/finite-logit tests against an independent CPU oracle; require actual EOS-qualified stops. | `NOT_RUN` | No verified artifact identity or independently bound reference run exists; model execution is outside P0. | `rustilio maintainers` | 2027-01-25 | `workload-contracts.md` `calibration-qwen38-first`; §2. |
| `P0-QUALITY-CALIBRATION-DENSE` | `b6f05a0f43a13888ab966a508265063c2886dc46` | For each compact Qwen3 candidate, execute independent same-artifact token/EOS/finite-logit and structured-tool cells. | `NOT_RUN` | Exact verified identities and an independent same-artifact reference are absent; no model read/run is permitted here. | `rustilio maintainers` | 2027-01-25 | `workload-contracts.md` `calibration-compact-qwen3`; `portfolio-manifest.md` §2. |
| `P0-PRIMARY-DAILY-QWEN4` | `b6f05a0f43a13888ab966a508265063c2886dc46` | Execute the declared primary-daily context, recurrence/MoE/tool/output and matched prefill/decode cells on a separately authorized exact model/device cell. | `NOT_RUN` | No whole-file identity, placement plan or authorized model/device run; no fit or performance inference is made from header spans. | `rustilio maintainers` | 2027-01-25 | `workload-contracts.md` `primary-daily-qwen4`; `portfolio-manifest.md` Qwen4 row. |
| `P0-SECOND-GRAPH-INKLING` | `b6f05a0f43a13888ab966a508265063c2886dc46` | Verify native/container and graph state, reserved output rows, exact token/EOS parity and structured behavior against a same-artifact independent reference. | `NOT_RUN` | Native/index identity and companion integrity are unverified; no exact-artifact reference or authorized model execution. | `rustilio maintainers` | 2027-01-25 | `workload-contracts.md` `second-graph-inkling`; manifest Inkling identity and pairing controls. |
| `P0-BEYOND-MEMORY-FLASH` | `b6f05a0f43a13888ab966a508265063c2886dc46` | Exercise declared fit/reject, placement, IO/read-ahead and context behavior on an exact verified three-shard set. | `NOT_RUN` | Six whole-file identities/digests and an executable bounded-memory plan are absent; P0 has no execution authorization. | `rustilio maintainers` | 2027-01-25 | `workload-contracts.md` `beyond-memory-flash-next`; manifest exact shard lengths and mixed-type limits. |
| `P0-BEYOND-MEMORY-DEEPSEEK` | `b6f05a0f43a13888ab966a508265063c2886dc46` | Verify the exact base/component manifest, then exercise bounded admission and graph/IO behavior with engram topology explicit. | `NOT_RUN` | Whole-set digest and component manifest are absent; no engram-table companion relation is verified, and partial two-of-five material is rejected as a base. | `rustilio maintainers` | 2027-01-25 | `workload-contracts.md` `beyond-memory-deepseek`; manifest rejection controls. |
| `P0-INDEPENDENT-VISION` | `b6f05a0f43a13888ab966a508265063c2886dc46` | Compare image-to-token counts and projector embeddings against an independent reference on an exact manifest-bound base/projector pair. | `NOT_RUN` | No admitted projector pair or complete vision tower exists; names are not pairing and the DeepSeek tower is 1/48. | `rustilio maintainers` | 2027-01-25 | `portfolio-manifest.md` sidecar rows and §4; `safety-and-claims.md`. |
| `P0-DEVICE-NVDRIVER` | `b6f05a0f43a13888ab966a508265063c2886dc46` | Execute the eventual required model correctness and performance cell on nvdriver at the exact declared head, driver and device; retain raw logs and CPU/reference parity. | `NOT_RUN` | No P0 model execution is authorized or verified; existing external fixture runs cannot supply a model-acceptance cell. | `rustilio maintainers` | 2027-01-25 | P0 safety record; `docs/BENCH.md` is external bounded fixture history, not this gate. |
| `P0-DEVICE-STOCK-CONTROL` | `b6f05a0f43a13888ab966a508265063c2886dc46` | Repeat exactly the same model cell on the stock driver as a control; no cross-crediting between drivers. | `NOT_RUN` | No exact model device cell or separately authorized control window. Existing stock fixture evidence is not a model run. | `rustilio maintainers` | 2027-01-25 | P0 safety record; `docs/BENCH.md` external fixture history. |
| `P0-SUPPORT-CLAIM-REVIEW` | `b6f05a0f43a13888ab966a508265063c2886dc46` | For each claimed support row, independently compare complete tested-cell identity and actual measured output; reject unsupported bindings. | `NOT_RUN` | No P0 measured model cell has been presented for review. Header/snapshot/prototype rows remain non-supporting and cannot close this gate. | `rustilio maintainers` | 2027-01-25 | `safety-and-claims.md`; `negative-validation.md` NV-20 through NV-22. |

All rows above deliberately leave `owner_role`, `blocker` and `expiry` scoped
to their `NOT_RUN` results. None is an invented runtime assignee. A later row
that changes result must carry a new exact head/environment and the required
captured evidence, remove the NOT_RUN-only fields from any `PASS` or `FAIL`,
and link this record without deleting it. `FAIL` needs a written diagnosis;
`PASS` requires its gate-type-appropriate evidence.

## Proof and gate reality

The 33 product-plan tests, release tests, checksum/spec-index/version-truth,
OpenSpec structural validation, traceability and proof-ledger reports are
offline repository checks, not these P0 model/device gates. Where a check such
as the proof ledger is honestly red, that result remains visible under its own
normal record. The optional `.devgate/` overlay is excluded from definition of
done; its presence cannot fix a tracked red gate and its absence does not add
a required blocker to this already open P0 inventory.

No model, driver, device, model-service, quality or performance acceptance is
claimed. The first executable calibration path remains the exact owned
Qwen3.8 2B Q6_K artifact as ordered by the existing plan, not a synthetic model
or a download substituted for it.
