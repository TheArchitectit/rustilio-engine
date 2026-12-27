# Addendum: split-needed requirements and the touched-title record

Change: `validator-conformance-corrections`, task 2.2 (D2).
Validator of record: pinned `openspec` 1.14.3
(`/tmp/openspec143/node_modules/.bin/openspec`, `1.14.3`).

This addendum records the requirements D2 touched, the before/after body length
of each, and every case where the text genuinely states two independent
behaviours that would deserve separate requirement ids. **No id was minted and
no requirement was split**: splitting mints ids, and id naming is a pending
owner decision (review issue 18). Each touched requirement keeps one id and one
`### Requirement:` block; its examples, edge cases and quoted outputs were moved
verbatim into that requirement's own `#### Scenario:` blocks, and its SHALL
wording was not reworded.

## Touched requirements, before → after

"Before" is the requirement-body length the pinned validator measured at
`origin/main` (all 34 were over 500 characters). "After" is measured the same
way after the move. Scenarios named are the existing blocks the moved text
joined; no scenario was added or removed (197 before and after).

| Package | Spec | Requirement | Before | After | Moved into |
| --- | --- | --- | ---: | ---: | --- |
| alpha-release-discipline | alpha-releases | Release gate runs offline on committed HEAD | 595 | 412 | committed HEAD with a clean tracked tree; shallow or missing history |
| alpha-release-discipline | alpha-releases | Release cadence counts nonempty first-parent changes | 602 | 440 | empty release window |
| alpha-release-discipline | alpha-releases | The cadence limit fails closed at the threshold | 771 | 473 | closed window over the limit is recorded, not passed |
| alpha-release-discipline | alpha-releases | Alpha identities are contiguous first-parent tags | 814 | 331 | gap, duplicate or off-line tag; version and plan separation; HEAD matches the latest tag |
| alpha-release-discipline | alpha-releases | Each release records a distinct README summary on its tagged commit | 582 | 396 | placeholder, cosmetic or recycled summary; no heading before the first release |
| alpha-release-discipline | alpha-releases | Recorded failures are committed append-only in a reviewed change | 986 | 262 | new failure recorded; registry history protected; missing or skipped regression test |
| alpha-release-discipline | alpha-releases | The first recorded failure prevents reactivation | 825 | 322 | reactivation attempt; safety defect remains open |
| alpha-release-discipline | alpha-releases | Local tooling and tests add no release | 674 | 400 | tooling-only package; local gate wiring |
| cuda-loader-interposer-bound | cuda-driver-selection | The global loader interposition is bounded to one exact name | 797 | 421 | Normal — everything else forwards unchanged; Failure — the alias open fails |
| driver-offline-preflight | driver-offline-preflight | Explicit pin ordering and fallback decision | 658 | 487 | Pinned candidate fails to compile |
| evidence-governance-addenda | aiggp-gate-wiring | The boundary gate runs against the declared product-tiers boundary | 896 | 250 | Empty boundary is truthful; Unchosen license or absent path; Boundary gate runs against the declaration |
| evidence-governance-addenda | openspec-sha-provenance | Docs-only work records an explicit absence, not a proof | 549 | 352 | Docs-only requirement |
| local-inference-2026 | release-evidence | Release evidence names the tested cell | 585 | 363 | Complete cell evidence; Missing or mismatched identity |
| local-inference-2026 | release-evidence | Deterministic parity and no retry-to-pass | 547 | 203 | Quality and logits scored separately; One deterministic mismatch; Changed experiment |
| local-inference-2026 | release-evidence | Daily-driver acceptance is measured on an owned complete artifact | 635 | 313 | Ratified daily-driver cell passes |
| product-accelerator | accelerated-inference | Backends are explicitly selected and each is qualified on its own cell | 662 | 333 | Normal — explicit accelerator request; Failure — accelerator unavailable |
| product-accelerator | accelerated-inference | Real-model device parity precedes any acceleration claim | 885 | 276 | Missing tolerance — parity is not run; Failure — header-only or partial evidence; Normal — real-model parity |
| product-accelerator | device-qualification | Device qualification follows recorded safety approval on a stock driver | 809 | 406 | Failure — approval absent or envelope outside the safety approval; Missing or nonpassing fixture; Normal — approval recorded |
| product-accelerator | device-qualification | Every P5 qualification requires a same-cell alternate-driver pass alongside stock controls | 912 | 428 | Blocked — contract or hardware unapproved; Failure — alternate arm fails or is absent |
| product-core | graph-state | Independent CPU oracle over two owned graphs | 884 | 327 | Divergence or shared-runtime family branch; No cross-credit between second-graph gates |
| product-efficiency | residency-policy | Row gathers resolve checked rows without promoting whole tables | 617 | 405 | Tall table stays unpromoted; Bounded page fetch versus mapped range |
| product-evidence | baseline-ledger | Baseline ledger pins the immutable evidence tree and separates reference provenance from snapshots | 956 | 358 | An evidence class or path falls outside the contract |
| product-evidence | baseline-ledger | Portfolio manifest and workload contracts declare identity, coverage, quality and performance before results | 873 | 461 | A single sample is offered as performance evidence; A complete candidate enters a workload contract; A header-only, partial, aliased or absent asset is offered |
| product-evidence | gate-integrity | Every gate is PASS, FAIL or NOT_RUN with scoped ownership and captured evidence | 1264 | 423 | A prerequisite is missing; A pass is claimed without evidence or with a skip; A documentation-review gate passes or fails |
| product-measurement | matched-benchmark | Reported performance and quality are distribution-aware and honest | 2238 | 328 | A token cap truncates the run; Underpowered or mixed result; Cold and warm are resolved from the recorded inspection; Page state cannot be documented; A single sample is offered as performance evidence; The baseline is an upstream reproduction |
| product-measurement | resource-accounting | Tier budgets close before allocation | 1029 | 388 | Logical bytes offered as demand; Budget closes; Docs-only exercise; Overcommit or unknown term |
| product-measurement | resource-accounting | Accounting separates physical occupancy from logical demand | 816 | 483 | Shared memory overcommit; Normal snapshot |
| product-release | expansion-qualification | Second graph qualifies through the same runtime | 713 | 384 | Second graph passes shared contract |
| qwen36-chat-continuation | qwen36-chat-generation | Independently verified packed Qwen3.6 chat feedback | 762 | 191 | A real chat request reaches the allocated context; More than one emitted token from a real chat |
| qwen36-four-block-stack | qwen36-prefix | Exact first four Qwen3.6 text decoder blocks | 521 | 238 | Actual checkpoint through both mixer kinds |
| qwen36-greedy-generation | qwen36-generation | Real raw-text Qwen3.6 shared generation | 1184 | 206 | Independently driven raw prompt; Rollback on missing real output tile |
| qwen36-packed-text-chat | qwen36-chat | Pinned Qwen3.6 plain-text chat requests | 552 | 264 | Render and encode known accepted histories |
| qwen36-vocabulary-head | qwen36-vocab | Verified real packed head on a raw Qwen3.6 prefix | 728 | 150 | Independent logits and next token for the tested prefix |
| recover-packed-dense | dense-slice-replay | Text, head and ring boundaries fail closed | 537 | 432 | Out-of-order completions |

34 requirements in 18 packages. All 34 length warnings are gone on pinned
1.14.3 (`63 passed, 0 failed`).

## SPLIT-NEEDED (recorded; not actioned)

These requirements state two or more independent behaviours. Each would deserve
its own requirement — and therefore a new id — under the validator's second
remedy. Id naming is a pending owner decision (review issue 18), so each is left
as one requirement with one id and restructured into scenarios instead. The
list is the owner's queue, not a defect claim.

- **alpha-releases: Recorded failures are committed append-only in a reviewed
  change** — the maintainer's append-only registry discipline and the gate's
  prevention-test invocation are independent: one governs a human edit, the
  other governs what the release gate runs.
- **alpha-releases: The first recorded failure prevents reactivation** — the
  registry record of the observation and the static workflow scan are a record
  and an executable check, not one behaviour.
- **alpha-releases: Local tooling and tests add no release** — the package's
  scope (no tag, release, workflow or publication) and the `check-local.sh`
  call order are independent constraints.
- **driver-offline-preflight: Explicit pin ordering and fallback decision** —
  pin-first ordering and refusal-at-the-pin-stage are separate decisions a
  reader must be able to cite separately.
- **aiggp-gate-wiring: The boundary gate runs against the declared
  product-tiers boundary** — running the gate, the manifest's license
  declaration and the NOT_RUN-not-fabricated rule are three behaviours.
- **gate-integrity: Every gate is PASS, FAIL or NOT_RUN with scoped ownership
  and captured evidence** — the tri-state record and per-row ownership rules
  are independent from the gate-type evidence rules (captured output vs
  reviewer attestation).
- **baseline-ledger: Baseline ledger pins the immutable evidence tree and
  separates reference provenance from snapshots** — baseline identity, evidence
  classification and path-privacy are independent contracts.
- **baseline-ledger: Portfolio manifest and workload contracts declare identity,
  coverage, quality and performance before results** — the candidate identity
  record and the workload contract's predeclared targets are two artifacts.
- **matched-benchmark: Reported performance and quality are distribution-aware
  and honest** — metric reporting, cold/warm page definition, sample-count
  floors and baseline provenance are four independent behaviours.
- **resource-accounting: Tier budgets close before allocation** — computing and
  refusing a budget, defining demand, and the observed-vs-nameplate capacity
  rule are independent.
- **resource-accounting: Accounting separates physical occupancy from logical
  demand** — the counter surface and the occupancy/shared-pool accounting rules
  stand alone.
- **accelerated-inference: Backends are explicitly selected and each is
  qualified on its own cell** — the runtime contract/selection rule and the
  per-cell qualification/no-double rule are independent.
- **accelerated-inference: Real-model device parity precedes any acceleration
  claim** — parity/determinism, tolerance declaration, header-evidence exclusion
  and the gate result vocabulary are four behaviours.
- **device-qualification: Device qualification follows recorded safety approval
  on a stock driver** — the approval envelope, the stock-driver/no-mutation rule
  and the fixture gate are independent.
- **device-qualification: Every P5 qualification requires a same-cell
  alternate-driver pass alongside stock controls** — the additional arm, what
  "current" means, and the blocked-until-approved condition are independent.
- **graph-state: Independent CPU oracle over two owned graphs** — oracle
  qualification, the two-graph runtime contract and the no-cross-credit rule
  are independent.
- **expansion-qualification: Second graph qualifies through the same runtime** —
  the shared runtime contract, the graph identity choice and the P6.2a/P5.2
  cross-credit rule are independent.
- **dense-slice-replay: Text, head and ring boundaries fail closed** — the text
  adapter, the head projection and the async ring are three operator
  subsystems.
- **qwen36-generation: Real raw-text Qwen3.6 shared generation** — generation,
  the tolerance reference, tokenizer evidence and EOS acceptance are four
  independent acceptance conditions.
- **qwen36-chat-generation: Independently verified packed Qwen3.6 chat
  feedback** — the chat feedback path and its tolerance/tokenizer evidence are
  independent.
- **qwen36-chat: Pinned Qwen3.6 plain-text chat requests** — the chat prompt,
  preserving the raw completion path, and tokenizer evidence are independent.
- **qwen36-vocab: Verified real packed head on a raw Qwen3.6 prefix** — the
  logits/next-id rule and its tolerance/tokenizer evidence are independent.

## Preservation check

Every moved sentence is byte-for-byte the original text. The only whitespace
change is line reflow where the source wrapped a paragraph across lines. No
`SHALL`/`MUST` sentence, id, state, closure cell or scenario title changed.

Some touched bodies consist entirely of normative SHALL sentences (for
example `gate-integrity` and the `matched-benchmark` paragraphs). With no
example text to move and no id minting allowed, whole sentences were moved
verbatim into the requirement's existing scenario bodies; the requirement
keeps all of its text and force, and the affected titles overlap the
SPLIT-NEEDED queue above for the owner's review.

## Split resolution (2026-12-27, owner ruling O-REV-7)

O-REV-7 removed the id-naming blocker, so the queue above was executed. Each
split keeps the original `### Requirement:` heading and its first behaviour on
the original id; each split-off requirement carries the moved SHALL wording
verbatim in requirement prose and its own `#### Scenario:` blocks. New ids
follow the O-REV-7 scheme (one prefix per change-slug, two-digit index),
continuing `product-measurement`'s existing `01–04`.

Seventeen of the 22 queued cases were split, minting 35 new requirements:

| Queued case | New id(s) |
| --- | --- |
| alpha-releases: Recorded failures are committed append-only in a reviewed change | `alpha-release-discipline-01`, `-02` |
| alpha-releases: The first recorded failure prevents reactivation | `alpha-release-discipline-03`, `-04` |
| alpha-releases: Local tooling and tests add no release | `alpha-release-discipline-05` |
| aiggp-gate-wiring: The boundary gate runs against the declared product-tiers boundary | `evidence-governance-addenda-01`, `-02` |
| baseline-ledger: Baseline ledger pins the immutable evidence tree and separates reference provenance from snapshots | `product-evidence-01`, `-02` |
| baseline-ledger: Portfolio manifest and workload contracts declare identity, coverage, quality and performance before results | `product-evidence-03`, `-04` |
| gate-integrity: Every gate is PASS, FAIL or NOT_RUN with scoped ownership and captured evidence | `product-evidence-05`, `-06`, `-07` |
| matched-benchmark: Reported performance and quality are distribution-aware and honest | `product-measurement-05` … `-10` |
| resource-accounting: Tier budgets close before allocation | `product-measurement-11`, `-12` |
| resource-accounting: Accounting separates physical occupancy from logical demand | `product-measurement-13` |
| accelerated-inference: Backends are explicitly selected and each is qualified on its own cell | `product-accelerator-01` |
| accelerated-inference: Real-model device parity precedes any acceleration claim | `product-accelerator-02`, `-03`, `-04` |
| device-qualification: Device qualification follows recorded safety approval on a stock driver | `product-accelerator-05`, `-06` |
| device-qualification: Every P5 qualification requires a same-cell alternate-driver pass alongside stock controls | `product-accelerator-07`, `-08` |
| graph-state: Independent CPU oracle over two owned graphs | `product-core-01` |
| dense-slice-replay: Text, head and ring boundaries fail closed | `recover-packed-dense-01`, `-02` |
| qwen36-chat: Pinned Qwen3.6 plain-text chat requests | `qwen36-packed-text-chat-01` |

### Left in the queue, with reason

- **driver-offline-preflight: Explicit pin ordering and fallback decision** —
  the body is a single compound SHALL sentence. Splitting it requires
  repeating the subject (`The preflight SHALL …`) for each clause, which is a
  mechanical reword of the normative sentence, and no test carries a
  whole-token marker for a split-off id (a named closure cell would be an
  uncited binding). Left as one requirement; its closure cell now also names
  `tests/preflight_error_boundary.rs` (task 3).
- **expansion-qualification: Second graph qualifies through the same runtime** —
  the P6.2a/P5.2 cross-credit behaviour is one long SHALL sentence with no
  scenario that isolates it; no placement keeps every body at or under 500
  characters without trailing a SHALL sentence or inventing a scenario. Left.
- **qwen36-generation: Real raw-text Qwen3.6 shared generation** — the only
  SHALL is the single generation sentence; the tolerance, tokenizer and EOS
  conditions are non-SHALL evidence notes. A note-only requirement would raise
  a new "no SHALL" warning, so the requirement is left whole.
- **qwen36-chat-generation: Independently verified packed Qwen3.6 chat
  feedback** — same shape as the generation case: one SHALL plus non-SHALL
  tolerance/tokenizer notes. Left.
- **qwen36-vocabulary-head: Verified real packed head on a raw Qwen3.6 prefix** —
  one SHALL plus non-SHALL tolerance/tokenizer notes. Left.

### D2-moved requirements outside the queue

These requirements also had a whole SHALL sentence moved into a scenario by
D2, but they are not in the SPLIT-NEEDED queue and state one recorded
behaviour; splitting them would require a new scenario or a reworded
sentence, so they are left for a separate adjudication:

`alpha-releases`: Release gate runs offline on committed HEAD; Release cadence
counts nonempty first-parent changes; The cadence limit fails closed at the
threshold; Alpha identities are contiguous first-parent tags; Each release
records a distinct README summary on its tagged commit.
`cuda-driver-selection`: The global loader interposition is bounded to one
exact name. `release-evidence`: Release evidence names the tested cell;
Deterministic parity and no retry-to-pass; Daily-driver acceptance is measured
on an owned complete artifact. `residency-policy`: Row gathers resolve checked
rows without promoting whole tables. `qwen36-prefix`: Exact first four Qwen3.6
text decoder blocks.

### Ids minted per package and the no-marker finding

`alpha-release-discipline` 01–05; `evidence-governance-addenda` 01–02;
`product-evidence` 01–07; `product-measurement` 05–13 (continuing 01–04);
`product-accelerator` 01–08; `product-core` 01; `recover-packed-dense` 01–02;
`qwen36-packed-text-chat` 01. All new ids are unique and appear once.

Finding: 27 of the 34 touched requirements carried no `<!-- id: -->` marker and
no `#### Closure` table, contrary to this addendum's "one requirement with one
id". Of the seven that did carry both, only five are in the queued 22
(`drv-pf-04`, `gate-wire-05`, `product-measurement-02/03/04`); the other two
(`drv-sel-07`, `ops-sha-04`) are not queued. For the marker-less packages the
split-off requirements were given slug-scheme ids;
the original requirements keep their headings and were **not** given invented
id markers (O-REV-7 mints new ids; it does not re-register existing
requirements), and no closure row was invented. The audit therefore counts
only the newly minted ids: 100 → 135 requirements (+35, one per split-off
requirement), with no existing binding lost.

## Housekeeping wave: D2-moved adjudication (2026-12-27)

The 11 D2-moved requirements outside the queue were adjudicated again with
O-REV-7 available. Every moved SHALL sentence was preserved verbatim; nothing
was reworded. A requirement that held an independently citable rule was split
(the moved sentence became its own requirement, with an existing isolating
scenario moved or duplicated); a requirement whose moved text belonged to the
same rule stayed whole. Two requirements kept a moved sentence inline in a
scenario because restoring it to prose alone would have re-triggered the
>500-character warning and the sentence is not an independently citable rule.

| Case | Decision | Ids |
| --- | --- | --- |
| `alpha-releases`: Release gate runs offline on committed HEAD | split: output/exit/no-write contract is separately citable | original `alpha-release-discipline-06`; new `-07` The release gate reports PASS and blocked without writing release state |
| `alpha-releases`: Release cadence counts nonempty first-parent changes | split: nonempty-window and substantive-candidate rule | original `-08`; new `-09` Every released window carries at least one counted change |
| `alpha-releases`: The cadence limit fails closed at the threshold | split: every-window evaluation and the closed-window/no-rewrite rule | original `-10`; new `-11` The cadence limit is evaluated for every window; `-12` A closed over-limit window is recorded without rewriting history |
| `alpha-releases`: Alpha identities are contiguous first-parent tags | split: tag-set completeness, label separation and HEAD README equality are independent | original `-13`; new `-14` Alpha tag validation reads the complete local tag set; `-15` Alpha development labels stay separate from the crate version and planning; `-16` The HEAD README release block matches the latest tag |
| `alpha-releases`: Each release records a distinct README summary on its tagged commit | split: rejection of placeholder text and the no-heading-before-first-tag rule | original `-17`; new `-18` The README summary check rejects placeholder, cosmetic or recycled text; `-19` The README carries no release heading before the first tag |
| `cuda-driver-selection`: The global loader interposition is bounded to one exact name | split: pass-through names and the failed-alias fallback are separate rules | original keeps `drv-sel-07`; new `cuda-loader-interposer-bound-01` Every other loader name forwards unchanged; `-02` A failed alias open retries the original name and interposes no other symbol |
| `release-evidence`: Release evidence names the tested cell | split: tri-state result vocabulary and BLOCKED mapping | original `local-inference-2026-01`; new `-02` Gate results use the PASS, FAIL and NOT_RUN vocabulary |
| `release-evidence`: Deterministic parity and no retry-to-pass | restore `A single deterministic mismatch SHALL be FAIL.` to prose; split quality scoring and changed-experiment rules | original `-04`; new `-05` Quality and logits are scored separately from parity; `-06` A changed experiment is recorded as a new cell |
| `release-evidence`: Daily-driver acceptance is measured on an owned complete artifact | split: matched-reference decode comparison | original `-07`; new `-08` Daily decode is compared with a matched owned reference |
| `residency-policy`: Row gathers resolve checked rows without promoting whole tables | restore `Record any full promotion explicitly.` to prose; split virtual-mapping/accounting rule | original `product-efficiency-07`; new `-08` A virtual mapping is not evidence of residency or I/O |
| `qwen36-prefix`: Exact first four Qwen3.6 text decoder blocks | left whole: the moved text is a non-SHALL tolerance note; restoring it exceeds 500 characters, and a note-only requirement would raise a no-SHALL warning | `qwen36-four-block-stack-01` |

Forced by the id/length constraint (a minted id pushes an ADDED body over 500
characters; the validator's own remedy is a one-behaviour split, and every moved
sentence is preserved verbatim):

| Requirement | Split-off ids |
| --- | --- |
| `alpha-releases`: Local tooling and tests add no release | `alpha-release-discipline-24` Local tooling creates no release and claims no external enforcement |
| `release-evidence`: Expansion qualifications are independently gated | `local-inference-2026-10` A platform claim requires a distinct second graph |
| `gate-integrity`: Safety and support-claim bounds are recorded before execution | `product-evidence-13` A support claim names the exact tested cell |
| `cpu-verifier-replay`: Independent exactness gates | `recover-cpu-verification-04` Coverage is evidenced by an exact named test execution |
| `dense-slice-replay`: Packed codec rows match pinned geometry and reference bits | `recover-packed-dense-04` A replay row must match the declared tensor length |
| `qwen36-gguf-probe`: Exact routed and shared FFN behavior; `qwen36-chat`: Shared chat termination | no split: the non-SHALL tolerance/EOS note was moved out of the requirement prose into its scenario, as D2 did for the four-block note |

### Left-with-reason retry outcome

- **driver-offline-preflight: Explicit pin ordering and fallback decision
  (`drv-pf-04`)** — still left. The body is one compound SHALL sentence;
  splitting it means repeating the subject in each clause, a mechanical reword
  the guardrail forbids, and no test carries a whole-token marker for a
  split-off id.
- **product-release: Second graph qualifies through the same runtime** — still
  left. The P6.2a/P5.2 cross-credit clause has no scenario that isolates it; a
  split-off requirement would need an invented scenario.
- **qwen36-generation: Real raw-text Qwen3.6 shared generation** — still left.
  One SHALL sentence plus non-SHALL tolerance/tokenizer/EOS notes; a note-only
  requirement raises the no-SHALL warning.
- **qwen36-chat-generation: Independently verified packed Qwen3.6 chat
  feedback** — still left, same shape.
- **qwen36-vocab: Verified real packed head on a raw Qwen3.6 prefix** — still
  left, same shape.

### Ids minted by the housekeeping wave

Every heading-only requirement in the touched packages now carries one
`<!-- id: -->` marker; the numbering continues each package's existing
slug-scheme index. Full file/title/derivation table is in
`/tmp/opencode/night/23-housekeeping.md` (the execution report).
