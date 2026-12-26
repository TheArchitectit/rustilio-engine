# Execution plan — evidence governance addenda

This queue is the route for the package. No box starts checked: the documents
below exist in the working tree, but a task is complete only when the lead has
committed it and an independent audit has passed it. Nothing in this package
runs a build, test, device, driver, model, network call or release.

Wave 1 is this commit and the core re-documentation. Wave 2 is the remaining
re-documentation. Wave 3 is implementation. Wave 4 is validation, and it does
not run until builds resume. Wave 5 is the CI-and-fleet wiring that makes every
AIGGP gate run locally and on the runner (D-REV-6) and keeps the proof ledger
and SHA provenance current (D-REV-5). Finding identifiers refer to
[`findings-ledger.md`](findings-ledger.md), which carries one row for each of the
105 review findings and a separate post-review gate-validation section for the
defects the 30-gate run found.

**Owner-directed storage addendum (2026-12-26):** the detailed append-only
ledger is now gitignored `infra-info/failure-registry.md`; the linked path is a
sanitized redirect. The description above records the original authoring
queue. Future findings append to the private record, historical task boxes do
not change, and `.guardrails/failure-registry.jsonl` remains a distinct
tracked regression-gate input, not a narrative failure log.

## Wave 1 — package and core re-documentation (this commit)

- [x] 1.1 Author [`proposal.md`](proposal.md): why, scope, supersession, the
  release-window position as change #5, and the capability list.
- [x] 1.2 Author [`design.md`](design.md): the tree-wide application of the seven
  architect decisions and six owner rulings, with the decisions recorded in
  substance and dated 2026-12-25.
- [x] 1.3 Author [`specs/evidence-envelope/spec.md`](specs/evidence-envelope/spec.md)
  with `ev-env-01..05` requirement markers and scenarios.
- [x] 1.4 Author [`specs/test-double-scope/spec.md`](specs/test-double-scope/spec.md)
  with `td-01..05` requirement markers and scenarios.
- [x] 1.5 Author [`specs/gpu-cell-separation/spec.md`](specs/gpu-cell-separation/spec.md)
  with `gpu-cell-01..04` requirement markers and scenarios.
- [x] 1.6 Author [`specs/p5-nvdriver-gate/spec.md`](specs/p5-nvdriver-gate/spec.md)
  with `p5-nv-01..05` requirement markers and scenarios.
- [x] 1.7 Author [`findings-ledger.md`](findings-ledger.md) with one row per
  review finding and [`traceability.md`](traceability.md) with the marker plan.
- [ ] 1.8 Independent audit of this package: requirements map to decisions,
  dispositions are from the fixed vocabulary, no tracked file carries a host
  identifier, and no live PASS is claimed.

Note: the package also carries two in-wave authored spec deltas,
`specs/aiggp-gate-wiring/` and `specs/openspec-sha-provenance/`, that have no
explicit 1.x authoring row above. They exist, `openspec validate` passes for
them, and the post-commit audit reviewed them as spec content (see the audit
section at the end of this file). This is a record, not a new task row.

## Wave 2 — remaining re-documentation

- [x] 2.1 Review-2026 hostname sweep. Rename every tracked record whose filename
  or text carries a hostname, username or personal absolute path; move the raw
  identifier to `infra-info` and leave a host-class reference. Cover `docs/qa/`,
  `docs/review-2026/` and the research set (`ev-env-01`, `ev-env-02`; GOV-07).
- [x] 2.2 Add the tracked ignore rule for the local `infra-info/` drop, so the
  placement rule in `ev-env-01` is enforced by the repository rather than by
  habit. The external `infra-info` checkout remains the primary store.
- [x] 2.3 Per-package contradiction fixes, one reviewed diff per package:
  - `product-accelerator/device-qualification`: remove the "independent hold,
    not a prerequisite" text and add the same-cell nvdriver requirement
    (`p5-nv-01`, `p5-nv-02`; LI-02, P5-SAFETY-02).
  - `product-core` and `product-release`: state the P5.2/P6.2a second-graph
    split and its evidence rule (`O-REV-1`; PC-06, LI-01, P3-NAMING-01).
  - `product-evidence`, `product-measurement` and `local-inference-2026`: use
    the four evidence classes only and treat `NOT_RUN` as a disposition
    (`O-REV-4`; P0-03, LI-12).
  - `alpha-release-discipline`: make candidate mode block at the limit
    (`O-REV-5`; LI-04) and make the policy file required rather than
    "defaulting to 5" (LI-13).
  - `qwen36-local-api` documentation: correct the token-budget precedence to the
    code's reject behaviour (`O-REV-6`; QWEN36-DOC-01).
  - `docs/GPU-PLAN.md` and the research set: record the D-REV-4 supersession,
    correct the G0 fakes wording to refusal proofs only, reconcile the driver
    status statements and the G-ladder labels (GPU-02, GPU-04, GPU-07, GPU-10;
    LI-03).
  - Out-of-envelope records in the root evidence ledgers: keep them as labelled
    history and remove any acceptance-shaped citation (`ev-env-03`; GOV-01,
    GOV-02, GPU-11).
  - Remaining contradiction rows in the ledger, each closed with its evidence
    path.

  Ticked by the post-commit independent audit (2026-12-25). inspected: every
  sub-bullet re-checked at `67ed423` — the package diffs named above are
  in-tree, one reviewed diff per package. The audit's refuter named one gap,
  remediated in this same diff: the stale present-tense candidate-mode claims
  in `alpha-release-discipline` (`tasks.md:25,43`, `traceability.md:9,12`)
  "only warns and exits 0" were false since the LI-04 fix and now match the
  committed gate (measured at `d751ba8`: candidate mode raises at count >=
  limit).
- [x] 2.4 SPRINTS registrations: register this change as active documentation,
  register `nvrtc-generation-selection` and its task state, give the fourteen
  qwen36 packages an explicit disposition, and give `strata-parity-baseline` a
  stated status (`re-doc`; GOV-11, GPU-09, QWEN36-GOV-06, QWEN36-STRUCT-07,
  LI-09). Ticked by the post-commit independent audit (2026-12-25). measured at
  `67ed423`: `openspec/SPRINTS.md` registers this change as active
  documentation, `nvrtc-generation-selection` with its task state, fourteen
  qwen36 rows matching the fourteen package directories (QWEN36-STRUCT-07
  remains a named structural row), and `strata-parity-baseline` with a stated
  status — zero missing registrations.
- [x] 2.5 Dispositions: record an owner-and-reason disposition for every
  requirement with no executable test, in the tracked disposition ledger, so
  `spec_traceability.py --require-dispositions` reports zero unhandled IDs. Use
  the committed `rustilio maintainers` role with the reason naming this package;
  a row that needs a named individual or an expiry is
  `BLOCKED: architect input (see evidence-governance-addenda)` and is not
  invented. Ticked by the post-commit independent audit (2026-12-25). measured:
  `spec_traceability.py --require-dispositions` → `32 dispositioned, 0
  unhandled`; owners are `rustilio maintainers` x30 and the exact
  `BLOCKED: architect input (see evidence-governance-addenda)` x2
  (drv-lane-01/03) — none invented. Dated correction 2026-12-26: the owner
  ruled that marker void as a decision gate and it is swept from every
  disposition row (all 32 carry `rustilio maintainers`, expiry `2027-01-25`);
  the measurement above is the historical record at its date, not the current
  ledger.
- [x] 2.6 Tracked-input corrections: reconcile the size overrides with current
  file sizes (GOV-06), path-neutralize or retire the overnight queue (GOV-08),
  remove or relocate the other programme's backlog (GOV-09), correct the
  failure-registry schema text (GOV-15), and state the advisory-overlay position
  in README and SPRINTS (GOV-14). Ticked by the post-commit independent audit
  (2026-12-25). measured at `67ed423`: all five corrections re-checked — the 14
  size-override entries are strictly above current sizes (the only cap edit is
  900→950 for `src/strata_native_index.rs`, 915<950), the overnight queue is
  retired path-neutral, DIGEST-FOLLOWUPS lives in the infra-info drop, the
  failure-registry schema text and `file_glob` are documented, and the
  advisory-overlay position is stated at `README.md:78` and in SPRINTS.
- [x] 2.7 Cut the release required by this window before any further change
  package. The over-limit state is refused in every mode, candidate included
  (`O-REV-5`). Cut 2026-12-25 at `0feaba0753ccb52d0b001f899c73848c39e49f7a`
  (tags `v0.1.0-alpha.1` + `v0.1.0` pushed). The O-REV-5 refusal clause is now
  implemented: `scripts/check-release.py` candidate mode refuses at count >=
  limit (LI-04 closed; `python3 -B tests/test_release.py` measured 33 tests OK
  at the fix commit). Ticked by the post-commit independent audit (2026-12-25).
  measured: tags `v0.1.0-alpha.1` and `v0.1.0` at `0feaba0` on local and origin;
  inspected: the candidate refusal is present in `scripts/check-release.py` and
  reproduced by the 33-test suite.
- [x] 2.8 Create `openspec/SHA-PROVENANCE.md` with one entry per active change
  package (`ops-sha-01`). Each entry's authored-at tree SHA is `UNSET` until the
  release commit exists; existing citations are pinned to full 40-hex SHAs and
  every HEAD-resolving relative link is replaced (`ops-sha-02`; D-REV-5). No SHA
  is invented; an unknown value is `UNSET` with the reason.

## Wave 3 — implementation

- [ ] 3.1 Enumerate every double and fault fixture in `tests/` and `src/`, and
  classify each as a refusal proof or an impersonation (`td-01`, `td-05`).
- [ ] 3.2 Remove or convert every non-fail-closed double and every
  impersonating fixture; the result each supported returns to `NOT_RUN` until a
  real run replaces it (`td-04`, `td-05`; D-REV-2).
- [ ] 3.3 Verify no production load path can select a double, and that every
  remaining double sits behind the production type's seam (`td-02`, `td-03`).
- [ ] 3.4 Apply evidence labels in code, tests and QA records; add `// spec:`
  markers for `ev-env-*`, `td-*`, `gpu-cell-*` and `p5-nv-*` wherever executable
  code exists to carry them.
- [ ] 3.5 Confirm the tracked ignore rule covers the local `infra-info/` drop
  and that new files add no scanner path-class exclusion.
- [ ] 3.6 Add `// spec:` / `# spec:` markers for `gate-wire-*` and `ops-sha-*`
  where executable tooling exists to carry them, and rebuild the proof ledger
  in the same diff as any marked-source change (`gate-wire-01`, `ops-sha-03`,
  `ops-sha-05`). Extend the same marker binding to the three pre-existing
  unmarked requirements the proof ledger surfaced (`drv-lane-01`, `drv-lane-03`,
  `drv-lane-05` of `nvdriver-ci-lane`), wherever the lane tooling or
  `tests/driver_lane_policy.rs` carries their coded work.

## Wave 4 — validation when builds resume (never run now)

- [ ] 4.1 `cargo fmt --all -- --check`, `cargo test --locked`,
  `cargo test --locked --all-features`, `cargo clippy --locked --all-targets
  --all-features -- -D warnings` and `cargo build --locked --release
  --all-features` on a trusted-toolchain host.
- [ ] 4.2 `openspec validate --all --strict`.
- [ ] 4.3 `spec_traceability.py --require-dispositions` reports zero unhandled
  IDs, over a physical local `.devgate/` if one is present; a missing overlay is
  a `NOT_RUN` row, not a pass (`O-REV-2`).
- [ ] 4.4 Guardrails scan and secret scan; record every finding honestly and
  never report `NOT_RUN` as green.

All four are `NOT_RUN` now: the recorded 1.100.1 matrix is green on this host
(`docs/qa/2026-12-26-g0-cargo-cell.md`) and the 1.101.0 engine matrix is
unmeasured; this package executes nothing.

## Wave 5 — CI and fleet

D-REV-6 wires every gate in the AIGGP suite (`openspec-gate-suite.json`, 30
gates) to run both locally and on the CI runner; D-REV-5 keeps the proof ledger
and SHA provenance current. Local gates are fixed first; CI wiring and the fleet
image follow. The wiring artifacts for 5.2-5.6, 5.12 and 5.13 landed in this
change, and the 2026-12-25 lead close-out ran the full suite locally (results in
`ops/ci/GATES.md`). Every checkbox here stays unchecked until the post-commit
independent audit ticks it: a task is never complete merely because a script
exists, and the audit's re-run is the tick's evidence. The post-commit
independent audit of 2026-12-25 ticked 2.3-2.7, 5.1 and 5.7 (its re-run at
`67ed423` is the tick evidence; its one refutation — the stale candidate-mode
claims in `alpha-release-discipline` — is remediated in the tick commit). 5.8
is a named blocker; 5.9 (completion-audit rows) and 5.10 (image build at CI
enrollment) remain open work; 5.11 (standing ceremony discipline) was ticked by
the post-commit independent audit of `6f0f06f`.

- [x] 5.1 Complete `openspec/SHA-PROVENANCE.md` at the release commit: every
  active package entry records its authored-at tree SHA and full-SHA evidence
  (`ops-sha-01`, `ops-sha-02`). Values are `UNSET` until the commit exists; none
  is invented. Completed 2026-12-25 in the post-release record commit: 53/53
  rows refreshed at the release commit
  `0feaba0753ccb52d0b001f899c73848c39e49f7a` — 8 pinned / 45
  recorded-no-citations / 0 UNSET, none invented. Ticked by the post-commit
  independent audit (2026-12-25). measured: all 53 manifest rows re-derived
  against `git log`/`git show` at `0feaba0` — 0 mismatches, 0 UNSET; the six
  cited full SHAs that do not resolve in-checkout are disclaimed at
  `SHA-PROVENANCE.md:150-154`.
- [ ] 5.2 Wire the gate runner and the CI workflow so all 30 gates run locally
  and on the runner, each printing the uniform `gate-report: <name> <result> —
  <N> checked` line (`gate-wire-01`, `gate-wire-02`, `gate-wire-03`). Run
  `openspec validate --all --strict` through the openspec CLI directly: the
  `.devgate/scripts/openspec-validate.sh` wrapper is not shipped in the overlay
  (PRG-16). The runner produces `gate-fleet.tsv` for the not-run monitor
  (PRG-18). The workflow supplies the `.github/workflows/` scan target
  artifact-hygiene reads (PRG-04).
- [x] 5.3 Create the fail-closed overlay configs the gates need, and the scope
  fields they require: `.guardrails/charset-allowlist.json`,
  `.guardrails/manifest-joins.json` (a declared, non-empty joins list),
  `.guardrails/silent-success-allowlist.json` (object shape), and
  `.guardrails/scope.json` `extra_source_dirs`/`inventory_dirs`/`anchor_exts`/
  `inventory_note`. Evaluate the project `.guardrails/failure-registry.jsonl`
  at the correct root; the bundled `.devgate` rows are the framework owner's to
  repair (`gate-wire-01`; PRG-06, PRG-09, PRG-10, PRG-11, PRG-14).
- [x] 5.4 Generate `openspec/INDEX.md` with `spec_index.py --write`, run
  `--check`, and resolve the root with `--repo` so the gate inspects this
  repository, not the `.devgate` host repo (PRG-13; `gate-wire-01`).
- [x] 5.5 Repository-state fixes: set the exec bit on the 83 shebang'd files the
  exec-bits gate named (via the git index, by the lead), re-encode the
  intentional U+FFFD literals in `src/inkling2_tokenizer.rs` and
  `src/local_chat_api.rs` as behavior-identical `\u{FFFD}` escapes, and generate
  `CHECKSUMS.sha256` at the end of the wave (`gate-wire-01`; PRG-07, PRG-08,
  PRG-17).
- [x] 5.6 Build and verify the proof ledger: `openspec_proof_gate.py --build`,
  then `--check`; a docs-only requirement records an explicit absence (a GAP,
  never a proof); rebuild in the same diff as any marked-source change
  (`ops-sha-03`, `ops-sha-04`, `ops-sha-05`; D-REV-5; PRG-01).
- [x] 5.7 Version truth: `VERSION` must equal the newest `v*` tag and the
  CHANGELOG sections (`gate-wire-03`; PRG-02). Unblocked 2026-12-25 by the
  release cut: tags `v0.1.0-alpha.1` and `v0.1.0` sit at
  `0feaba0753ccb52d0b001f899c73848c39e49f7a` and the gate reports
  `VERSION 0.1.0 == newest tag v0.1.0, 1 tag(s) all documented in CHANGELOG.md`.
  Ticked by the post-commit independent audit (2026-12-25). measured: that
  version-truth line at `67ed423`, both directions (VERSION to newest tag, and
  every bare `vX.Y.Z` tag documented in `CHANGELOG.md`).
- [ ] 5.8 Secret scan stays a named blocker until the pinned gitleaks release is
  installed on `PATH`; the scan is not skipped, it is `NOT_RUN` with the tool
  named (`gate-wire-04`; PRG-03).
- [ ] 5.9 Add the `.github/workflows/` target and record the completion-audit
  verification rows: named tests, evidence-only implementations, and `NOT_RUN`
  verifications for the requirements that have no executable proof yet
  (`gate-wire-01`; PRG-15). The completion-audit verification rows (the 15
  closure tables: 64 requirement rows over 62 distinct ids, 123 scenarios)
  landed in `6f0f06faf518668a6da25cc017de31c02ffcabfd`, but this row stays open:
  the `.github/workflows/` scan target has been tracked since `36ebf8b` and the
  runner/wired scan it needs is owned by task 5.2, and the completion-audit gate
  is still red on the 43 non-DONE rows plus framework-convention findings (see
  the 6f0f06f audit section at the end of this file). Row-state semantics are
  defined in `openspec/STATE-VOCABULARY.md`.
- [ ] 5.10 Build the fleet runner image Containerfile carrying the full Rust
  toolchain (pinned Rust 1.101.0, cargo, rustfmt, clippy, locked builds) and the
  gate toolchain (Node, Python 3, pinned gitleaks, the openspec CLI, the AIGGP
  framework), pinned so every platform resolves the same tools (`gate-wire-04`;
  D-REV-6).
- [x] 5.11 Regenerate ceremony: after any change to a marked source or a
  package's normative content, rebuild the ledger, re-run `spec_index.py
  --check`, and refresh `CHECKSUMS.sha256` in the same diff; a stale ledger is a
  stop (`ops-sha-05`, `gate-wire-01`). Ticked by the post-commit independent
  audit of `6f0f06faf518668a6da25cc017de31c02ffcabfd` (worded "measured", not
  "PROVEN COMPLETE"): that commit rebuilt the ledger
  (`openspec-proof-ledger.json`, +157 lines, generated 2026-12-26T06:20:18Z),
  re-ran `spec_index.py --check` (OK) and refreshed `CHECKSUMS.sha256` in the
  same diff. At the audit re-run the ledger re-resolves with zero hash drift —
  the proof gate `--check` reports the inherited 29/62 proven with 34 failures
  and no drift line — `spec_index.py --check` is OK and `gen-checksums.py
  verify` is 77/77. The `ops-sha-05` closure row is left unchanged
  (RECORD / NOT_RUN): no executable same-diff check exists in the tracked tree,
  so the discipline is demonstrated in this commit, not mechanized.
- [x] 5.12 Charset zero-tolerance sweep: re-encode the 279 deny-listed non-ASCII
  occurrences across the 26 tracked files the charset gate named (PRG-21) to
  ASCII, with NO charset-baseline grandfather file. In prose, U+00A7 becomes
  "Sec." with doubled markers collapsed, U+00B1 becomes "+/-", U+00B5 becomes
  "u", and U+00B2/B3/B9 become "^2/^3/^1". In code, test-vector literals (emoji,
  CJK, Thai, Arabic in `src/` and `scripts/`) become unicode escapes that
  preserve the runtime value. Re-run the charset gate to green after the sweep.
- [x] 5.13 BSD-3-Clause application (D-REV-7): record the applied artifacts —
  `LICENSE` at the repo root, `license = "BSD-3-Clause"` in `Cargo.toml`, the
  rewritten `CONTRIBUTING.md` license paragraph, and the empty product-tiers
  boundary declaration at `fleet-manager/manifest.json` + `README.md`. Verify the
  boundary gate stays green (`[boundary] OK … 682 checked`, 2026-12-25). The
  ruling supersedes every "license selection not authorized" statement
  (`gate-wire-05`; PRG-05, PRG-22).
- [x] 5.14 Close-out lead run (2026-12-25): run the full 30-gate suite at the
  work checkout and record every result in `ops/ci/GATES.md`; fix the runner
  wiring defects the first run surfaced (a relative `DEVGATE_ROOT` broke the six
  framework-cwd gates with a `.devgate/.devgate/` double join); bootstrap
  `openspec/INDEX.md` through the generator; record the proof-gate disposition
  (32 unproven requirements + the unaccepted gap manifest = tracked debt for
  Waves 2-3/5.9 and the hardware-blocked rows, never a green) and the three
  pre-existing unmarked requirements the ledger surfaced (`drv-lane-01`,
  `drv-lane-03`, `drv-lane-05`). Tick at the post-commit independent audit
  (`gate-wire-01`, `gate-wire-03`).

### Gate rulings (2026-12-25)

- **Boundary gate under D-REV-7 — the license is BSD-3-Clause and the boundary
  is declared empty.** The architect's ruling is BSD-3-Clause applied
  project-wide, and the product-tiers boundary is declared EMPTY at
  `fleet-manager/manifest.json` (no enterprise/commercial/proprietary tier,
  `separate_grant` false, `license.file` `LICENSE`, paths = the two declaration
  files). The gate runs green: `[boundary] OK: 2 file(s) under fleet-manager/,
  all declared` / `gate-report: boundary OK — 682 checked` (2026-12-25). It is
  no longer `NOT_RUN`. The no-fabrication rule holds sharpened: a manifest SHALL
  NEVER name an unchosen license or a path that does not exist; a real tier, if
  ever introduced, is declared in `manifest.json` in the same change
  (`gate-wire-05`; PRG-05, PRG-22).
- **Version truth — resolved at the first tag.** `VERSION` is required to equal
  the newest `v*` tag and the CHANGELOG sections; the tag was once blocked on
  the architect, and since `v0.1.0` (`0feaba0`) `check_version_truth.py` is OK
  (VERSION 0.1.0 == newest tag, 1 tag documented in `CHANGELOG.md`)
  (`gate-wire-03`; PRG-02).
- **Proof gate — CRITICAL, now ledger-backed and honestly red.** The proof
  ledger was built at the 2026-12-25 close-out (14/46 requirements PROVEN from
  source markers; the other 32 are tracked debt: Waves 2-3/5.9 work and the
  hardware-blocked rows; current status at `7755611`, 2026-12-26: 29/62 proven,
  34 failures). The gate FAILS on those unproven requirements plus the
  unaccepted gap manifest — and it must: `seal-gap-acceptance.py` REFUSES to seal
  a manifest whose entries are absences ("a recorded absence is a gap record, not
  a proof"), so the refusal is the honest audit answer, never a missing step.
  Never bind a spec file as an implementation (F3); the mechanical circularity
  check misses `openspec/changes/*/specs/**`, so the discipline is manual. The
  gate is never claimed green until the waves convert absences into real
  implementation bindings and the audit re-run seals acceptance (`ops-sha-03`;
  PRG-01).

## Release-cadence consequence

This package is change #5 of the current release window. The limit blocks in
every mode; an over-limit batch is refused, not warned (`O-REV-5`). A release is
required before any further change package, and this wave creates no other
package. Wave 2.7 is therefore a prerequisite for later documentation work, not
an optional cleanup.

## Finding coverage

The 105-finding ledger disposes 5 rows to the evidence-envelope spec, 3 to the
test-double spec, 3 to the P5 nvdriver spec, 9 to an owner ruling, 1 to this
package's own text, 56 to Wave 2 and 28 to architect input (the six question-type
rows and twenty-two owner-value rows). The `gpu-cell-separation` requirements are
bound by D-REV-3 and covered by the GPU-08 row's coverage note; no finding is
dispositioned to a cell spec because the cell question is one of the open rows.

The separate post-review gate-validation section disposes 22 rows: 1 to
`spec-ops-sha` (PRG-01), 17 to `spec-gate-wire` (PRG-03..PRG-18, PRG-21), 1 to
`blocked-architect` (PRG-02, the first-tag blocker), 2 to Wave 2
re-documentation (PRG-19, PRG-20) and 1 to this package's own text
(`re-doc-this-wave`, PRG-22). PRG-21 is the charset zero-tolerance sweep under
`spec-gate-wire`; PRG-22 is the D-REV-7 BSD-3-Clause ruling. None of these
renumbers a review finding; they are closed by the Wave 5 CI-and-fleet tasks and
the two new specs.

## Post-commit independent audit (2026-12-25)

This section is the audit's record. The audit owns every tick; the lead applied
the surviving ticks as its scribe and changed nothing else in this file.

**Method.** A fresh full-suite 30-gate re-run against the work checkout at
`83edd9a2f5f139ac4c22f6a15d306fd7907cd5d8` (the tip after the SHA-PROVENANCE
follow-up): **24 OK / 3 FAIL / 3 NOT_RUN at 693 checked**, identical to close-out
run 3 — the re-run is the tick evidence and its tallies are recorded in
`ops/ci/GATES.md`. Over that base: seven read-only evidence agents on disjoint
task slices, three adversarial refuters (evidence-exists, scope-complete,
honesty-vocabulary) over the 20 proposed ticks, and one completeness critic. No
builder, device, driver, model or network ran; no agent ran a mutating git
command. 17 ticks survived; 23 boxes stay open.

### Ticked (17)

| task | evidence |
| --- | --- |
| 1.1 | `proposal.md`: why at the top, supersession, change #5 of the window, capabilities present |
| 1.2 | `design.md`: tree-wide D-REV-1..7 and O-REV-1..6 rulings recorded; structure intact |
| 1.3 | `traceability.md` exists, 29 gap-manifest ids plus the PRG rows mapped |
| 1.4 | `specs/evidence-envelope/`: 11 scenarios, 5 requirement markers |
| 1.5 | `specs/test-double-discipline/`: 8 scenarios, 5 requirement markers |
| 1.6 | `specs/gpu-cell-separation/` + `specs/p5-nvdriver-gate/`: 6+8 scenarios, 4+5 requirement markers |
| 1.7 | `findings-ledger`: 105 unique review rows + 22 PRG rows, disposition coverage complete |
| 2.1 | tracked tree sweep clean (1.8(c): 0 deny-listed identifiers over the tracked set); pre-scrub originals preserved in the gitignored `infra-info/` drop (30 files, mirrored paths); the drop's QA originals keep their pre-scrub filenames, which are never quoted here or in tracked text |
| 2.2 | `.gitignore` covers the `infra-info/` drop and the framework clone |
| 2.8 | `openspec/SHA-PROVENANCE.md`: 53/53 rows, full-40-hex authored-at SHAs, cited SHAs recorded not invented; the wave row pinned at its authored-at commit `36ebf8bc…` |
| 5.3 | every overlay config and `scope.json` field is consumed by a named gate |
| 5.4 | `openspec/INDEX.md` generated through `spec_index.py`, `--check` green, `--repo` resolution correct |
| 5.5 | 83 shebang'd files at 100755 (index + worktree); U+FFFD literals re-encoded as `\u{FFFD}` escapes in the two named files; `CHECKSUMS.sha256` 77/77 verified |
| 5.6 | proof ledger built and `--check`-clean at 14/46 PROVEN; GAP semantics correct (absence is a gap record, not a proof); hash-drift control fires |
| 5.12 | charset zero-tolerance sweep: 0 deny-listed occurrences at HEAD; the only ratchet baseline in play is framework-internal, and no project-side grandfather file exists |
| 5.13 | BSD-3-Clause applied (LICENSE, `Cargo.toml`, CONTRIBUTING); product-tiers boundary declared empty; boundary gate green |
| 5.14 | close-out run record in `ops/ci/GATES.md` (runs 1-3) complete and consistent |

### Not ticked (23, with the missing clause named)

- **1.8** — charter clause (a) unmet: `ev-env-03` binds to no D-REV/O-REV id
  (only findings GOV-01/GOV-02), `ev-env-04` is composite-only, and O-REV-1/2/3/5/6
  bind to no requirement delta although `design.md` claims the six deltas bind
  the thirteen decisions. Clauses (b)(c)(d) hold (hostname sweep, placeholder
  vocabulary, KEEP class).
- **2.3** — per-package residue still named: the research set lacks the D-REV-4
  supersession record; `gaps.md` retains superseded interchangeable-backends
  text; `alpha-release-discipline` retains "defaulting to 5" (LI-13).
- **2.4** — this change is not registered as active documentation in
  `openspec/SPRINTS.md`.
- **2.5** — zero-unhandled-unproven not evidenced in the authoritative run, and
  3 disposition rows carry `UNSET-D4-OPEN`/`UNSET-D5-OPEN` placeholder owners
  instead of a mandated role or a `BLOCKED` marker.
- **2.6** — GOV-08 overnight queue is still tracked and stale; GOV-15
  failure-registry schema text still omits `file_glob`.
- **2.7 / 5.7** — **BLOCKED: the architect's word.** The first release tag is
  not authorized; no tag is created by any of this work.
- **3.1-3.6** — Wave 3 (test doubles / negative controls / marker binding) is
  open work, not done by this audit.
- **4.1-4.4** — Wave 4 is NOT_RUN by design until builds resume (hermetic
  synthetic validation is a unit at build-resume, not a scattered per-task run).
- **5.1** — waits for the release commit; 46/53 provenance rows still lack
  full-SHA evidence and complete only there.
- **5.2** — the local side is proven (30 uniform gate-report lines; gate-fleet
  rows consumed; workflow scan target present), but the "on the runner" clause
  is unmet: CI is `wired-unenrolled` and no `gate-report:` line exists.
- **5.8** — gitleaks pinned release is not on PATH (operator install).
- **5.9** — completion-audit rows are absent; the gate FAILs honestly at 0 named
  tests.
- **5.10** — fleet image authored but unbuilt/unenrolled; several toolchain pins
  are `UNSET-OPERATOR`.
- **5.11** — standing regeneration discipline; no same-diff regeneration
  evidence exists yet.

### Post-wave reconciliation (2026-12-25)

This subsection reconciles the "Not ticked" list above with the Wave 2 FOLLOW-UP
edits that landed on disk after the audit. The audit history above stays
readable as the pre-wave record; the boxes are unchanged (17 [x] / 23 [ ]), and
each bullet below states the current post-wave truth and what still keeps its
box open.

- **1.8** — no O-REV ruling is an unfilled named gap any more. The Wave 2
  addenda-bindings writer bound O-REV-1 through the cross-package
  product-core/product-release requirement deltas
  (`product-core/specs/graph-state/spec.md:26,36-39`;
  `product-release/specs/expansion-qualification/spec.md:3`), and the
  `ev-env-03`/`ev-env-04` bindings were restated (`design.md:354,356-357`;
  `traceability.md:76,78-79`). O-REV-2/5/6 were bound by the
  `orev-ruling-bindings` package (2026-12-25) to ids `gate-int-05`,
  `alpha-rel-03` and `chat-api-02`, two of them with source markers; the box
  stays open only until the post-commit audit re-run ticks task 1.8.
- **2.3** — REMEDIATED. The research set carries the D-REV-4 record
  (`docs/review-2026/gaps.md:113,123`); `gaps.md` no longer keeps the superseded
  interchangeable-backends text (the P5.2 exit gate is restated as general
  backend coverage, not an interchangeable one, `sprint-plan.md:39`); and
  `alpha-release-discipline` no longer says "defaulting to 5" (a positive integer
  with no default; an absent or malformed value blocks). The box still waits for
  the post-commit audit tick.
- **2.4** — DONE. `openspec/SPRINTS.md` registers `evidence-governance-addenda`
  as active documentation in its Active changes table; the nvrtc,
  strata-parity and fourteen qwen36 disposition rows sit in the separate
  "Registered packages outside the active queue" table's Disposition column
  (row positions move; cite the rows by name, not line number). Tick by
  the post-commit audit.
- **2.5** — placeholder owners replaced. The `UNSET-D4-OPEN`/`UNSET-D5-OPEN`
  markers became the mandated `BLOCKED: architect input (see
  evidence-governance-addenda)` literal or the committed `rustilio maintainers`
  role. The read-only check
  `python3 -B .devgate/scripts/spec_traceability.py --require-dispositions`
  reports "32 dispositioned, 0 unhandled". Tick by the post-commit audit.
- **2.6** — REMEDIATED. The overnight queue is retired in place
  (`openspec/OVERNIGHT-QUEUE.md:1-4`, never armed) and the failure-registry
  schema now documents `file_glob` (`docs/RELEASING.md:84`). Tick by the
  post-commit audit.
- **2.7 / 5.7** — the release cut is DONE: tags `v0.1.0-alpha.1` and `v0.1.0`
  are cut and pushed at `0feaba0753ccb52d0b001f899c73848c39e49f7a`. 2.7's
  O-REV-5 clause is implemented at the LI-04 fix commit (candidate mode now
  refuses at count >= limit — LI-04/LI-05 closed); 5.7's version-truth
  condition holds and the gate reports OK. Tick only by the post-commit audit.
- **3.1-3.6** — still design-open: Wave 3 (test doubles, negative controls,
  marker binding) is implementation work not done by this pass.
- **4.1-4.4** — still `NOT_RUN` by design until builds resume.
- **5.1** — completed in the post-release record commit: 53/53 rows at the
  release commit, 8 pinned / 45 recorded-no-citations / 0 UNSET. Tick by the
  post-commit audit.
- **5.2** — the local side is proven but the "on the runner" clause is still
  unmet: CI is `wired-unenrolled` and no `gate-report:` line exists.
- **5.8** — operator stage: the pinned gitleaks release is still not on `PATH`.
- **5.9** — SUPERSEDED by the 6f0f06f audit: the completion-audit verification
  rows landed in `6f0f06f`, but the row stays open for the `.github/workflows/`
  scan-target/runner half owned by 5.2 and because the completion-audit gate is
  still red (43 non-DONE rows plus EVIDENCE-ONLY / TEST-NOT-RUN framework
  findings).
- **5.10** — the fleet image is authored but unbuilt and unenrolled.
- **5.11** — SUPERSEDED by the 6f0f06f audit: that commit performed the
  same-diff regeneration (ledger rebuild + `spec_index.py --check` + CHECKSUMS
  refresh) with zero hash drift; task 5.11 is ticked (measured).

### Refutation adjudications

- **2.8 upheld** against the scope refuter. The refuter read ops-sha-01's "an
  authored-at SHA … SHALL be recorded as `UNSET` until the release commit
  exists" without its qualifier "**that is not yet fixed**". The recorded
  authored-at value is a fixed commit that exists (`36ebf8bc…`, the wave
  landed); inventing `UNSET` for an existing commit would be the false record
  this rule forbids. Task 5.1 still re-pins every entry at the release commit.
- **2.1 upheld** against the honesty refuter. A proposed evidence string quoted
  a pre-scrub drop filename that carries a private identifier — auditor-output
  hygiene, not tree state (the tracked tree is clean, and drop filenames
  carrying the identifier are the sanctioned unredacted store). Nothing from
  that string enters tracked text; auditors' outputs are not tracked artifacts.

### Critic findings carried as tracked remediation (not ticks)

1. Wave 1 authoring rows under-enumerate the package: the two specs
   `aiggp-gate-wiring` and `openspec-sha-provenance` have no 1.x authoring row
   (both files exist and validate). Owed: a plan-text note or rows.
2. `findings-ledger` row content is count-checked against the in-session review
   digest; no separate tracked digest enumerates the 105 ids for source
   reconciliation.
3. RESOLVED (2026-12-25 Wave 2 FOLLOW-UP): the refresh that was owed is done.
   `findings-ledger.md` "Run-3 (final) reconciliation" restates every row that
   moved and supersedes the run-2 23/4/3@688 snapshot with the authoritative
   24/3/3@693, which the post-commit re-run matched. The run-2 section is kept
   verbatim as history.
4. `gate-fleet.tsv` is transient (not committed); not-run-monitor's 3 rows rest
   on the run log.
5. One pre-image (the gap-features sweep-note before-values) was not mirrored to
   the drop before tracking. The identifiers themselves remain preserved in the
   drop's other unredacted originals, and the placeholder vocabulary is recorded
   in the `ops/ci/GATES.md` redaction note. A reconstructed original is never
   fabricated to paper over the miss.
6. Task 5.5's text once said 82 shebang'd files while the gate named and the
   close-out fixed 83; the count is now corrected to 83 in the task text — text
   drift only, and the work is complete and verified at 83.
7. The framework clone carries its own ratchet charset baseline
   (framework-internal paths only). The project has no grandfather file, and an
   independent scan finds 0 deny-listed occurrences at HEAD.

## Post-commit audit — 6f0f06faf518668a6da25cc017de31c02ffcabfd (2026-12-26)

Independent audit of `6f0f06faf518668a6da25cc017de31c02ffcabfd` (parent `2be4ac4`; "Add the task-5.9 completion-audit closure rows"; 24 files, +329/−22). Gates at HEAD: gen-checksums `verify` PASS (77 checksums match, 740 checked); spec_index `--check` PASS (INDEX.md matches the generator); check_version_truth PASS (VERSION 0.1.0 == newest tag v0.1.0, 1 tag documented); openspec_proof_gate `--check` FAIL — 34 failures (29/62 proven = 33 pre-existing unproven requirements + 1 `__gap-manifest__` no-acceptance-claim), identical in count on the parent and with no hash-drift line, so the inherited paused-build baseline, not drift from this commit; regression_check `--range HEAD^..HEAD` PASS (24 checked, 0 over hard limit, 0 scope gaps, 18 over soft limit). The commit adds zero task-checkbox changes (`git show HEAD -- '*tasks.md'` matches no `- [ ]`/`- [x]` line) and the D-REV-1 sweep over its added lines is clean (no home paths, emails, PCI BDFs or serials). No cargo/rustc/check-local.sh, no device/driver/model action.

Verdicts: GATE-BOOKKEEPING CONFIRMED (all four green-or-honest-red results above, ledger rebuilt in the same diff with no drift); COMPLETION-ROW CONTENT — one MEDIUM and two LOW overstatements found and corrected in the closure cells; DISCLOSURE GAP corrected on three DONE rows; TICK/DIRECTIVE — only 5.11 proven complete and ticked, 5.9/5.10/5.2 stay open; NO-CHECKBOX CONFIRMED. Ticked: task 5.11 (same-diff regeneration ceremony, measured — see its row). Left unticked with named blockers: 5.9 (the completion-audit rows landed in this commit but the row stays open for the `.github/workflows/` scan-target/runner half owned by 5.2 and because the completion-audit gate is still red), 5.10 (fleet image authored, unbuilt/unenrolled, UNSET-OPERATOR pins), 5.2 (the local side is proven; the "on the runner" clause is unmet — CI wired-unenrolled).

Defects (all prose-only corrections in the closure cells; no source or ledger change): MEDIUM — drv-sel-04 was marked PARTIAL with an Implementation/Verification pair that presented the requirement as merely untested, but the tracked driver audit records it as not met as written (`docs/review-2026/audit/driver.md:51-59`, item 3: the probe never reports the driver version or a CUDA runtime version, and there is no per-fact NOT_RUN report); the Implementation cell also omitted `src/cuda.rs`, where ordinal/name/compute-capability are assembled (`src/cuda.rs:59,101,103`); corrected in `alternate-driver-support/specs/cuda-driver-selection/spec.md:85`. LOW — drv-lane-01's blocker named only the missing GPU runner, omitting the tracked code blocker that the template's host preflight cannot satisfy as written (`ops/ci/nvdriver-lane/cuda-nvdriver.yml.disabled:55-58` requires the nvidia/nvidia_uvm initstate live while forbidding loaded nvidia-family modules, and a missing device exits 1 with no NOT_RUN record; audit items 1 and 9); corrected at `alternate-driver-support/specs/nvdriver-ci-lane/spec.md:92`. LOW — drv-lane-02's disclosure said `tests/driver_lane_policy.rs` "asserts the no-install/no-load half", but that test reads only `.github/workflows/` and `scripts/` plus the PREVENT-DRV id list and never the inert relocated template (`tests/driver_lane_policy.rs:58-89`), so the lane artifact itself and the missing-prerequisite NOT_RUN half are uncovered; corrected at `nvdriver-ci-lane/spec.md:93`. Residual — drv-pf-08/10/11 carried no disclosure that the file's own coverage map labels their second scenario "structural" review (`tests/preflight.rs:27,31`), and drv-pf-11's process exit-non-zero half is genuinely asserted by `parity_line_absent_from_stdout_on_refusal` (`tests/preflight_bin_test.rs:45-48`) yet that test carries only the drv-pf-07 marker; disclosures added to `driver-offline-preflight/specs/driver-offline-preflight/spec.md:194,196,197`, with drv-pf-11 citing the bin test inline and explicitly stating the drv-pf-11 whole-token marker is not on that line — the marker was deliberately not added, because writing it is a source edit outside this audit's prose-only scope and would drift the binding ledger. Residual — the commit message's "64 requirements" is the count of requirement rows/headings; the distinct id count is 62 because `nvrtc-sel-01` and `nvrtc-sel-02` are each restated in two package spec files (measured across the 15 files: 64 rows, 62 distinct ids, 123 scenarios); the message cannot be rewritten, so this note records the correction, and the 62 figure agrees with `openspec/SHA-PROVENANCE.md:204` and the ledger summary. Residual — the DONE State cells and the 29/62 "proven" count are static sha256 source/marker bindings, not executed-test results: the bound Rust tests are NOT_RUN at this head because builds are paused (`README.md:64,70`; `SPRINTS.md:46-49`), drv-sel-03's test compiles only under `#[cfg(not(feature = "cuda"))]` (`tests/cli.rs:34-42`), and the gated modules (`tests/preflight.rs` `#![cfg]` line — 45 at that head, 46 after the 2026-12-26 header edits, `tests/preflight_bin_test.rs:17`, `tests/local_chat_api.rs:1`) are likewise feature-gated; the State cells are not relabelled (DONE stays the binding-level vocabulary), but DONE and "29/62 proven" are not to be cited as passing tests. Residual — gate 29's exit 1 is not caused only by the 43 unproven rows: `implementation_audit.py:387-389` returns 1 on any finding, and this run also has EVIDENCE-ONLY and TEST-NOT-RUN framework findings, so clearing the 43 would not by itself green it. Self-caught before commit — the drv-sel-05 closure row briefly carried a backticked path inside a NOT_RUN cell (UNCITED-BINDING / SCENARIO-UNBOUND); it was fixed in the same diff and now names the preflight-bin refusal under `drv-pf-07` in prose without a backticked path binding (`alternate-driver-support/specs/cuda-driver-selection/spec.md:86`).

G2/G3/G4 residuals, recorded as verified rather than corrected: spec_index `--check` passes and INDEX.md is byte-identical to the generator, but with `openspec/specs/` absent the generator renders 0 published specs (`openspec/INDEX.md:19,42-48`), so the green validates only the 60-change catalog and does not cover the 15 change-delta closure tables edited here. check_version_truth passes at 740 checked; the eight `v0.1.0-alpha.N` cadence tags are outside its bare-semver scope by design and tracked via `README.md`'s "Latest alpha: v0.1.0-alpha.8" and `scripts/check-release.py`. The proof gate red is pre-existing and honestly disclosed (29/62, 34 failures), with no ledger or hash drift in this commit; the 33 unproven rows stay unticked until real implementation bindings and a sealed acceptance claim exist, and the gate is never reported green. Tasks 5.10 and 5.2 are outside this commit's scope and stay open (F-03/F-04).

## Post-release audit - v0.1.0-alpha.9 (eede05f, 2026-12-26)

Independent post-release audit of `eede05f113235712688fa46277ad60c5e03406c9` ("Release v0.1.0-alpha.9", parent `009841d`; README.md only, +7/-1, tagged `v0.1.0-alpha.9`). Every command ran in the audit worktree at that commit; the audit made no git mutation and ran no build (cargo/rustc/rustfmt/check-local.sh NOT_RUN - builds paused under the page-cache investigation).

**Gates.** gen-checksums `verify` EXIT 0 ("VERIFY OK - 77 checksums match", 741 checked) matches the documented baseline. spec_index `--check` EXIT 0 ("INDEX.md matches the generator", 741 checked) matches. check_version_truth EXIT 0 ("VERSION 0.1.0 == newest tag v0.1.0, 1 tag(s) all documented in CHANGELOG.md"; the bare-semver scan takes no alpha tag) matches. openspec_proof_gate `--check` EXIT 1 - 29/62 requirements proven, 34 failures (33 unproven requirements plus the `__gap-manifest__` no-acceptance-claim), no hash-drift line - matches the documented paused-build baseline and is never reported green. check-release.py EXIT 0 - `PASS count=0 limit=5 remaining=5 latest=v0.1.0-alpha.9 head=eede05f... next=v0.1.0-alpha.10 total=56 excluded=5` - matches, including its five labelled overdue-recovery warnings. implementation_audit `--root . --report` EXIT 1 - 64 requirement(s), 123 scenario(s), 253 named test(s), 24 evidence-only, 3 NOT_RUN; TEST-MISSING 43, EVIDENCE-ONLY 24, TEST-NOT-RUN 3 - matches the documented baseline. regression_check `--all --no-audit` EXIT 3 NOT_RUN ("scope empty: no files classified against a diff", 0 checked) - this does NOT match a green and is not drift from the release commit: `--all` resolves its base to the newest tag, which is HEAD, so the range is empty; with an explicit base the same window is green (`--base ff9a914` EXIT 0, 34 checked, 0 over hard limit, 0 scope gaps; `--base 009841d` EXIT 0, 1 checked, 0 scope gaps). The same NOT_RUN RC=3 was recorded at the tagged alpha.8 head; the gate fails closed by design, so `--all` must be run before the tag is applied or with an explicit base.

**Release note.** Every claim in the `## Latest alpha: v0.1.0-alpha.9` block was checked against the window's six first-parent commits (`eede05f, 009841d, 7755611, 6f0f06f, 2be4ac4, 1e89f51`). The counts are correct: 15 delta spec.md files with 64 requirement rows over 62 distinct ids (nvrtc-sel-01 and nvrtc-sel-02 each restated in two package files), 123 scenarios, 253 named tests; the closure rows landed in 6f0f06f and audit commit 7755611 ticked only task 5.11; STATE-VOCABULARY.md and the resynced close-out figures are in the window; the alpha.8 post-release audit record and the regenerated SHA-PROVENANCE manifest complete it. Two Changed claims were prose-inaccurate and are corrected (below): "rise to 29 of 62 proven" was stale - the ledger was already 29/62 at the window-opening alpha.8 commit ff9a914 (first reached at d76f2f7) and its summary does not change through the window - and "four requirement rows" undercounted 7755611, which changed six closure rows (three overstatements plus three disclosure notes). The release figures 29/62 proven and 34 failures are otherwise accurate and are static bindings, not test results.

**Tag hygiene.** `v0.1.0-alpha.9` is a lightweight tag pointing directly at eede05f; docs/RELEASING.md prescribes plain `git tag v0.1.0-alpha.N`, and neither check-release.py nor tests/test_release.py requires an annotation (alpha.1 and alpha.3 are likewise lightweight), so the form is consistent. Earlier tags are unmoved: alpha.8 annotated object 62e0714 peels to ff9a914, alpha.7 object 8445b5a peels to 3f16620; local and remote object/peeled SHAs agree for all ten tags. The README's single `## Latest alpha:` heading is `v0.1.0-alpha.9`, equal to the newest tag, and README at HEAD is identical to the tagged tree. The commit changes README.md only (+7/-1), adds no task checkbox, and its seven added lines pass the D-REV-1 sweep with zero hits (no home paths, emails, PCI BDFs, MAC/IP, serials, credentials or absolute paths). Window budget: the first-parent window alpha.8..alpha.9 holds six commits, and check-release prints `release v0.1.0-alpha.9 recovered an overrun: window count=6 reached limit=5`; that is the permitted recording of a window already closed by a validated tag (an open window or candidate at the limit is refused, and the PASS line shows the open-window count=0), not a defect. The five warnings (alpha.1, alpha.4, alpha.7, alpha.8, alpha.9) are bookkeeping; no tag is rewritten.

**Corrections applied.** The only prose corrections this audit owed are the two README.md Changed claims above: "rise to 29 of 62 proven" became "stand at 29 of 62 proven", and "corrected four requirement rows it found overstating their implementation" became three overstated rows plus three disclosure-note preflight rows, stating that six closure rows changed. No state cell, spec.md row, task checkbox, source file, .devgate file or ledger was touched, and no prose correction was needed elsewhere.

**Residuals recorded as verified, not corrected.** The 29/62 "proven" count and the DONE closure cells are static sha256/marker bindings, not executed results; the bound Rust tests stay NOT_RUN while builds are paused, as the README already says. The three TEST-NOT-RUN rows are an environment fact (the audit python3 has no pytest module) and stay NOT_RUN; no Python test lane was run or claimed. The tag/history surface shows no defect beyond the permitted count=6 notice.

**Refuted findings (ignored).** sha-provenance-lag and check-release-readme-note-counted.

## Post-commit audit — cb2b67382a2cd804b01ef7042ce0ada6ff94a991 (PR #4 landing) (2026-12-26)

Independent post-commit audit of the PR #4 landing wave — merge `19e8f131d44d60d749304a298872ee39763a2b96` (M), re-lay `3301950d7c202b0018e9d3ca28ac91b421ceb270` (R), claims/registration `cb2b67382a2cd804b01ef7042ce0ada6ff94a991` (C, HEAD) — over six dimensions (merge-credit, relay-content, claims-adjudication, provenance-manifest, gates-head, package-claims), 30 agents with two independent adversarial verifiers per finding: 12 findings confirmed, 0 refuted.

**Merge and credit (clean).** `19e8f131` has first parent `7894bef273ed07aa3077abba6cd4964d50e868ba` and second parent `ea5d23dbb8a6df9e5ef4e4ad59b1d541fe1c494f` verbatim; message carries `Co-authored-by: wizzense` and the Claude Code trailer and contains no `Closes`/`Fixes` keyword; at M the two conflicted paths are byte-identical to the PR head (blobs 9cfcb1ec / 93b23e8a) while every other path equals git's auto-merge of the two parents (merge-tree conflict set exactly those two paths). `gh api .../pulls/4` shows PR #4 `MERGED`, `merge_commit_sha 19e8f131`, merged_by the repo owner; `ea5d23db` is an ancestor of `main`; the head branch is kept. Local and remote refs agree (both `cb2b6738` on `main` and `work/review-addenda-2026-12-25`); all ten tags unmoved (alpha.9 = `eede05f`).

**Re-lay (clean).** `git diff --name-status 19e8f13 3301950` = exactly `src/cuda_soname.rs`, `src/local_chat_api.rs`, `src/verified_pack.rs`, `.guardrails/openspec-proof-ledger.json`, `CHECKSUMS.sha256`; `src/cuda_soname.rs` byte-identical to pre-merge main (175 lines, tests wired at `src/cuda_soname.rs:174`); `src/local_chat_api.rs` exactly 1150 lines with Stamp at :859, `DigestTable::scan` at :875, `VerifiedPack::reopen` at :897 and zero `sleep`/`from_millis` remnants (the PR's 20 ms sleep died with the re-lay); `src/verified_pack.rs` exactly 360 lines with the two vertical-split sites at :267-272 and :298-303 and the three binding-extracts living at `src/local_chat_api.rs:1084,1121,1146` (the audit's own prompt had mis-attributed them to verified_pack; measured placement matches the addendum). CHECKSUMS verify 77/77; all 58 ledger-bound source sha256s match HEAD (nvrtc-sel-01/-02/-04 bound to the post-fmt `mod.rs`/`discovery.rs` hashes).

**Gates at HEAD (clean).** checksums 77/77; spec_index OK (747 checked); version_truth OK (0.1.0 == newest tag); proof gate honest red 29/62, 34 failures, no drift line; regression `--all --no-audit` OK (16 checked over `eede05f..HEAD`, 0 over hard); implementation_audit profile 43/24/3 with no UNCITED-BINDING or SCENARIO-UNBOUND; `check-release.py` FAILs on "HEAD README note no longer matches latest tag v0.1.0-alpha.9" — adjudicated a legitimate transient, not a defect: the alpha.9 post-release audit corrected two prose lines inside the note block after the tag (`7894bef`), the script's rule (`scripts/check-release.py:297-307`) requires HEAD's note text to equal the tagged note, and the invariant resets at the next cadence cut (window count 4 ≤ 5, so a cut is in budget).

**Confirmed defects (12; all prose/manifest, corrected in this commit).** MEDIUM PR4-1/pr4-design-claims-1 — `external-pr4-integration/design.md`'s rejected-option rationale overstated what `-X theirs` would drop: the option resolves conflicted hunks per-hunk and never touches the auto-merged `src/nvrtc_compat/*` files (so `discover` and GAP-DRV-07 select survive), and `src/cuda.rs:51` is not a `discover` caller (the callers are `src/driver/preflight.rs:51` and `src/nvrtc_compat/mod.rs:265`); corrected to the per-hunk-hybrid rationale. MEDIUM P4-PROV-1 — the manifest's `external-pr4-integration` row claimed the files land in the merge commit and used an unmarked base SHA; measured `git log --all` shows all six files authored at C `cb2b6738`, so the row now records `pinned` at `cb2b6738` with its two full-SHA citations. MEDIUM P4-PROV-2 — eight rows were stale against `git log -1` at HEAD (movers `1e89f51c`, `6f0f06fa`, `77556114`, `7894bef2`); the whole table was mechanically regenerated at `cb2b6738` with citations re-grepped. LOW pr4-design-claims-2/PR4-4 — `proposal.md` said all three PR formatting hunks were kept verbatim; only hunks 3/4 are, hunk 6's site is re-shaped; corrected. LOW pr4-design-claims-3/PR4-6 — the claims addendum's "Exact replacement text" blockquote carried an em dash where the landed paragraph has an ASCII hyphen; quote corrected to byte-exact. LOW P4-PROV-3 — the manifest header still asserted the `ff9a914` pass state ("no row is `new-this-wave`", "each row below still pins... the release commit"); a dated landing-pass paragraph now records the second regeneration and the one-commit lag for the directories this very commit touches. LOW PR4-2 — the fmt-debt addendum claimed "At HEAD the class has five instances" with pre-merge coordinates; corrected to "At pre-merge `main` (7894bef)" with the five fixed in the re-lay. LOW PR4-3 — the ">60 breaks" rule was stated for all multi-arg macros but established only for `assert_eq!`; a static scan found the sibling `assert!(cond, fmt, …)` class at four sites (61/65/64/67 args-width: `src/nvrtc_compat/pin_policy_tests.rs:48`, `tests/preflight.rs:246,370,483` at that landing-audit head `6f0f06f`/`252f036`, 493 lines); the rule is narrowed and the four sites recorded as a follow-up row. LOW PR4-5 — "the PR author's rustfmt pass left every one of them" (113 over-100-column lines) was false: 24 of HEAD's 113 do not exist at PR head (89 there) and the pass did split the 103-column `order_candidates` signature; corrected.

**Ticks (owned by this audit).** Ticked `external-pr4-integration/tasks.md` rows: merge for credit (both rows), re-lay (all four rows: cuda_soname restore, local_chat restore, 5.11 ceremony, fmt-debt class), and the two fix-the-rest rows (claims relabel, adjudication correction). Left unticked: the SHA-PROVENANCE/registration row — its substance is completed in this very commit but the landing audit found the registration defective, so its tick is the next audit's adjudication of the regenerated manifest; the two follow-up rows (Q5_0 fixture hardening, `assert!` fmt class) stay open with named blockers.

**Residuals recorded, not corrected.** DONE cells and the 29/62 proven count remain static bindings, not executed-test results (rustfmt and the pytest module are still absent from this toolchain, so `cargo fmt --check` and the three TEST-NOT-RUN rows stay NOT_RUN; builds themselves resumed 2026-12-26 — one transient rustc SIGSEGV in the linker on `tests/inkling2_static` cleared on rebuild). `tests/gguf.rs` sits at 2497/2500. `check-release`'s note-match red persists until the alpha.10 cut that follows this record. Refuted findings: none.

## Dated corrections (2026-12-26)

- Scope note for the 53-row era: the "53/53 rows" claims above (the 5.1
  recap, the 2.8 closure row and the 5.1 bullet) are the record of the
  2026-12-25 pass at `0feaba0753ccb52d0b001f899c73848c39e49f7a` — 53
  packages then, 8 pinned / 45 recorded-no-citations / 0 UNSET.
  `openspec/SHA-PROVENANCE.md` is a living manifest: it now holds 62
  packages (16 pinned / 46 recorded-no-citations, recounted from the table
  2026-12-26). The rows above stay as the record of their pass; this note is
  the scope correction so those counts are never read as current.
