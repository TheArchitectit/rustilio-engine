## Decision
P1 defines two contracts, not code. `artifact-lifecycle` turns one owned file or shard set into a checked artifact whose identity and per-tensor facts are known before execution. `graph-state` turns that artifact into an immutable prepared graph plus request-owned mutable state, with an explicit operator match, a family seam that states the lengths of one step and the request-state terms, and an independent oracle.

## Artifact identity and ingest
- **D1 — Identity is a tuple plus a live descriptor.** An artifact is `(dev, ino, len, mtime, ctime, whole-file SHA-256, header-coverage state)`. The verified descriptor is held for the run and duplicated per read; a path reopen is never trusted by size or timestamps. Hardlink aliases collapse to one inode and one residency identity; a same-size, same-time different inode is a different artifact and is rejected.
- **D2 — Shard join is declared and checked.** The declared shard count, index and tensor table are joined before any tensor is read. Missing, duplicated or conflicting shards fail closed. A partial set is labelled partial and can never pass as a complete base.
- **D2b — An absent component table is a dependency, not an inference.** A shard-complete set can still lack a table the manifest requires: the DeepSeek 3-shard set carries `engram_gate` and `engram_kv` but no `engram_embd`. Absence is recorded and fails closed when the component is required, unless a manifest proves the component optional or binds a companion by index, tensor name, shape, dtype and identity. The 2-of-5 set holding the `blk.1`/`blk.14` tables is rejected as a base, bound only by such a manifest, and never discarded as scrap or assumed optional.
- **D3 — Tensor facts outrank labels.** Each tensor's dtype, shape, offset and byte span are checked against the file's tensor table; filename and `general.file_type` are hints only. Mixed-type packs are accepted only when every tensor maps to a declared operator type. Record misleading filenames and aggregate type hints; reject a contradictory binding per-tensor declaration. Never reinterpret or silently dequantize the bytes.
- **D4 — One adapter view, two containers.** GGUF and native adapters both produce the same checked artifact view: tensor descriptors, metadata, tokenizer/template references, sidecar bindings. Container parsing and graph-specific layout stay in the adapter; the runtime sees no container or family branch. An unsupported construct fails at ingest, not mid-run.
- **D5 — Load is a transaction.** Validate identity, shards, tensors and resource budget first; stage into unregistered storage; publish the prepared model only after all checks pass. Any failure drops staging, leaves no registered artifact and no reusable partial state; retry starts clean.

## Graph state and operators
- **D6 — Model state is immutable; request state is owned.** A prepared graph holds weights, tables and shared constants immutably. A request owns all mutable state it can touch: its token list, the last completed step's logits and sampler state. State that belongs to a model family, such as recurrent or repeat state, is declared by that family as a state term or a step length at the family seam, and the plan admits it before any tensor byte is read. The only family on this branch, the toy bigram family, declares neither. No request mutates the prepared graph; interleaved sessions share only immutable data. Session state drops on success or error.
- **D7 — Operator matching is explicit.** Each operator declares supported dtype/quant layout, shape constraints and backend. Each tensor's requirement is matched before execution. An unmatched tensor or device returns a typed error naming the operator and tensor; there is no silent dequant, precision or device fallback.
- **D8 — The oracle is independent.** The CPU oracle is a separate implementation path, not the operator under test with a flag; it runs the same artifact. Pinned prompts, inputs and expected token streams and logits are fixed before a run; tokens, stops and EOS must match exactly and the logit tolerance is declared before results. Oracle agreement gates correctness; it is not a performance or acceptance measure.
- **D9 — Reuse is proven cumulatively.** Phase 1 proves the exact owned Qwen3.8 2B Q6_K graph through the artifact view, model/session contract and operator match. Later models, including Qwen4-35B-A3B and a Muse 1.5 30B or Inkling-2-Mini contrast graph, reuse those contracts as support is added one model at a time. A family-specific branch in the shared runtime is a design defect: a family states its needs at the family seam and holds its own scoring, and the shared runtime holds none of it. A new model never bypasses the engine gates.

## Interfaces
`ArtifactView { tensors, metadata, tokenizer, templates, sidecars }`; `OperatorCapability { name, layouts, shapes, backend, kernel }`; `GraphPlan { spec, primary, backend, operators, state, family }`, where `family` is a `FamilyId`, `state` is a `StatePlan` carrying every demand term of the resource contract and `backend` is the backend kind the operators were matched for. `StatePlan::declared` states the request-state terms; `with_model_terms` states the sliding-window, engram, nextn and safety terms, which are `Unknown` until then. `FamilyFactory` checks the primary tensor's facts and returns a `FamilyExecutor`; `FamilyExecutor` states `step_lengths` (the count of logits and the length of the activation input of one step), `state_terms` (the bytes of one held token and the recurrent, sliding-window, engram and nextn bytes) and scores a token list in `evaluate`. An operator covers a dtype only when it names the dtype and its kernel consumes that storage form. `prepare(&dyn Backend, &dyn TensorSource, &ArtifactView, &GraphPlan, &Budget) -> Result<PreparedGraph, GraphError>` matches every tensor, checks the backend against the plan's kind and refuses an operator bound to a kernel the backend does not provide, then closes the demand of the one declared step before it reads any tensor byte, refusing an unknown term first; `Session::new(&PreparedGraph)`; `Session::step` owns only request state. `prepare` opens the plan's family, then refuses a plan whose output or scratch term cannot hold the step's buffers at the lengths the family declares, before any tensor byte is read; a graph the family does not take is refused with `GraphError::Family` at the same point.

## Tradeoffs
Full-file hashing costs I/O but is the only honest identity for serving; held descriptors cost one fd per active artifact. Per-tensor validation costs parse time and may initially reject more packs than a label-only loader. Strict operator refusal narrows coverage before widened support exists, but preserves the no-silent-precision-change rule. A transactional load can peak higher than incremental registration, yet it is the only way to guarantee an aborted load leaves nothing executable. A duplicate CPU oracle costs maintenance, but a shared implementation cannot catch its own defect.

## Scope limits
No model is downloaded or loaded for serving. The code on this branch reads one owned artifact, the Phase 1 artifact M-13, and only in the CPU oracle's gated test, which runs only when the local file is named. Its result is recorded in `evidence/p12b/00-declarations.md`. The graph-state runtime has not been compared with the oracle at the time
this design was written. Correction, 2026-12-29: the comparison was run at
`488a516` and failed at all 36 compared positions under the declared
tolerance pair, with the largest logit agreement at every position
(`evidence/p12b/00-summary.md`). Every geometry above is header-measured and unverified for usable context, quality, pairing or completeness. No GPU, driver or device work is in P1; device qualification is P5 and remains independently gated. Serving behavior, tiering and performance belong to P2-P4.

## Addendum 2026-12-28 (PT-0002 records pass): the family seam as the code has it

This section is added by the records pass of partition PT-0002. Six
sentences of this file were brought into line with the code on branch
`work/2026-12-28-pt-0002-1ccddf80bf71` at
`082adceb03b4bda35da4e68cdef5a27cab600001`; each former wording is kept here.
Every statement about the code is `inspected` in `src/graph_state/` at that
commit. Nothing was run.

| Section | Former wording | Wording now |
| --- | --- | --- |
| Decision | "with an explicit operator match and an independent oracle" | names the family seam beside the operator match and the oracle |
| D6 | "A request owns all mutable state it can touch: KV, recurrent/repeat state, activation scratch and sampler state." | the request holds its token list, the last step's logits and sampler state; a family declares recurrent or repeat state as a state term and an activation buffer as a step length |
| D9 | "A family-specific branch in the shared runtime is a design defect; a new model never bypasses the engine gates." | the family states its needs and holds its scoring at the seam |
| Interfaces | "`GraphPlan { spec, primary, backend, operators, state }`" | `GraphPlan` carries `family`, and `FamilyFactory` and `FamilyExecutor` are named |
| Interfaces | "`prepare` refuses a plan whose output or scratch term cannot hold the step's buffers, before any tensor byte is read." | `prepare` opens the family first, the two checks run at the lengths the family declares, and a graph the family does not take is refused with `GraphError::Family` |
| Scope limits | "No model is read, downloaded, loaded or run." | the CPU oracle reads the Phase 1 artifact in a gated test; no model is downloaded or loaded for serving |

What did not change: a request still owns no part of the prepared graph, D7,
D8, the tradeoffs, and the limits on geometry, device work, serving and
performance.

- The pre-registration of the oracle comparison that D8 and requirement
  `product-core-08` call for is `evidence/p12b/00-declarations.md`. Its
  form and its declared limits are described in
  `addendum-oracle-pre-registration.md`.
- A finding against the accepted work of P1.2a, the reading of a projection's
  two dimensions in `src/graph_state/dispatch.rs`, is recorded in
  `evidence/p12/00-summary.md` in the section dated 2026-12-28. It is not
  corrected on this branch. Correction, 2026-12-29: the correction landed at
  `6ad2c53`; the sentence above is true of this addendum's own `082adce`
  snapshot.
