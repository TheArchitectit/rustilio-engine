# Proposal — evidence governance addenda

## Why

The 2026-12-25 full-tree review produced 105 findings: 7 critical, 61 major,
31 minor and 6 question. Four classes recur across the tree:

- **Evidence-envelope breaches.** Device results produced outside the approved
  execution envelope sit beside accepted evidence, tracked records carry machine
  identifiers and private paths, and out-of-envelope runs are retained without a
  label that separates them from acceptance evidence.
- **Privacy leaks.** Hostnames, usernames, personal absolute paths and another
  programme's operational backlog appear in tracked documents and filenames,
  although the repository's own rule forbids them.
- **Gate-integrity contradictions.** The definition of done depends on a tool
  that exists only in the untracked overlay; package states disagree about which
  gate owns the second graph; four decision-numbering schemes and two gate
  ladders coexist; and "no waivers" is asserted over an advisory gate that
  cannot block.
- **No-double-policy collisions.** The governance set instructs proving
  refusals "with fakes" and describing an "offline fakes" preflight, while the
  global rule forbids mock, fake and stub code. No text states which doubles are
  permitted, so some packages rest acceptance-shaped results on fixtures.

The review's questions need one authoritative answer rather than another round
of per-package edits. This package records the answers as decisions and binds
them as requirements, so the implementation waves that follow can work against a
fixed contract instead of re-litigating each point.

## What Changes

- Record seven architect decisions (D-REV-1..7) and six engineering-owner
  rulings (O-REV-1..6), all dated 2026-12-25, in `design.md`.
- Add six capability deltas, each with requirement IDs and scenarios:
  - `evidence-envelope` (`ev-env-01..05`): sensitive data placement, no host
    identifiers in tracked evidence, out-of-envelope results as labelled
    history, authorization-bearing device evidence, and one evidence class per
    claim.
  - `test-double-scope` (`td-01..05`): doubles only for fail-closed, refusal,
    negative and error-boundary proofs, only behind a real injected seam, only
    under `tests/`, never supporting a success or acceptance claim, with
    impersonating fixtures scheduled for removal.
  - `gpu-cell-separation` (`gpu-cell-01..04`): a Pascal GP102 research-control
    cell and a 16 GiB Ada product-qualification cell with separate gates, never
    cross-credited.
  - `p5-nvdriver-gate` (`p5-nv-01..05`): a current same-cell nvdriver PASS is a
    hard requirement of every P5 qualification, additional to and never
    replacing the stock P5.1a and P5.1b controls; tri-state results; execution
    self-authorized; failure of the nvdriver arm stops the row.
  - `openspec-sha-provenance` (`ops-sha-01..05`): every openspec package
    records an authored-at tree SHA and pinned full-SHA evidence; the proof
    ledger binds requirement to source sha256; docs-only work records an
    explicit GAP; ledgers regenerate in the same diff. No competing digest
    format (D-REV-5).
  - `aiggp-gate-wiring` (`gate-wire-01..05`): the full 30-gate suite runs
    locally and in CI; the uniform gate-report contract; `NOT_RUN` with a named
    reason instead of a silent drop; the fleet image carries the Rust toolchain
    at the exact per-run stable identity plus the gate toolchain; the boundary
    gate runs against the declared product-tiers
    boundary (BSD-3-Clause per D-REV-7, declared empty), and a gate whose premise
    truly does not exist reports `NOT_RUN`, never faked (D-REV-6).
- Add `findings-ledger.md`: one row per finding from the review digest, each
  with a severity, a repo-relative location, a short issue, a disposition and
  the requirement or task that covers it; plus a separate post-review
  gate-validation section for the defects the 30-gate validation run found.
- Add `tasks.md`: unchecked waves for this package and core re-documentation,
  the remaining re-documentation, implementation, and validation when builds
  resume.
- Add `traceability.md`: the marker plan, and what is offline or NOT_RUN.

## Supersession

D-REV-4 supersedes every statement that the alternate kernel driver "is never a
dependency of P5", including the accelerator capability's current wording that
the alternate driver is an independent hold and not a prerequisite. A current
same-cell nvdriver PASS becomes a hard requirement of every P5 qualification, in
addition to the stock controls. Execution is self-authorized work: the AI sets up its own safeguards and executes on the named cell.

## Decisions

| ID | Decision (short) | Decider | Date |
| --- | --- | --- | --- |
| D-REV-1 | Sensitive operational data goes to `infra-info` or an ignored local drop; tracked text and filenames are sanitized | architect | 2026-12-25 |
| D-REV-2 | Doubles are permitted only for fail-closed, refusal, negative and error-boundary proofs; no claim rests on one | architect | 2026-12-25 |
| D-REV-3 | Pascal GP102 is the research-control cell (G2); the 16 GiB Ada card is the product-qualification cell; never cross-credited | architect | 2026-12-25 |
| D-REV-4 | A current same-cell nvdriver PASS is a hard requirement of every P5 qualification, additional to the stock controls | architect | 2026-12-25 |
| D-REV-5 | Every openspec package carries SHA provenance (authored-at tree SHA + pinned full-SHA citations), tracked in `openspec/SHA-PROVENANCE.md` and enforced by the framework's sha256 proof ledger | architect | 2026-12-25 |
| D-REV-6 | Every gate in the AIGGP suite is wired locally and in CI (green, honest debt, or NOT_RUN with a named reason); the fleet image carries the full Rust toolchain at the exact per-run stable identity and the gate toolchain | architect | 2026-12-25 |
| D-REV-7 | BSD 3-Clause applied project-wide (LICENSE, Cargo.toml, CONTRIBUTING); the product-tiers boundary is declared empty at `fleet-manager/manifest.json` | architect | 2026-12-25 |
| O-REV-1 | P5.2 owns device-path second-graph qualification; P6.2a owns its own release-envelope GPU product-path second-graph qualification against the independent CPU oracle; no cross-credit. GPU-only product inference on open GGUF; the CPU side is a test phase only, never a product backend, serving path or fallback | engineering owner | 2026-12-25 |
| O-REV-2 | The definition of done counts tracked gate inputs only; `.devgate/` runs are optional local extras | engineering owner | 2026-12-25 |
| O-REV-3 | Docs-only P3.2 exercises use labelled nameplate-plus-margin inputs and never claim observed capacity | engineering owner | 2026-12-25 |
| O-REV-4 | Evidence classes are exactly measured, inspected, inferred and unverified; NOT_RUN is a disposition | engineering owner | 2026-12-25 |
| O-REV-5 | The cadence limit blocks in every mode, candidate included; an over-limit batch is refused, not warned | engineering owner | 2026-12-25 |
| O-REV-6 | Token budgets are code-as-truth: a conflicting `max_completion_tokens`/`max_tokens` pair is rejected | engineering owner | 2026-12-25 |

The full substance of each decision, and how it applies tree-wide, is in
[`design.md`](design.md).

## Scope and release cadence

This package lands the gate wiring and provenance artifacts it specifies,
alongside its documentation. It adds `scripts/run-aiggp-gates.sh`, the
`.github/workflows/gates.yml` workflow, `ops/ci/fleet-image/`, the `.guardrails`
fixtures (`charset-allowlist.json`, `manifest-joins.json`,
`silent-success-allowlist.json` and the required `scope.json` fields), `LICENSE`
(BSD-3-Clause), `fleet-manager/manifest.json`, the proof ledger
(`.guardrails/openspec-proof-ledger.json`), `openspec/INDEX.md` and
`CHECKSUMS.sha256`, plus doc and spec refreshes and small `src/` and `tests/`
spec-marker edits. It is change **#5** of the current release window. The
cadence limit blocks in every mode, including candidate mode: a release is
required before any further change package, and an over-limit batch is refused
rather than warned (O-REV-5). No other new change package is created by this
wave.

What remains future is the fleet image builder run at CI enrollment and the
fleet-runner enrollment, plus the platform-operator tasks still open in
`tasks.md` (5.2, 5.8, 5.9, 5.10). The gate runner
runs every AIGGP gate locally, and the CI workflow is wired but unenrolled until
a runner is enrolled; the close-out suite reports its real dispositions rather
than a silent green, with the proof, version-truth and completion-audit gates
honestly red (PRG-01, PRG-02, PRG-15; D-REV-5, D-REV-6).

## Capabilities

### New Capabilities

- `evidence-envelope`: where sensitive operational data lives, what a tracked
  evidence record may contain, and how out-of-envelope results are labelled.
- `test-double-scope`: the only permitted uses of test doubles, and the ban on
  acceptance claims resting on them.
- `gpu-cell-separation`: the two hardware cells and the rule that neither
  credits the other.
- `p5-nvdriver-gate`: the nvdriver requirement layered on every P5
  qualification.
- `openspec-sha-provenance`: per-package SHA provenance, pinned full-SHA
  citations, the proof-ledger binding, recorded absence for docs-only work, and
  regeneration.
- `aiggp-gate-wiring`: the full suite locally and in CI, the uniform gate-report
  contract, NOT_RUN with a named reason, the fleet image toolchain, and
  structurally inapplicable gates reported honestly.

## Impact

This package lands tracked gate wiring, provenance and repository scaffolding
alongside its documentation: the gate runner script, the CI workflow, the fleet
image definition, the `.guardrails` fixtures, `LICENSE`,
`fleet-manager/manifest.json`, the proof ledger, `openspec/INDEX.md` and
`CHECKSUMS.sha256`, together with doc and spec refreshes and small `src/` and
`tests/` spec-marker edits that add no runtime behaviour or dependency change
and cut no release. The 105-row review ledger gives every finding one
disposition: 5 to the evidence-envelope spec, 3 to the test-double spec, 3 to
the P5 nvdriver spec, 9 to an owner ruling, 1 corrected by this package's own
text, 56 to the second re-documentation wave, and 28 to architect input (the
six question-type rows plus twenty-two rows whose answer needs an owner value
this wave cannot supply). A separate post-review gate-validation section
records the defects the 2026-12-25 30-gate validation run found, each
dispositioned to the SHA-provenance or gate-wiring spec, the second wave, or a
named architect blocker. Every tracked file added here carries sanitized text
only; raw operational detail belongs in the external `infra-info` checkout or a
local, ignored `infra-info/` drop.

Links: [design](design.md), [findings ledger](findings-ledger.md),
[tasks](tasks.md), [traceability](traceability.md),
[evidence-envelope](specs/evidence-envelope/spec.md),
[test-double-scope](specs/test-double-scope/spec.md),
[gpu-cell-separation](specs/gpu-cell-separation/spec.md),
[p5-nvdriver-gate](specs/p5-nvdriver-gate/spec.md),
[openspec-sha-provenance](specs/openspec-sha-provenance/spec.md),
[aiggp-gate-wiring](specs/aiggp-gate-wiring/spec.md).
