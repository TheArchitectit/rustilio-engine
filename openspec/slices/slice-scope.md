# Slice scope — self-contained claimable work units

**Generated-by:** hand-reviewed planning data. `scripts/slices-tracker.py` reads
the `Package:` and `Owned tasks:` lines below to count ticked/open task boxes per
slice. Requirement ids come from
[`requirement-map.md`](requirement-map.md); the task ids are the unchecked rows in
each package's `tasks.md`. Nothing here changes requirement text, ticks a box or
authorizes execution.

**What this records.** The registry (`registry.jsonl`) names each slice's
`change` package and its true `depends_on` edges. The briefs and package
`tasks.md` are shared across slices, so this file pins the exact slice scope:
which spec deltas, which task rows and which acceptance rows a claimant of that
slice owns, and the artifacts it consumes from its dependencies. A slice is
claimable and reviewable on this scope alone.

## SL-0001 (P0.1a) — package: product-evidence

- **Owned requirements:** product-evidence-08, product-evidence-01, product-evidence-02
- **Owned tasks:** 1.1, 1.2
- **Acceptance rows:** pin, provenance table, snapshot index and drift record complete; every fact names a path and revision; reviewer reproduces the pin and labels; no snapshot or docs-only tree used as baseline.
- **Consumed artifacts:** none (root).

## SL-0002 (P0.1b) — package: product-evidence

- **Owned requirements:** product-evidence-09, product-evidence-03, product-evidence-04
- **Owned tasks:** 1.3, 1.4
- **Acceptance rows:** every admitted row has identity and declared targets; hardlink aliases share one budget; reviewer finds no header-only or partial asset described as complete, fit, paired or usable.
- **Consumed artifacts:** SL-0001 baseline pin, provenance and evidence-class vocabulary.

## SL-0003 (P0.2a) — package: product-evidence

- **Owned requirements:** product-evidence-10, product-evidence-05, product-evidence-06, product-evidence-07, product-evidence-11, product-evidence-14
- **Owned tasks:** 2.1, 2.2
- **Acceptance rows:** reviewer classifies every sample record; every invalid case rejected (blank, SKIP, PASS without evidence, stale head, retry-to-green, NOT_RUN without a named blocker); no success claim rests on a double.
- **Consumed artifacts:** SL-0001 baseline ledger head/identity binding.

## SL-0004 (P0.2b) — package: product-evidence

- **Owned requirements:** product-evidence-12, product-evidence-13, product-evidence-15
- **Owned tasks:** 2.3, 2.4, 2.5
- **Acceptance rows:** task 2.5 reconciles all post-baseline class, attestation, double and tracked-input requirements; inventory complete; safety bounds explicit; claim matrix rejects unsupported claims; each scenario maps to a task and evidence row; reviewer PASS.
- **Consumed artifacts:** SL-0002 portfolio manifest and workload contracts; SL-0003 tri-state gate schema and claim rules.

## SL-0005 (P1.1) — package: product-core

- **Owned requirements:** product-core-02, product-core-03, product-core-04, product-core-05
- **Owned tasks:** 1.1a.1, 1.1a.2, 1.1a.3, 1.1b.1, 1.1b.2, 1.1b.3, 1.1b.4
- **Acceptance rows:** all fixtures green at the handed-off head; each candidate carries an identity record; both adapters expose one schema; post-staging failure leaves nothing registered; reviewer confirms no container branch reaches the runtime.
- **Consumed artifacts:** SL-0001 ledger head; SL-0002 manifest identity tuple; SL-0003 gate schema; SL-0004 P0 gate inventory.

## SL-0006 (P1.2) — package: product-core

- **Owned requirements:** product-core-06, product-core-07, product-core-08, product-core-01
- **Owned tasks:** 1.2a.1, 1.2a.2, 1.2a.3, 1.2b.1, 1.2b.2, 1.2b.3
- **Acceptance rows:** two interleaved sessions independent; unsupported dtype/layout returns a typed error; over-budget load rejected before allocation; both graphs agree exactly on tokens/stops/EOS and logits within the predeclared tolerance; no family branch in the runtime.
- **Consumed artifacts:** SL-0005 checked artifact view and identity; SL-0011 resource contract and admission budget.

## SL-0007 (P2.1) — package: product-loopback

- **Owned requirements:** product-loopback-04, product-loopback-05, product-loopback-06, product-loopback-07
- **Owned tasks:** 2.1a.1, 2.1a.2, 2.1a.3, 2.1a.4, 2.1a.5, 2.1a.6, 2.1a.7, 2.1b.1, 2.1b.2, 2.1b.3, 2.1b.4, 2.1b.5
- **Acceptance rows:** one corpus renders, stops and fails as declared on primary, second-graph and calibration packs; equal normalized JSON/SSE; exactly one SSE terminal marker; no undeclared reasoning or tool event accepted as success; pinned SDK matrix only.
- **Consumed artifacts:** SL-0006 graph state and request-owned state (carries SL-0005 identity); SL-0011 admission and context-tier contract.

## SL-0008 (P2.2) — package: product-loopback

- **Owned requirements:** product-loopback-01, product-loopback-02, product-loopback-03, product-loopback-08
- **Owned tasks:** 2.2a.1, 2.2a.2, 2.2a.3, 2.2a.4, 2.2a.5, 2.2a.6, 2.2b.1, 2.2b.2, 2.2b.3, 2.2b.4, 2.2b.5, 2.2c.1, 2.2c.2, 2.2c.3, 2.2c.4, 2.2c.5, 2.2c.6, 2.2c.7
- **Acceptance rows:** overlapping sessions return exact independent outputs on both graphs; cancellation at every boundary yields no success and no further decode; queue-full or over-budget rejected before allocation; state returns to the pre-test baseline; no throughput claim.
- **Consumed artifacts:** SL-0006 graph state/session contract; SL-0007 pack-scoped text/tool contract and limits manifest; SL-0011 admission/resource contract.

## SL-0009 (P3.1a) — package: product-measurement

- **Owned requirements:** product-measurement-01, product-measurement-06, product-measurement-07, product-measurement-09, product-measurement-10
- **Owned tasks:** 1.1, 1.2, 1.3, 1.4
- **Acceptance rows:** every cell field maps to an observation; no target set after data; single sample labelled smoke; cold/warm resolved only from the recorded inspection and threshold; token-cap stop disqualified from decode-throughput posting.
- **Consumed artifacts:** SL-0001 baseline pin/provenance; SL-0002 workload contracts (quality gates, targets, sample floors).

## SL-0010 (P3.1b) — package: product-measurement

- **Owned requirements:** product-measurement-02, product-measurement-05, product-measurement-08
- **Owned tasks:** 1.5, 3.1, 3.2
- **Acceptance rows:** each percentile recomputed from raw samples; drifted manifest rejected; every available cell recorded or an explicit NOT_RUN; quality stays separate from speed; no result called a support claim.
- **Consumed artifacts:** SL-0006 graph state; SL-0009 declared baseline, cell key and manifest template; SL-0011 resource contract/envelope.

## SL-0011 (P3.2a) — package: product-measurement

- **Owned requirements:** product-measurement-03, product-measurement-11, product-measurement-12
- **Owned tasks:** 2.1, 2.2, 2.3, 2.4, 2.5, 2.7
- **Acceptance rows:** every tier and state term has an observed or explicitly unknown source; fit, exact boundary and overcommit cases reproduce; Qwen4 three-hardlink dedupe; logical bytes never offered as physical demand.
- **Consumed artifacts:** SL-0002 portfolio manifest identity tuple and workload classes.

## SL-0012 (P3.2b) — package: product-measurement

- **Owned requirements:** product-measurement-04, product-measurement-13
- **Owned tasks:** 2.6, 2.8
- **Acceptance rows:** every counter has a named observation point; same-inode two-path and shared-page-cache cases reproduce; long-context step re-evaluated; a missing counter rejects instead of reading zero.
- **Consumed artifacts:** SL-0006 graph state; SL-0011 resource algebra; SL-0013 a P4.1 allocation and ranges (carries SL-0005 identity).

## SL-0013 (P4.1) — package: product-efficiency

- **Owned requirements:** product-efficiency-01, product-efficiency-02, product-efficiency-03
- **Owned tasks:** 4.1a.1, 4.1a.2, 4.1a.3, 4.1a.4, 4.1a.5, 4.1b.1, 4.1b.2, 4.1b.3, 4.1b.4, 4.1b.5
- **Acceptance rows:** every requirement has a named test; descriptor negatives reject before read; each supported quant family matches the CPU oracle; over-budget scratch fails before allocation; repeated calls show no hidden growth.
- **Consumed artifacts:** SL-0005 artifact identity/descriptor and P0 gate integrity; SL-0009 benchmark cell and pinned oracle ranges; SL-0011 scratch/tier budget.

## SL-0014 (P4.2) — package: product-efficiency

- **Owned requirements:** product-efficiency-04, product-efficiency-05, product-efficiency-06, product-efficiency-07, product-efficiency-08, product-efficiency-09, product-efficiency-10, product-efficiency-11, product-efficiency-12
- **Owned tasks:** 4.2a.1, 4.2a.2, 4.2a.3, 4.2a.4, 4.2a.5, 4.2a.6, 4.2a.7, 4.2a.8, 4.2a.9, 4.2a.10, 4.2b.1, 4.2b.2, 4.2b.3, 4.2b.4
- **Acceptance rows:** every requirement has a named test; plan emitted before allocation; bytes reconcile with the resource contract; counters reproduce reported locality; gathers match the independent reference without whole-table promotion; reject/fallback explicit.
- **Consumed artifacts:** SL-0006 graph state and admission; SL-0011 resource contract; SL-0013 audited packed-operator allocation and ranges.

## SL-0015 (P5.1a) — package: product-accelerator

- **Owned requirements:** product-accelerator-14, product-accelerator-05, product-accelerator-06, product-accelerator-15, product-accelerator-16, product-accelerator-17, product-accelerator-07, product-accelerator-08
- **Owned tasks:** 1.1, 1.2, 1.3, 1.4, 1.5
- **Acceptance rows:** the cell note names approval, identity, revision and exits, and the stock fixture gate records PASS; a missing or nonpassing fixture, approval or window stops with no model step; no driver install/reset/retry into green.
- **Consumed artifacts:** SL-0003 tri-state gate schema and no-weakening rule (host approval is D-LI-05, not a P0.1/P0.2b artifact).

## SL-0016 (P5.1b) — package: product-accelerator

- **Owned requirements:** product-accelerator-10, product-accelerator-02, product-accelerator-03, product-accelerator-04, product-accelerator-13
- **Owned tasks:** 2.1, 2.2, 2.3, 2.4, 2.5, 2.6
- **Acceptance rows:** calibration token streams, stops and EOS match the same-artifact CPU reference exactly; finite teacher-forced logits meet the predeclared tolerance; fit and context measured; the primary model stays BEHAVIOR-PENDING; any mismatch is FAIL.
- **Consumed artifacts:** SL-0015 same-cell P5.1a PASS; SL-0005 verified artifact identity; SL-0006 CPU reference; SL-0011 admission; SL-0013 packed operators and calibration backend.

## SL-0017 (P5.2) — package: product-accelerator

- **Owned requirements:** product-accelerator-09, product-accelerator-01, product-accelerator-11, product-accelerator-12
- **Owned tasks:** 3.1, 3.2, 3.3, 3.4, 3.5, 3.6, 4.1, 4.2, 4.3
- **Acceptance rows:** GPU-only selection rejects a CPU-only build without substitution; primary-model parity exact within tolerance and this same-cell P5.2 primary qualification is mandatory before P6.1; transfer reports bytes, counts, bandwidth and variance; second graph labelled separately as a device-path result with no P6.2a credit; split plan and single-device rollback recorded before execution with a NOT_RUN split.
- **Consumed artifacts:** SL-0016 P5.1b PASS; SL-0006 CPU parity; SL-0013 packed operators; SL-0014 residency plan.

## SL-0018 (P6.1) — package: product-release

- **Owned requirements:** product-release-04, product-release-05, product-release-06, product-release-07
- **Owned tasks:** 1.1, 1.2, 1.3, 1.4, 2.1, 2.2, 2.3, 2.4
- **Acceptance rows:** candidate has pinned identity, complete manifest and tested controls; every quality, tool, error, sustained-performance and envelope gate PASS on the declared cell; any missing measured cell or failed gate stops the track as NOT_RUN with cell, blocker, owner and expiry.
- **Consumed artifacts:** all P0–P4 evidence: SL-0001…SL-0014 (see `dep_notes` in the registry); measured P5 through SL-0017 (P5.2, which carries SL-0016 and SL-0015) is mandatory before P6.1 because product inference is GPU-only on open GGUF (D-LI-06 resolved for the GPU requirement); the CPU is a test-phase oracle only, with no CPU product backend, serving or fallback.

## SL-0019 (P6.2a) — package: product-release

- **Owned requirements:** product-release-01, product-release-03
- **Owned tasks:** 3.1, 3.2, 3.3, 3.4
- **Acceptance rows:** one second graph passes the shared request, operator and backend contracts in a separate release-envelope rerun on the GPU product path compared against the independent CPU oracle, with its own gate; no forked generation loop or model-specific placement; no credit from the P5.2 device-path second graph and no cross-credit back (O-REV-1); per-graph verdict transfers to no other family or container.
- **Consumed artifacts:** SL-0018 P6.1 release candidate and measured core evidence.

## SL-0020 (P6.2b) — package: product-release

- **Owned requirements:** product-release-02
- **Owned tasks:** 4.1, 4.2, 4.3, 4.4, 4.5
- **Acceptance rows:** native-container, vision-embedding and speculative-verifier tracks are each dispositioned independently; an unobserved track stays NOT_RUN with an owner; a bundled or inherited claim is rejected.
- **Consumed artifacts:** SL-0019 P6.2a second-graph release-envelope qualification.

## SL-0021 (P6.3) — package: minicpm5-packed-moe

- **Owned requirements:** minicpm5-packed-moe-01, minicpm5-packed-moe-02
- **Owned tasks:** 1.1, 1.2, 1.3, 1.4, 1.5
- **Acceptance rows:** the pinned MiniCPM5-15B-A2.5B GGUF indexes with alignment, bounds and overlap checks against an independent reader; the layer-one routed transform over the separate Q4_K gate/up and Q6_K down expert spans reproduces the reference top-16 sigmoid-weighted selection, normalized weights and combined output within tolerance, and fails closed on unavailable ranges and non-finite inputs; evidence `evidence/pt0022-real-ranges.md`.
- **Consumed artifacts:** the provider-pinned MiniCPM5 pack (repo commit, file, byte count, LFS digest) as the real-range oracle.

## SL-0022 (P6.4) — package: qwen36-local-chat-api

- **Owned requirements:** qwen36-local-chat-api-04
- **Owned tasks:** 1.1, 1.2, 1.3, 1.4, 1.5
- **Acceptance rows:** GET `/v1/models` returns `object: "list"` carrying exactly the bound model id without opening a backend; GET `/v1/models/<bound id>` returns the single model object and any other id a `model_not_found` client error; non-GET methods are refused with `method_not_allowed` advertising `Allow: GET` and remote callers keep the existing `local_only` refusal; the loopback suite carries the route matrix and a zero-backend assertion.
- **Consumed artifacts:** the loopback chat route and its local-client guard from the earlier qwen36-local-chat-api work.

## SL-0023 (P6.5) — package: minicpm5-packed-moe

- **Owned requirements:** minicpm5-packed-moe-03
- **Owned tasks:** 2.1, 2.2, 2.3, 2.4, 2.5
- **Acceptance rows:** bind the verified pack, compare the graph and prove the served path separately from the CPU reference.

## SL-0024 (P6.6) — package: qwen36-local-chat-api

- **Owned requirements:** qwen36-local-chat-api-05, qwen36-local-chat-api-06
- **Owned tasks:** 3.1, 3.2, 3.3, 3.4, 3.5, 3.6
- **Acceptance rows:** enforce the remaining context, answer control requests during inference, and recover from retryable overload.

## SL-0025 (P5.2b) — package: product-accelerator

- **Owned requirements:** product-accelerator-18
- **Owned tasks:** 4.1, 4.2, 4.3, 4.4, 4.5
- **Acceptance rows:** TK-0124 through TK-0128 describe batched prefill, not the separate split-plan tasks. Parity alone is not a latency result.

## SL-0026 (P5.2c) — package: product-accelerator

- **Owned requirements:** product-accelerator-19
- **Owned tasks:** 5.1, 5.2, 5.3
- **Acceptance rows:** prove bounded full-tile reads, pooled scratch and deterministic quantization. Do not infer device results from default tests.

## SL-0027 (P0.3c) — package: validator-conformance-corrections

- **Owned requirements:** validator-conformance-corrections-01
- **Owned tasks:** 2.3, 2.4, 2.5
- **Acceptance rows:** compare `product-loopback-08` and `qwen36-local-chat-api-02` before and after restructuring, including their refusal cases. Record strict validation with the pinned CLI; no runtime ownership transfers.

## SL-0028 (P0.4a) — package: product-evidence

- **Owned requirements:** product-evidence-16
- **Owned tasks:** 6.1, 6.2, 6.3
- **Acceptance rows:** product-evidence-16 is proven by PT-0029's reviewed evidence; no device result is claimed from the default check path.

## SL-0029 (P0.4b) — package: product-evidence

- **Owned requirements:** product-evidence-17
- **Owned tasks:** 7.1, 7.2
- **Acceptance rows:** product-evidence-17 is proven by PT-0030's reviewed evidence; no device result is claimed from the default check path.

## SL-0030 (P4.3) — package: product-efficiency

- **Owned requirements:** product-efficiency-13
- **Owned tasks:** 8.1, 8.2
- **Acceptance rows:** product-efficiency-13 is proven by PT-0031's reviewed evidence; no device result is claimed from the default check path.

## SL-0031 (P5.2d) — package: product-accelerator

- **Owned requirements:** product-accelerator-20
- **Owned tasks:** 9.1, 9.2
- **Acceptance rows:** product-accelerator-20 is proven by PT-0032's reviewed evidence; no device result is claimed from the default check path.

## SL-0032 (P5.3) — package: product-accelerator

- **Owned requirements:** product-accelerator-21
- **Owned tasks:** 10.1, 10.2, 10.3, 10.4, 10.5
- **Acceptance rows:** product-accelerator-21 is proven by PT-0033's reviewed evidence on the device; this project is research, any internal use is for research, and all use of the model is subject to the end user's licence agreement with the model's creator.

## SL-0033 (P6.6) — package: minicpm5-packed-moe

- **Owned requirements:** minicpm5-packed-moe-04
- **Owned tasks:** 3.1, 3.2
- **Acceptance rows:** minicpm5-packed-moe-04 is proven by PT-0034's reviewed evidence on the pinned publisher file; no speed claim.

## SL-0034 (P0.5) — package: product-evidence

- **Owned requirements:** product-evidence-18
- **Owned tasks:** 10.1, 10.2, 10.3
- **Acceptance rows:** product-evidence-18 is proven by PT-0035's reviewed evidence; no device result is claimed.

## SL-0035 (P0.6) — package: product-evidence

- **Owned requirements:** product-evidence-19
- **Owned tasks:** 11.1, 11.2
- **Acceptance rows:** product-evidence-19 is proven by PT-0036's reviewed evidence; no device result is claimed.

## SL-0036 (P0.7) — package: product-evidence

- **Owned requirements:** product-evidence-20
- **Owned tasks:** 12.1, 12.2
- **Acceptance rows:** product-evidence-20 is proven by PT-0037's reviewed evidence: the advisory check reports no serde_json, tiny_http or paste finding, the lockfile carries the fixed versions and the maintained replacement, and no advisory is ignored.

## SL-0037 (P0.8) — package: product-evidence

- **Owned requirements:** product-evidence-21
- **Owned tasks:** 13.1
- **Acceptance rows:** product-evidence-21 is proven by PT-0038's reviewed evidence: the licence file and model card are quoted, and the project's research use is recorded.

## SL-0038 (P6.2e) — package: product-release

- **Owned requirements:** product-release-08
- **Owned tasks:** 5.1, 5.2, 5.3
- **Acceptance rows:** product-release-08 is proven by PT-0039's reviewed evidence on a clean host account: install, start, stop, restart, upgrade and missing-configuration refusal, with no reboot and no driver change.

## SL-0039 (P1.3) — package: product-core

- **Owned requirements:** product-core-09
- **Owned tasks:** 4.1, 4.2, 4.3, 4.4, 4.5
- **Acceptance rows:** product-core-09 is proven by PT-0040's reviewed evidence: the same tests pass before and after the split, with no call site and no test changed; no device result is claimed.

## SL-0040 (P0.9) — package: product-evidence

- **Owned requirements:** product-evidence-22
- **Owned tasks:** 14.1, 14.2
- **Acceptance rows:** product-evidence-22 is proven by PT-0041's reviewed evidence: the two-clone protocol suite shows a 24-hour stale release and an audited lead override, and the PT-0016 override is recorded with its reason.

## SL-0041 (P0.10) — package: product-evidence

- **Owned requirements:** product-evidence-23
- **Owned tasks:** 15.1, 15.2
- **Acceptance rows:** product-evidence-23 is proven by PT-0042's reviewed evidence: dependent partitions are claimable in either order, an unknown dependency is reported without blocking, and an explicit blocker still holds.

## SL-0042 (P5.2e) — package: product-accelerator

- **Owned requirements:** product-accelerator-22
- **Owned tasks:** 16.1, 16.2, 16.3
- **Acceptance rows:** product-accelerator-22 is proven by PT-0043's reviewed evidence: a measured baseline, one or more kept optimizations with same-cell before/after numbers and passing correctness suites, and recorded negative results.

## SL-0043 (P6.2f) — package: product-release

- **Owned requirements:** product-release-09
- **Owned tasks:** 6.1, 6.2, 6.3, 6.4
- **Acceptance rows:** product-release-09 is proven by PT-0044's reviewed evidence: the loopback page and API show every setting and provenance, valid changes persist atomically and apply on restart, invalid or foreign requests change nothing, and explicit settings are not rewritten by auto tuning.

## SL-0044 (P4.4) — package: product-efficiency

- **Owned requirements:** product-efficiency-14
- **Owned tasks:** 9.1, 9.2, 9.3, 9.4, 9.5
- **Acceptance rows:** product-efficiency-14 is proven by PT-0045's reviewed evidence: exact demotion/promotion, reconciled per-tier counters, tiered preparation and per-token reads, fail-closed SSD behavior and parity with the tier on and off.

## SL-0045 (P4.5) — package: product-efficiency

- **Owned requirements:** product-efficiency-15
- **Owned tasks:** 10.1, 10.2, 10.3, 10.4
- **Acceptance rows:** product-efficiency-15 is proven by PT-0046's reviewed evidence: exact output rows for the streamed tensors against the all-device path, streamed reads in the RAM and SSD counters and the admitted device set in the plan; no device result or qualification is claimed.

## SL-0046 (P4.6) — package: product-efficiency

- **Owned requirements:** product-efficiency-16
- **Owned tasks:** 11.1, 11.2, 11.3
- **Acceptance rows:** product-efficiency-16 is proven by PT-0047's reviewed evidence: the Qwen3.6 adapter's artifact reads pass through the shared tiered cache and are counted in the same RAM and SSD counters as the Qwen3.8 path; no device result is claimed.

## SL-0047 (P4.7) — package: product-efficiency

- **Owned requirements:** product-efficiency-17
- **Owned tasks:** 12.1, 12.2, 12.3
- **Acceptance rows:** product-efficiency-17 is proven by PT-0048's reviewed evidence: one request's RAM and SSD delta reconciles with the cumulative counters, and the read-ahead fill stays inside the declared window with no whole-table promotion; no device result is claimed.


## SL-0048 (P5.2f) — package: product-accelerator

- **Owned requirements:** product-accelerator-23
- **Owned tasks:** 17.1, 17.2, 17.3
- **Acceptance rows:** product-accelerator-23 is proven by PT-0049's reviewed evidence: the engine-parity class row and the strict exact-F32 row both pass on a supervised cell with the pinned artifact, and the anchor identities are recorded beside the digests; no qualification, speed or support claim is made.


## SL-0049 (P5.2g) — package: minicpm5-packed-moe

- **Owned requirements:** minicpm5-packed-moe-05
- **Owned tasks:** 18.1, 18.2, 18.3
- **Acceptance rows:** minicpm5-packed-moe-05 is proven by PT-0050's reviewed evidence: a served MiniCPM5 request on a supervised cell prints the backend it declared, its placement set and the staging tier's state, and a device declaration the prepared graph cannot honour is refused by name; no qualification, speed, fit or support claim is made.
