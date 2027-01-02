# P0.2b safety envelope — bounds, pre-GPU checklist and driver HOLD

**Status:** P0.2b working record; it authorizes no execution. No task box is
ticked by this file.
**Package:** `product-evidence` under `local-inference-2026`.
**Recorded:** 2026-12-27, at the P0.2b working head (base
`87b52e4873914743192588f0c2b6be2e1fe49a1e`).
**Companions:** [gate-registry.md](gate-registry.md) and the owner record in
[decisions.md](decisions.md) Section 8.
**Scope:** a documentation safety record. It sets the bounds every later
execution record must satisfy and the checklist that must be met before any GPU
step. It is not an approval, a window, a support claim or a measurement.

---

## 1. Bounds in force now (P0.2b)

| Bound | State | What it rules out |
| --- | --- | --- |
| LLMs off | in force | No model weights are loaded, interpreted or executed. A bounded header read is not a model run; P0.2b reads no weight body because it reads no model at all. |
| No device or driver action | in force | No GPU probe, no `nvidia-smi`, no device open, no driver install, module load, unload or reset, no VFIO dispatch and no CI dispatch. |
| No negative test on a device | in force | Refusal, malformed-input and error-boundary tests stay offline and are proven with fakes or injected sources. A device is never opened to observe a refusal. |
| No model read or run | in force | No checkpoint is read, opened or tokenized in P0.2b. The separately authorized P0.1b identity digest pass is not repeated or extended here. |
| No download | in force | No model, tokenizer, sidecar, corpus, package or tool is fetched. |
| No host mutation | in force | The tracked tree and the operator's host are unchanged by this record; the no-host-mutation rule (`drv-sel-06`) holds. |
| Tracked text only | in force | Every recorded claim is sanitized: no hostnames, usernames, personal paths, serials, private addresses or hardware topology. Operational detail belongs to infra-info, never to the tracked tree. |

These bounds are the P0 evidence constraint from
[design.md](design.md) Decision 6 and [gate-contract.md](gate-contract.md)
Section 3.1; this record repeats them for P0.2b and adds the pre-GPU checklist.

---

## 2. Future authorization

Any work that would load a driver or a device, run a model, download an asset
or dispatch CI is **outside P0** and stays `NOT_RUN` with its named blocker. It
must have a separately recorded authorization before it can even be planned.
Authorization is per class and per window: a record for one cell, window or
device never authorizes another, and a stock-driver run never authorizes the
alternate driver.

The owner rulings in Section 5 supply the GPU cell, the supervised-window
condition and the alternate-driver HOLD. They do **not** schedule a window,
sign the checklist, authorize a model run or admit a support claim. A window is
authorized only when a dated record names the cell, the supervised window and
the person or role supervising it, and the pre-GPU checklist below is recorded
as satisfied for that window.

---

## 3. Pre-GPU checklist

Every line must hold for the exact window before any device step starts. A
missing line stops the step; it is recorded `NOT_RUN` with its blocker, owner
role and expiry (or the architect-input placeholder), never skipped into a
green.

- [ ] **C1 — Cell and ruling.** The cell is the 16 GiB Ada product-qualification
  cell of O-REV-9 (D-LI-05); its class is named in the cell note. No other GPU
  or cell is substituted, and the research-control cell is never cross-credited
  (D-REV-3).
- [ ] **C2 — Supervised window.** A dated approval names the supervised window,
  the supervising role physically present, the power-cycle authority, the
  watchdog and the restart alert. Unsupervised, unattended or ad-hoc execution
  is refused.
- [ ] **C3 — Single assigned GPU, executed bare metal.** Exactly one GPU is
  assigned and the run executes bare metal on the approved machine that owns
  it, with the display on the integrated GPU (owner record Section 13; the
  earlier disposable-guest requirement is retired). Bare-metal multi-GPU work
  stays forbidden, and no container, VM or passthrough guest is a run target.
  No other workload may share the cell.
- [ ] **C4 — Stock driver identity.** The stock driver kind and version are
  recorded from the running engine process at window start and re-checked at
  handoff. A
  driver install, module load, unload or reset happens only inside the approved
  window; none is part of P0.2b.
- [ ] **C5 — Source identity.** The upstream source identity is refreshed and
  recorded at run start with `python3 -B scripts/check-nvdriver.py` on the
  explicit per-session clean clone, and the run-start SHA is re-verified at
  handoff with `--expect <run-start-sha>`. Drift invalidates the window and
  requires a new run start. No SHA is pinned, committed or vendored.
- [ ] **C6 — Engine head and fixtures.** The engine head is pinned and recorded.
  The stock fixture gate runs first; a missing or non-passing fixture stops the
  window with no model step, and the failure is preserved.
- [ ] **C7 — Offline negatives only.** The refusal and error-boundary paths are
  proven offline with fakes or injected sources before the window. No negative
  driver test is ever run on the device.
- [ ] **C8 — Reference and tolerance predeclared.** The same-artifact CPU
  reference, the comparison method and the tolerance are recorded before the
  device result. No tolerance, corpus or target is changed after seeing data.
- [ ] **C9 — No download, no unrecorded model.** The window downloads nothing.
  The exact model identity is the pinned manifest identity; a model step needs
  its own authorization, and no header-only or partial row is run.
- [ ] **C10 — Evidence capture and sanitization.** Raw output is captured to a
  fresh temporary log and summarized into the cell note with the cell class,
  O-REV-9, the engine head and the command exits. The tracked note carries no
  hostname, username, personal path, serial, private address or topology.
- [ ] **C11 — Abort and rollback.** Any non-zero gate, missing approval or
  window, identity drift, driver mismatch, device loss or non-passing fixture
  stops the run; the result is recorded `FAIL` or `NOT_RUN`, never retried into
  green. Rollback withdraws the note and leaves the host unchanged; the failure
  record survives.
- [ ] **C12 — Post-run re-verification and host restore.** The source identity
  and stock driver identity are re-checked after the run, and the host is returned to
  its pre-window state (the engine process stopped; the driver binding may be
  the one the next run needs, recorded as such). A restore failure is a
  finding, not a silent cleanup.

The checklist is the safety prerequisite the owner ruling D-LI-05 names. Until
every line is recorded as satisfied for a specific window, every device gate in
[gate-registry.md](gate-registry.md) stays `NOT_RUN`.

Window record (2026-12-28): the owner named the cell, the supervision, the two
waived recovery rows and the driver arm of the P5.1a window of that day in
[decisions.md](decisions.md) Section 10. That entry covers one window on the
early-testing cell of O-REV-11 and transfers to no other window.

---

## 4. Driver arms and the HOLD

- **Stock arm.** The stock driver is the control. Its identity is recorded per
  window and it is never replaced by the alternate driver.
- **Alternate arm.** The alternate kernel driver is a separate self-authorized track. Loading
  it mutates the host, which the no-host-mutation rule forbids in automated
  work; its contract approval belongs to its own supervised bring-up window.
  No driver work, install, load, test, pin or implementation starts from P0.2b.
- **No cross-credit.** A stock result supports no alternate-driver claim and an
  alternate-driver result supports no stock claim. Each P5 qualification still
  needs its own same-cell alternate-driver `PASS` beside the stock control
  (D-REV-4), and a failure on either arm stops the P5 row. No row in the P0
  registry is cleared by this HOLD.

---

## 5. Owner rulings recorded (2026-12-27)

These are owner values, recorded as given; this writer does not re-decide them.
The canonical entry is [decisions.md](decisions.md) Section 8.

**D-LI-05 — GPU host, window and safety (RATIFIED, 2026-12-27).** The GPU host
is the 16 GiB Ada qualification cell of O-REV-9. Execution windows are
supervised. The safety prerequisite for any GPU step is the pre-GPU checklist
in Section 3 of this envelope. The ruling supplies the cell and the
supervised-window condition; it schedules no window, authorizes no model run
and makes no support claim.

**D-LI-07 — alternate kernel driver (CONFIRMED HOLD, 2026-12-27).** The
alternate kernel driver is a separate self-authorized track. No driver work is performed.
The no-host-mutation rule holds. The HOLD is not a blocker on any P0 row by
itself; it is the reason every alternate-driver row stays `NOT_RUN`.

---

## 6. What this envelope does not authorize

No device, driver, model, download or CI action. No gate `PASS`, no measurement
and no support claim. It does not clear the `nvdriver` HOLD, schedule a window
or sign the checklist. The next step is the independent audit of every
gate-integrity spec scenario against this record at the landed head.

Amendment (2026-12-29): for the driver-support window of record Section 11,
the single-GPU condition's VFIO-only and bare-metal lines are amended for
that window only. The cell is opened bare-metal on its own hardware; every
other condition holds unchanged. No later window inherits this amendment.

Amendment 2 (2026-12-29, owner record Section 13): the executor clause of C3
is amended platform-wide. Device runs execute bare metal on the approved
machine that owns exactly one GPU, with the display on the integrated GPU; no
container, VM or passthrough guest is a run target. Every other C3 condition —
one assigned GPU, approved dedicated hardware — holds unchanged. C4 and C12
are reworded to the running engine process so they are satisfiable by this
executor; no other checklist item changes.
