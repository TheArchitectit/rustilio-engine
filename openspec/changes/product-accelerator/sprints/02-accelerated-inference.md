# Sprint 02 — accelerated inference (P5.2)

**Goal:** make the accelerator an explicitly selected, parity-gated backend, qualified per cell, with measured transfer and a declared split plan. **State:** proposed; self-authorized; no device step in this change. **Entry:** P5.1b PASS; P4 and P1.2 landed.

## P5.2a — explicitly selected backend, parity and transfer

- **Entry / dependencies:** P5.1b PASS on the qualified cell; P4.1 packed operators; P4.2 residency; P1.2 CPU parity; P3.2 resource contract.
- **Owner / reviewer / effort:** owner role backend writer; reviewer role a separate independent auditor plus parity-oracle reviewer; L, 5–8 writer-days plus a device window.
- **Deliverables / tests:** one GPU backend contract with explicit selection and identity report; off-device CPU-only rejection with no CPU product backend, serving or fallback; injected-seam failure tests; parity for the primary model (calibration was gated in P5.1b) and a separate second-graph device-path record that is not P6.2a credit; a per-cell transfer table.
- **Pass / stop:** pass — the CPU-only build rejects without substitution, the primary model's exact deterministic same-artifact token streams, stops, EOS and finite teacher-forced logits match within the predeclared tolerance, transfer reports bytes, counts, bandwidth and variance, and the second graph is labelled separately; this same-cell P5.2 primary qualification is mandatory before P6.1 (D-LI-06 resolved for the GPU requirement). stop — parity mismatch or any other non-PASS gate, silent CPU substitution, an estimate presented as measured, or a proposal to trigger a negative test on a device. Stop and record; never force a device failure. A gate result is PASS, FAIL or NOT_RUN only; BLOCKED is workflow status mapped to NOT_RUN with a named blocker, owner and expiry.
- **Rollback:** keep selection explicit, revert the contract or feature, leave the CPU oracle untouched (it is a test-phase reference, never a product fallback), and preserve the failure record; return any claim to FAIL or NOT_RUN as proven, never rewrite a failure as NOT_RUN.
- **Evidence:** backend note, QA note, transfer table and the independent reviewer verdict.

## P5.2b — multi-device split plan and rollback

- **Entry / dependencies:** P5.2a green; single-device parity and transfer evidence; P4.2 residency; owner decision on split scope.
- **Owner / reviewer / effort:** owner role backend writer; reviewer role a separate independent auditor plus the owner decision holder; M, 3–5 writer-days, planning only.
- **Deliverables / tests:** a split plan naming placement, peer-access assumptions and failure handling; an explicit single-device rollback (the CPU oracle is the test-phase reference of record, never a product fallback); a 2/5 admission reject test for the beyond-memory packs (DeepSeek 116.84 GB requires an engram manifest; Ling 8.41 GB is a MoE isolation test, not beyond memory); a NOT_RUN split record.
- **Pass / stop:** pass — plan and rollback recorded before execution, the split NOT_RUN with a named blocker, owner and expiry, no silent placement, and Flash-Next ~94 GB and DeepSeek 116.84 GB kept as separate rejects; stop — the plan needs an unqualified device, proposes a device negative test, or claims a split result without single-device parity. Stop and record.
- **Rollback:** withdraw the plan; the single device remains the only qualified product placement, the CPU reference remains the test-phase oracle of record and never a product fallback, and any failure record is preserved rather than rewritten as NOT_RUN.
- **Evidence:** plan document, owner decision record and the independent reviewer verdict.

## Served dense prefill (PT-0026)

Scope: SL-0025, product-accelerator-18 only. No new hardware authorization.

1. TK-0124: predeclare the model and tokenizer hashes, build, backend, cache
   conditions, prompt IDs and sample floor. Capture baseline from real served
   requests at 512, 1024 and 2048 tokens. Separate preparation, queue, prompt
   processing and client first-token time. Missing intervals are not zero.
2. TK-0125: count launches, synchronizations, scratch allocations, packed bytes
   read and transfers by operator. Optimize one measured bottleneck at a time:
   head residency, reusable packed tiles, then device-local intermediates.
3. TK-0126: first compare fresh and reused sessions on the same path in both
   orders. With one token no prefix batch executes. Compare quantized codes,
   scales, projection outputs, recurrent and KV state at the first differing
   block before attributing a cause. Cover full tiles and tails, including
   prompt lengths 8/9/10 and 512/513/514 for the separately scored last token.
   Preserve the full pinned case, original tolerances and independent oracle.
   Stop at EOS; never require every generated token to be EOS.
4. TK-0127: after parity, compare the actual server path against the matched
   baseline. Keep the long CPU oracle separate from device timing. Reject
   malformed length lists, missing rows, wrong backends and stale results.
5. TK-0128: retain raw samples, exits and provenance, including negative results.
   Report p50/p95 TTFT with n only when adequately sampled. No qualifying speed
   result on parity failure or source drift. Roll back the candidate optimization,
   not the gate; submit the exact tree for independent review.
