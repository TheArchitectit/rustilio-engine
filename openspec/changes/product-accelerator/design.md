# Design — product accelerator

## Decisions

1. **One runtime, interchangeable backends.** CPU is the numerical reference; every accelerator implements the same contract; selection is explicit; failure is an error, never a silent substitution to CPU, another device or another driver.
2. **Stock driver first.** Order: safety approval → stock identity → stock fixture gate → real-model parity → transfer measurement. The stock fixture gate must PASS; a missing or nonpassing fixture always stops and no model step follows. The alternate kernel driver is an independent HOLD, not a prerequisite, and is not implemented here.
3. **A cell, not a device class.** Name ordinal, device, compute capability, UUID or PCI address, driver version and kind, runtime, toolkit, revision and commands; an unreadable field is NOT_RUN, never a default.
4. **Metadata is a candidate, not loader support.** Primary Qwen4 35B-A3B (38.58 GB, three hardlinks, 8/256 experts, SSM+attention, embedded nextn); the exact Qwen3.8 2B Q6_K artifact as calibration (never a generic small Qwen3); Glimmer 30B or Inkling-2-Mini as the second graph, qualified only in P5.2; Ling 8.41 GB is a separate MoE isolation test (not beyond memory); the ~94 GB and 116.84 GB packs are beyond-memory admission tests, DeepSeek requiring an engram manifest. Header evidence is not proof of completeness, fit, pairing or usable context.
5. **Measure transfer, plan splits.** Record bytes, counts, elapsed, achieved bandwidth and variance; vendor peak is a reference. A split needs a written plan and a rollback to single device or CPU; placement never changes silently.
6. **Negative tests stay off-device.** Prove failure with injected seams and CPU-only builds; never force a device failure, mismatch, reset or hang.
7. **Parity and gates are exact.** Parity accepts only exact deterministic same-artifact token streams, stops, EOS and finite teacher-forced logits within a tolerance declared before the run. A gate result is only PASS, FAIL or NOT_RUN; BLOCKED is workflow status and maps to NOT_RUN with a named blocker, owner and expiry (never invented). A rollback preserves the failure record; it never rewrites a failure as NOT_RUN.
## Interfaces (proposed; not implemented)

- `Backend::identity() -> DeviceIdentity`; `Backend::prepare(&PreparedModel) -> Result<PreparedBackend, BackendError>`
- `DeviceIdentity { ordinal, name, compute_capability, uuid_or_pci, driver_kind, driver_version, runtime, toolkit }`
- `TransferStats { h2d_bytes, d2h_bytes, ops, elapsed, achieved_bandwidth, variance }`
- `SplitPlan { placement, peer_access, failure_policy, rollback }`
## Tradeoffs

- Trait-object dispatch costs an indirect call; static dispatch is faster but couples models to backends. UUID/PCI is stronger than an ordinal but not portable; unreadable fields become NOT_RUN.
- Per-cell records do not scale into a support matrix. Measured transfer costs more than quoting peak but is the only comparable figure; planning the split adds a review cycle but prevents silent placement.
## Non-claims and holds

No owned model has run on a device, no transfer figure exists, multi-device is unqualified, and H1 remains blocked and independent. Every step is a proposed future experiment on an approved host.
