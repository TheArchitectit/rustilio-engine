# Sprint 01 — artifact lifecycle (P1.1)

**Goal:** make one owned artifact's identity, shards and tensor facts checkable before execution, through one GGUF/native view and an all-or-nothing load.
**Entry:** P0 evidence ledger and gate integrity accepted; a read-only artifact location is authorized. No model body is read or run until a separate authorization exists.
**Owner role:** artifact engineer. **Reviewer role:** independent spec auditor, different session. **Effort:** M for P1.1a, M–L for P1.1b.

## P1.1a — checked ingest and identity
**Deliverables:** identity tuple and held-descriptor rule; manifest and alias handling; shard-count/index/tensor-table join; complete-versus-partial evidence labels; fixtures for a hardlink alias and a same-size, same-time different inode.
**Tests:** alias resolves to one inode; swapped inode rejected; missing or duplicate shard rejected by name; partial set cannot pass as complete; metadata-only cases read no weight body.
**Pass / stop:** all fixtures pass at the handed-off head and each candidate carries an identity record. If identity needs an unapproved full-file read, record `NOT_RUN` with the blocker and keep the candidate sparse-labelled; never infer completeness from shard counts.
**Rollback / evidence:** revert fixture and check code together with no store mutation or registration; QA note records identities, commands, outputs and evidence labels.

## P1.1b — tensor truth, adapters, and transaction
**Entry:** P1.1a accepted by the reviewer.
**Deliverables:** per-tensor dtype/shape/offset/span parsing; label-versus-table handling; GGUF and native adapters producing one checked artifact view; staged load with publish-on-pass; sidecar references in the view, not the runtime; absent-component dependency records and manifest-proven external companion binding (DeepSeek engram tables), with no pairing by directory proximity.
**Tests:** mixed-type fixture maps each tensor to a declared operator type; misleading filename is reported, contradictory per-tensor manifest rejects; both adapters expose the same schema while preserving actual container-specific values; injected post-staging failure leaves nothing registered and retry is clean; the 3-shard DeepSeek set with `engram_embd` absent is not reported complete when the component is required; the 2-of-5 `engram_embd` set is rejected as a base and stays unpaired unless a manifest proves the pairing; a missing required companion fails closed.
**Pass / stop:** every test green, view comparison recorded, reviewer confirms no container branch reached the runtime. Reject rather than reinterpret; never dequantize to fit a fixture; never discard an unpaired companion as scrap or assume absent tables optional. If the native form cannot be bounded, stop at the GGUF view and record the gap.
**Rollback / evidence:** staged data drops on fail; reverting adapter and transaction code restores the prior state. QA note carries both views, fixture inputs, failure output and the verdict.

## Handoff
P1.2a may start only after P1.1b is accepted and the P3.2a resource contract exists. P1.1 proves no run, fit or usable context; those remain open.
