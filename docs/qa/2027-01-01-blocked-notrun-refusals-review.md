# Review: blocked, NOT_RUN and refusal surfaces (2027-01-01)

[inspected and measured, commands `python3 -B scripts/collaboration.py status`,
`.guardrails/spec-dispositions.json` read, `scripts/slice_ledger.py check` CI
row, `seal-gap-acceptance.py` refusal record, gate tables from the day's CI
runs] Owner instruction: "the blocked not run and refusals are causing problems
we need to review." This note classifies every such surface observed today,
separates the ones that are broken from the ones that are the system working,
and records what was fixed. It changes no gate and weakens no rule.

## A. Broken process - recovered today

**A1. The PT-0050 claim dead-end.** One partition was stuck for hours in a
state no ordinary command could leave: `claimed` by a retired session label
(`direct-fix`) at a submitted SHA that two events had superseded (the
record-only descendant, then the ordered topology history scrub that moved
every SHA). A `reject` returned the claim without clearing it (by design: the
holder keeps the claim to fix the submission), a fresh `checkout` was refused
(`claimed by direct-fix`), and the recorded commit can never match a reachable
tip again. The only exits were the 24-hour lease expiry or the lead override.

Recovered at 2027-01-01 by the documented override path: `release --override`
with the reason recorded in the ledger, a fresh claim, and a re-anchored
submission of the reviewed content (`40ae527fcbe21f3e787ca800c9160b05568f4748`,
pushed ref verified). The partition is now `in_review` at its real tip.

Root causes, for the record: (1) the state machine has no re-anchor path - a
history rewrite (which the scrub policy explicitly contemplates) invalidates
every recorded submission SHA permanently, and the holder cannot submit a
superseded SHA by definition; (2) a holder label can outlive its session, so
the reject-to-holder return can park a claim on an actor that will never act.
Neither is a lie detector problem; both are lifecycle gaps.

Recommended (tooling, small): a `resubmit`/`reanchor` operation that lets the
holder - or the lead with a recorded reason - replace the submission commit of
an open claim with its reviewed successor, and a scrub checklist step that
re-anchors open claims through the preserved commit map. Until then, the
override path above is the sanctioned recovery and is what happened here.

## B. Stale records - needs a ruling

**B1. `.guardrails/spec-dispositions.json` contradicts the sealed gap
manifest.** All 32 rows carry the literal placeholder `BLOCKED: architect
input (see evidence-governance-addenda)` in BOTH the owner and expiry fields,
and 23 of them label requirements `ABSENT` or `NOT_RUN` - while the
independently sealed gap manifest (2027-01-01, 32 entries verified) proves
exactly those requirements. Two records in one tree disagree about the same
requirements. The placeholders were honest when written ("an owner and expiry
are required and absent, so they are recorded as the BLOCKED marker and not
invented"), but they have become the dominant texture of the record surface -
this is the "blocked not run" the owner is seeing.

Recommended: reconcile the table to the sealed manifest (rows now proven cite
the acceptance claim as their record), and replace the placeholder with the
owner the repo's role table can actually name - lead for gate wiring and
provenance rows, CI lead for runner rows, device owner for the device rows -
plus a revisit date in the expiry field. Rows that genuinely wait on an
architect decision keep the marker but name the decision (D-4, D-5) and a
revisit date. This is a records change, not a rule change.

## C. Honest holds - keep these

**C1. Device legs (LQ-026/LQ-027, the served-request row, the
product-accelerator device family).** NOT_RUN with a named blocker and owner
is the CORRECT record: the runs need the approved bare-metal cell, and the
fail-closed acceptance rule the owner set demands exactly this shape. The fix
is a device window and its owner, not the label.

**C2. The completion backlog** (54 proof rows, 83 completion rows after
today's wiring). Open rows with named owners and reasons are the honest
labels until the code and measurements exist. Recasting them green would be
the lie the gates exist to catch.

## D. Refusals that are the system working - keep these

- The independent audit's refusal of the first gap binding (a mechanically
  perfect citation whose artifact registered the rule without stating it, and
  whose note claimed an owner the artifact explicitly denied). This refusal
  is the reason the seal means anything.
- The completion lane's refusal of four wrong proof bindings proposed for
  tests that do not assert those requirements.
- The tooling's fail-closed refusals: a push refused without the check, a
  claim refused while held, a seal refused while the verifier is the actor,
  an accept refused without both test legs. Each one is load-bearing.

## E. In flight at this note

- The `claim-ledger` gate reports 7 rows (`SL-0001..0005`, `SL-0009`,
  `SL-0011`): "accepted commit not on origin/main" - the scrub moved their
  accepted SHAs. The re-anchoring is designed (registry baselines re-point
  through the preserved commit map with the old SHA kept in the note;
  event-backed slices go through the sanctioned reopen -> claim -> submit ->
  accept at the successor) and lands next.
- PT-0050 sits correctly in `in_review`: its acceptance waits on the GPU legs,
  which is the fail-closed rule and not a defect.

## The standing question this feeds

None of the above changes the pending ruling: whether the pending branches
land now with these honest NOT_RUN rows named (the repo's release practice,
option a) or wait for the completion gates to reach zero (option b). The
review's position: the C and D classes must stay as they are under either
option; A is fixed; B is a records reconciliation that should happen either
way.
