# Sprint 02 — gate integrity (P0.2a and P0.2b)
**Entry / dependencies:** P0.1a pin accepted; P0.1b manifest and contracts available for P0.2b. No gate execution on hardware or live models.
**Owner role:** gate writer. **Reviewer role:** independent auditor in a different session. No named assignee.
**Effort:** 1.5 days total (P0.2a 0.5, P0.2b 1.0).
**Rollback:** documentation only. Supersede a gate record with a new dated entry or revert the package files; never delete a `FAIL` or `NOT_RUN` record or turn a red result green by editing.

## P0.2a — tri-state schema and claim rules

**Entry / dependencies:** P0.1a baseline ledger.
**Deliverables:** (1) gate record schema with `PASS`, `FAIL`, `NOT_RUN` and evidence, where every `NOT_RUN` row names an owner role and a reason (blocker) and records an expiry, with the `BLOCKED: architect input (see evidence-governance-addenda)` placeholder where the owner or expiry is not supplied, and `BLOCKED` is workflow status mapped to `NOT_RUN`, not a gate value; (2) head, command or check and environment binding, with a runtime gate's `PASS` evidence being captured command output and a documentation-review gate's `PASS` evidence being inspected evidence (a reviewer attestation, never captured runtime output), and each `FAIL` retaining its evidence plus a diagnosis; (3) no-weakening and no-retry-to-green rules; (4) support-claim matrix template; (5) the double boundary and tracked-input definition of done.
**Checks / tests:** blank, `SKIP`, `PASS` without the evidence its gate type requires, stale head and retry-to-green are rejected; a `NOT_RUN` without a named blocker or an invented owner or expiry is invalid; a `PASS` or `FAIL` row carrying an owner, blocker or expiry is rejected; a documentation-review `PASS` without inspected evidence (a reviewer attestation) at the pinned head, or one claiming captured runtime output, is rejected; a success claim resting on a double is rejected; a missing optional overlay row stays `NOT_RUN` without blocking done; a support claim without an exact cell is non-supporting.
**Pass:** the reviewer can classify every sample record and every invalid case is rejected.
**Stop:** any record can imply a pass without the evidence its gate type requires, or a `NOT_RUN` can be counted green; record the schema as incomplete.
**Evidence:** gate contract and negative validation note.

## P0.2b — gate inventory, safety and audit

**Entry / dependencies:** P0.1b manifest and contracts plus the P0.2a schema.
**Deliverables:** (1) P0 gate inventory with every current result `NOT_RUN`, a named blocker, owner role and expiry (or the `BLOCKED: architect input (see evidence-governance-addenda)` placeholder where an owner role or expiry is not supplied); (2) safety record covering LLMs off, no device or driver action, no negative test on a device, no model read or run, no download and future authorization; (3) claim matrix rows for metadata and header, historical snapshot, prototype slice and measured cell; (4) independent audit of all spec scenarios.
**Checks / tests:** every P0 gate has a tri-state result; no `NOT_RUN` lacks a named blocker, and no owner role or expiry is invented (an absent one is the `BLOCKED: architect input (see evidence-governance-addenda)` placeholder); no support claim rests on an unmeasured source; each spec scenario maps to a task and evidence row.
**Pass:** the inventory is complete, the safety bounds are explicit, the claim matrix rejects unsupported claims, and the reviewer returns PASS or records findings.
**Stop:** an unowned `NOT_RUN`, an unsupported support claim or a scenario with no evidence; leave the package open.
**Evidence:** inventory, safety and claim records and reviewer verdict.
