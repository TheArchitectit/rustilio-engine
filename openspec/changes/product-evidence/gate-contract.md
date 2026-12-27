# P0.2a gate contract — tri-state schema, claim rules and negative validation

**Status:** Revised after first independent audit (`FAIL` at `ca0a9221`) on
2026-12-27; **awaiting independent re-audit** (tasks 2.1 and 2.2 remain
unchecked until an independent reviewer session records a `PASS` verdict under
`reviews/`).
**Package:** `product-evidence` under `local-inference-2026`.
**Entry dependency:** P0.1a baseline ledger (`1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5`,
independently audited PASS in [reviews/2026-12-27-p01a.md](reviews/2026-12-27-p01a.md)).
**Scope:** documentation and schema contract only, aligned strictly to the
in-tree [specs/gate-integrity/spec.md](specs/gate-integrity/spec.md) and
[sprints/02-gate-integrity.md](sprints/02-gate-integrity.md). LLMs are off; P0
performs no device or driver action, no negative test on a device, no model
read or run and no download. Every row below is a normative schema rule or
classification case; no gate execution is claimed here.

---

## 1. Tri-state gate record schema

Every gate record MUST use the exact tri-state result domain
`{PASS, FAIL, NOT_RUN}`.

- **`BLOCKED` is not a gate value:** `BLOCKED` is a workflow status only. A
  gate whose workflow status is blocked MUST be recorded with
  `result = NOT_RUN` along with its named `blocker`, `owner_role` and `expiry`.
- **`SKIP` and blank are invalid:** Blank results and `SKIP` are rejected.
- **`PASS WITH FINDINGS` is not a fourth gate state:** Per
  [design.md](design.md) and [openspec/COLLABORATION.md](../../COLLABORATION.md),
  an independent audit verdict of `PASS WITH FINDINGS` never introduces a
  fourth gate result; affected gates stay `FAIL` or `NOT_RUN` until all
  findings are addressed.
- **Package-level rollup:**
  - `NOT_RUN` never counts as `PASS`. When any gate is `NOT_RUN`, **the package
    cannot claim green**.
  - When any gate record is invalid (blank, `SKIP`, `BLOCKED`, or `PASS`
    without captured output at the recorded `head`), **the package result is
    `FAIL` or `NOT_RUN`, never `PASS`**.

### 1.1 Record fields

| Field | Required on | Rules |
| --- | --- | --- |
| `gate_id` | `PASS`, `FAIL`, `NOT_RUN` | Stable gate identifier matching the gate inventory |
| `head` | `PASS`, `FAIL`, `NOT_RUN` | Full 40-hex commit SHA at which the gate was evaluated or dispositioned |
| `command_or_check` | `PASS`, `FAIL`, `NOT_RUN` | Exact executable command or named check being evaluated |
| `environment` | `PASS`, `FAIL`, `NOT_RUN` | Sanitized host class, OS/toolchain class and authorization reference (never hostnames, usernames, personal paths, serials or private IPs) |
| `result` | `PASS`, `FAIL`, `NOT_RUN` | Exactly one of `PASS`, `FAIL`, `NOT_RUN` |
| `blocker` | `NOT_RUN` (none on `PASS`, `FAIL`) | Concrete named prerequisite or missing resource; MUST NOT be invented |
| `owner_role` | `NOT_RUN` (none on `PASS`, `FAIL`) | Role accountable for clearing the blocker (never a named assignee); MUST NOT be invented |
| `expiry` | `NOT_RUN` (none on `PASS`, `FAIL`) | Expiry or review date of the blocker supplied by the owning role; MUST NOT be invented |
| `evidence_path` | `PASS`, `FAIL` (optional on `NOT_RUN`) | Repo-relative path to captured command/check output from the recorded `head`; `PASS` requires captured output from the recorded `head`; `FAIL` retains the failing output; empty/absent allowed only on `NOT_RUN` when nothing ran |

---

## 2. Reproducible binding, no-weakening and no-retry-to-green

1. **`command_or_check`, `head` and `environment` binding:** Every gate record
   binds its exact `command_or_check`, `head` and `environment`. Output
   captured from a different command or check, an earlier or different `head`,
   or a different `environment` is **stale** and MUST NOT be accepted at
   handoff; the gate MUST be re-run at the handed-off `head` and environment or
   recorded `NOT_RUN` with its blocker, owner role and expiry.
2. **No retry-to-green:** After a `FAIL`, an agent MUST NOT re-run the same
   gate until it passes without a recorded disposition. The original `FAIL`
   record and its failing output remain visible.
3. **No silent skipping, weakening or editing away a `FAIL`:** After a `FAIL`,
   an agent MUST NOT skip, weaken, relax thresholds or edit the gate without a
   recorded disposition. Any changed gate produces a **new dated record** with
   a stated reason while preserving the original `FAIL`.

---

## 3. Pre-execution safety bounds and support-claim matrix template

### 3.1 Safety bounds (recorded before execution)

- **LLMs off:** No model weights are loaded or executed in P0.
- **No device or driver action:** No GPU probe, driver install/load, VFIO
  dispatch or hardware execution occurs in P0.
- **No negative test on a device:** Refusal and error-boundary tests never run
  on a physical GPU.
- **No model read, run or download:** External checkpoints are neither fetched
  nor executed in P0.
- **Separate authorization required:** Any task or experiment that would load a
  driver or device or run a model **is outside P0, stays `NOT_RUN`, and needs a
  separately recorded authorization before it can be planned**.

### 3.2 Support-claim matrix template

A support claim is valid **only** when backed by a measured same-cell `PASS`
naming all six cell coordinates below (`model_identity`, `quant`, `backend`,
`os_and_driver`, `settings`, `input`) together with the recorded `head` and
`evidence_path`. Metadata, headers, upstream releases, historical snapshots,
prototype slices and unexecuted targets MUST be labelled **non-supporting**;
any document claiming support from them is **rejected as non-supporting and
recorded as an open gap**.

| Source class | Model identity | Quant | Backend | OS & driver | Settings & input | Head & evidence | Support-claim verdict |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Measured same-cell `PASS` | Exact artifact id + digest | Exact tensor quant(s) | Exact backend | Host class, OS, driver kind & version | Exact settings & input | 40-hex `head` + captured output | **ADMITTED** (for that exact tested cell only) |
| Metadata / header inspection | Header fields only | Declared label only | None | None | None | Inspected path | **REJECT — non-supporting (record as open gap)** |
| Upstream release / publisher claim | Upstream release ref | Publisher table | Upstream | Upstream | Upstream | Release link | **REJECT — non-supporting (record as open gap)** |
| Historical snapshot | Historical ref | Historical | Historical | Historical / out-of-envelope | Historical | Snapshot path | **REJECT — non-supporting (record as open gap)** |
| Prototype / sparse-range slice | Partial / pinned ranges | Pinned slice | CPU slice | Dev host | Fixed short input | Slice QA path | **REJECT — non-supporting (record as open gap)** |
| Unexecuted target (`NOT_RUN`) | Planned target | Planned | Planned | Unprovisioned | Planned | None (`NOT_RUN`) | **REJECT — non-supporting (record as open gap)** |

---

## 4. Negative validation matrix (sample classification cases)

Every sample case below maps directly to a requirement and scenario in
[specs/gate-integrity/spec.md](specs/gate-integrity/spec.md) and
[sprints/02-gate-integrity.md](sprints/02-gate-integrity.md). Each rejection
case tests one atomic defect so an independent reviewer can classify every
record unambiguously.

### 4.1 Valid sample records

| Case | Sample record | Expected verdict | Rule satisfied |
| --- | --- | --- | --- |
| `V-01` | `result=PASS`, exact 40-hex `head`, matching `command_or_check` and `environment`, captured output at `evidence_path`, no blocker/owner/expiry | **VALID** | Tri-state `PASS` with captured output at recorded head (Sec. 1.1, Sec. 2.1) |
| `V-02` | `result=FAIL`, exact 40-hex `head`, matching `command_or_check` and `environment`, failing output retained at `evidence_path`, no blocker/owner/expiry | **VALID** | Tri-state `FAIL` retaining failing output (Sec. 1.1, Sec. 2.2) |
| `V-03` | `result=NOT_RUN`, exact 40-hex `head`, `command_or_check`, `environment`, concrete `blocker`, role-based `owner_role`, owner-supplied `expiry`, empty `evidence_path` (package cannot claim green) | **VALID** | Tri-state `NOT_RUN` with blocker, owner role and expiry (Sec. 1, Sec. 1.1) |

### 4.2 Invalid / rejected sample records

| Case | Sample record defect | Expected verdict | Package / disposition effect |
| --- | --- | --- | --- |
| `R-01` | `result=""` (blank) | **REJECT** | Invalid record; package result is `FAIL` or `NOT_RUN`, never `PASS` (Sec. 1) |
| `R-02` | `result=SKIP` | **REJECT** | Invalid record; package result is `FAIL` or `NOT_RUN`, never `PASS` (Sec. 1) |
| `R-03` | `result=BLOCKED` (workflow status used as gate result) | **REJECT** | Invalid gate value; map workflow status to `NOT_RUN` with blocker, owner role and expiry (Sec. 1) |
| `R-04` | `result=PASS` with missing or empty `evidence_path` (no captured output at recorded `head`) | **REJECT** | Invalid record; package result is `FAIL` or `NOT_RUN`, never `PASS` (Sec. 1, Sec. 1.1) |
| `R-05` | `result=FAIL` with missing or empty `evidence_path` (failing output discarded) | **REJECT** | Violates `FAIL` output retention (Sec. 1.1) |
| `R-06` | `result=NOT_RUN` with missing or empty `blocker` | **REJECT** | Invalid `NOT_RUN`; every `NOT_RUN` requires a named blocker (Sec. 1.1) |
| `R-07` | `result=NOT_RUN` with missing or empty `owner_role` | **REJECT** | Invalid `NOT_RUN`; every `NOT_RUN` requires an owner role (Sec. 1.1) |
| `R-08` | `result=NOT_RUN` with missing or empty `expiry` | **REJECT** | Invalid `NOT_RUN`; every `NOT_RUN` requires a blocker expiry (Sec. 1.1) |
| `R-09` | `result=NOT_RUN` with an invented `blocker`, `owner_role` or `expiry` not supplied by the owning role | **REJECT** | Violates no-invention rule (Sec. 1.1) |
| `R-10` | `result=PASS` whose captured output names an earlier commit than the handed-off `head` | **REJECT** | Stale head; not accepted — re-run at handed-off `head` or record `NOT_RUN` (Sec. 2.1) |
| `R-11` | `result=PASS` at the same `head` whose captured output came from a different `environment` | **REJECT** | Stale environment; not accepted — re-run in matching environment or record `NOT_RUN` (Sec. 2.1) |
| `R-12` | `result=PASS` whose captured output came from a different `command_or_check` than declared | **REJECT** | Command binding mismatch; not accepted (Sec. 2.1) |
| `R-13` | Unchanged gate re-run after a `FAIL` until it reports `PASS`, without a recorded disposition | **REJECT** | Retry-to-green forbidden; invalid record and original `FAIL` remains visible (Sec. 2.2) |
| `R-14` | Failing gate skipped, relaxed or deleted without a recorded disposition and new dated record | **REJECT** | No-weakening violation; invalid record and original `FAIL` remains visible (Sec. 2.3) |
| `R-15` | Support claim citing headers, an upstream release, a historical snapshot or a prototype slice without an exact tested cell | **REJECT** | Rejected as non-supporting and recorded as an open gap (Sec. 3.2) |
| `R-16` | Task proposing to load a driver or device or run a model inside P0 without separate recorded authorization | **REJECT** | Outside P0; stays `NOT_RUN` until separately recorded authorization exists before planning (Sec. 3.1) |

---

## 5. Review handoff status

- **Tasks covered (pending independent audit):** `product-evidence/tasks.md`
  tasks `2.1` and `2.2` remain unchecked `[ ]` until the independent auditor
  returns `PASS` per [openspec/COLLABORATION.md](../../COLLABORATION.md).
- **Next step:** Independent re-audit of this revised contract against
  [specs/gate-integrity/spec.md](specs/gate-integrity/spec.md) and
  [sprints/02-gate-integrity.md](sprints/02-gate-integrity.md), followed by
  recording the verdict in `openspec/changes/product-evidence/reviews/2026-12-27-p02a.md`.
