# Gate contract — product evidence (P0.2a)

**Authored:** 2026-12-26, candidate for independent review, tasks 2.1–2.2.
No task is ticked by this contract. **P0 execution bounds:** LLMs remain off;
this artifact performs no model read/run, device or driver action, negative
device test or download. A separate future authorization is required for any
such experiment. The separately reviewed nvdriver fixture records are not P0
model evidence and are not promoted here.

## 1. Record schema

Every gate record has exactly these required core fields, using the field
names shown. Additional environment or evidence details are allowed; an empty
core field is not.

| Field | Required content |
| --- | --- |
| `gate_id` | Stable, unique identifier for the check; a workflow step name alone is not a result. |
| `head` | Full 40-hex commit identity whose artifacts and environment were evaluated. Short SHAs, branch names and `HEAD` are pointers, not sufficient identities. |
| `command_or_check` | Exact runtime command, or the explicit inspection procedure for a documentation-review gate. |
| `environment` | Captured OS, backend, driver and toolchain as applicable, exact artifact identity, settings and input. Hardware cell is named where applicable; operational identifiers stay in the sanctioned private drop. A field that is genuinely inapplicable says why rather than disappearing. |
| `result` | Exactly one of `PASS`, `FAIL`, `NOT_RUN`. `PASS` is not a count of checks executed; every required condition must hold. `NOT_RUN` never counts as a pass. |
| `evidence_path` | Sanitized, repository-relative pointer to the captured runtime evidence or reviewer attestation. Raw operational material is appropriately gitignored rather than leaked into this field. |

`evidence_class` is a separate field: `measured`, `inspected`, `inferred` or
`unverified`. Runtime command output is `measured`; an inspected documentation
attestation is `inspected`. `NOT_RUN` is never an evidence class. Coverage and
artifact-admissibility are separate from both result and evidence class.

The schema uses gate dispositions, not a second vocabulary for the same
result: `PENDING`, `BLOCKED`, `SKIP`, an empty row and a checkbox alone are not
valid result values. A workflow blocker becomes `NOT_RUN` with its scoped
ownership fields. A failed precondition does not become a qualitative pass.

### Conditional ownership fields

| Result | `owner_role` | `blocker` | `expiry` | Additional evidence requirement |
| --- | --- | --- | --- | --- |
| `PASS` | **Absent** | **Absent** | **Absent** | Type-correct evidence from section 2 at this exact head and environment. |
| `FAIL` | **Absent** | **Absent** | **Absent** | The type-correct evidence is retained, with a written diagnosis. |
| `NOT_RUN` | Required named role | Required concrete prerequisite or dependency | Required ISO date | The evidence pointer or statement establishes why execution did not occur; this is not success evidence. |

Where an owner role or expiry required for a `NOT_RUN` has not been supplied,
use **owner `rustilio maintainers` and expiry `2027-01-25`** (D-8) rather than
an invented name or date. This is a bounded settlement, not an unowned-record
loophole and not a new expiration for subsequent work. A blocker must describe
the actual missing prerequisite, never "not run" alone, `TBD`, `unknown` or
the void `BLOCKED: architect input` marker.

## 2. PASS and FAIL evidence shapes

A **runtime gate** retains captured stdout/stderr, exit code, input and full
environment binding. A quoted command without its output is not a PASS. A
preserved command failure establishes a `FAIL` only when that exact failure is
the check's intended outcome; otherwise it is a failing execution, not a
successful negative test.

A **documentation-review gate** has no executable claim. Its inspected
attestation names the independent reviewer session, the full reviewed head,
all reviewed artifacts, the verdict and every unresolved finding. It is not
labelled captured command output, and a terminal stamp from a structural
validator does not substitute for the reviewer's adjudication. A review `FAIL`
retains the attestation and adds a written diagnosis. A missing attestation or
diagnosis makes the record invalid, not an implicit pass.

Both types retain their evidence after failure. `PASS WITH FINDINGS` is a
review verdict, never a fourth gate result: every affected gate is separately
recorded `PASS`, `FAIL` or `NOT_RUN`, and findings cannot silently become a
pass. Open failures in the tracked tree are not erased by a later narrative.

## 3. Reproduction, staleness and no weakening

1. Compare full gate head, environment and exact artifact identity against the
   handed-off cell. A result from another head or environment is stale and is
   re-run under the correct binding or recorded `NOT_RUN`; it is not relabelled.
2. Preserve every `FAIL` and `NOT_RUN` with its evidence. Never delete it,
   replace it with `SKIP`, edit the expected output to fit an observation or
   relax a threshold after a result.
3. No agent retries a failure until it turns green. Before a new attempt,
   record the issue's disposition and the independent authorization to change
   the input or implementation. The new execution gets a new dated record that
   links the failure; the original remains visible.
4. A gate change is a new record with a stated reason, never an in-place edit
   that converts red to green. A newly fixed gate is not retroactively passed
   at an old head. Proof of the fix and proof that the original negative case
   remains rejected are both required.
5. An independent **audited sub-sprint acceptance marker** permits a task tick
   under the lifecycle addendum. It is not a gate result, a publication action,
   or permission to waive any red gate.

## 4. Support-claim template

A support claim is complete only when all these fields are populated from the
same measured cell:

- exact verified model/artifact identity and, when applicable, sidecar manifest;
- quant/precision actually verified, not inferred from a filename;
- backend, OS, driver and exact compute cell;
- graph, placement, context, batch geometry, precision and all relevant settings;
- exact input/seed/template, expected output and actual stop/EOS behavior;
- full-head command and raw evidence, with any required independent reference;
- supported behavior bounded to that measurement and the open unsupported cases.

Metadata, bounded headers, upstream release notes, historical snapshots,
prototype slices, planned targets and structural checks are **non-supporting
sources**. They may identify work or prove an exact isolated fact but do not
support family/generation, device, fit, quality, performance or usable-context
claims. A measured cell supports only what it actually measured; it is not a
blanket model or backend certification.

## 5. Real behavior and the double boundary

No success, parity, throughput, quality or acceptance claim may rest on a
mocked, fake, stub or fixture path. This includes a synthetic model standing
in for an owned model, a forced driver identity standing in for a successful
device path, or a server double standing in for live generation.

A double may prove **only** named fail-closed, refusal, negative or
error-boundary behavior. Its record names the behavior proven and says
"negative evidence only." It never certifies that the real component works,
and it cannot satisfy a model execution, quality, performance, parity or
hardware-acceptance gate. Any other evidence-bearing double must be removed
or replaced before acceptance. Existing fixture and structural-test suites
remain regression aids; they are not upgraded into model evidence by this
contract.

## 6. Definition of done: tracked inputs only

Definition-of-done accounting uses gate inputs in the tracked tree. The
optional `.devgate/` checkout and its outputs are local supplementary evidence:
absence gets an optional-local-extras row of `NOT_RUN` with the named blocker,
D-8 owner and expiry as applicable, outside the tracked definition-of-done
inventory. That absence is neither a pass nor a blocker to done. A present
overlay result cannot upgrade a tracked `NOT_RUN` or `FAIL`. Missing required
tracked inputs cannot be replaced by an untracked success claim.

A proposed `product-evidence` task accepted under the independent-review rule
is a document deliverable. It does not imply a populated P0 model, hardware,
quality or performance gate. The P0.2b inventory records those dispositions
separately, without silently converting the documentation milestones into
support.

## 7. Author's classification guide

The negative examples in `negative-validation.md` are **invalid illustrative
records for review**, not executed gates and not current failure results. The
reviewer must reject each for its stated reason and classify the two valid
shapes (runtime capture and documentation attestation) without confusing
them. P0.2b supplies the actual gate inventory; this authoring artifact alone
changes no gate state.
