# Tasks — P4

P4.1a: [entry and synthetic fixture evidence](evidence/p41a.md) and [independent review](reviews/p41a-packed-descriptors.md). Checkboxes are reserved for independent audit.

- [ ] 4.1a.1 Record the P0, P1.1, P3.1a and P3.2a entry evidence: pinned pack identity, resource contract and benchmark cell for this sprint.
- [ ] 4.1a.2 Define the immutable `TensorDescriptor` fields (quant/dtype, block, shape, offset, length, alignment, hash).
- [ ] 4.1a.3 Implement ingest checks against the inspected file and reject overlap, truncation and misalignment before any read.
- [ ] 4.1a.4 Add negative fixtures for truncated, overlapping, misaligned and label-mismatched descriptors; cross-check with an independent reader.
- [ ] 4.1a.5 Prove the descriptor set is stable across two loads and cannot be mutated by request state.
- [ ] 4.1b.1 Build the capability table mapping each supported quant family and block layout to one operator.
- [ ] 4.1b.2 Compare each declared family to the independent CPU oracle on pinned ranges.
- [ ] 4.1b.3 Exercise a heterogeneous per-tensor mixed-quant model without reinterpreting labels.
- [ ] 4.1b.4 Declare each operator's scratch bound per shape and fail before allocation when the bound or tier budget is exceeded.
- [ ] 4.1b.5 Record P4.1 evidence rows in traceability and dispatch a separate reviewer.
- [ ] 4.2a.1 Record the P1.2 admission, P4.1 and P3.2 entry evidence.
- [ ] 4.2a.2 Emit a per-tier placement plan before allocation for the Qwen4 lead cell and the small calibration cell.
- [ ] 4.2a.3 Reconcile the per-tier byte ledger with the P3.2a resource contract.
- [ ] 4.2a.4 Define route order and a bounded read-ahead window; instrument segment hit/miss and byte counters.
- [ ] 4.2a.5 Run the Flash-Next and DeepSeek plans as reject cases; keep the 2/5 engram-table partial set separate.
- [ ] 4.2a.6 Resolve each gathered row to a checked table/row/byte range; fetch through a bounded page window or an ingest-verified mapped range; reject out-of-range or padding rows before read; prove no whole-table promotion by default.
- [ ] 4.2a.7 Compare pinned gathers with an independent row reference, including repeated and out-of-range ids; record distinct rows touched separately from total row requests.
- [ ] 4.2a.8 Record logical rows and bytes, physical bytes, hits and misses, and cold-versus-warm amplification per route; label absolute traffic as cache-dependent and report the ratio.
- [ ] 4.2a.9 Declare separate expert-bank and row-table policies with per-bank read-ahead and per-table coalescing windows; test that changing one leaves the other's configuration unchanged; measure any shared-cache effects on both sets of counters.
- [ ] 4.2a.10 Exercise the gather policy against Qwen4 lead-cell geometry and Flash-Next declared geometry without allocation or whole-table promotion; keep the Flash-Next full plan a reject.
- [ ] 4.2b.1 Place cancellation checks at segment boundaries; test mid-route cancel and allocation release.
- [ ] 4.2b.2 Account spill and re-read bytes; test post-admission overrun fallback versus reject.
- [ ] 4.2b.3 Prove fallback never substitutes precision or layout; verify two interleaved sessions keep separate plans and counters.
- [ ] 4.2b.4 Record P4.2 evidence rows and open gaps, then dispatch the independent audit.

## P4.3 — Tier plan enforcement (row product-efficiency-13)

- [ ] 8.1 Make TierPlan device bytes known or unknown instead of a pinned zero, with the admission threshold derived from the admitted tier budgets.
- [ ] 8.2 Bound every segment by the artifact and require the set to sum to it before placement.

## P4.4 — RAM and SSD tiers serve the resident path (row product-efficiency-14)

- [ ] 9.1 Add an SSD tier seam to the RAM cache: demote evicted ranges, promote on re-read and count per-tier bytes and events.
- [ ] 9.2 Implement the file-backed SSD store with a byte ceiling, fail-closed writes and exact byte tests.
- [ ] 9.3 Route preparation and per-token reads through the tiered source, with `ssd_path` and `ssd_bytes` settings and plan accounting.
- [ ] 9.4 Prove parity with the tier on and off, reconcile the counters and record the served-path evidence.
- [ ] 9.5 Update the README and record the remaining device and NVMe gaps; no qualification is claimed.
