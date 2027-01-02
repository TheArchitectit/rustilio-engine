# Sprint 01 — device qualification (P5.1)

**Goal:** turn one approved stock accelerator into a recorded qualification cell. **State:** proposed; self-authorized; no hardware step recorded in this change note. **Entry:** P0 and a named GPU host.

## P5.1a — qualification cell on an approved stock host

- **Entry / dependencies:** P0 and D-LI-05 (approved host, window, power-cycle authority, watchdog and restart alert); no driver install or load.
- **Owner / reviewer / effort:** owner role accelerator writer; reviewer role a separate independent auditor, never the writer; S, 1–2 writer-days plus the approved window.
- **Deliverables / tests:** a `docs/qa/` cell note with identity table, commands, exits, device-execution flag and stock fixture-gate result; NOT_RUN rows for unreadable fields.
- **Pass / stop:** pass — the note names approval, identity, revision and exits, and the stock fixture gate records PASS. Stop — a missing or nonpassing fixture, missing approval or window, no device, driver mismatch, or any non-zero gate; record and stop, no model step follows, never install, reset or retry into green.
- **Rollback:** withdraw the note; the host is unchanged, the failure record is preserved and never rewritten as NOT_RUN, and no claim survives.
- **Evidence:** `docs/qa/<date>-product-accelerator-qual-<cell>.md` with inspected/measured/inferred/NOT_RUN labels.

## P5.1b — real-model stock-device qualification

- **Entry / dependencies:** current same-cell P5.1a PASS (no NOT_RUN shortcut); P1.1 verified artifact identity; a P1.2 CPU reference for the calibration graph; P3.2a admission; P4.1 packed operators plus the calibration backend brought up here, not depending on P5.2; the exact Qwen3.8 2B Q6_K calibration artifact; no download and no model run here.
- **Owner / reviewer / effort:** owner role accelerator writer; reviewer role a separate independent auditor plus a parity-oracle reviewer; M, 2–4 writer-days plus a device window.
- **Deliverables / tests:** CPU-reference tokens and logits for the calibration graph on a pinned input; a stock-device prefill/decode comparison requiring exact deterministic same-artifact token streams, stops, EOS and finite teacher-forced logits at the predeclared tolerance; measured fit and usable context. The second graph is not part of calibration.
- **Pass / stop:** pass — calibration token streams, stops and EOS match the same-artifact CPU reference exactly, finite teacher-forced logits meet the predeclared tolerance, fit and context are measured, and the primary 38.58 GB model stays BEHAVIOR-PENDING. stop — any mismatch or other non-PASS gate, fit or admission failure, incomplete artifact, or a proposed quantization change to force a pass. Log the rung; no silent quality downgrade.
- **Rollback:** the failure record is preserved and never rewritten as NOT_RUN; the claim returns to FAIL or NOT_RUN as proven, and the CPU reference and prior cell stay unchanged.
- **Evidence:** QA note with raw logs, oracle comparison and the independent reviewer verdict.
