
<!-- validator-conformance-corrections (2026-12-27): `## Closure` section dissolved; each row moved byte-for-byte into a `#### Closure` table under the requirement it names, per D1. -->

<!-- validator-conformance-corrections (2026-12-27): over-long requirement text restructured (D2): examples, edge cases and quoted outputs moved verbatim into that requirement's scenarios; SHALL wording, ids and states unchanged. -->

<!-- validator-conformance-corrections (2026-12-27): SPLIT-NEEDED requirements split into one-behavior requirements per O-REV-7; new ids continue the package slug scheme. -->

## ADDED Requirements

### Requirement: The full gate suite runs locally and in CI
<!-- id: gate-wire-01 -->

Every gate in the AIGGP suite (`openspec-gate-suite.json`, 30 gates) SHALL be wired to run both locally and on the CI runner infrastructure. Each gate SHALL terminate in exactly one of three states: green, honestly failing with tracked debt, or `NOT_RUN` with a named reason. No gate SHALL be silently dropped from either invocation. Local gates SHALL be fixed first; CI wiring SHALL follow.

#### Scenario: Local run

- **WHEN** the suite is run locally
- **THEN** all 30 gates produce a result — green, an honest failure with its tracked debt, or a `NOT_RUN` with a named reason

#### Scenario: CI run

- **WHEN** the suite is run on the CI runner
- **THEN** the same 30 gates run and each produces its result, with no gate omitted

#### Scenario: A gate is dropped

- **WHEN** a gate that exists in the suite produces no result
- **THEN** the run fails and the missing gate is named; a silent drop is never accepted

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| gate-wire-01 | PARTIAL | `scripts/run-aiggp-gates.sh`, `scripts/check-local.sh`, `.github/workflows/gates.yml` | `tests/test_gate_wiring.py` (`test_ci_workflow_wires_the_suite_checks`: fetch-depth 0, the Python floor runner, the slice-ledger check, `DEVGATE_ROOT: .devgate`, the suite script, and the `secrets.TOPOLOGY_DENYLIST` temp-file handoff; `test_local_check_runs_the_same_suite_checks`: the local script runs the same floors, ledger, suite and Rust gates; the existing absent-framework tests assert every declared gate reports `NOT_RUN` with a named reason, never a silent drop). Does NOT cover: that the suite actually executes on the enrolled fleet runner — that half is CI run evidence (a real gate-report line from the runner), not this test; these tests read the wiring and run the absent-framework path, they do not execute the 30 gates on hardware |

### Requirement: Every gate reports the uniform gate-report contract
<!-- id: gate-wire-02 -->

Every gate SHALL terminate with a `gate-report: <name> <result> — <N> checked; <surfaces> (subject sha256:…, standard sha256:…)` line. `<result>` SHALL be `OK`, `FAIL` or `NOT_RUN` and SHALL never be a bare echo. `<N> checked` SHALL be the count of evaluated inputs; zero evaluated inputs SHALL be `NOT_RUN`, never green.

#### Scenario: Conforming report

- **WHEN** a gate finishes
- **THEN** it prints the uniform `gate-report` line with a real result and a non-zero checked count

#### Scenario: Zero inputs

- **WHEN** a gate evaluates zero inputs
- **THEN** it reports `NOT_RUN` (or the suite's zero-input failure), never `OK`

#### Scenario: Bare success echo

- **WHEN** a gate prints a success message with no `gate-report` line or no checked count
- **THEN** the report is rejected as non-conforming

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| gate-wire-02 | PARTIAL | `scripts/run-aiggp-gates.sh` | `tests/test_gate_wiring.py` (`test_every_gate_report_matches_the_uniform_contract`: uniform `gate-report: <name> <result> — <N> checked; … (subject sha256:…, standard sha256:…)` shape, zero checked ⇒ NOT_RUN; asserts the absent-framework run, OK/FAIL lines need the enrolled runner) |

### Requirement: NOT_RUN names its reason instead of a silent drop
<!-- id: gate-wire-03 -->

A gate a repository cannot run SHALL report `NOT_RUN` with a named reason; it SHALL NEVER be dropped silently and SHALL never be reported green. A `NOT_RUN` whose reason needs an owner or expiry SHALL carry them, or state `BLOCKED: architect input (see evidence-governance-addenda)` rather than an invented owner.

#### Scenario: Gate cannot run

- **WHEN** a required tool, input or environment is absent
- **THEN** the gate reports `NOT_RUN` with the absent item named as the reason

#### Scenario: Anonymous skip

- **WHEN** a gate is skipped with no reason
- **THEN** the run fails the not-run monitor; an unnamed skip is never accepted

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| gate-wire-03 | PARTIAL | `scripts/run-aiggp-gates.sh` | `tests/test_gate_wiring.py` (`test_absent_framework_reports_every_gate_with_a_named_reason`: every declared gate plus rust-warnings reported NOT_RUN naming DEVGATE_ROOT, no silent drop, no placeholder reason; the framework not-run-monitor itself is an untracked overlay) |

### Requirement: The fleet image carries the Rust and gate toolchain
<!-- id: gate-wire-04 -->

The fleet runner image SHALL carry the full per-run stable Rust toolchain and the gate toolchain. It SHALL require numeric `RUST_VERSION` plus full rustc `RUST_COMMIT` and Cargo `CARGO_COMMIT` args, retain non-Rust pins, validate args before interpolation, assert the respective tool identities, and name an absent tool in a `NOT_RUN` gate.

#### Scenario: Image provides the toolchain

- **WHEN** the fleet runner image is built with the current run's `--build-arg RUST_VERSION --build-arg RUST_COMMIT --build-arg CARGO_COMMIT`
- **THEN** it carries that exact stable Rust with cargo, rustfmt, clippy and rust-src, plus Node, Python 3, pinned gitleaks, the openspec CLI and the AIGGP framework

#### Scenario: Build args are missing or mismatched

- **WHEN** any build arg is malformed, or rustc/Cargo `commit-hash:` does not match its respective 40-hex arg
- **THEN** the image build fails closed instead of producing a runner with another toolchain

#### Scenario: Toolchain is incomplete

- **WHEN** a gate's tool is absent from the image
- **THEN** that gate reports `NOT_RUN` naming the missing tool, and no other gate is affected

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| gate-wire-04 | PARTIAL | `ops/ci/fleet-image/Containerfile`, `scripts/rebuild.py` | `tests/fleet_image_policy.rs` binds all 21 contract rows to fail-closed assertions; no defaults exist for `RUST_VERSION`, rustc `RUST_COMMIT` or Cargo `CARGO_COMMIT`, validation precedes install, and rustc/Cargo assert their own identities while non-Rust pins stay unchanged. `tests/test_rebuild.py` proves exact rustc/Cargo/toolchain/target exports. Does NOT cover: image build is `NOT_RUN`; actual tool resolution and CI require a built image and its gate-report lines, not static checks |

### Requirement: The boundary gate runs against the declared product-tiers boundary
<!-- id: gate-wire-05 -->

The boundary gate SHALL run against the declared product-tiers boundary at `fleet-manager/manifest.json`. A gate whose premise truly does not exist SHALL report `NOT_RUN` with a named reason and SHALL NEVER be made green by fabricating its inputs.

#### Scenario: Boundary gate runs against the declaration

- **WHEN** the boundary gate runs against a repository whose `fleet-manager/manifest.json` declares the real product-tier content with a BSD-3-Clause license (D-REV-7)
- **THEN** the gate evaluates the declared paths and license and reports `OK` with its checked count, not a fabricated result

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| gate-wire-05 | PARTIAL | `scripts/run-aiggp-gates.sh`, `fleet-manager/manifest.json` | NOT_RUN — the boundary gate is framework-side (untracked overlay) and the fleet CI runner is not enrolled; no executable test asserts the boundary declaration |

### Requirement: The product-tiers manifest license is chosen and its paths exist
<!-- id: evidence-governance-addenda-01 -->

That manifest's license SHALL be BSD-3-Clause per D-REV-7, with `separate_grant` `false` and `license.file` `LICENSE`. A manifest SHALL NEVER name a license the architect has not chosen and SHALL NEVER declare a path that does not exist.

#### Scenario: Unchosen license or absent path

- **WHEN** a change proposes a `fleet-manager` manifest naming a license the architect has not chosen, or declaring a path that does not exist
- **THEN** the proposal is rejected and the gate does not report green on it

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| evidence-governance-addenda-01 | PARTIAL | `scripts/run-aiggp-gates.sh`, `fleet-manager/manifest.json` | NOT_RUN — the boundary gate is framework-side (untracked overlay) and the fleet CI runner is not enrolled; no executable test asserts the boundary declaration |

### Requirement: The product-tiers declaration matches the real tree
<!-- id: evidence-governance-addenda-02 -->

The declaration SHALL match the tree's real product-tier content: an empty boundary — no enterprise, commercial or proprietary tier — is valid and truthful, and the directory name stays `fleet-manager` because the framework gate contract fixes it (OD-002). If a real product tier is ever introduced it goes under `fleet-manager/` and is declared in `manifest.json` in the same change.

#### Scenario: Empty boundary is truthful

- **WHEN** the repository has no enterprise, commercial or proprietary tier
- **THEN** the manifest declares the boundary empty (`separate_grant` false, paths = the declaration files) and the gate reports `OK`; the empty declaration is valid, never a fabricated product

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| evidence-governance-addenda-02 | PARTIAL | `scripts/run-aiggp-gates.sh`, `fleet-manager/manifest.json` | NOT_RUN — the boundary gate is framework-side (untracked overlay) and the fleet CI runner is not enrolled; no executable test asserts the boundary declaration |

### Requirement: Work branches are dated and closed
<!-- id: gate-wire-06 -->

Every `work/` branch SHALL carry a date in its name and SHALL be closed once it lands or is abandoned. A claim SHALL generate the name `work/<YYYY-MM-DD>-<claimed id>-<claim handle>`; the name SHALL never be chosen by the caller, and the `work-branches` gate SHALL report every `work/` branch left open without a live claim.

#### Scenario: Dated unique name from the claim

- **WHEN** a partition (`PT-nnnn`) is claimed
- **THEN** the claim opens `work/<UTC date>-pt-nnnn-<claim handle>` and a supplied `--slug` is refused with exit 2; a slice id is refused with exit 2 because slice claims are retired

#### Scenario: Landed branch is reported

- **WHEN** a `work/` branch tip is already contained in `origin/main` and the branch is still open
- **THEN** the `work-branches` gate reports `FAIL` naming that branch and its tip

#### Scenario: Unlanded branch needs a released claim

- **WHEN** a `work/` branch tip is not in `origin/main`
- **THEN** it is retired only with `--abandon`, and a branch whose name encodes a live claim is refused until that claim is released

#### Scenario: Unreachable origin is NOT_RUN

- **WHEN** `origin` cannot be reached
- **THEN** the `work-branches` gate reports `NOT_RUN` with zero checked and names the unreachable origin; it never reports `OK`

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| gate-wire-06 | PARTIAL | `scripts/collaboration_claim.sh`, `scripts/retire-work.sh`, `scripts/check-work-branches.py`, `.github/workflows/gates.yml`, `scripts/check-local.sh` | `tests/test_work_branch_policy.py` (10 tests: dated claim name, landed retirement, `--abandon` only for an unlanded tip, live claim refusal for a partition, an `sl-` label as plain work, other labels as plain work, compare-and-delete, each gate finding, `NOT_RUN` without origin) and `tests/test_slice_ledger.py` (a partition claim lands on `refs/claims/ledger`, not a branch; a slice id is refused with exit 2). `scripts/claim-set.sh` was deleted when slice claims were retired. A local run at the implementing head was `FAIL` on one pre-existing undated branch, since renamed; the `gates` CI run at `a13aff3` (run `52347824407`) printed `work-branches OK — 1 checked; 1 open with a live claim`, while the job's rebuild step stopped at its driver-source identity recheck |
