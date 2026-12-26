# Negative validation — product evidence (P0.2a)

**Date:** 2026-12-26. **Reader contract:** these are deliberately invalid or
illustrative records used to audit the decision rules in `gate-contract.md`.
They are not current execution results, invented PASS claims or substitutes
for gates. The independent reviewer classifies each; none is accepted merely
because this table says "reject." All SHA strings below are explicitly
reserved example identities, not asserted repository commits.

## 1. Required rejections and boundary cases

| Case | Offered record or claim | Required adjudication | Contract test demonstrated |
| --- | --- | --- | --- |
| NV-01 blank result | `result` empty, with a command named | **Invalid; not PASS.** Execute and retain evidence or record `NOT_RUN` with real blocker and D-8 fields. | Blank is not a state implying success. |
| NV-02 skipped gate | `result = SKIP` because an artifact is unavailable | **Invalid result.** Convert to `NOT_RUN`, name the artifact blocker, owner role and expiry. | `SKIP` never hides a prerequisite failure. |
| NV-03 outputless runtime PASS | `result = PASS`, `command_or_check = python3 -B checks/example.py`, no output | **Invalid.** Runtime PASS requires captured stdout/stderr and exit code at the same head. | Running or naming a command is not captured evidence. |
| NV-04 documentation review mislabelled | Reviewer writes a useful attestation but labels it runtime output | **Invalid as submitted.** Preserve it as `inspected` documentation evidence; correct the evidence type rather than promote it to runtime PASS. | Documentation decisions are attestations, not terminal output. |
| NV-05 missing documentation attestation | "Looks correct" with no reviewer session or full head | **Invalid.** Supply independent session, reviewed full head, reviewed artifact list and verdict; a text assertion is not proof. | Identity and scope of review are mandatory. |
| NV-06 failing review without diagnosis | Attestation says the gate fails, with no explanation of what failed | **Invalid.** Retain the attestation and add a written diagnosis. The failure is not edited away. | `FAIL` requires its evidence and diagnosis. |
| NV-07 stale head | A captured PASS at `aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa` is offered for handed-off head `bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb` | **Stale; reject for this handoff.** Rebind with a new run/check or `NOT_RUN`. Do not edit the original record's head. | Captures never float across commits. |
| NV-08 environment substitution | A stock-driver cell is offered to satisfy an nvdriver-cell requirement | **Reject.** Driver is part of environment identity; the unmatched cell cannot cross-credit the target gate. | Environment equality is essential, not cosmetic. |
| NV-09 failure erased by retry | First test fails, command is rerun after an undocumented change and the replacement record reports only PASS | **Invalid new record and unchanged original FAIL.** Name the issue, disposition and authorization for the change; link old and new records, and prove the negative case still rejects. | No retry-to-green or history erasure. |
| NV-10 weakened check after failure | Measured mismatch occurs; expected value or tolerance is edited to make it agree | **Invalid.** Keep original failure and observed values; a separately justified new contract gets a new independently reviewed record. | No editing the gate to fit a result. |
| NV-11 unowned `NOT_RUN` | `result = NOT_RUN`, blocker `TBD`, no owner or expiry | **Invalid.** Name the actual blocker, use supplied ownership or D-8 `rustilio maintainers` / `2027-01-25`; never invent or leave blank. | Ownership fields are real and scoped. |
| NV-12 ownership added to PASS | `result = PASS` with `blocker = needs GPU owner`, `owner_role = example` | **Invalid.** Such a row has a missing prerequisite and cannot be PASS; a PASS/FAIL row has no owner/blocker/expiry. | Ownership fields appear only on `NOT_RUN`. |
| NV-13 fourth evidence class | A row uses `NOT_RUN` or `BLOCKED` as its evidence class | **Invalid.** Use the appropriate one of measured/inspected/inferred/unverified; gate disposition remains a separate field. | Four evidence classes exactly. |
| NV-14 double-backed model success | A fake model returns plausible tokens and is offered as successful model inference or quality evidence | **Reject as support; remove/replace the double before acceptance.** Exact artifact identity and a real measured cell are required. | No fake success or quality. |
| NV-15 fixture performance | A one-shot synthetic fixture throughput is offered as model decode performance | **Reject as performance evidence.** The sample is at most an isolated fixture observation; model throughput needs the declared real-artifact cell and minimum samples. | Fixture paths never support model performance. |
| NV-16 valid refusal using a double | An injected invalid driver-kind probe refuses before any device action | **Admissible negative evidence only**, provided it is off-device, fail-closed and the output is captured. Record the exact refusal behavior; do not infer a successful driver/model path. | Doubles have one bounded permitted role. |
| NV-17 unrelated refusal | A passing test of malformed request rejection is offered as proof that generation works | **Reject the inference.** Keep the bounded refusal result if otherwise valid; generation remains `NOT_RUN`. | Negative coverage is not transferable success. |
| NV-18 absent optional overlay | `.devgate/` is absent locally, while the tracked required checks have valid records | Optional-local-extras row stays `NOT_RUN` with its named reason and D-8 fields. **It does not block tracked definition of done, does not count as a pass and cannot erase any tracked red gate.** | O-REV-2 tracked-input boundary. |
| NV-19 present optional overlay | Untracked overlay reports PASS beside a tracked hard-gate FAIL | Retain only as local supplementary evidence. **Tracked FAIL stays FAIL.** | Overlay cannot upgrade tracked state. |
| NV-20 claim from metadata | Header/file size/declared context is used to say a model fits and supports its declared maximum context | **Reject as non-supporting.** Keep bounded header coverage and unknown context; require identity, placement and measured cells. | Metadata is not fit or usable-context proof. |
| NV-21 claim from history or slice | A historical snapshot or bounded CPU slice is used to claim family or GPU model support | **Reject as non-supporting.** Preserve its exact isolated observation; it does not prove a family, model-class or device acceptance claim. | Historical/prototype evidence has a bounded role. |
| NV-22 incomplete support row | Actual output is measured, but model digest, driver or driver/backend identity is missing | **Reject as a support claim.** Preserve raw observations but complete tested-cell identity first. | Support requires all identity and input fields. |

## 2. Reviewer acceptance exercise

The reviewer must be able to state, without inferring from the writer's
summary:

1. Why each row above is invalid or, for NV-16, strictly negative evidence;
   how NV-18 differs from a missing required tracked input.
2. What exact evidence distinguishes a runtime PASS from a documentation PASS,
   and what additional information a FAIL retains.
3. Where the ownership fields are forbidden, where D-8 supplies an otherwise
   missing owner/expiry, and why that settlement does not make an unowned or
   expired row green.
4. Why a stale head or changed environment requires new evidence and why an
   old failure remains visible after a separately dispositioned fix.
5. Which support statements remain outside every P0 gate: actual generation,
   family/model support, fit, usable context, device acceptance, quality and
   performance.

A proposed sprint-acceptance marker and a gate record provide different
controls. Neither can replace the other. No author claim or ticket alone
satisfies this exercise; the independent reviewer must persist its findings
before task acceptance.
