# Sprint 01 — portfolio review and baseline ledger

**State:** proposed, planning only, not started. No task in this brief is
authorized by this package. It is the runbook for a future writer and auditor.
**Capabilities:** `baseline-ledger` (P0.1), `gate-integrity` (P0.2).
**Child plan:** [`../../product-evidence/sprint-plan.md`](../../product-evidence/sprint-plan.md).
**Child briefs:** [`../../product-evidence/sprints/01-baseline-ledger.md`](../../product-evidence/sprints/01-baseline-ledger.md),
[`../../product-evidence/sprints/02-gate-integrity.md`](../../product-evidence/sprints/02-gate-integrity.md).
**Specs:** [`../../product-evidence/specs/baseline-ledger/spec.md`](../../product-evidence/specs/baseline-ledger/spec.md),
[`../../product-evidence/specs/gate-integrity/spec.md`](../../product-evidence/specs/gate-integrity/spec.md).
**Queue:** [`../tasks.md`](../tasks.md) Sprint 01.
**Total effort (hypothesis):** 3.0 writer-days plus 1.0 independent-audit day.
**Entry:** the parent package is reviewed and this brief is separately
authorized. The planning baseline `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5` is available; no artifact ingest,
model load, hardware window or download is needed for either sub-sprint.

## Sprint goal

Make the baseline, the owned portfolio and the gates reviewable before any
implementation. Both sub-sprints produce documents and a disposition ledger
only; neither changes source, runs a model or touches a device.

## P0.1 Baseline ledger and workload contracts

**Named sub-sprint:** Baseline ledger and workload contracts.
**Roles:** evidence writer (ledger, manifest, contracts); independent auditor
(re-derives the file and snapshot facts); owner for D-LI-01..04 ratifications.
**Effort:** 1.5 writer-days; 0.5 audit day.
**Entry:** parent package reviewed; `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5` and `258b785db9ba3a2cedd95996c3157655021e5675` available; the
review-2026 portfolio documents available. No acquisition or execution
authorized.

**Steps**

1. Pin `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5` as the planning baseline and record `258b785db9ba3a2cedd95996c3157655021e5675` as review
   documentation only. List every historical ref inspected with its role
   (history, not merge candidate) and its date.
2. Record the overlapping-file set and per-file disposition. State explicitly
   that no automatic merge is safe.
3. Freeze the portfolio manifest: one row per asset with
   `(dev, ino, len, mtime/ctime, whole-file SHA-256 if measured, header-coverage
   state)`. Collapse hardlink aliases to one backing-file identity and mark partial
   or absent members.
4. Write one workload contract per class: a fixed corpus and independent
   same-artifact reference with 100% exact deterministic tokens, stops and EOS;
   task/tool quality and finite logits on matched teacher-forced positions under
   tolerances predeclared before results; performance targets recorded before
   results; context floor and ceiling; reference provenance; sidecar pairing
   state; owner and expiry. No post hoc threshold change.
5. Record rejected and historical assets (partial DeepSeek 2-of-5 set, the
   absent prototype Qwen3.6-35B pin, a derived trunk carrier) so none is cited
   as a base. A 2-of-5 fragment may be an external table companion pending a
   proven manifest, not a base.
6. Present H-DD-01..12 and the hardware envelope for D-LI-01 and D-LI-02; record
   the owner's ratified, replaced or rejected values. No value is assumed and a
   hypothesis is not sign-off; H-DD-04's 12 tok/s is an early feasibility
   hypothesis, not the daily target, and daily decode requires a matched owned
   Qwen4 reference.

**Pass**

- Every manifest row has identity fields and a header-coverage state; aliases
  resolve to one budget.
- Every workload contract has a fixed corpus and independent same-artifact
  reference, 100% exact deterministic tokens/stops/EOS, separately predeclared
  task/tool and logit tolerances, a target recorded before any run, a provenance
  statement, an owner and an expiry.
- Any miss is recorded FAIL immediately; there is no retry-to-pass and a changed
  experiment is recorded separately.
- No row claims completeness, fit, pairing or usable context from headers.
- The ledger names the baseline revision and why each snapshot is history.
- Strict OpenSpec validation passes and the independent audit returns PASS or
  its findings are fixed and re-verified.

**Stop**

- If an object lacks a stable identity or whole-file digest and D-LI-03 does not
  authorize ingest, stop at the header-coverage label. Do not infer
  completeness or promote it to a daily target.
- If D-LI-02 is undecided, keep Qwen4 primary and Muse/Inkling as the second
  graph as the conservative default; do not substitute silently.
- If the portfolio review contradicts the parity inventory, record the
  contradiction and stop that row; do not reconcile by prose.
- If a contract result misses, record FAIL immediately. Do not retry the same
  cell to pass; a changed experiment is recorded separately with the earlier
  result retained.

**Rollback**

Documentation only. Revert the Sprint 01 diff and remove the entries from the
gate registry; no runtime, artifact or host state exists to restore.

**Evidence**

- Ledger, manifest and workload contracts at their committed paths.
- The exact inspection commands and revisions used.
- The audit note with PASS, PASS WITH FINDINGS or FAIL and file:line findings.
- No private paths, host or user names, fine-tune labels or secrets.

## P0.2 Gate integrity and tri-state dispositions

**Named sub-sprint:** Gate integrity and tri-state dispositions.
**Roles:** gate writer (gate registry, matching policy, skip and safety
records); independent auditor (re-runs each gate and a doctored negative);
owner for D-LI-05 (GPU) and D-LI-07 (driver HOLD).
**Effort:** 1.5 writer-days; 0.5 audit day.
**Entry:** P0.1's manifest schema is fixed; the existing gate scripts and
workflow files are readable. No CI dispatch.

**Steps**

1. Build the gate registry: every row is PASS, FAIL or NOT_RUN; every NOT_RUN
   names an owner, reason and expiry.
2. Reproduce gate matching against the line the code prints. For the CUDA parity
   line, `f32` display prints `atol=0.00001, rtol=0.00001`; match that, and
   prove a doctored line fails.
3. Pin `rust-version` or record a toolchain policy that makes local and lane
   Clippy classes agree.
4. Confirm `.guardrails/scope.json` repeats the baseline skip directories, and
   that size overrides stay visible warnings rather than skips.
5. Record the safety envelope: LLMs off, pre-GPU checklist, no driver action
   outside an authorized disposable guest, never run a negative driver test on a
   device, no download.
6. Record D-LI-07 as confirmed: the alternate kernel driver is an independent
   HOLD and is not required by any row.
7. Independent audit: re-run every executed gate and one negative; read the
   artifacts, not the writer's reasoning.

**Pass**

- Zero gate rows are green by absence; every NOT_RUN has owner, reason and
  expiry.
- The actual printed line is what the gate matches, and a doctored line fails.
- Local and lane toolchain policy is stated, not assumed.
- The safety envelope and driver HOLD are recorded without a support claim.
- The audit returns PASS or findings are fixed and re-verified.

**Stop**

- If a gate cannot run here, record NOT_RUN with the named blocker. Do not
  weaken, skip or retry it into green.
- If the toolchain pin conflicts with an existing accepted run, record the
  conflict and stop the pin; do not rewrite history.
- If the driver HOLD is challenged, stop and return the decision to the owner;
  no driver implementation or test starts from this sprint.

**Rollback**

Documentation and registry only. Revert the Sprint 01 diff; no gate is
loosened in place, and no prior disposition is deleted to make a row green.

**Evidence**

- Gate registry with states, owners, reasons and expiries.
- The matching policy and the doctored-line result.
- The safety-envelope record and D-LI-07 confirmation.
- The independent audit note.

## Sprint exit

Both sub-sprints are done only when their pass conditions hold, the audit is
recorded, and the registry contains no unowned NOT_RUN. A sprint that stops
records the stop reason as its outcome; it is not restated as complete.

## What this sprint does not prove

No implementation, fit, context, quality, performance, device or release
result. The manifest is header-level. The thresholds are unratified hypotheses
until the owner records a decision; no D-LI decision is assumed. No model ran
and no hardware was touched.
