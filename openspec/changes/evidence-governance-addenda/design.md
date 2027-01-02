# Design — evidence governance addenda

## Decision

Seven architect decisions and six engineering-owner rulings fix the tree-wide
rules. Six of this package's requirement deltas bind nine of the thirteen
decisions. O-REV-1 is bound by the cross-package Wave 2 deltas that assign the
P5.2/P6.2a split and bar cross-credit: `product-core` `graph-state:26` with its
no-cross-credit scenario at `:36-39`, and `product-release`
`expansion-qualification:3` (at HEAD). The remaining three engineering-owner
rulings — O-REV-2, O-REV-5 and O-REV-6 — had no enforcing requirement id in this
package; their requiring deltas were later found in the tree and bound by
`orev-ruling-bindings` (2026-12-25), recorded below. The addenda are
documentation and specification only. They change no engine behaviour, and the
implementation waves that remove doubles, relabel evidence and correct package
text follow once this re-documentation is reviewed.

The addenda apply to tracked text everywhere in the tree, not only to the
packages that produced the review findings. A package that predates them keeps
its own requirements until the second wave reconciles it; where the two
conflict, these decisions win.

## Privacy and infra-info placement

Sensitive operational data never enters the tracked tree. Hostnames, usernames,
personal absolute paths, serial numbers, private addresses, machine topology and
hardware inventory belong in the external infrastructure checkout (`infra-info`)
and/or a local `infra-info/` drop covered by a tracked ignore rule. Tracked
records identify an environment by host class and authorization reference, and
cite commands with repo-relative paths.

A tracked filename is also tracked text: a record named after a host is renamed
before it lands, and its raw identifiers move to `infra-info`. A location that
exists only on one machine is described, never pasted. Reviewers treat a
hostname or private path in a diff as a blocking finding, not a style note.

The rule is not a prohibition on device evidence. It is a placement rule:
evidence stays, the identifiers around it are replaced by the class and the
authorization that make it attributable without disclosing the machine.

## Fail-closed-only doubles

A test double is permitted only to prove fail-closed, refusal, negative or
error-boundary behaviour. It must sit behind the seam the production type
already exposes — the `ProbeSources` pattern in `src/driver.rs` is the model —
and it must live under `tests/`. Production code cannot select a double: no
environment variable, feature flag, registry or runtime switch may load one.

A double can never support a success, parity, throughput, quality or acceptance
claim. Such a claim needs a real run on its exact cell; without one the row is
`NOT_RUN`. A fixture that impersonates a driver, device, server, session or model
to produce an acceptance-shaped result is forbidden and is scheduled for removal
or conversion in the implementation wave.

This settles the collision that runs through the review: the governance text
that says refusals are proven "with fakes" is correct only for refusal proofs.
The offline-fakes preflight (G0) remains legitimate as a refusal proof; any
success-shaped output from it is not acceptance evidence. No success, parity or
performance claim in the tree may cite a double.

## Dual GPU cells

Hardware work uses two cells with separate gates:

- **Pascal GP102** is the research-control cell (G2). It answers research
  questions about the alternate driver on the control architecture.
- **The 16 GiB Ada card** is the product-qualification cell. It is the only cell
  that can support a product hardware claim.

A result in one cell is never cited, transferred or accepted as evidence for the
other, and a comparison is never assembled from different cells. An upstream
support-matrix row is a vendor statement, not a qualification of either cell.
Each claim names its cell; a cell with no run is `NOT_RUN` for that cell and
does not inherit the other cell's status.

## Hard P5 nvdriver requirement

D-REV-4 makes a current same-cell nvdriver PASS a hard requirement of every P5
qualification. It is additional to the stock P5.1a fixture control and the
P5.1b calibration control, never a replacement for either. "Current" means the
run-start identity was verified at the evidence write and the handoff; a frozen
SHA or an earlier run is not current.

The requirement supersedes the text it contradicts: the accelerator capability's
statement that the alternate driver is an independent hold and not a
prerequisite, and any "never a dependency of P5" wording derived from it. The
contradiction is scheduled for correction in the second wave, not silently left
in place.

The P5 result stays tri-state — `PASS`, `FAIL`, `NOT_RUN`. `BLOCKED` is workflow
status mapped to `NOT_RUN` with a named blocker, and `BEHAVIOR-PENDING` is not a
gate value. A failure of the nvdriver arm stops the P5 row: there is no partial
credit and no stock-only completion of a qualification. Execution remains on
HOLD until the alternate-driver contract and the hardware are separately
approved; until then the affected rows are `NOT_RUN`, and any required owner or
expiry that is absent is recorded as
`BLOCKED: architect input (see evidence-governance-addenda)` rather than
invented.

## Second-graph split

Two gates had been assigned the same second-graph obligation:

- **P5.2** owns device-path second-graph qualification. It records its
  device-cell evidence and, with no device claim, stays `NOT_RUN`.
- **P6.2a** owns a separate release-envelope second-graph qualification on the
  GPU product path against the independent CPU oracle.

Each gate records its own evidence. Neither cross-credits the other: a P5.2
device result does not satisfy P6.2a's envelope contract, and a P6.2a
release-envelope result does not satisfy P5.2's device qualification. The split
also bounds the P1.2b question: the graph chosen for P1.2b supplies the runtime
contract that P6.2a consumes, but its oracle evidence is not cited in P5.2.

Product inference is GPU-only on an open GGUF; the CPU side is a test phase only
(fixtures, prototypes and the independent oracle), with no CPU product backend,
serving path or fallback (RAM/SSD staging is allowed). P6.2a therefore executes
the GPU product path and keeps its CPU oracle evidence test-phase only; it still
cross-credits nothing with P5.2.

## Definition of done: tracked inputs only

The definition of done counts tracked gate inputs: `.guardrails/scope.json`,
`openspec/gate-config.json`, `.guardrails/spec-dispositions.json`, the OpenSpec
CLI and the Rust gates. A run of the untracked `.devgate/` overlay is an
optional local extra. Its absence is a `NOT_RUN` row with a named blocker:
never a pass and never a blocker to done. The overlay stays advisory for alpha;
an empty `specs` map means no DevGate spec gate can block, which is stated
plainly rather than described as "no waivers" over a gate that cannot waive.

This replaces the current definition that requires a traceability check only the
overlay can run. The requirement that no unqualified support claim survives a
diff is unchanged.

## Evidence vocabulary

There are exactly four evidence classes: measured, inspected, inferred and
unverified. Every claim carries exactly one, and a claim does not change class
without a new recorded result. `NOT_RUN` is a gate disposition, never an
evidence class; a workflow `BLOCKED` maps to `NOT_RUN` with a named blocker.
A document is not a completion claim.

## Cadence blocking

The release-cadence limit blocks in every mode, including candidate mode. An
over-limit batch is refused, not warned. This package is change #5 of the
current window; a release is required before any further change package, and no
other new package is created by this wave.

## Token budgets: code-as-truth

Where client-facing documentation and the server disagree on token budgets, the
code is the truth. A conflicting `max_completion_tokens`/`max_tokens` pair is
rejected; the documentation is corrected to the rejecting behaviour rather than
the server changed to a "newer spelling wins" rule. No precedence rule is
documented that the server does not implement.

## SHA provenance for every openspec package

D-REV-5 makes SHA provenance a property of every openspec change package, not
of the packages that happened to remember it. Each package records an
authored-at tree SHA and pins the full-SHA evidence it cites. The record is
tracked in `openspec/SHA-PROVENANCE.md`, one entry per
`openspec/changes/<change>` id. A citation of committed work names a full
40-hex SHA; a relative link that resolves to repository HEAD is not a pin and
does not identify the bytes it claims to cite. That is the P0-01 lesson
recorded as a tree-wide rule: a baseline cited by a moving relative link is
not pinned at all.

The provenance is enforced by the framework's sha256 proof machinery, not by a
per-package digest. `.guardrails/openspec-proof-ledger.json`, built with
`openspec_proof_gate.py --build` and verified with `--check`, binds each
requirement id to the source file(s) that implement it and to their sha256.
No package hand-rolls a competing digest format: the framework's proof ledger
is the one format. A requirement with no coded work records an explicit
absence — a GAP with a named reason, never a proof — and a requirement that is
neither proven nor recorded-absent is a failure, never a silent omission. The
ledger and the provenance record are regenerated in the same diff as any change
to a marked source or a package's normative content; a pin bump carries the
rebuild. A stale ledger is a stop, not a formality.

The check is an AIGGP gate in the suite this change wires: the local runner
`scripts/run-aiggp-gates.sh` and the CI invocation `.github/workflows/gates.yml`
both carry it. The ledger exists rather than being absent —
`.guardrails/openspec-proof-ledger.json` recorded 14 of 46 requirements proven
and 32 unproven at close-out — and the gate is ledger-backed and honestly red:
close-out run 2 reported 33 proof failures, the 32 unproven requirements plus
the unaccepted `__gap-manifest__`. Current status (`7755611`, 2026-12-26):
29 of 62 requirements proven, 34 failures (33 unproven requirements plus the
unaccepted `__gap-manifest__`); the count is 64 closure rows over 62 distinct
ids after the driver and preflight tables landed. It is never green while a requirement is
unproven or the gap manifest is unaccepted, and CI stays `wired-unenrolled`
until an enrolled run reports.

## Gate wiring: the full suite locally and in CI

D-REV-6 requires every gate in the AIGGP suite (`openspec-gate-suite.json`, 30
gates) to be wired both locally and on the CI runner infrastructure. Each gate
terminates in exactly one of three states — green, an honest failure with
tracked debt, or `NOT_RUN` with a named reason — and no gate is silently
dropped from either invocation. Local gates are fixed first; CI wiring follows.

Every gate reports through the uniform contract: a `gate-report: <name>
<result> — <N> checked; <surfaces>` line whose result is `OK`, `FAIL` or
`NOT_RUN`, and whose checked count is the number of evaluated inputs. Zero
evaluated inputs is `NOT_RUN`, never a green pass.

The gate-report subject commitment resolves from the process CWD, not from the
`--repo` argument: the report layer hashes the tree it is standing in. A gate
invoked from the wrong directory therefore scopes the wrong tree and yields
"evaluated zero inputs" or "the subject commitment is unavailable". The local
runner must `cd` to the repository root before invoking any gate; the subject it
commits is then the tree the gates actually evaluate.

The fleet runner image carries the full Rust and gate toolchain at the exact
per-run official stable identity: numeric `RUST_VERSION`, rustc `RUST_COMMIT`
and Cargo's distinct `CARGO_COMMIT` resolved by `scripts/rebuild.py` and passed
with `--build-arg RUST_VERSION --build-arg RUST_COMMIT --build-arg
CARGO_COMMIT` (no defaults, no permanent version). The build validates all
three args before interpolation, asserts rustc and Cargo against their own
identities, and sets `RUSTUP_TOOLCHAIN` to the exact installed toolchain. It
retains cargo, rustfmt, clippy, rust-src and locked builds, plus Node, Python 3,
pinned gitleaks, the openspec CLI and the AIGGP framework. A tool absent from the
image makes the dependent gate `NOT_RUN` with the tool named; it never runs
green on a partial toolchain, and no image build has been run at this head
(`NOT_RUN`).

A gate whose premise does not exist here reports `NOT_RUN` with its reason and
is never made green by fabricating inputs. The boundary gate runs against the
declared product-tiers boundary at `fleet-manager/manifest.json`, whose license
is BSD-3-Clause per D-REV-7. The boundary is declared EMPTY: there is no
enterprise, commercial or proprietary product tier anywhere in the tree,
`separate_grant` is `false`, and the only declared paths are the two
declaration files. The directory name is fixed by the framework gate contract
(OD-002); the declaration is truthful about the tree rather than a fabricated
product. The gate runs and reports green: `[boundary] OK: 2 file(s) under
fleet-manager/, all declared; no open-core reference to the boundary`, `gate-report:
boundary OK — 682 checked` (2026-12-25). It is no longer a `NOT_RUN` row.

The no-fabrication rule survives, sharpened: a boundary manifest SHALL NEVER
name a license the architect has not chosen, and its `paths` SHALL match the
tree's real product-tier content. If a real product tier is ever introduced it
goes under `fleet-manager/` and is declared in `manifest.json` in the same
change; an empty boundary stays a valid and truthful declaration.

This package wires the gates locally and in CI. `scripts/run-aiggp-gates.sh`
dispatches the full suite from the repository root, `.github/workflows/gates.yml`
invokes it on the CI runner infrastructure, and the fleet image definition lands
with them (`ops/ci/fleet-image/`). What stays open: the fleet image builder run
at CI enrollment, fleet-runner enrollment (CI stays `wired-unenrolled` until an
enrolled run reports), the platform-operator tasks still open in `tasks.md`
(5.2 runner wiring, 5.8 gitleaks, 5.9 a green completion-audit, 5.10 the fleet
image build), and the hardware rows that await the pre-GPU-run checklist (the
cadence release/tag is cut under the architect's standing authorization).

## License and the product-tiers boundary

D-REV-7 settles the license question the review left open. The architect's
ruling — "bsd 3 yes apply it", 2026-12-25 — authorizes and applies the BSD
3-Clause License project-wide. It supersedes every earlier statement that no
project license exists and that license selection is not authorized. The applied
artifacts, already committed to the working tree:

- `LICENSE` at the repo root, "BSD 3-Clause License", "Copyright (c) 2026,
  TheArchitectit", copied verbatim from the owner's AIGGP framework tree.
- `Cargo.toml` `[package] license = "BSD-3-Clause"`.
- The `CONTRIBUTING.md` license paragraph, rewritten to state the BSD 3-Clause
  License and that there is no separate product-tier grant.
- `fleet-manager/manifest.json` and `fleet-manager/README.md`, a real boundary
  declaration.

The `fleet-manager/` declaration is a truthful statement about this tree, not a
fabricated product. The product-tiers boundary is declared EMPTY: there is no
enterprise, commercial or proprietary tier anywhere in the repository,
`separate_grant` is `false`, `license.file` is `LICENSE`, the declared `paths`
are the two declaration files, `forbidden_roots` are `enterprise`, `commercial`
and `proprietary`, and the `invocation_paths` are `.github/workflows/gates.yml`
and `scripts/run-aiggp-gates.sh`. The directory name is fixed by the framework
gate contract (OD-002); the declaration does not invent a tier to satisfy it.

The boundary gate runs against that declaration and is green. From the repo root
the lead's 2026-12-25 run reported `[boundary] OK: 2 file(s) under
fleet-manager/, all declared; no open-core reference to the boundary` and
`gate-report: boundary OK — 682 checked`. It is no longer a `NOT_RUN` row.

The no-fabrication rule is unchanged in spirit and sharper in form: a boundary
manifest SHALL NEVER name a license the architect has not chosen, and its
`paths` SHALL match the tree's real product-tier content. An empty boundary is a
valid, truthful declaration. If a real product tier is ever introduced it goes
under `fleet-manager/` and must be declared in `manifest.json` in the same
change.

## Decisions recorded

### Architect decisions (2026-12-25)

- **D-REV-1 — Sensitive data placement.** All sensitive operational data goes
  to `infra-info` (the external infrastructure checkout) and/or a gitignored
  local `infra-info/` drop. The tracked tree carries only sanitized text, and
  tracked filenames must not carry hostnames.
- **D-REV-2 — Doubles are fail-closed only.** Test doubles are permitted only
  to prove fail-closed, refusal, negative or error-boundary behaviour. No
  success, parity, throughput, quality or acceptance claim may rest on a double.
  Every other mock, fake, stub or fixture double is removed or replaced, and the
  removal is scheduled as implementation work, not performed in this wave.
- **D-REV-3 — Two GPU cells.** Pascal GP102 is the research-control cell (G2);
  the 16 GiB Ada card is the product-qualification cell. They are two separate
  gates and are never cross-credited.
- **D-REV-4 — nvdriver is required for P5.** A same-cell nvdriver PASS is a
  hard requirement of every P5 qualification, in addition to — never replacing —
  the stock P5.1a and P5.1b controls. Any text saying the alternate driver is
  "never a dependency of P5" is superseded. Execution proceeds once the architect
  names the alternate-driver contract, the hardware cell and the window and
  directs the run.
- **D-REV-5 — Every openspec carries SHA provenance.** Every openspec change
  package carries SHA provenance — an authored-at tree SHA and pinned full-SHA
  evidence citations — tracked in `openspec/SHA-PROVENANCE.md` and enforced by
  the framework's sha256 proof machinery (`.guardrails/openspec-proof-ledger.json`
  via `openspec_proof_gate.py --build`/`--check`). No competing digest format is
  hand-rolled. The check is an AIGGP gate in the suite this change wires, and
  the tracked manifest in `openspec/SHA-PROVENANCE.md` keeps it visible and
  never silent.
- **D-REV-6 — Every gate wired locally and in CI; the fleet image is complete.**
  Every gate in the AIGGP suite (30 gates) is wired both locally and on the CI
  runner infrastructure, each green, honestly failing with tracked debt, or
  `NOT_RUN` with a named reason — never silently dropped. The fleet runner image
  carries the full Rust toolchain at the exact per-run official stable identity
  (numeric `RUST_VERSION`, rustc `RUST_COMMIT` and Cargo `CARGO_COMMIT` build
  args, no defaults and no permanent pin; cargo, rustfmt, clippy, rust-src,
  locked builds) plus the gate toolchain
  (Node, Python 3, pinned gitleaks, the openspec CLI and the AIGGP framework).
  Local gates are fixed first; CI wiring follows.
- **D-REV-7 — BSD 3-Clause applied project-wide; the product-tiers boundary is
  declared empty.** The architect's ruling, "bsd 3 yes apply it" (2026-12-25),
  authorizes and applies the BSD 3-Clause License project-wide. It supersedes
  every "license selection is not authorized" and "there is no project license"
  statement. The applied artifacts are `LICENSE` at the repo root ("BSD 3-Clause
  License", "Copyright (c) 2026, TheArchitectit", copied verbatim from the owner's
  AIGGP framework tree), `Cargo.toml` `[package] license = "BSD-3-Clause"`, the
  rewritten `CONTRIBUTING.md` license paragraph, and the `fleet-manager/`
  boundary declaration (`manifest.json` + `README.md`) that declares the
  product-tiers boundary EMPTY. The boundary gate runs green against that
  declaration (see "License and the product-tiers boundary" below).

### Engineering-owner rulings (2026-12-25)

- **O-REV-1 — Second-graph split.** P5.2 owns device-path second-graph
  qualification; P6.2a owns its own release-envelope GPU product-path
  second-graph qualification against the independent CPU oracle. The CPU side is
  test infrastructure only, never a product backend or fallback. Each records
  its own evidence; neither cross-credits the other. With no device claim the
  P5.2 row stays `NOT_RUN`.
- **O-REV-2 — Tracked-only done.** The definition of done counts tracked gate
  inputs only. `.devgate/` overlay runs are optional local extras; their
  absence is a `NOT_RUN` row, never a pass and never a blocker to done.
- **O-REV-3 — Nameplate in docs-only exercises.** Docs-only P3.2 exercises use
  labelled nameplate-plus-margin inputs and may never claim observed capacity.
  "Observed, not nameplate" binds real measurement cells.
- **O-REV-4 — Evidence vocabulary.** The evidence class vocabulary is exactly
  measured, inspected, inferred, unverified. `NOT_RUN` is a gate disposition,
  never an evidence class.
- **O-REV-5 — Cadence blocks in every mode.** The release cadence limit blocks
  in every mode, including candidate mode. An over-limit batch is refused, not
  warned.
- **O-REV-6 — Token budgets are code-as-truth.** A conflicting
  `max_completion_tokens`/`max_tokens` pair is rejected.

### Requirement-delta bindings

Charter clause (a) requires each of the thirteen decisions to name the
requirement delta that enforces it. The bindings are explicit here; a decision
with no enforcing delta is recorded as a named gap owed a delta, never given an
invented one.

| Decision | Enforcing requirement delta(s) | Note |
| --- | --- | --- |
| D-REV-1 sensitive-data placement | `ev-env-01`, `ev-env-02`, `ev-env-03`, `ev-env-04` | `ev-env-03` binds the placement-rule substance: an out-of-envelope device record is labelled history and supports no acceptance claim. `ev-env-04` binds the host-class-and-authorization half. |
| D-REV-2 fail-closed-only doubles | `td-01`, `td-02`, `td-03`, `td-04`, `td-05` | The test-double delta enforces the ruling in full. |
| D-REV-3 dual GPU cells | `gpu-cell-01`, `gpu-cell-02`, `gpu-cell-03`, `gpu-cell-04`, `ev-env-04` | `ev-env-04` binds the cell-naming half of accepted device evidence. |
| D-REV-4 hard P5 nvdriver | `p5-nv-01`, `p5-nv-02`, `p5-nv-03`, `p5-nv-04`, `p5-nv-05`, `ev-env-04` | `ev-env-04` binds the run-start-identity, the `NOT_RUN`-until-authorized and the not-invented-owner (`BLOCKED`) parts. |
| D-REV-5 SHA provenance | `ops-sha-01`, `ops-sha-02`, `ops-sha-03`, `ops-sha-04`, `ops-sha-05` | |
| D-REV-6 gate wiring | `gate-wire-01`, `gate-wire-02`, `gate-wire-03`, `gate-wire-04` | |
| D-REV-7 license / product-tiers boundary | `gate-wire-05` | |
| O-REV-1 second-graph split | `product-core` `graph-state:26` + no-cross-credit scenario `:36-39`; `product-release` `expansion-qualification:3` | Bound by cross-package Wave 2 deltas, not by this package's six specs. `openspec/changes/product-core/specs/graph-state/spec.md:26` assigns the two second-graph obligations (the P1.2b runtime contract feeds product-release P6.2a; the P5.2 device path stays separate) and its scenario at `:36-39` rejects cross-credit, leaving the receiving gate `NOT_RUN` without its own evidence (PC-06); `openspec/changes/product-release/specs/expansion-qualification/spec.md:3` carries the same O-REV-1 enforcement at HEAD. Charter clause (a) (`tasks.md` 1.8) requires a requirement delta, not one of these six; `tasks.md` 2.3 assigns O-REV-1 to product-core and product-release. |
| O-REV-2 tracked-only definition of done | `gate-int-05` (package `orev-ruling-bindings`) | The substance was found in the tree as the fifth requirement of `product-evidence/specs/gate-integrity/spec.md:55`; the id and proof binding land in `orev-ruling-bindings` (2026-12-25). The requirement is procedural and stays unproven with the named reason "no executable surface; enforced by the tracked-input rule and the SPRINTS definition of done". |
| O-REV-3 nameplate in docs-only exercises | `gpu-cell-03`, `ev-env-05` | A nameplate figure is not measured on a cell, so `gpu-cell-03` forces it to `NOT_RUN`/unverified and it cannot stand as observed capacity; `ev-env-05` fixes its evidence class (never `measured`). The nameplate-plus-margin input method is a documentation convention, not an acceptance claim, and is not itself specified by a delta. |
| O-REV-4 evidence vocabulary | `ev-env-05` | Existing binding, unchanged. |
| O-REV-5 cadence blocks in every mode | `alpha-rel-03` (package `orev-ruling-bindings`) | The substance was found in the tree as the third requirement of `alpha-release-discipline/specs/alpha-releases/spec.md:39`; the id and proof binding land in `orev-ruling-bindings` (2026-12-25), bound to `tests/test_release.py:273`. |
| O-REV-6 token budgets code-as-truth | `chat-api-02` (package `orev-ruling-bindings`) | The substance was found in the tree as the second requirement of `qwen36-local-chat-api/specs/local-chat-api/spec.md:19`; the id and proof binding land in `orev-ruling-bindings` (2026-12-25), bound to `tests/local_chat_api.rs:72`. |

`ev-env-04` is composite and is decomposed across decisions rather than bound to
one. Its host-class-and-authorization clause enforces D-REV-1 (an accepted device
result is identified by class and authorization, never by a host identifier); its
cell-naming clause enforces D-REV-3 (the result names a cell); and its
run-start-identity, `NOT_RUN`-until-authorized and not-invented-owner clauses
enforce D-REV-4 ("current" means the run-start identity was verified at the
evidence write and the handoff, an unapproved window leaves the row `NOT_RUN`,
and an absent owner is `BLOCKED: architect input (see evidence-governance-addenda)`,
never invented).

## What this package does not do

It runs no build, test, device, driver, model or release. It records no live
PASS. It edits no package outside its own directory; the contradictions it
identifies are fixed in the second documentation wave, and the doubles it
forbids are removed in the implementation wave. What it does land: the sha256
proof ledger (`.guardrails/openspec-proof-ledger.json`), the local gate runner
(`scripts/run-aiggp-gates.sh`), the CI invocation
(`.github/workflows/gates.yml`) and the fleet image definition
(`ops/ci/fleet-image/`). The proof gate is ledger-backed and honestly red, not
green: 32 unproven requirements plus the unaccepted `__gap-manifest__`, 33
proof failures at close-out; current status (`7755611`, 2026-12-26) is 29/62
proven with 34 failures. Still open: the fleet image builder run at CI
enrollment, fleet-runner enrollment (CI stays `wired-unenrolled` until an
enrolled run reports, never green without one), the Waves 2-4 work in
`tasks.md`, and the release/tag blocked on the architect. Twenty-eight findings
await architect input — the six question-type rows and twenty-two rows whose
answer needs an owner, expiry, tolerance, minimum, authority or ratification
that this wave must not invent.
