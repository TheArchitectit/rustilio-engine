# Design — product accelerator

## Decisions

1. **One runtime, explicitly selected GPU backends, each qualified on its own cell.** Product inference is GPU-only on open GGUF; the CPU is the test-phase numerical oracle only and is never a product backend, serving path or fallback, while RAM/SSD staging is allowed. Every accelerator implements the same contract; selection is explicit; each backend is qualified on its own cell with no cross-credit (D-REV-3), and no success, parity or quality claim rests on a substitute or a double (D-REV-2). The driver lane is not interchangeable with stock: a current same-cell nvdriver PASS is an additional hard requirement of every P5 qualification and never replaces the stock controls (D-REV-4). Failure is an error, never a silent substitution to CPU, another device, another driver or another backend.
2. **Stock driver first.** Order: safety approval → stock identity → stock fixture gate → real-model parity → transfer measurement. The stock fixture gate must PASS; a missing or nonpassing fixture always stops and no model step follows. The alternate kernel driver stays a separately approved track that is not implemented here; once approved, a current same-cell alternate PASS is required in addition to the stock controls and never replaces them (D-REV-4).
3. **A cell, not a device class.** Name ordinal, device, compute capability, UUID or PCI address, driver version and kind, runtime, toolkit, revision and commands; an unreadable field is NOT_RUN, never a default.
4. **Metadata is a candidate, not loader support.** Primary Qwen4 35B-A3B (38.58 GB, three hardlinks, 8/256 experts, SSM+attention, embedded nextn); the exact Qwen3.8 2B Q6_K artifact as calibration (never a generic small Qwen3); Glimmer 30B or Inkling-2-Mini as the second graph, device-path qualified in P5.2 with a separate release-envelope rerun on the GPU product path against the independent CPU oracle in product-release P6.2a and no cross-credit between the two (O-REV-1); Ling 8.41 GB is a separate MoE isolation test (not beyond memory); the ~94 GB and 116.84 GB packs are beyond-memory admission tests, DeepSeek requiring an engram manifest. Header evidence is not proof of completeness, fit, pairing or usable context.
5. **Measure transfer, plan splits.** Record bytes, counts, elapsed, achieved bandwidth and variance; vendor peak is a reference. A split needs a written plan and a rollback to the single-device product path; the CPU reference is the test-phase oracle of record, never a product fallback, and placement never changes silently.
6. **Negative tests stay off-device.** Prove failure with injected seams and CPU-only builds; never force a device failure, mismatch, reset or hang.
7. **Parity and gates are exact.** A same-artifact repeat run must reproduce exact deterministic token streams, stops and EOS. A CPU-versus-device comparison must match the reference token streams, stops, EOS and finite teacher-forced logits within a tolerance declared before the run and recorded in the parity ledger; with no approved tolerance the parity row is NOT_RUN (`BLOCKED: architect input (see evidence-governance-addenda)`) and no tolerance is invented. A gate result is only PASS, FAIL or NOT_RUN; BLOCKED is workflow status and maps to NOT_RUN with a named blocker, owner and expiry (never invented). A rollback preserves the failure record; it never rewrites a failure as NOT_RUN.
## Interfaces (proposed; not implemented)

- `Backend::identity() -> DeviceIdentity`; `Backend::prepare(&PreparedModel) -> Result<PreparedBackend, BackendError>`
- `DeviceIdentity { ordinal, name, compute_capability, uuid_or_pci, driver_kind, driver_version, runtime, toolkit }`
- `TransferStats { h2d_bytes, d2h_bytes, ops, elapsed, achieved_bandwidth, variance }`
- `SplitPlan { placement, peer_access, failure_policy, rollback }`
## Tradeoffs

- Trait-object dispatch costs an indirect call; static dispatch is faster but couples models to backends. UUID/PCI is stronger than an ordinal but not portable; unreadable fields become NOT_RUN.
- Per-cell records do not scale into a support matrix. Measured transfer costs more than quoting peak but is the only comparable figure; planning the split adds a review cycle but prevents silent placement.
## Served dense prefill (SL-0025 / PT-0026)

Keep one prepared graph and request-private candidate state. Separate prompt
projection batches from single-position decode. The last prompt token goes
through the head once. Advance recurrence and KV in prompt order; publish only
after the head succeeds. Bound scratch by the admitted chunk size, not by the
whole prompt. Reuse an activation quantization only across identical inputs,
geometry and precision. Do not reuse buffers until all consumers finish.

Bind the tied head's residency before reading its weights. An advertised
resident handle must exist and match shape. Test-only per-call support is not
residency. Count head reads after preparation separately from device transfers.
Profile synchronization and copies at projection boundaries before fusing
operations. Keep a deterministic reduction control for split reductions; a
matching first greedy token cannot establish logit parity.

## Non-claims and holds

No owned model has run on a device, no transfer figure exists, multi-device is unqualified, and H1 remains blocked and independent. Every step is a proposed future experiment on an approved host.
