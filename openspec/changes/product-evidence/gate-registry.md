# P0 gate registry — inventory, matching policy, toolchain and scope (P0.2b)

**Status:** P0.2b working record; every inventory row below is `NOT_RUN`;
independent audit not yet performed. No task box is ticked by this file.
**Package:** `product-evidence` under `local-inference-2026`.
**Entry dependencies:** P0.1b manifest and workload contracts (SL-0002) and the
P0.2a tri-state schema and claim rules (SL-0003), both as recorded in
[the gate contract](gate-contract.md); the consumed manifest is
[portfolio-manifest.md](portfolio-manifest.md).
**Scope:** documentation, registry and claim records only. No gate execution on
hardware or live models, no device or driver action, no model read or run, no
download and no CI dispatch. The executed checks in Section 3 are offline,
device-free reproductions; they are checks, not product gate records.
**Companions:** [safety-envelope.md](safety-envelope.md),
[support-claim-matrix.md](support-claim-matrix.md) and the owner record in
[decisions.md](decisions.md) Section 8.

---

## 1. Schema and reading rules

Every gate record obeys [gate-contract.md](gate-contract.md) Section 1 and
[specs/gate-integrity/spec.md](specs/gate-integrity/spec.md): the exact
tri-state result domain `{PASS, FAIL, NOT_RUN}`, the `gate_id`, `head`,
`command_or_check`, `environment` and `evidence_path` fields, and
`blocker`/`owner_role`/`expiry` on `NOT_RUN` rows only. `BLOCKED` is a workflow
status and never a gate value. Where an owner role or expiry has not been
supplied, the row carries the literal placeholder
`BLOCKED: architect input (see evidence-governance-addenda)`; no owner, blocker
or expiry is invented. A `PASS` or `FAIL` row carries no owner, blocker or
expiry.

**Two tables, two jobs.**

1. **Section 2 is the P0 gate inventory.** It seeds every gate the package
   tracks: the P0 exit gates and the product gates those exits feed. No gate
   record has been opened at a handed-off head, so every row is `NOT_RUN` with
   a named blocker, owner role and expiry (or the placeholder). This is the
   "every current result `NOT_RUN`" deliverable of
   [the sprint brief](sprints/02-gate-integrity.md).
2. **Section 3 is the executed verification record.** These are the sprint's
   own offline checks (strict validation, gate-line matching, toolchain
   identity, scope visibility and the local/suite runs). They are recorded as
   checks so a green check can never be mistaken for a product gate `PASS`; the
   sprint proves no implementation, fit, context, quality, performance, device
   or release result. Their results are `PASS`/`FAIL` against the command and
   the working head named there.

**Head binding.** Every row is seeded at the P0.2b working tree on
`work/p02b`, whose base is `87b52e4873914743192588f0c2b6be2e1fe49a1e`. The
landing commit is verified by the pushed `origin/main` ref and recorded in the
slice ledger submission, not restated here. A record from another head or
environment is stale (gate-contract Section 2.1). The independent auditor
re-runs the Section 3 checks at the landed head; a mismatch is a finding, never
a silent reuse.

---

## 2. P0 gate inventory

Every row: `result = NOT_RUN`; `evidence_path` is `-` because nothing ran at a
handed-off head. Environments are sanitized to a host class, a toolchain class
and an authorization reference (never hostnames, usernames, personal paths,
serials or private addresses).

| gate_id | class | command_or_check | environment | blocker | owner_role | expiry |
| --- | --- | --- | --- | --- | --- | --- |
| `p0.2b-audit` | documentation-review | Independent audit of every gate-integrity spec scenario against this package and its evidence | docs host, no device | P0.2b has not been handed off; no auditor attestation naming a reviewer session and pinned head exists | independent auditor | `BLOCKED: architect input (see evidence-governance-addenda)` |
| `p0.1b-re-review` | documentation-review | Independent re-review of the P0.1b manifest, contract and freeze fixes | docs host, no device | The 2026-12-27 P0.1b audit is working evidence, not acceptance; no re-review at a handed-off head is recorded | independent auditor | `BLOCKED: architect input (see evidence-governance-addenda)` |
| `check-local` | runtime | `bash scripts/check-local.sh` (release cadence, openspec-sync, slice ledger, work branches, Python floors, fmt, tests, clippy, release build, three integer fixtures) | CPU build host, stable Rust toolchain, no device | No run at a P0 exit head; the release cadence window and every floor must be re-run at exit | gate writer | `BLOCKED: architect input (see evidence-governance-addenda)` |
| `work-branches` | runtime | `python3 -B scripts/check-work-branches.py --repo .` | CPU docs host with network access to `origin`, no device | `OK — 1 checked; 1 open with a live claim` in the `gates` run at `a13aff3` (run `52347824407`); the job's rebuild step stopped at its driver-source identity recheck | gate writer | `BLOCKED: architect input (see evidence-governance-addenda)` |
| `aiggp-gate-suite` | runtime | `DEVGATE_ROOT="$PWD/.devgate" bash scripts/run-aiggp-gates.sh` | CPU build host, AIGGP framework overlay, no device | Two tracked gates remain `FAIL` (`completion-audit`, `openspec-proof`); no exit-head run exists and neither may be retried into green | gate writer | `BLOCKED: architect input (see evidence-governance-addenda)` |
| `openspec-strict` | runtime | `openspec validate --all --strict` (pinned 1.14.3) | CPU docs host | No exit-head record; the CLI pin is operator-local and the tracked tree carries only its version policy | gate writer | `BLOCKED: architect input (see evidence-governance-addenda)` |
| `topology-hygiene` | runtime | External deny-list tree scan; the list lives outside the tree | CPU docs host, operator-managed deny-list | No exit-head scan is recorded and the deny-list is never tracked, so its presence cannot be assumed | gate writer | `BLOCKED: architect input (see evidence-governance-addenda)` |
| `rust-toolchain-identity` | runtime | `python3 -B scripts/rebuild.py` identity probe before and after the wrapped run | CPU build host, live stable toolchain | No exit-head run; the live stable release must be resolved at run start and re-verified after | gate writer | `BLOCKED: architect input (see evidence-governance-addenda)` |
| `cuda-parity-stock` | runtime, device | `cargo run --locked --release --features cuda -- check-cuda 0`, then the literal parity line match | 16 GiB Ada product-qualification cell (O-REV-9), supervised window | No supervised GPU execution window is scheduled and the pre-GPU checklist in [safety-envelope.md](safety-envelope.md) is not satisfied for a cell | accelerator writer | `BLOCKED: architect input (see evidence-governance-addenda)` |
| `nvdriver-same-cell` | runtime, device | `python3 -B scripts/check-nvdriver.py` run-start identity and the same-cell identity check at handoff | supervised alternate-driver bring-up window, exactly one assigned GPU | Alternate-driver HOLD stands (D-LI-07): no contract approval, no bring-up window and no host mutation are authorized | engine writer | `BLOCKED: architect input (see evidence-governance-addenda)` |
| `p5.1a-stock-fixture` | runtime, device | Stock fixture gate on an approved stock host, then a `docs/qa/` cell note | 16 GiB Ada cell (O-REV-9), supervised window | No supervised window, no signed pre-GPU checklist and no P5.1a cell note; the device rows above precede it | accelerator writer | `BLOCKED: architect input (see evidence-governance-addenda)` |
| `p5.1b-calibration-parity` | runtime, device | Calibration token/stop/EOS and teacher-forced logit parity against the same-artifact CPU reference | 16 GiB Ada cell, supervised window | P5.1a is not `PASS`; no calibration backend or parity evidence exists | accelerator writer | `BLOCKED: architect input (see evidence-governance-addenda)` |
| `p5.2-primary-qualification` | runtime, device | Same-cell primary-model qualification, mandatory before P6.1 | 16 GiB Ada cell, supervised window | P5.1b is not `PASS` and no primary measured cell exists | accelerator writer | `BLOCKED: architect input (see evidence-governance-addenda)` |
| `p6.1-release-envelope` | runtime | Quality, tool, error, sustained-performance and envelope gates on the declared cell | declared GPU cell, measured window | Measured P5 including the same-cell P5.2 primary is absent and the P0–P4 evidence is incomplete | release engineer | `BLOCKED: architect input (see evidence-governance-addenda)` |
| `p6.2a-second-graph` | runtime | Separate release-envelope rerun of the second graph on the GPU product path | declared GPU cell, measured window | P6.1 is not `PASS`; the second-graph envelope has no evidence | release engineer | `BLOCKED: architect input (see evidence-governance-addenda)` |
| `p6.2b-expansion` | runtime | Beyond-memory and expansion-track gates, each dispositioned independently | declared GPU cell, measured window | P6.2a is not `PASS` and the expansion tracks are not dispositioned | QA engineer | `BLOCKED: architect input (see evidence-governance-addenda)` |
| `ci-gate-runner` | runtime | `.github/workflows/gates.yml` live run report lines on an enrolled runner | enrolled fleet CPU gate runner (class only) | The runner is unenrolled and the fleet image is not built or enrolled; wiring alone is not evidence | infrastructure operator | `BLOCKED: architect input (see evidence-governance-addenda)` |

**Why every row is `NOT_RUN`.** No product or device gate has been opened at a
handed-off head. A green pre-push run at a writer's head is workflow evidence
for that head, not a P0 exit gate record; promoting it would be a green by
inference. A row is never omitted to imply green: every tracked gate is named
here with its blocker.

---

## 3. Executed verification checks (not gate rows)

These checks were executed offline on the Section 1 working tree with no
device, driver, model or download. `PASS`/`FAIL` here is a check verdict, not a
product gate result, and it cannot upgrade a Section 2 row.

| check | command | result | evidence | note |
| --- | --- | --- | --- | --- |
| strict OpenSpec validation | `openspec validate --all --strict` (1.14.3) | `PASS` | `evidence/p02b/openspec-strict.txt` | `Totals: 63 passed, 0 failed (63 items)`; no spec or requirement text changed by P0.2b |
| gate-line matching and doctored negative | `python3 -B scripts/check-gate-lines.py` | `PASS` | `evidence/p02b/gate-matching.txt` | real printed lines accepted; every doctored line rejected; policy literal bound to the registry |
| toolchain identity and policy | `rustc -Vv`, `cargo -Vv`, `rustup show active-toolchain`, `cargo clippy -V` | `PASS` | `evidence/p02b/toolchain-identity.txt` | the local identity matches the policy in Section 5 |
| guardrails scope and override visibility | scope comparison and per-override line classification | `PASS` | `evidence/p02b/scope-visibility.txt` | `skip_dirs` equals the baseline list; every size override is an `overridden` warning, none a skip |
| local deterministic gate | `bash scripts/check-local.sh` | `FAIL` | pre-push log at the landing head | the deterministic floors (release cadence, openspec-sync, slice ledger, Python floors, fmt, tests, clippy, release build, fixtures) are green, but the script embeds `run-aiggp-gates.sh` and `rebuild.py` returns the child status, so the composite cannot exit 0 while the two tracked `FAIL`s stand (see the suite row). Labeling this `PASS` would be green-by-inference; the nonzero is inherited from the tracked baseline, not a regression.
| AIGGP gate suite | `DEVGATE_ROOT="$PWD/.devgate" bash scripts/run-aiggp-gates.sh` | `FAIL` | pre-push fleet summary at the landing head | the two tracked `FAIL`s (`completion-audit`, `openspec-proof`) remain; no new failure; the red result is preserved, never retried to green |
| deny-list hygiene | external `topology_hygiene.py --tree` | `PASS` | `evidence/p02b/topology-hygiene.txt` | no deny-list match in the tracked tree; no value is printed |

The local and suite check results are captured by the writer's pre-push run and
re-run by the independent auditor at the landed head. They live outside the
tracked tree (fresh temporary logs) and do not become tracked gate inputs.

---

## 4. Gate matching policy

**Rule.** An acceptance gate matches the **full literal line the code prints**,
as a fixed string (`grep -Fq` for a runtime log). A regular expression is used
only to parse a structured protocol line, never to accept a free-form result,
and a prefix or substring presence check is a liveness signal only. A matcher
that accepts a doctored line may never gate acceptance.

| line | producer | matcher | acceptance? | doctored line |
| --- | --- | --- | --- | --- |
| `CUDA parity PASS (atol=0.00001, rtol=0.00001)` | `src/main.rs` `println!` with `ATOL`/`RTOL` `f32` constants | fixed string, full line (`grep -Fq`) | yes, for the device parity gate | `atol=1e-5`, `atol=1e-05`, `atol=0.000010`, a changed `rtol` or a truncated line: all rejected |
| `^CUDA parity PASS ` | the same line, in the disabled lane workflow | anchored prefix regex (`grep -qE`) | **no — liveness only** | it accepts a doctored line by design; it proves only that some parity line appeared |
| `gate-report: <name> OK|FAIL|NOT_RUN — <N> checked; <details>` | `run-aiggp-gates.sh` and `scripts/gate_report.py` | strict protocol regex plus the zero-checked rule | yes, for suite gate results | `SKIP`, a missing em dash, a missing count and `OK` with `0 checked` are rejected |
| `PASS nvdriver <branch> <40-hex sha>[ up to date| advanced from <40-hex sha>]` | `scripts/check-nvdriver.py` | full-line identity grammar, then `--expect` at handoff | yes | a short SHA, a missing status or a substituted word is rejected |
| `Totals: 63 passed, 0 failed (63 items)` | the pinned OpenSpec CLI | `\(([0-9]+) items\)` count parse | yes, for the count | a missing count or a removed number is rejected |
| `PASS rust stable <X.Y.Z> <40-hex sha>` | `scripts/rebuild.py` | full-line identity grammar | yes, for identity | a channel name or a short SHA is rejected |

**The CUDA parity line.** The engine emits it at `src/main.rs:176` from
`println!("CUDA parity PASS (atol={ATOL}, rtol={RTOL})")` with `ATOL` and
`RTOL` both typed `f32` and written `1e-5`. Rust's `Display` for `f32` renders those constants in
positional form, `0.00001`, not `1e-5` and not `1e-05`; the exact printed
literal is therefore
`CUDA parity PASS (atol=0.00001, rtol=0.00001)`. The checker extracts the
format string and both constants from the source, compiles that same program
with the local `rustc` (no CUDA feature, no device) and asserts the emitted
line equals the literal above. The qualification matcher then accepts that
line and rejects five doctored spellings. The negative path is also covered by
the repository's own offline test: `tests/preflight_bin_test.rs` asserts that a
refused run prints no `CUDA parity PASS` line on stdout or stderr. A device
gate `PASS` still requires the real cell and window; the matching proof is not
a parity result.

**Evidence.** `evidence/p02b/gate-matching.txt` is the captured output of

```sh
python3 -B scripts/check-gate-lines.py
```

It names each matcher, the number of doctored cases and the verdict, and exits
nonzero if any real line is rejected or any doctored line is accepted. The
script reads the source and the registry, so a change to either without the
other fails the policy-literal binding.

---

## 5. Toolchain policy (local and lane Clippy classes)

**The pin.** `rust-toolchain.toml` selects `channel = "stable"` with the
`rustfmt` and `clippy` components and states that an exact release is never
pinned there. `Cargo.toml` carries **no** `rust-version`; that value is the
open GAP-DRV-06 architect question recorded by the external-audit remediation
(`openspec/changes/external-audit-wave4-remediation/traceability.md`) and is
not invented here. The policy is therefore the exact-identity policy below,
not a guessed MSRV.

**The policy.** Local and lane runs use one compiler build for the Clippy
class:

1. `scripts/rebuild.py` resolves the official live stable release at run start
   and probes the actual `rustc -Vv`, `cargo -Vv`, `rustfmt` and Clippy
   identities. It refuses a stale or offline fallback (`NOT_RUN`, never a
   pass).
2. On a local host it runs `rustup update stable --no-self-update` and then
   requires rustc's release and commit, Cargo's release and its distinct
   build commit, and both `rustfmt` and Clippy hashes to match the live stable
   manifest. It exports the exact `RUSTUP_TOOLCHAIN` and a unique
   `CARGO_TARGET_DIR` to the wrapped run.
3. In CI (`rebuild.py --ci`) it installs nothing, refuses an unset or
   mismatched `RUSTUP_TOOLCHAIN`, and requires the preinstalled toolchain to
   be exactly that live stable release. A lane image that lags the live stable
   release fails closed instead of producing a skewed Clippy class.
4. Both sides run the identical command
   `cargo clippy --locked --all-targets --all-features -- -D warnings`, and
   both re-probe the identity after the run. See
   `.github/workflows/gates.yml` and `scripts/check-local.sh`.

Because both classes execute the same compiler build (same rustc commit and the
same Clippy hash) with the same arguments and the same lockfile, a Clippy class
cannot differ between local and lane by toolchain version. A class that appears
on only one side is an identity or environment finding to investigate at the
recorded identities, never a waiver, and a lane `PASS` on a different identity
is not transferable. The exact identity of the current run is captured in
`evidence/p02b/toolchain-identity.txt`.

**History, not a rewritten pin.** The 2026-12-24 lane red was a host/lane skew
(Clippy 0.1.97 versus 0.1.100) that the local gate could not reproduce. It is
kept as history at its exact identities; this policy is the fix, and it
rewrites no accepted run and adds no `rust-version` guess. It conflicts with no
accepted run, so the sprint's toolchain Stop condition is not triggered.

---

## 6. Guardrails scope and size-override visibility

`.guardrails/scope.json` is the repository overlay consumed by every gate
through the framework's `load_skip_dirs`. Because the overlay **replaces** the
baseline list, the overlay must repeat every baseline skip directory or
`target/` and `node_modules/` would be scanned as first-party. The check
confirms:

- `skip_dirs` in `.guardrails/scope.json` is exactly equal, as a set and with
  the same 19 names, to the framework baseline in
  `.devgate/.guardrails/scope.json`: `.claude`, `.crew`, `.devgate`, `.git`,
  `.next`, `.nuxt`, `.sandbox-home`, `.venv`, `__pycache__`, `build`, `dist`,
  `egg-info`, `node_modules`, `out`, `target`, `vendor`, `venv`, `worktrees`,
  `.pytest_cache`.
- The repository-only extensions (`extra_source_dirs`: `cuda`, `ops`; the
  inventory surface in `inventory_dirs` and `anchor_exts`) are additive and
  change no skip.
- All 15 `size_overrides` are **visible warnings**, never skips: each named
  file is over the default hard limit but under its reasoned override, so the
  size gate reports `kind = "overridden"` with the recorded reason. The check
  re-classifies each entry against the current line count. No override is in
  `skip_dirs`, and no override removes a file from the size walk.

Evidence: `evidence/p02b/scope-visibility.txt`. The regression gate that
prints the warnings runs in the suite; the Section 3 suite check keeps it
visible.

---

## 7. Definition of done and optional local extras

The definition of done counts **tracked gate inputs only**: the Section 2
inventory rows and the tracked files that carry their evidence. An untracked
private artifact, an operator-local log or a checkout outside the tree never
counts toward done.

The `.devgate/` overlay is an **optional local extra** (O-REV-2). Its absence
is a `NOT_RUN` row in the optional local-extras table below and is neither a
pass nor a blocker to done. An overlay run that is present is supplementary
local evidence and cannot upgrade a tracked `NOT_RUN` or `FAIL`.

| optional extra | state | note |
| --- | --- | --- |
| `.devgate/` AIGGP framework overlay | present at the writer's checkout; `NOT_RUN` as tracked evidence | Used to run the Section 3 suite check only. It is untracked, not audited here and not part of the definition of done. |

The suite's two tracked `FAIL`s (`completion-audit`, `openspec-proof`) stay
red and visible; the overlay's presence changes neither.

---

## 8. What this registry does not prove

No implementation, fit, context, quality, performance, device, driver or
release result. No gate passed, no model was read or run, no download occurred
and no hardware or CI action was taken. Zero support claims are admitted; see
[support-claim-matrix.md](support-claim-matrix.md). The next step is the
independent audit of every gate-integrity spec scenario at the landed head.
