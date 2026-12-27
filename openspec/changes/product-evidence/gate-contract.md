# P0.2a gate contract — tri-state schema, claim rules and negative validation

**Status:** Drafted by writer session `antigravity-c858a078` on 2026-12-27;
**awaiting independent audit** (tasks 2.1 and 2.2 remain unchecked until an
independent reviewer session records a verdict under `reviews/`).
**Package:** `product-evidence` under `local-inference-2026`.
**Entry dependency:** P0.1a baseline ledger (`1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5`,
independently audited PASS in [reviews/2026-12-27-p01a.md](reviews/2026-12-27-p01a.md)).
**Scope:** documentation and schema contract only. LLMs are off; P0 performs no
device or driver action, no negative test on a device, no model read or run and
no download. Every row below is `inspected` or normative schema definition; no
gate execution is claimed here.

---

## 1. Tri-state gate record schema

Every gate record MUST use the exact tri-state result domain
`{PASS, FAIL, NOT_RUN}` and bind its execution or inspection context to a
specific commit and environment. `BLOCKED` is a workflow status only; a blocked
gate MUST be recorded with `result = NOT_RUN`, never `result = BLOCKED`.
`SKIP` and blank results are invalid. `NOT_RUN` never counts as `PASS`.

### 1.1 Record fields and conditional ownership rules

| Field | Required on | Rules |
| --- | --- | --- |
| `gate_id` | `PASS`, `FAIL`, `NOT_RUN` | Stable identifier matching the gate inventory |
| `gate_type` | `PASS`, `FAIL`, `NOT_RUN` | Exactly `runtime` or `documentation-review` |
| `head` | `PASS`, `FAIL`, `NOT_RUN` | Full 40-hex commit SHA at which the gate was evaluated or dispositioned |
| `command_or_check` | `PASS`, `FAIL`, `NOT_RUN` | Exact executable command (`runtime`) or named review checklist (`documentation-review`) |
| `environment` | `PASS`, `FAIL`, `NOT_RUN` | Sanitized host class, OS/toolchain class and authorization reference (never hostnames, usernames, personal paths or serials) |
| `result` | `PASS`, `FAIL`, `NOT_RUN` | Exactly one of `PASS`, `FAIL`, `NOT_RUN` |
| `evidence` | `PASS`, `FAIL`, `NOT_RUN` | Required on `PASS` and `FAIL` per Sec. 1.2; repo-relative path or captured artifact reference; absent/empty allowed only on `NOT_RUN` when nothing ran |
| `diagnosis` | `FAIL` only | Written root-cause diagnosis; required on every `FAIL`, forbidden on `PASS` and `NOT_RUN` |
| `owner_role` | `NOT_RUN` only | Role owning the blocker, or exact literal `BLOCKED: architect input (see evidence-governance-addenda)` when unsupplied; **forbidden** on `PASS` and `FAIL` |
| `blocker` | `NOT_RUN` only | Concrete named prerequisite or missing resource; **forbidden** on `PASS` and `FAIL` |
| `expiry` | `NOT_RUN` only | Owner-supplied review/expiry date, or exact literal `BLOCKED: architect input (see evidence-governance-addenda)` when unsupplied; **forbidden** on `PASS` and `FAIL` |

**No-invention rule:** No row may carry an invented owner role, blocker or
expiry. When an owner role or expiry has not been supplied by the owning role,
a `NOT_RUN` row MUST carry the literal placeholder
`BLOCKED: architect input (see evidence-governance-addenda)`.

### 1.2 Evidence contract by gate type

| `gate_type` | Required `PASS` evidence | Required `FAIL` evidence | Invalid cross-type claim |
| --- | --- | --- | --- |
| `runtime` | Captured command output (exit status + stdout/stderr report lines) produced at the exact recorded `head` and `environment` | Captured command output at the recorded `head` plus written `diagnosis` | Claiming `PASS` from prose, inspection alone or a test double |
| `documentation-review` | Inspected evidence: a reviewer attestation naming the independent reviewer session, the pinned `head` and the reviewed artifact paths | Reviewer attestation naming session, pinned `head` and artifacts plus written `diagnosis` | Recording a documentation-review `PASS` as captured runtime output, or omitting reviewer session / pinned `head` |

---

## 2. Head binding, no-weakening and no-retry-to-green

1. **Head and environment binding:** A gate record is valid only for the exact
   `head` and `environment` it names. Output captured at an earlier commit, a
   different branch or a different environment is **stale** and MUST NOT be
   accepted for handoff; the gate MUST be re-run at the handed-off `head` or
   recorded `NOT_RUN` with a named blocker.
2. **No retry-to-green:** After a `FAIL`, an agent MUST NOT re-run the same
   gate until it passes or delete/overwrite the `FAIL` row. The original `FAIL`
   record stays preserved in history.
3. **No silent weakening:** An agent MUST NOT skip, narrow, relax thresholds or
   edit a gate to turn a red result green without a separately recorded
   disposition. Any changed gate definition creates a **new dated record** with
   a stated reason, leaving the prior `FAIL` intact.

---

## 3. Safety bounds and support-claim matrix template

### 3.1 Pre-execution safety bounds (P0)

- **LLMs off:** No model weights are loaded or executed for P0 gate definition.
- **No device or driver action:** No GPU probe, driver install/load, VFIO
  dispatch or hardware run occurs in P0.
- **No negative test on a device:** All refusal, fail-closed and error-boundary
  checks run off-device behind injected test seams.
- **No model read, run or download:** External checkpoints are neither fetched
  nor executed.
- **Separate authorization required:** Any future hardware, driver or
  live-model experiment stays `NOT_RUN` until a separately recorded approval
  names the host class, window, owner role and recovery authority.

### 3.2 Support-claim matrix template

A support claim is valid **only** when backed by a measured same-cell `PASS`
naming every cell coordinate below. Metadata, headers, historical snapshots,
prototype slices and unexecuted targets are **non-supporting** and MUST be
rejected if cited as support.

| Source class | Model identity | Quant | Backend | OS & driver | Settings & input | Head & evidence | Admissible as support claim? |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Measured same-cell `PASS` | Exact artifact id + whole-file SHA-256 | Exact tensor quant(s) | Exact backend (`cpu` / `cuda` / etc.) | Host class, OS, driver kind & version | Exact context, decode cap, prompt/corpus | 40-hex `head` + captured output path | **YES** (for that exact cell only) |
| Header / metadata inspection | Header fields only | Declared label only | None | None | None | Inspected path | **NO** — non-supporting (open gap) |
| Historical snapshot / out-of-envelope run | Historical ref | Historical | Historical | Out-of-envelope | Historical | Labelled history path | **NO** — non-supporting (history only) |
| Prototype / sparse-range slice | Partial ranges | Mixed/pinned | CPU slice | Dev host | Fixed short prompt | Slice QA doc | **NO** — non-supporting for general support |
| Unexecuted target (`NOT_RUN`) | Planned target | Planned | Planned | Unprovisioned | Planned | None (`NOT_RUN`) | **NO** — non-supporting |

---

## 4. Test-double boundary and tracked-input definition of done

### 4.1 Test-double admissibility boundary

- **Forbidden:** No gate result may rest on a mock, fake, stub or fixture
  double for a **success, parity, throughput, quality or acceptance** claim.
  Any such double cited as positive evidence MUST be rejected and recorded as
  an open gap.
- **Permitted (negative evidence only):** A test double is admissible solely to
  prove **fail-closed, refusal, negative or error-boundary** behavior (for
  example: unknown driver kind rejected, over-budget request refused, missing
  NVRTC pin refused without fallback). The record MUST name the exact negative
  behavior proven and label it negative evidence only.

### 4.2 Tracked-input definition of done (optional `.devgate/` overlay)

- The definition of done counts **tracked gate inputs only** (files and gates
  held in version control).
- A local `.devgate/` overlay run is an **optional local extra**:
  - When **absent**, it is recorded as `NOT_RUN` in a separate *Optional local
    extras* table outside the definition-of-done gate inventory; it is neither
    a pass nor a blocker to done.
  - When **present**, its output is local supplementary evidence only and
    **SHALL NOT** upgrade any tracked `NOT_RUN` or `FAIL` to `PASS`.

---

## 5. Negative validation matrix (sample classification cases)

Every sample case below tests a normative requirement from
[specs/gate-integrity/spec.md](specs/gate-integrity/spec.md). An independent
reviewer can classify each sample deterministically against Sec. 1–4.

| Case | Sample record summary | Expected verdict | Rule / reason |
| --- | --- | --- | --- |
| `V-01` | `gate_type=runtime`, `result=PASS`, exact 40-hex `head`, captured output path, no owner/blocker/expiry/diagnosis | **VALID** | Satisfies runtime `PASS` contract (Sec. 1.1–1.2) |
| `V-02` | `gate_type=documentation-review`, `result=PASS`, reviewer attestation naming independent session, pinned `head`, reviewed files; no owner/blocker/expiry | **VALID** | Satisfies doc-review `PASS` contract (Sec. 1.2) |
| `V-03` | `gate_type=runtime`, `result=FAIL`, captured output at `head` + written `diagnosis`; no owner/blocker/expiry | **VALID** | Satisfies `FAIL` contract (Sec. 1.1–1.2) |
| `V-04` | `gate_type=runtime`, `result=NOT_RUN`, named `blocker`, `owner_role` and `expiry` set to `BLOCKED: architect input (see evidence-governance-addenda)` | **VALID** | Satisfies `NOT_RUN` contract without inventing ownership (Sec. 1.1) |
| `R-01` | `result=""` (blank) | **REJECT** | Blank is outside `{PASS, FAIL, NOT_RUN}` (Sec. 1) |
| `R-02` | `result=SKIP` | **REJECT** | `SKIP` is forbidden; missing prerequisites use `NOT_RUN` (Sec. 1) |
| `R-03` | `result=BLOCKED` | **REJECT** | `BLOCKED` is a workflow status, never a gate value; map to `NOT_RUN` (Sec. 1) |
| `R-04` | `gate_type=runtime`, `result=PASS`, `evidence=""` (missing captured output) | **REJECT** | Runtime `PASS` requires captured command output at recorded `head` (Sec. 1.2) |
| `R-05` | `gate_type=documentation-review`, `result=PASS`, `evidence="captured stdout from script"` (no reviewer attestation) | **REJECT** | Doc-review `PASS` requires inspected reviewer attestation, never runtime output (Sec. 1.2) |
| `R-06` | `result=PASS` carrying `owner_role="qa"` or `result=FAIL` carrying `expiry="2027-01-01"` | **REJECT** | `owner_role`, `blocker` and `expiry` belong exclusively to `NOT_RUN` rows (Sec. 1.1) |
| `R-07` | `result=NOT_RUN` with empty `blocker`, or with an invented `expiry="2027-03-31"` not supplied by the owner | **REJECT** | Every `NOT_RUN` requires a named blocker and zero invented values (Sec. 1.1) |
| `R-08` | `result=PASS` whose captured output names commit `aaaa...` while handed-off `head` is `bbbb...` | **REJECT** | Stale head; must re-run at `bbbb...` or record `NOT_RUN` (Sec. 2.1) |
| `R-09` | Prior `FAIL` row deleted and replaced by a later `PASS` after editing the gate threshold with no disposition | **REJECT** | Violates no-retry-to-green and no-weakening rules (Sec. 2.2–2.3) |
| `R-10` | `result=PASS` claiming CUDA kernel parity using a mocked/fake `Backend` double | **REJECT** | Doubles cannot support success/parity/acceptance claims (Sec. 4.1) |
| `R-11` | Support claim citing GGUF header metadata or an out-of-envelope historical run without a same-cell `PASS` | **REJECT** | Non-supporting source lacks an exact tested cell (Sec. 3.2) |
| `R-12` | Local `.devgate/` overlay run reports green and is used to flip a tracked `FAIL` or `NOT_RUN` row to `PASS` | **REJECT** | Optional local extra cannot upgrade tracked gate results (Sec. 4.2) |
| `V-05` | Refusal test using an injected `ProbeSources` double proving unknown driver kind fails closed, labelled negative evidence only | **VALID** | Permitted negative/error-boundary double evidence (Sec. 4.1) |
| `V-06` | `.devgate/` overlay absent; recorded `NOT_RUN` in Optional local extras table while all tracked DoD gates pass | **VALID** | Missing optional overlay does not block definition of done (Sec. 4.2) |

---

## 6. Review handoff status

- **Tasks covered (pending independent audit):** `product-evidence/tasks.md`
  tasks `2.1` and `2.2` (intentionally left unchecked `[ ]` by the writer per
  [openspec/COLLABORATION.md](../../COLLABORATION.md)).
- **Next step:** An independent reviewer session audits this contract against
  [specs/gate-integrity/spec.md](specs/gate-integrity/spec.md) and
  [sprints/02-gate-integrity.md](sprints/02-gate-integrity.md), records its
  verdict under `openspec/changes/product-evidence/reviews/`, and only after a
  `PASS` verdict are tasks `2.1`–`2.2` checked and `P0.2a` moved to `complete`.
