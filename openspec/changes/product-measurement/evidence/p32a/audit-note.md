# P3.2a audit note - evidence classes, stop conditions, findings

**Status:** P3.2a writer self-audit; documentation only. This is **not** the
independent audit (which a separate session performs and which owns every task
tick). It records what the writer produced, the evidence class of each claim, the
Stop/Pass/Rollback assessment, and any divergence from the brief. No task box is
ticked.
**Slice:** SL-0011 (P3.2a). **Requirements:** product-measurement-03,
product-measurement-11, product-measurement-12.
**Recorded at:** `87b52e4873914743192588f0c2b6be2e1fe49a1e` (SL-0002 accepted).

---

## 1. Artifacts produced

| Artifact | Role |
| --- | --- |
| [`../../resource-contract.md`](../../resource-contract.md) | the resource contract: two-class envelope, capacity/budget equation, demand algebra, weights + dedupe, step schedule, closure, fail-before-allocation, partial reject, admission/context unit, counter hooks |
| [`budget-worksheet.md`](budget-worksheet.md) | per-tier GPU/RAM/SSD budget worksheet, Class R (observed, `NOT_RUN`) and Class D (nameplate-plus-margin) |
| [`demand-worksheet.md`](demand-worksheet.md) | per-workload-class demand worksheet (WC-01..WC-04, M-16 engram example) |
| [`worked-cases.md`](worked-cases.md) | W1 dedupe (measured), W2 fit, W3 boundary, W4 overcommit, W5 unknown term, W6 partial 2/5 reject, W7 beyond-memory reject, W8 daily residual closure |

No source, spec delta, loader or allocator was changed. The resource-accounting
spec and its closure rows are untouched.

## 2. Evidence-class census

| Claim | Class | Basis |
| --- | --- | --- |
| Hardware envelope (16 GiB GPU, 64 GiB RAM, NVMe) | `inspected` | ratified envelope (D-LI-01) in `local-inference-2026/design.md` |
| H-DD-01 usable budgets 15.0 GiB / 52 GiB | `inspected` | ratified H-DD-01 |
| Reserves 1 GiB / 12 GiB (6.25% / 18.75%) | `inferred` | nameplate - ratified usable |
| Model backing bytes (`W`) | `measured` | portfolio manifest measured `st_size` at `87b52e4` |
| Identity tuple / nlink 3 for M-01 | `measured` | manifest + decisions.md Sec. 4 ingest |
| Kernel/graph state, scratch, read-ahead, output terms | `unverified` (unknown) | owners P1.2 / P4.1 / P4.2; expiry `2027-03-31` |
| Worked-case sums and rule outcomes | `inferred` | arithmetic over measured weights + labelled allowances |
| Real-cell usable capacity / reserves | `measured` (required) | **not populated**: `NOT_RUN` (D-LI-05) |
| SSD capacity | `unverified` | `BLOCKED: architect input` |

**No `measured` capacity or demand figure exists in this slice.** The only
`measured` demand input is the backing-file length, which is not resident bytes.

## 3. Pass / Stop / Rollback assessment

**Pass (brief).** "every tier and state term has an observed or explicitly
unknown source; worked fit, boundary and overcommit cases reproduce; every
counter has a named observation point."
- Every term has a source: measured (`W`), explicitly unknown with owner/expiry
  (state/scratch/read-ahead/output), declared margin (`SAFE`), or
  nameplate-plus-margin (capacity). See the term-source table in the contract Sec. 10
  and the demand worksheet.
- Fit/boundary/overcommit reproduce: W2-W4 carry exact integer arithmetic.
- Counter *observation points*: the contract Sec. 9 fixes the hook requirement and
  defers the counter schema to P3.2b (SL-0012, task 2.6), so the P3.2a pass
  criterion "every counter has a named observation point" is satisfied *for the
  algebra* by naming the hooks; the counters themselves are P3.2b.

**Stop (brief).** "a term rests on an unmeasured assumption, hardlink identity is
unavailable, or logical bytes are offered as physical capacity."
- **Unmeasured assumption:** no *real* closure rests on one. Every Class R row is
  `NOT_RUN`; the exercise allowances are labelled, and the exercise is a
  procedure reproduction, never a gate. **Not triggered.**
- **Hardlink identity:** available and measured (M-01 `dev 66305`, `ino
  18874418`, `nlink 3`). **Not triggered.**
- **Logical bytes as physical:** explicitly forbidden and demonstrated (W1
  records the 107.782 GiB alias sum as *logical only*). **Not triggered.**

No Stop condition halted the work.

**Rollback (brief).** "remove these planning artifacts; no allocator or runtime
state changes." Honoured by construction: the artifacts are planning documents
only; there is no allocator or runtime change to revert.

## 4. Divergence from the brief / finding for the owner

**Finding (D-LI-04 wording tension).** The operating documents disagree:
`local-inference-2026/sprint-plan.md` states the admission/context tier is
"recorded inside P3.2a (task 7.6)", while `product-evidence/decisions.md` Sec. 5 lists
D-LI-04 among the decisions it does **not** ratify, and the sprint-plan decision
table defaults D-LI-04 to "No admission contract; P2 stays not run".

**Resolution used.** This slice **records the admission/context unit** (4,096 /
8,192 / 32,768 tokens; 8,192 primary, 32,768 stress) in the resource contract Sec. 8,
because P2 consumes it, but **does not ratify D-LI-04**: the ratification stays an
owner act and P2 remains gated on it. This is the conservative reading of
`decisions.md` and the decision table; it does not block the P3.2a contract, which
is a declaration. The owner may ratify D-LI-04 in a dated entry; no value was
changed here.

**Task 7.6 note.** Task 7.6 ("Ratify the admission and context-tier unit") is a
`local-inference-2026` umbrella task, not one of this slice's owned
`product-measurement` tasks (2.1-2.5, 2.7). The unit is recorded here; the
ratification is left to the owner. No box is ticked.

## 5. Owned requirement states

| Requirement | State recorded | Note |
| --- | --- | --- |
| product-measurement-03 (tier budgets close before allocation) | **contract written**; spec closure row still `NOT_RUN` | the SHALL is implemented as the written algebra + closure + fail-before-allocation + worked cases; the spec closure row is left for independent review |
| product-measurement-11 (demand and weights = physical resident bytes) | **contract written**; spec closure row still `NOT_RUN` | demand pinned to peak physical resident bytes; logical recorded separately (W1); per-pool weights + dedupe |
| product-measurement-12 (usable capacity observed, not nameplate) | **contract written**; spec closure row still `NOT_RUN` | two-class split: Class R observed (`NOT_RUN` now), Class D nameplate-plus-margin (O-REV-3) |

This file neither edits nor ticks the spec closure tables; only the independent
audit/review may revise them. The writer's claim is scoped: the requirements are
implemented as a written contract plus worked cases, **not** as a measured fit.

## 6. Deny-list / hygiene

- No hostname, username, private path, serial, private IP or hardware topology is
  recorded. Cells are named by cell class ("16 GiB Ada product-qualification
  cell", O-REV-9) with no host identifier (D-REV-1).
- The only numeric identity values quoted are the `dev`/`ino`/`len` already
  published in the accepted portfolio manifest; no store path is recorded.
- Model and family names are public artifact names (O-REV-10); no fine-tune label
  variants are introduced.
- No secret, token or credential appears; nothing is printed from the deny-list.

## 7. What this note does not do

- It is not the independent audit; it confirms no task box.
- It does not claim a fit, support, quality or performance result; no observed
  capacity; no measurement beyond the manifest backing bytes.
- It does not ratify D-LI-04 or D-LI-05; no GPU host, window or device action.
