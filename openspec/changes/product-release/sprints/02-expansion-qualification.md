# P6.2 — Expansion qualification

**Entry / dependencies:** P6.1b passed for the shared runtime; P1.2, P4.1 and the P3.2a resource contract are available; measured P5 including the same-cell P5.2 primary qualification is already required through P6.1 because product inference is GPU-only on open GGUF (D-LI-06 resolved for the GPU requirement). This track is separately gated and does not block P6.1. No download, hardware, driver or service action.
**Owner role:** model adapter engineer for P6.2a; qualification lead for P6.2b. **Separate reviewer role:** independent QA auditor and independent auditor; a different session, never the writer.
**Effort:** M-L, 5-8 sessions for P6.2a; M, 3-5 sessions for P6.2b.
**Observable pass:** one distinct second graph passes the same request, operator and backend contracts with oracle and resource evidence, and every expansion track has its own gate, owner and status.
**Stop:** a required runtime fork, a sidecar paired by proximity, an unowned or partial asset, or any bundled/inherited claim stops that track as `NOT_RUN` with the cell, blocker, owner and expiry named; `BLOCKED` is only the matching workflow status.
**Rollback:** retain the prior candidate and container; no native migration or model substitution.
**Evidence:** second-graph evidence note for P6.2a; qualification ledger for P6.2b, with one row per track.

## P6.2a — Release-envelope second-graph qualification (GPU rerun against the CPU oracle)

- **Deliverable:** one selected graph, Muse Glimmer 30B (dense, mixed quants, windowed attention) or Inkling-2-Mini (loop/SWA, GGUF or native), with identity, header coverage, container and sidecar coupling recorded. No pairing by filename or directory.
- **Test:** run the graph through the shared request, operator and backend contracts in a separate release-envelope rerun on the GPU product path compared against the independent CPU oracle; assert no forked generation loop and no model-specific placement logic. This P6.2a rerun consumes no P5.2 device-path second-graph evidence as credit, and none crosses back (O-REV-1).
- **Test:** quality, tool and error cases at the declared context floor and ceiling, with real EOS and the same tolerance policy as P6.1b.
- **Test:** apply the same resource algebra and sustained-performance method; record a per-graph verdict that transfers to no other family or container.

## P6.2b — Expansion qualification registry

- **Deliverable:** native container gate (index/shard identity and parity; GGUF evidence cannot satisfy it), vision embedding parity gate (projector embeddings and tokens vs reference, separate budget, partial tower refused), and speculative verifier-only differential gate (target output and tool events unchanged; acceptance is not quality).
- **Deliverable:** wider backlog and beyond-memory rows for product surfaces, multi-device, Flash-Next (~94 GB, 10/512) and DeepSeek (116.84 GB, 6/384); each is a separate admission test, and the partial 2/5 DeepSeek set is rejected.
- **Test:** each track is dispositioned independently; an unobserved track stays `NOT_RUN` with an owner.
- **Test:** a bundled or inherited claim is rejected and the affected tracks return to `NOT_RUN`.
