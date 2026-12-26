# Traceability

Every state here is a plan state, not a result. This package runs no test and
records no live PASS. Requirement IDs are the exact markers in the six spec
deltas; task IDs refer to [`tasks.md`](tasks.md); finding references are local
rows reached through [`findings-ledger.md`](findings-ledger.md). By owner
decision dated 2026-12-26 that path is a sanitized redirect: the detailed,
append-only registry lives in gitignored `infra-info/failure-registry.md`.
The machine-readable regression-pattern input `.guardrails/failure-registry.jsonl`
is distinct and remains tracked; this relocation neither disables nor waives
its gate.

## Marker plan

- Requirement markers are `<!-- id: ev-env-NN -->`, `<!-- id: td-NN -->`,
  `<!-- id: gpu-cell-NN -->`, `<!-- id: p5-nv-NN -->`, `<!-- id: ops-sha-NN -->`
  and `<!-- id: gate-wire-NN -->`, placed directly under the requirement
  heading, following the `alternate-driver-support` convention.
- Source markers are `// spec: <id>` on a named test, added in Wave 3 and the
  later closure waves only where executable code exists. This package adds no
  source marker because it adds no code: a marker on behaviour with no test
  behind it is not coverage. The `ops-sha` and `gate-wire` rows carry no source
  marker because their tooling lives in the untracked framework overlay; they
  bind their implementation paths instead (row states: `openspec/STATE-VOCABULARY.md`).
- Until Wave 3 adds a marker or Wave 2.5 adds a disposition, the traceability
  tool reports each new ID as unhandled. That is a `NOT_RUN` row, not a pass,
  and it is the expected state of a documentation-only package.
- The `ops-sha` rows are additionally bound through the proof ledger
  (`.guardrails/openspec-proof-ledger.json`) once it is built in Wave 5.6: a
  docs-only requirement records an explicit absence, a GAP and never a proof.

## Requirements

| Requirement | Spec | Finding reference | Task | Evidence state |
| --- | --- | --- | --- | --- |
| `ev-env-01` sensitive operational data is never tracked | evidence-envelope | GOV-07, GOV-09 | 1.3; 2.1, 2.2 | Specification adopted; enforcement is the Wave 2 hostname sweep and the tracked ignore rule. `NOT_RUN` as a test. |
| `ev-env-02` evidence records carry no host identifiers | evidence-envelope | GOV-02, GOV-07 | 1.3; 2.1 | Specification adopted; prose enforcement only until a scanner rule exists. `NOT_RUN` as a test. |
| `ev-env-03` out-of-envelope results are labelled history | evidence-envelope | GOV-01, GOV-02 (D-REV-1) | 1.3; 2.3 | Specification adopted; binds the D-REV-1 placement-rule substance — an out-of-envelope device record is labelled history and supports no acceptance claim; the 2026-12-24 records keep the label. `NOT_RUN` as a test. |
| `ev-env-04` accepted device evidence names host class and authorization | evidence-envelope | (no single finding; binds `ev-env-02`; enforces D-REV-1, D-REV-3, D-REV-4) | 1.3; 2.5 | Specification adopted; composite — host-class/authorization half enforces D-REV-1, the cell-naming clause enforces D-REV-3, and the run-start-identity/`NOT_RUN`-until-authorized/not-invented-owner clauses enforce D-REV-4. No device result may be accepted until an authorization reference exists. `NOT_RUN`. |
| `ev-env-05` one evidence class per claim | evidence-envelope | P0-03, QWEN36-EXT-10 | 1.3; 2.3, 2.5 | Specification adopted; vocabulary correction is Wave 2. `NOT_RUN` as a test. |
| `td-01` doubles only for refusal proofs | test-double-scope | GOV-12, GPU-01, LI-03 | 1.4; 3.1-3.3 | Specification adopted; existing doubles are classified in Wave 3. `NOT_RUN` as a test. |
| `td-02` doubles behind a real injected seam | test-double-scope | GOV-12, GPU-01 | 1.4; 3.3 | Specification adopted; the `ProbeSources` seam is the reference pattern. `NOT_RUN`. |
| `td-03` doubles only under tests | test-double-scope | (policy requirement) | 1.4; 3.1, 3.3 | Specification adopted; inventory in Wave 3. `NOT_RUN`. |
| `td-04` no claim rests on a double | test-double-scope | GPU-01, LI-03 | 1.4; 3.2 | Specification adopted; affected claims return to `NOT_RUN` in Wave 3. `NOT_RUN`. |
| `td-05` impersonating fixtures are removed | test-double-scope | D-REV-2 scope | 1.4; 3.2 | Specification adopted; removal scheduled, not performed. `NOT_RUN`. |
| `gpu-cell-01` two qualification cells are defined | gpu-cell-separation | GPU-08 (D-REV-3) | 1.5; 2.3 | Specification adopted; the cell question stays an open architect row. `NOT_RUN`. |
| `gpu-cell-02` cells are never cross-credited | gpu-cell-separation | GPU-08 (D-REV-3) | 1.5; 2.3 | Specification adopted; no hardware result is accepted in this change. `NOT_RUN`. |
| `gpu-cell-03` every hardware claim names its cell | gpu-cell-separation | (policy requirement; enforces O-REV-3) | 1.5; 2.3 | Specification adopted; prose enforcement. Also enforces O-REV-3: a nameplate figure is not measured on a cell, so it must be labelled `NOT_RUN`/unverified and cannot stand as observed capacity. `NOT_RUN`. |
| `gpu-cell-04` a cell with no run does not inherit status | gpu-cell-separation | (policy requirement) | 1.5 | Specification adopted; both cells are `NOT_RUN`. `NOT_RUN`. |
| `p5-nv-01` current same-cell nvdriver PASS required | p5-nvdriver-gate | LI-02, P5-LABEL-10 | 1.6; 2.3, 2.5 | Specification adopted; D-REV-4 supersedes the conflicting text. `NOT_RUN`. |
| `p5-nv-02` stock controls never replaced or waived | p5-nvdriver-gate | LI-02, P5-SAFETY-02 | 1.6; 2.3 | Specification adopted. `NOT_RUN`. |
| `p5-nv-03` the result is tri-state | p5-nvdriver-gate | P5-STATUS-04 | 1.6; 2.3 | Specification adopted; `BEHAVIOR-PENDING` is not a gate value. `NOT_RUN`. |
| `p5-nv-04` execution stays on HOLD until approved | p5-nvdriver-gate | LI-02, D-REV-4 | 1.6; 2.7 | Specification adopted; the alternate-driver contract and hardware are unapproved. `NOT_RUN`. |
| `p5-nv-05` failure of the nvdriver arm stops the row | p5-nvdriver-gate | LI-02 | 1.6 | Specification adopted. `NOT_RUN`. |
| `ops-sha-01` every openspec package carries a provenance record | openspec-sha-provenance | PRG-01 (D-REV-5) | 5.1; 2.8 | Specification adopted; `openspec/SHA-PROVENANCE.md` is authored in this wave (a git-SHA provenance manifest); its wave row is pinned at its authored-at commit `36ebf8bc7cf4b7b66dea07dd5737239dea830369` (that commit exists and is fixed; an `UNSET` for an existing commit would be the false record — tasks 2.8/5.1), and task 5.1 re-pins every entry at the release commit. `NOT_RUN`. |
| `ops-sha-02` evidence citations are pinned to full SHAs | openspec-sha-provenance | P0-01 (D-REV-5) | 5.1; 2.8 | Specification adopted; the P0-01 lesson is restated tree-wide. `NOT_RUN`. |
| `ops-sha-03` the proof ledger binds requirement to source sha256 | openspec-sha-provenance | PRG-01 (D-REV-5) | 5.6; 3.6 | Specification adopted; the proof ledger exists (`.guardrails/openspec-proof-ledger.json`; built at the 2026-12-25 close-out at 14/46 proven, now 29/62 proven at `7755611`; unproven rows remain tracked debt; `--build`/`--check`). `NOT_RUN`. |
| `ops-sha-04` docs-only work records an explicit absence, not a proof | openspec-sha-provenance | D-REV-5 | 5.6 | Specification adopted; an absence is a GAP. `NOT_RUN`. |
| `ops-sha-05` regeneration keeps ledgers and provenance current | openspec-sha-provenance | PRG-01 (D-REV-5) | 5.11 | Specification adopted; the rebuild ceremony is Wave 5. `NOT_RUN`. |
| `gate-wire-01` the full gate suite runs locally and in CI | aiggp-gate-wiring | PRG-04, PRG-06, PRG-09, PRG-13, PRG-14, PRG-15, PRG-16, PRG-17 (D-REV-6) | 5.2-5.6, 5.9-5.11 | Specification adopted; the suite is wired and ran locally at close-out (23 OK / 4 FAIL / 3 NOT_RUN, `ops/ci/GATES.md`); CI is `wired-unenrolled` until the fleet runner produces report lines. `NOT_RUN`. |
| `gate-wire-02` every gate reports the uniform gate-report contract | aiggp-gate-wiring | PRG-04, PRG-12, PRG-15 (D-REV-6) | 5.2 | Specification adopted; the contract is specified, not enforced here. `NOT_RUN`. |
| `gate-wire-03` NOT_RUN names its reason instead of a silent drop | aiggp-gate-wiring | PRG-10, PRG-12, PRG-18 (D-REV-6) | 5.2, 5.7 | Specification adopted; every unrunnable gate is `NOT_RUN` with a reason. `NOT_RUN`. |
| `gate-wire-04` the fleet image carries the Rust and gate toolchain | aiggp-gate-wiring | PRG-03 (D-REV-6) | 5.8, 5.10 | Specification adopted; the fleet image is not yet built. `NOT_RUN`. |
| `gate-wire-05` the boundary gate runs against the declared product-tiers boundary | aiggp-gate-wiring | PRG-05 (D-REV-7) | 5.13 ruling | Specification adopted; the boundary gate is wired-green locally against the empty product-tiers declaration (`boundary OK — 682 checked`, 2026-12-25). Not enforced on CI until the runner is enrolled. |

No fixed covered or total count is quoted: the traceability tool computes it, and
this package's committed evidence records no live PASS for any row above.

## Decision bindings

Each of the thirteen decisions names the requirement delta that enforces it, or
is a named gap. The remaining O-REV bindings run through the requirement rows
above (`gpu-cell-03` and `ev-env-05` for O-REV-3; `ev-env-05` for O-REV-4); the
D-REV rulings run through their capability deltas, and O-REV-1 binds through the
cross-package Wave 2 deltas (`product-core` `graph-state:26` with its
no-cross-credit scenario `:36-39`; `product-release` `expansion-qualification:3`).
The remaining three rulings (O-REV-2, O-REV-5, O-REV-6) are bound by ids
assigned in `orev-ruling-bindings` (2026-12-25).

| Decision | Enforcing requirement delta(s) | State |
| --- | --- | --- |
| D-REV-1 | `ev-env-01`, `ev-env-02`, `ev-env-03`, `ev-env-04` | bound |
| D-REV-2 | `td-01`, `td-02`, `td-03`, `td-04`, `td-05` | bound |
| D-REV-3 | `gpu-cell-01`, `gpu-cell-02`, `gpu-cell-03`, `gpu-cell-04`, `ev-env-04` | bound |
| D-REV-4 | `p5-nv-01`, `p5-nv-02`, `p5-nv-03`, `p5-nv-04`, `p5-nv-05`, `ev-env-04` | bound |
| D-REV-5 | `ops-sha-01`, `ops-sha-02`, `ops-sha-03`, `ops-sha-04`, `ops-sha-05` | bound |
| D-REV-6 | `gate-wire-01`, `gate-wire-02`, `gate-wire-03`, `gate-wire-04` | bound |
| D-REV-7 | `gate-wire-05` | bound |
| O-REV-1 | `graph-state` (product-core) `:26` + no-cross-credit scenario `:36-39`; `expansion-qualification` (product-release) `:3` | bound via cross-package Wave 2 deltas (charter clause (a) counts any requirement delta; PC-06) |
| O-REV-2 | `gate-int-05` (package `orev-ruling-bindings`) | bound (procedural; unproven — no executable surface) |
| O-REV-3 | `gpu-cell-03`, `ev-env-05` | bound (never an observed-capacity claim) |
| O-REV-4 | `ev-env-05` | bound (unchanged) |
| O-REV-5 | `alpha-rel-03` (package `orev-ruling-bindings`) | bound (source marker `tests/test_release.py:273`) |
| O-REV-6 | `chat-api-02` (package `orev-ruling-bindings`) | bound (source marker `tests/local_chat_api.rs:72`) |

The three rulings (O-REV-2, O-REV-5, O-REV-6) are bound by ids assigned in
`orev-ruling-bindings` (2026-12-25): `gate-int-05`, `alpha-rel-03` and
`chat-api-02`. Their substance was found in the tree — this package
under-reported it as a gap — and the ids and proof bindings land in that
package. `gate-int-05` stays unproven with the named reason "no executable
surface"; the other two bind the tests named above.

## What runs offline and what does not

- **Offline, when a build host is available:** `openspec validate --all
  --strict`, the guardrails and secret scans, and the traceability tool over the
  tracked inputs.
- **Not run here:** every Rust gate at the current head. The recorded 1.100.1
  matrix is green on this host (`docs/qa/2026-12-26-g0-cargo-cell.md`); the
  1.101.0 engine matrix is unmeasured, so those rows are `NOT_RUN` and are never
  reported as green.
- **Never run by this package:** any device, driver, model, network or release
  action. The `p5-nv`, `gpu-cell` and `ev-env-04` rows cannot pass without an
  approved hardware window and a recorded authorization reference. The owner and
  expiry for that hardware window are the D-4 settlement's
  (`rustilio maintainers`, expiry `2027-01-25`); the `ev-env-04` disposition
  row itself is a non-hardware (docs-only-deliverable) row under the D-8
  settlement's owner and expiry (`rustilio maintainers`, expiry `2027-01-25`).

## What is NOT_RUN now

- Every `ops-sha-01..05` row is `NOT_RUN`: `openspec/SHA-PROVENANCE.md` (authored
  in this wave) and the proof ledger (`.guardrails/openspec-proof-ledger.json`,
  14/46 proven at the 2026-12-25 close-out, 29/62 proven at `7755611`) now
  exist, but the obligations are specified and tracked, not satisfied (PRG-01).
- The `gate-wire-01..05` rows are `NOT_RUN` on CI: the 30-gate suite is wired and
  ran locally at close-out (23 OK / 4 FAIL / 3 NOT_RUN, `ops/ci/GATES.md`) but is
  not yet enrolled in CI, the uniform report is specified but not CI-enforced, and
  the fleet runner image is not built. Locally, the boundary gate (D-REV-7) now
  runs green against the empty product-tiers declaration (`boundary OK — 682
  checked`, 2026-12-25), so `gate-wire-05` is wired-green locally and only waits
  on CI enrollment. Version truth is `BLOCKED` on the first tag (PRG-02).
- It is a finding to claim any of these green while unimplemented; the package
  records the unenforced rows as `NOT_RUN`, never as a pass.

## Source identity

The review's nvdriver run-start identity was
`526f1d916d6c9eb6f981f4cbe8e168ec9f361e10`; the earlier
`13a64a2a` identity is historical only. Neither is a pin. Any future nvdriver
task refreshes the dedicated source and verifies the run-start identity at the
evidence write and the handoff; drift invalidates the current claim.

This change does not touch the nvdriver task track's code. It records the policy
that a same-cell nvdriver PASS is required for P5, and leaves the gate itself to
`alternate-driver-support` and the future harness.
