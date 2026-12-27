# Spec, guardrails and AIGGP wiring for alternate driver support

Sanitized 2026-12-25 (D-REV-1): host identity and node names replaced with bracketed placeholders (`[ci-node]` among them); host-specific absolute paths removed; unredacted copy in the local infra-info drop at `research/05-spec-guardrails-aiggp.md`.

**Date:** 2026-12-23
**Scope:** research and wiring only. No driver was installed, loaded or reset; no
device ran; no workflow, spec package or guardrail file was committed by this
pass. `openspec validate --all --strict` was run read-only and still reports
**39 passed, 0 failed (39 items)**, exit 0.
**Question:** what is the smallest correct set of OpenSpec, guardrail and AIGGP
wiring for the alternate-driver-support research drop, which parts must stay
advisory, and which framework requirements this repository does not actually
implement today?

## Bottom line

Wire **one** OpenSpec change package with **two** capability deltas, **four**
overlay pattern rules, and **one** integration test that is the real
enforcement for the rule the pattern scanner cannot evaluate. Change **no**
workflow, add **no** requirement-ID markers yet, and make **no** support claim.

Concretely, in this drop:

1. `openspec/changes/alternate-driver-support/` — `proposal.md`, `design.md`,
   `tasks.md`, `sprints/01-research-and-wiring.md`, and two deltas:
   `specs/cuda-driver-selection/spec.md`, `specs/nvdriver-ci-lane/spec.md`.
   Twelve requirements, heading-only (no `<!-- id: -->`), exactly matching the
   39 packages that validate today. Verified in a throwaway copy:
   40 passed / 0 failed with the package present.
2. `.guardrails/prevention-rules/pattern-rules.json` — the overlay's first rules
   file. Four rules, all measured at **zero findings** against the current tree
   (`guardrails-scan.mjs`: 464 files checked, clean).
3. `tests/driver_lane_policy.rs` — an integration test that reads
   `.github/workflows/*.yml` and `scripts/*.sh` and fails on a driver
   install/load step. This is not belt-and-braces: the pattern scanner only
   walks the extensions in `guardrails-scan.mjs:77`, which excludes `.sh`,
   `.yml` and `.md`, so a rule alone would be dead (measured — see Sec.5.3).
4. Evidence labels and an owner for the hardware row. Hardware parity is
   **BEHAVIOR-PENDING** → **NOT_RUN**, never EXERCISED. The acceptance claim
   binds artifacts, not behavior.

Deliberately **not** in this drop, each for a stated reason:

| Deferred | Why |
| --- | --- |
| `<!-- id: -->` requirement markers | Adds an ID universe to a tree that has none; flips `spec_traceability.py` from an honest exit-2 config error to a 0/12 advisory that reads like coverage. Phase it (Sec.4.3). |
| `"blocking"` in `gate-config.json` | The file the gate actually reads (`<root>/openspec/gate-config.json`) does not exist, so the existing `.guardrails/openspec/gate-config.json` is **inert** (Sec.4.5). Blocking before markers would fail on 12 uncovered IDs by construction. |
| `package.json` package identity / digests | The repo has zero identity files and the framework's reference verifier (`verify-package.py`, `verify-all-packages.sh`) is **not shipped** in `.devgate/scripts/` — the onboarding doc says so itself ("not yet shipped in any published tree"). A placeholder digest would be reported UNRESOLVED, which is worse than absent. |
| Workflow edits | The four existing workflows already cover the new package. Strict validation auto-discovers `openspec/changes/*/specs/**/*.md`; the scanners auto-discover the overlay. No change needed (Sec.10). |
| Archiving the change | `openspec/specs/` does not exist; archiving would publish unimplemented requirements as the source of truth and re-base path-pinned records. Keep it active (Sec.12.3). |
| Any "supported"/"verified" wording | No device run exists for this path. The only honest label is NOT_RUN with an owner. |

**The one-sentence version:** add the contract, add the local guardrails that
can actually fire, add the test that covers the gap the scanner cannot reach,
and leave every gate at the severity it can honestly hold today.

---

> **Tree growth note (2026-12-23):** the counts below were measured before the
> `alternate-driver-support` package and guardrail overlay landed. The tree now
> validates 40 items (39 + this change) and the scanner walks 485 files. The
> era-specific numbers in this document (39 packages, 39 spec files, 464
> scanned files, 0 ID markers) record the state at measurement; the gate logic
> and the mapped claims are unchanged.

> **Base note (2026-12-23):** every measurement, exit code and file count in
> this document was taken on the **CI-wiring branch**
> (`work/native-gates-and-bench`), which is where the [ci-node] lane, the DevGate
> scripts and `specs.yml` live. On **this** main-based tree (`origin/main`,
> `e56141429d717fccb29237f02e6ee4af7dcee616`) the wiring is absent: `.devgate` is not a tracked submodule (only
> an untracked local checkout), `.github/workflows/specs.yml` and `docs/ci.md`
> do not exist, and the `.guardrails` runtime — `scope.json`, the gitlink-backed
> scanners, the specs workflow — is not present. The overlay
> (`prevention-rules/pattern-rules.json`), the disposition ledger
> (`spec-dispositions.json`) and `openspec/gate-config.json` are **staged** here;
> nothing on this tree reads them yet, so the DevGate-only scanners are inert
> rather than passing. The numbers below are era-specific snapshots and are
> deliberately left unchanged.

## 1. Framework rules versus this repository's adoption

The framework's documentation is a contract for a consumer repo. This repo
implements part of it and diverges on part of it. The difference matters,
because a wiring plan built on the documented behaviour would add files that
nothing reads.

| Area | Framework says | This repo actually does | Consequence for this change |
| --- | --- | --- | --- |
| Tooling location | `.devgate/`, local and **untracked**; `PREVENT-SUB-001` blocks a `.gitmodules` naming it (`SUBMODULE_WIRING.md`, `NEW_REPO_ONBOARDING.md` Sec."The one rule") | `.gitmodules:1-3` names `DevGate-Agentic-Framework` and `.devgate` is a tracked gitlink (`git ls-files -s .devgate` → mode `160000`). Every workflow runs `git submodule update --init .devgate` (`specs.yml:71`, `drift-scan.yml:38`, `secret-validation.yml:67`). `docs/ci.md:56` states the submodule wiring as intended. | Inherited condition, out of scope. Do not "fix" it here; it would break all four workflows in the same push. Owner decision D-3. |
| Requirement IDs | Every requirement carries `<!-- id: … -->` (`.devgate/AGENTS.md` "OpenSpec Conventions"; `NEW_REPO_ONBOARDING.md` Sec.Step 3) | **0** `<!-- id:` markers in `openspec/` (`grep -rn '<!-- id:' openspec/` → 0). All 39 packages are heading-only. | The new package stays heading-only in Phase 0. Sec.4. |
| Source markers | `// spec: <id>` / `# spec: <id>`, both comment styles (`spec_discovery.py:38`) | 8 marker-shaped lines, all **indented job comments** in `.github/workflows/` (e.g. `specs.yml:56`, `guardrails-compliance.yml:32,75,135,194,239`, `secret-validation.yml:58,148`). `collect_markers(root)` returns `set()` — an indented YAML comment is explicitly not coverage (`spec_discovery.py:149-168`). | A workflow marker must be an **unindented** `# spec: <id>` line in the file preamble. The current ones bind nothing. Sec.4.2. |
| Marker file types | Source files, `.sh`/`.sql`/`.lua`/`.go`, plus YAML under `.github/workflows` (`spec_discovery.py:48,57`) | `.md` is **not** in `SCAN_EXTS`. A research doc cannot carry a covering marker. | A documentation deliverable must be dispositioned as NOT_RUN/ABSENT, not "bound". Sec.8. |
| Change package identity | `package.json` with raw-byte SHA-256 per file; seal before implementation (`NEW_REPO_ONBOARDING.md` Sec.Step 3/4b) | **0** `package.json` in `openspec/changes/`; `verify-package.py` and `verify-all-packages.sh` absent from `.devgate/scripts/`. | Not adopted. Do not hand-roll a digest format. Sec.2.4. |
| Traceability mode | Advisory during adoption, `blocking` per owned capability (`gate-config.json`) | `spec_traceability.py --root .` exits **2**: "found 39 spec file(s) … but 0 requirement IDs" (measured). CI runs it with `--report` and swallows the failure into a `::warning::` (`specs.yml:118-130`). The workflow comment says it "flips to `--ratchet`", but the step as written never does; `--ratchet` is also exit 2 at 0 IDs. | The gate is honest about having no universe. Adding IDs is the only thing that changes that. Sec.4. |
| Ratchet | `.guardrails/traceability-ratchet.json` `{"min_covered": N}` | File absent. `--ratchet` **writes** it at the current count when missing (`spec_traceability.py:229-240`). | Enable only after markers exist, or the floor initialises at 0 and proves nothing. Sec.4.6. |
| Dispositions | `.guardrails/spec-dispositions.json`, states WIRED/ABSENT/NOT_RUN/DIFFERS (`spec_traceability.py:10-18`) | File absent. Mechanism verified working (Sec.4.7). | This is the correct home for BEHAVIOR-PENDING requirements — in Phase 1. |
| Gate config path | `.guardrails/openspec/gate-config.json` (`NEW_REPO_ONBOARDING.md` Sec.Step 4), with `openspec` symlinked to `.guardrails/openspec` | `.guardrails/openspec/gate-config.json` = `{"specs": {}}`; `openspec/` is a **real directory** (39 change packages) and `openspec/gate-config.json` does **not** exist. `load_config` reads `root/"openspec"/"gate-config.json"` (`spec_traceability.py:41-45`). | The overlay file is inert. Use the path the tool reads, or the promotion never happens. Sec.4.5. |
| Overlay rules | `.guardrails/prevention-rules/pattern-rules.json`, merged over the baseline by `rule_id` (`gate_overlay.py:1-25`) | `.guardrails/prevention-rules/` is **empty**. Zero overlay rules exist. | This change adds the first file. Merge and zero-hit behaviour measured. Sec.5. |
| Scope | `.guardrails/scope.json` with `skip_dirs` (`fw-scope-01`) | Present, 9 entries, `.devgate` included (`scope.json:4-14`). | No change; `docs/research/` needs no entry (not a source dir, not walked). Sec.6. |
| File-size limits | 300 soft / 500 hard source; 600 test (`regression_sizes.py:48-50`) | `.md` is **not** in `SOURCE_EXTENSIONS` (`regression_sizes.py:63-65`); `.sh` **is**. | The research series is not size-gated. A new `scripts/*.sh` would be. Sec.6. |
| Failure registry | Append-only JSONL; a bug fix includes its row (`AGENTS.md` "When You Fix a Bug") | `.guardrails/failure-registry.jsonl` is 0 bytes. | Nothing to log yet; policy in Sec.7. |
| NOT_RUN | Must name a blocker; `--require-owner`/`--require-expiry` (`NOT-RUN.md`) | `not_run_monitor.py` is in the fleet suite (`openspec-gate-suite.json`) but **not wired** into any workflow here. | Our NOT_RUN rows name an owner anyway; the monitor is unwired, so say so rather than imply it gates. Sec.10. |
| Gap scan | Advisory; needs declared `inventory_dirs` for non-Godot repos (`spec_gap_scan.py:49-76`) | `scope.json` has no `inventory_dirs`; `spec_gap_scan.py --root .` exits 2 "unknown scope (no anchors found)" (measured). CI swallows it (`specs.yml:141-142`). | Advisory and honestly blind. Do not add `inventory_dirs` just to make it speak. Sec.10.3. |
| Acceptance claim | Audit role runs `seal-gap-acceptance.py`; claim binds entries (`OPEN-SPEC-WORK-PROCEDURE.md` Sec.5) | No gap manifest exists for this repo. | Write the claim as bindings only, in the audit report. Sec.8.4. |

The pattern in that table is the finding: **this repository has adopted
OpenSpec format validation and the scanner overlay, and has not adopted marker
traceability, package identity, the proof ledger, the dispositions ledger, or
the closure-cell process.** A plan that assumes the latter adds files no gate
reads. The plan below adds only what is read.

---

## 2. Change package design

### 2.1 Layout

```
openspec/changes/alternate-driver-support/
├── proposal.md
├── design.md
├── tasks.md
├── sprint-plan.md              # optional; repo convention is sprints/NN-*.md
├── specs/
│   ├── cuda-driver-selection/
│   │   └── spec.md
│   └── nvdriver-ci-lane/
│       └── spec.md
└── sprints/
    └── 01-research-and-wiring.md
```

That is the shape all 39 existing packages use: 39/39 have `proposal.md`,
`design.md`, `tasks.md` and `specs/<capability>/spec.md`; 27/39 also carry a
`sprints/` directory with numbered notes (`find openspec/changes -maxdepth 2
-name sprints -type d | wc -l` → 27). `.devgate/AGENTS.md` names the plan file
`sprint-plan.md`; no package here uses that spelling, so follow the repo
(27 examples) over the doc (0 examples), and say which you followed in the
audit report.

No `.openspec.yaml` and no `openspec/config.yaml` exist anywhere in the tree,
and strict validation passes without them. Adding one to the new package only
would make it the odd one out. The onboarding doc's `.openspec.yaml` guidance
applies to identity-only seal packages with `skip_specs: true`, which this is
not.

### 2.2 Two capabilities, not one

`cuda-driver-selection` is about the engine's runtime behaviour: which backend
runs, what happens when it cannot, and what the probe reports. It will be
enforced in Rust (`src/cuda.rs`, `src/main.rs`).

`nvdriver-ci-lane` is about the evidence pipeline: a CI lane that asserts a
pinned driver, refuses to install one, and labels what it executed. It will be
enforced in workflow YAML and shell.

They have different enforcement sites, closure risk and owners. One capability
would make a single `blocking` switch decide both and let a Rust-only marker
set look like it covered the CI lane. They are also independently falsifiable:
the engine contract can be tested on a CPU-only host with a negative path,
while the lane needs a host where a driver already exists.

The names follow the repo's existing `kebab-case` capability convention
(`qwen36-generation`, `local-chat-api`, `parity-evidence`). Capability
directory names are how `spec_traceability.py` keys per-spec mode
(`per_spec.get(capability, default_mode)`, `spec_traceability.py:154`), so the
name is load-bearing for Sec.4.5 — do not rename it later without editing
`gate-config.json`.

### 2.3 Requirement ID namespace

`drv-*`, split by capability:

- `drv-sel-01` … `drv-sel-06` — selection, probe, no-fallback, no-mutation.
- `drv-lane-01` … `drv-lane-06` — lane gating, no-install, evidence, claims,
  promotion, secrets.

Rationale: the framework's namespace list (`.devgate/AGENTS.md` "Requirement
IDs") is repo-local and already uses two- and three-letter prefixes
(`mon-*`, `gate-*`, `coh-sec-*`). `drv` is unused, unambiguous, and short
enough to survive the `// spec: drv-sel-01` marker grammar
(`[A-Za-z0-9-]+`, `spec_discovery.py:38`). IDs are compared **case-sensitively**
(`spec_discovery.py:24-27`): always lowercase `drv-…`, never `DRV-…`.

Do not reuse `rustilio-harness-01`. Eight workflow lines already carry it and
no requirement declares it; it is an orphan marker today. Adopting it as a real
ID would retroactively "cover" eight CI job comments with a requirement that
was never written. If a harness capability is ever specified, give it its own
ID and make the workflow markers unindented.

### 2.4 Required sections per file

| File | Must contain | Must not contain |
| --- | --- | --- |
| `proposal.md` | One-sentence what/why; the explicit non-claim ("does not claim device execution, driver parity or support") | Implementation detail, ownership claims, benchmark numbers |
| `design.md` | How the contract extends the existing `Cuda::new` fail-closed path; why the lane is separate and advisory; the NOT_RUN owner | Requirement prose (that belongs in the delta), invented driver versions |
| `tasks.md` | Checked research tasks; unchecked implementation tasks with the gate that will prove each | A checked box for anything not done; "mark complete" language for an unbuilt behavior |
| `sprints/NN-*.md` | Exit criterion that is a command and an expected output | A verdict ("lane verified") |
| `specs/<cap>/spec.md` | `## ADDED Requirements`; `### Requirement:` + body; ≥1 `#### Scenario:` with `- **WHEN**` / `- **THEN**` | `## Purpose` (not required for deltas; the 39 passing deltas do not carry it), prose without a SHALL, scenario without both bullets |

Two format facts, both measured rather than assumed:

- A requirement with no scenario fails strict validation with a precise
  message: `ADDED "Lane runs only on a pre-provisioned host" must include at
  least one scenario`.
- `<!-- id: … -->` markers are accepted by strict validation and may sit
  directly under the heading; adding six to one delta kept the package valid
  (tested in a copy, Sec.4.3).

---

## 3. Draft requirement and scenario text

The text below is the exact content of the two delta files. It was validated in
a throwaway copy of the tree (`cp -a openspec /tmp/opstest`, package added,
`openspec validate --all --strict` → **40 passed, 0 failed (40 items)**). It is
heading-only: no ID markers, matching the 39 existing packages (Sec.4.3 explains
the one-line-per-requirement Phase-1 diff that adds them).

### 3.1 `specs/cuda-driver-selection/spec.md`

```markdown
## ADDED Requirements

### Requirement: Explicit CUDA request fails closed
When a run explicitly requests the CUDA backend and any stage of that backend cannot be constructed or used, the engine SHALL return a backend error and SHALL NOT produce a result from the CPU backend.

#### Scenario: Driver library is absent
- **WHEN** a CUDA run is requested and the CUDA driver library cannot be loaded
- **THEN** the process exits non-zero with a diagnostic that names the missing driver library and states that no CPU fallback was used

#### Scenario: Device initialization fails
- **WHEN** a CUDA run is requested and device initialization, PTX loading, kernel lookup or launch returns an error
- **THEN** the process exits non-zero with a diagnostic naming the failing stage, and no tokens, logits or partial output are returned

### Requirement: CPU is never substituted for an unavailable CUDA backend
The engine SHALL NOT select the CPU backend, or run CPU compute, in response to any CUDA availability or execution failure.

#### Scenario: No visible device
- **WHEN** a CUDA run is requested on a host with no visible CUDA device
- **THEN** the run fails with a backend error and the CPU reference path is not executed for that request

#### Scenario: Unsupported compute capability
- **WHEN** a CUDA run is requested on a device whose compute capability the embedded kernel was not assembled for
- **THEN** the run fails with a capability diagnostic rather than falling back

### Requirement: Selection is explicit in the build
A binary built without the CUDA feature SHALL reject a CUDA request with a rebuild diagnostic instead of running the request on another backend.

#### Scenario: CUDA requested from a CPU-only build
- **WHEN** a CUDA command is invoked on a binary built without the CUDA feature
- **THEN** the command fails with a diagnostic naming the missing feature and performs no model work

### Requirement: Probe reports only observed runtime facts
A backend probe SHALL report the device ordinal, device name, compute capability, driver version and CUDA runtime version it actually observed, and SHALL report any unreadable fact as NOT_RUN rather than supplying a default.

#### Scenario: Successful probe
- **WHEN** the probe initializes the requested device successfully
- **THEN** its output carries the observed ordinal, name, compute capability, driver version and runtime version, each read from the host rather than assumed

#### Scenario: Unreadable fact
- **WHEN** one probed fact cannot be read on the host
- **THEN** that fact is reported as NOT_RUN with the blocker named, and the probe does not fabricate a value

### Requirement: Probe failure is distinguishable from parity failure
A probe that cannot initialize its device SHALL fail with a selection diagnostic and SHALL NOT emit a parity verdict.

#### Scenario: Selection failure is not a numerical mismatch
- **WHEN** the probe fails before any kernel executes
- **THEN** the parity pass line is absent from its output and the exit status is non-zero

### Requirement: Selection performs no host driver mutation
No selection, probe or failure path SHALL install, load, unload or reset a driver, kernel module or device.

#### Scenario: Failure path leaves the host unchanged
- **WHEN** selection or probe fails
- **THEN** no driver package is installed, no kernel module is loaded or removed, no service is restarted and no device reset is issued
```

### 3.2 `specs/nvdriver-ci-lane/spec.md`

```markdown
## ADDED Requirements

### Requirement: Lane runs only on a pre-provisioned host
The nvdriver lane SHALL assert the pinned driver version and the presence of the requested device before it runs any GPU work, and SHALL fail closed when either assertion does not hold.

#### Scenario: Driver version mismatch
- **WHEN** the lane starts on a host whose driver version differs from the pinned version
- **THEN** the lane stops before any GPU work and reports the observed and expected versions

#### Scenario: Device absent
- **WHEN** the lane starts on a host with no visible device
- **THEN** the lane records NOT_RUN with a named owner and executes no GPU step

### Requirement: The lane never installs or loads a driver
The lane and the scripts it runs SHALL NOT install a driver package, build or load a kernel module, or restart a driver service.

#### Scenario: Missing prerequisite
- **WHEN** a driver or CUDA runtime prerequisite is missing
- **THEN** the lane reports the missing prerequisite as a blocked NOT_RUN and does not attempt an installation

### Requirement: Lane evidence states what executed
Every lane result SHALL record the host, driver version, device, exact command, exit status and whether device execution occurred.

#### Scenario: No device execution
- **WHEN** a lane job completes without executing on a device
- **THEN** its record marks hardware parity as NOT_RUN and does not present the job as hardware acceptance

### Requirement: Support claims name their tested cell
Any statement that a driver, device or path is supported or verified SHALL name the tested driver version, device and model path, or SHALL be labelled BEHAVIOR-PENDING or NOT_RUN with an owner.

#### Scenario: Untested combination
- **WHEN** documentation describes a driver and device combination that no recorded run has exercised
- **THEN** the combination is labelled pending or not run, and is not described as supported

### Requirement: Lane promotion is a recorded decision
The lane MAY be advisory when first wired, and SHALL become blocking only after a recorded owner decision and a green run on the pinned host.

#### Scenario: Advisory adoption
- **WHEN** the lane is wired ahead of its first green run
- **THEN** its findings are reported without failing the build, and the promotion condition is recorded with an owner

### Requirement: No credentials, keys or firmware in the tree
The change SHALL NOT add credentials, private keys, firmware blobs or tokens to any tracked file, and any scanner disposition SHALL name a rule, a path and a reason.

#### Scenario: Scanner false positive
- **WHEN** a scanner reports key-shaped content that is a public digest
- **THEN** the disposition records the rule, the exact path and the reason, and does not disable the rule or exclude a path class
```

### 3.3 Coverage of the required topics

| Required topic | Requirement | How it is falsified |
| --- | --- | --- |
| Fail-closed driver selection | `drv-sel-01` | Run `check-cuda` with the driver library unloadable (or `LD_LIBRARY_PATH` empty in a container); expect non-zero and the named diagnostic, no tokens |
| Probe diagnostics | `drv-sel-03`, `drv-sel-04` | Compare probe output fields against `nvidia-smi --query-gpu=name,driver_version,compute_cap`; the parity line must be absent on probe failure |
| No silent CPU fallback | `drv-sel-02` | The existing negative-path test (`README.md:45`: CPU-only and missing-driver paths exit 1) plus a source-level assertion that no `Cpu` value appears on a CUDA error arm |
| nvdriver lane gating | `drv-lane-01` | Run the lane precondition step with a wrong `DRIVER_PIN`; expect fail-closed before any GPU step |
| Evidence honesty | `drv-lane-03`, `drv-lane-04` | Read a produced lane record and check the six required fields and the NOT_RUN label |
| No driver install in CI | `drv-lane-02` | `tests/driver_lane_policy.rs` greps workflows and scripts; an added `modprobe nvidia` fails it | <!-- guardrails-allow PREVENT-DRV-003: research prose naming the forbidden commands in a never-do-this / evidence context -->
| No unverified support claims | `drv-lane-04` | A docs review that asks for the tested cell on every claim; the guardrail rule is advisory (Sec.5) |

`drv-sel-05` and `drv-sel-06` carry the build-feature and no-mutation cases that
the other six depend on: a run that fails closed but leaves a module loaded, or
that silently uses CPU because the binary lacked the feature, would satisfy the
letter of `drv-sel-01` and violate the intent.

---

## 4. Requirement-ID markers and `// spec:` source markers

### 4.1 Current reality, measured

```
$ grep -rn '<!-- id:' openspec/ | wc -l
0
$ python3 .devgate/scripts/spec_traceability.py --root . --report
spec-traceability: found 39 spec file(s) under openspec/specs/ and
openspec/changes/*/specs/ but 0 requirement IDs in the supported
<!-- id: name --> format. …
exit 2
```

The marker side is subtler than "zero markers". There **are** eight
marker-shaped lines:

```
.github/workflows/specs.yml:56:    # spec: rustilio-harness-01
.github/workflows/secret-validation.yml:58:    # spec: rustilio-harness-01
.github/workflows/secret-validation.yml:148:    # spec: rustilio-harness-01
.github/workflows/guardrails-compliance.yml:32,75,135,194,239:    # spec: rustilio-harness-01
```

They bind nothing. `collect_markers()` returns `set()` (run directly against
the repo). The grammar for YAML is a preamble-only, **unindented** top-level
comment (`spec_discovery.py:149-170`): an indented comment "remains part of the
preamble but does not provide coverage". All eight are indented four spaces
inside a job block. Two conclusions follow:

1. Do not treat the presence of `# spec:` lines as adoption. Check
   `collect_markers`, not `grep`.
2. If a workflow must carry a marker, it goes at column 0, above `name:`, as
   `# spec: drv-lane-01`. That is the only shape the gate reads.

### 4.2 Why a research drop cannot bind its own requirements

`SCAN_EXTS` (`spec_discovery.py:48`) is
`{.rs, .py, .mjs, .js, .ts, .tsx, .sh, .zig, .gd, .sql, .lua, .go}`. Markdown
is absent. A research document is therefore **structurally incapable** of
carrying a covering marker. If this change added `<!-- id: -->` markers and no
code, every ID would be reported UNCOVERED — correctly, because nothing
enforces it. The disposition ledger (Sec.4.7) is the mechanism designed for that
case, and it exists precisely because a doc is not a marker site.

### 4.3 Phased adoption that never breaks strict validation or the ratchet

**Phase 0 — this drop (recommended).** Heading-only delta, no IDs, no
`gate-config.json` entry. Gate state is unchanged from today: strict validation
39 → 41 items, traceability exit 2, gap scan exit 2. Nothing that is red today
turns green, and nothing that is green turns red. The audit can state exactly
that.

**Phase 1 — when the first enforcement site exists.** Add IDs to this
capability only, one HTML comment per requirement:

```diff
 ### Requirement: Explicit CUDA request fails closed
+<!-- id: drv-sel-01 -->
 When a run explicitly requests the CUDA backend …
```

and mark the enforcement site:

```rust
// src/cuda.rs — spec: drv-sel-01, drv-sel-02
if !unsafe { cudarc::driver::sys::is_culib_present() } {
    return Err(Error::Backend("CUDA driver library is not loadable. … no CPU fallback was used.".into()));
}
```

Measured consequences of exactly that state (in the throwaway copy, six IDs,
zero markers):

```
drv-sel-01: UNCOVERED (mode=advisory)
…
spec-traceability: 0/6 requirements covered
spec-traceability: advisory — 6 uncovered requirement(s)
gate-report: spec-traceability OK — 464 checked
```

Exit 0, advisory. That is honest but weaker than today's exit 2 in one specific
way: `specs.yml:128-129` emits its `::warning::` only when the command fails,
so a 0/6 advisory would silence the "not yet adopted" warning while adoption is
still 0%. If Phase 1 lands, change that step in the same push to also warn when
`covered < total` (parse the summary line), or the warning becomes a lie by
omission.

**Phase 2 — when a capability is genuinely enforced.** Add
`.guardrails/spec-dispositions.json` for the requirements that are still
pending, then promote the capability:

```json
{
  "specs": {
    "cuda-driver-selection": "blocking"
  }
}
```

With that config and the six IDs uncovered, the gate exits 1 and names every
one (`spec-traceability: BLOCKING failures: drv-sel-01, …`). That is the point:
blocking is a statement that the work is done, and it is false until the
markers exist.

Order matters. Dispositions first, then blocking, or the first blocking run is
red for a reason that is not a regression.

### 4.4 What `gate-config` blocking actually means

| Mode | Exit | Effect on CI |
| --- | --- | --- |
| `advisory` (default, and the only mode reachable today) | 0 | `specs.yml:128` prints a warning; job passes |
| `blocking` for one capability | 1 if any requirement of that capability is uncovered | The step's `if ! …` fires the warning; the job **still passes** because the script is wrapped in `if !` and never exits non-zero (`specs.yml:128-130`) |

That last row is the trap worth writing down: **even in blocking mode, this
workflow does not fail the build.** The `if ! python3 …` construct converts a
non-zero exit into a `::warning::`. Blocking only becomes a hard gate if the
workflow is changed to `set -e` the command. So promotion is a two-part change:
`gate-config.json` plus the workflow. Say both, or "blocking" is a label with
no consequence.

### 4.5 The inert gate-config file

`spec_traceability.py:41-45`:

```python
def load_config(root: Path) -> dict:
    cfg_path = root / "openspec" / "gate-config.json"
    if not cfg_path.exists():
        return {"default_mode": "advisory", "specs": {}}
```

`<root>/openspec/gate-config.json` does not exist here, so the function always
returns the advisory default. The file that **does** exist,
`.guardrails/openspec/gate-config.json`, is never opened by this tool. The
onboarding doc's layout makes that work by symlinking `openspec` →
`.guardrails/openspec`; this repo cannot do that because `openspec/` is a real
directory that the CLI and 39 packages live in.

> **Update on this branch:** `openspec/gate-config.json` now exists with
> `{"default_mode":"advisory","specs":{}}`, so the tool reads it and still
> returns advisory. The paragraph above describes the tree before that file was
> added.

Two honest options, pick one and record it:

1. **Put the config where the tool reads it** — `openspec/gate-config.json`.
   Simple, works today, but it is a gate config living inside the spec tree
   rather than the overlay.
2. **Keep the overlay file and add `openspec/gate-config.json` as a symlink**
   to `../.guardrails/openspec/gate-config.json`. Preserves overlay-only
   editing; verify the openspec CLI ignores the file (it does today — strict
   validation passed with the overlay directory present and unread).

Recommendation: option 1 for Phase 2, with a one-line comment in the file
pointing at the overlay copy, and delete the overlay copy so two files cannot
disagree. Until Phase 2, leave both alone: `{"specs": {}}` is truthful.

### 4.6 The ratchet

The ratchet is a floor on **covered** count, not on total
(`spec_traceability.py:229-252`). It has one sharp edge: if
`.guardrails/traceability-ratchet.json` is missing, `--ratchet` **creates it**
at the current count and exits 0. Running it before markers exist writes
`{"min_covered": 0}`, which can never regress and therefore proves nothing.

Correct sequence:

1. Phase 1: markers exist; `--ratchet` once, committing the generated
   `{"min_covered": N}` in the same push.
2. Growth: `--update-ratchet` when the summary says coverage grew.
3. Never lower the floor. A deletion below it is the signal the ratchet exists
   to give (`RATCHET REGRESSION — … Markers were removed or specs outgrew the
   implementation`).

Until then, keep `--report` as the CI mode. That is what `specs.yml:126`
already does.

### 4.7 Dispositions, verified

The disposition ledger is the designed answer for a requirement whose
enforcement is pending or impossible. Measured in the throwaway copy with six
`NOT_RUN` rows carrying an owner and a reason:

```
spec-traceability: 6 dispositioned, 0 unhandled
gate-report: spec-traceability OK — 465 checked
exit 0
```

and with one row flipped to `WIRED` while no marker exists:

```
spec-traceability: drv-sel-01: WIRED but no source marker covers it
gate-report: spec-traceability FAIL
exit 1
```

So the ledger cannot be used to launder a claim: `WIRED`/`DIFFERS` require a
marker, `ABSENT`/`NOT_RUN` forbid one. Use `NOT_RUN` for the hardware rows and
`ABSENT` for a requirement whose code does not exist at all. Do not use
`WIRED` for a doc.

---

## 5. Guardrails overlay

### 5.1 The four rules

`.guardrails/prevention-rules/pattern-rules.json` (new file; the directory
exists and is empty):

```json
{
  "rules": [
    {
      "rule_id": "PREVENT-DRV-001",
      "name": "CPU fallback on explicit CUDA request",
      "enabled": true,
      "pattern": "unwrap_or[_a-z]*\\([^)\\n]*\\bCpu\\b|or_else\\([^)\\n]*\\bCpu\\b|Err\\([^)]*\\)\\s*=>\\s*[^\\n]*\\bCpu\\b|is_err\\(\\)[^\\n]*\\bCpu\\b",
      "forbidden_context": null,
      "message": "Explicit CUDA failure is being converted into a CPU run",
      "severity": "critical",
      "file_glob": ["*.rs"],
      "suggestion": "Propagate the backend error; a CUDA request must fail closed."
    },
    {
      "rule_id": "PREVENT-DRV-002",
      "name": "Unqualified support or verification claim",
      "enabled": true,
      "pattern": "(?i)\\b(fully supported|hardware[- ]verified|driver[- ]verified|verified support|production[- ]ready on)\\b",
      "forbidden_context": "(NOT_RUN|pending|not yet|unverified|evidence|parity|scenario)",
      "message": "Unqualified support/verification claim",
      "severity": "warning",
      "file_glob": ["*.rs", "*.py"],
      "scan_comments": true,
      "suggestion": "State the exact tested cell, or mark it BEHAVIOR-PENDING/NOT_RUN with an owner."
    },
    {
      "rule_id": "PREVENT-DRV-003",
      "name": "Driver install or load in project files",
      "enabled": true,
      "pattern": "(?i)(nvidia-installer|dkms\\s+(install|add)|modprobe\\s+(nvidia|nvdriver)|insmod\\s+\\S+\\.ko|rmmod\\s+nvidia|apt(-get)?\\s+install\\s+\\S*nvidia|pacman\\s+-S\\S*\\s+\\S*nvidia)", <!-- guardrails-allow PREVENT-DRV-003: research prose naming the forbidden commands in a never-do-this / evidence context -->
      "forbidden_context": null,
      "message": "Driver install/load step in a tracked project file",
      "severity": "error",
      "file_glob": ["*"],
      "suggestion": "CI must never install or load a driver; require a pre-provisioned host."
    },
    {
      "rule_id": "PREVENT-DRV-004",
      "name": "Private key material committed",
      "enabled": true,
      "pattern": "-----BEGIN [A-Z ]*PRIVATE KEY-----|(?i)\\bAKIA[0-9A-Z]{16}\\b",
      "forbidden_context": null,
      "message": "Key material in a source file",
      "severity": "critical",
      "file_glob": ["*"],
      "scan_comments": true,
      "suggestion": "Remove and rotate; secrets belong in the runner's secret store."
    }
  ]
}
```

All four IDs match `^PREVENT(-[A-Z]+)?-\d+$` (the `AGENTS.md` requirement) and
collide with none of the 38 bundled IDs (`PREVENT-001…032`, `PREVENT-Z-001…005`,
`PREVENT-SUB-001`).

### 5.2 Each rule, tested both ways

Regex tests were run directly against positive and negative samples:

| Rule | Matches (positive) | Does not match (negative) |
| --- | --- | --- |
| DRV-001 | `Cuda::new(0).unwrap_or_else(\|_\| Cpu)`, `Cuda::new(0).or_else(\|_\| Ok(Cpu))?`, `match … { Err(e) => run(Cpu) }`, `if …is_err() { return run(Cpu) }` | `let gpu = Cuda::new(device)?;`, `Cuda::new(ordinal).map_err(cuda_error("initialization"))?`, the existing "no CPU fallback was used" error string |
| DRV-002 | "the driver is fully supported", "hardware-verified on V100" | "CUDA parity PASS", "not yet verified", "BEHAVIOR-PENDING", and "hardware-verified; evidence below" (suppressed by `forbidden_context`) |
| DRV-003 | `nvidia-installer --silent`, `modprobe nvidia`, `modprobe nvidia_uvm`, `insmod nvidia_rs.ko`, `apt-get install nvidia-driver-580` | `nvidia-smi`, `echo nvidia` | <!-- guardrails-allow PREVENT-DRV-003: research prose naming the forbidden commands in a never-do-this / evidence context -->
| DRV-004 | a PEM `BEGIN … PRIVATE KEY` block, an `AKIA…` access key id | ordinary hex digests, `SHA-256` pins (no `-----BEGIN`, no `AKIA`) |

Full-tree run with only these four rules active
(`GUARDRAILS_RULES=/tmp/…/drv.json node .devgate/scripts/guardrails-scan.mjs`):

```
GUARDRAILS: pattern scan clean.
gate-report: pattern-scan OK — 464 checked
```

Zero findings on today's tree, so landing the file changes no gate result.

### 5.3 What the rules cannot do, measured

The scanner walks only `SOURCE_EXTENSIONS`
(`guardrails-scan.mjs:77`): `.ts .js .py .rs .go .gd .java .kt .rb .php .jsx
.tsx .svelte .zig .mjs .cjs .html`. `.sh`, `.yml` and `.md` are **not** walked.
Two probes proved it:

- a rule with `pattern: "set -euo pipefail"` and `file_glob: ["*"]` → **0
  hits**, although ~40 shell scripts contain that line;
- a rule with `pattern: "runs-on"` → **0 hits**, although five workflows
  contain it;
- the same probe with `pattern: "fn main"` → **1 hit**, confirming the scanner
  was running and `.rs` is walked.

Consequences, stated rather than papered over:

1. **DRV-003 cannot fire on the files it targets.** The rule documents intent
   and guards a future `.rs`/`.py` that shells out; the real enforcement is
   `tests/driver_lane_policy.rs`.
2. **DRV-002 cannot see documentation.** `.md` is not scanned, and
   `scan_comments` only affects comment-only lines inside walked files. The
   rule catches an unqualified claim in a Rust diagnostic string; the control
   for prose is the docs review in Sec.12.
3. **A rule that cannot fire is not a gate.** The live example is already in
   the tree: `PREVENT-SUB-001` exists, has `file_glob: [".gitmodules"]`,
   `severity: critical`, and a pattern matching this repo's own `.gitmodules`.
   The scan is clean because `.gitmodules` is not a walked source file. Check a
   rule's coverage before trusting it.

### 5.4 The integration test that is the enforcement

`tests/driver_lane_policy.rs` (new, ≤600 lines by the test limit) should:

- read every file under `.github/workflows/` and `scripts/`;
- assert none matches the DRV-003 alternation (reuse the same regex string; a
  small shared constant file keeps the rule and the test from drifting);
- assert `.guardrails/prevention-rules/pattern-rules.json` still contains
  `PREVENT-DRV-003` (a rule deleted is a control lost);
- assert no tracked file under `docs/` claims "fully supported" without a
  nearby NOT_RUN/pending label — a narrow, explicit allowlist rather than a
  broad claim detector;
- print the file count it evaluated and fail when it is zero (the
  `gate-vacuous-01` rule: zero inputs is not a pass).

Tests are excluded from blocking pattern rules (`isTestFile`,
`guardrails-scan.mjs:140-165`), so the test may contain the forbidden strings
as fixtures. That is exactly why it is the right place for them.

### 5.5 Suppression

`// guardrails-allow PREVENT-DRV-001: <reason>` on the offending line is the
only sanctioned suppression, and the reason is required (`AGENTS.md` "Inline
Rule Suppression"). A whole-file suppression goes in the file-scope header.
Neither may be added by the writer of the violating line without the auditor
seeing it in the diff.

---

## 6. Scope and file-size dispositions

`.md` is not size-gated: `SOURCE_EXTENSIONS` in `regression_sizes.py:63-65`
lists 23 extensions and Markdown is not one of them. The research series
(`00-…` through `05-…`) can be as long as it needs to be, and a
`size_overrides` entry for a `.md` file would be dead config.

The rules that do apply:

| Path | Limit | Applies here? |
| --- | --- | --- |
| `src/**/*.rs` | 300 soft / 500 hard | Only when Phase-1 code lands |
| `tests/*.rs` | 600 hard | `tests/driver_lane_policy.rs` |
| `scripts/*.sh` | 300 soft / 500 hard (`.sh` is in the size list) | Any new check script |
| `docs/**/*.md` | none | The six research documents |
| `openspec/**/*.md` | none | Proposal, design, tasks, deltas |

When a new file legitimately exceeds a limit:

- **Split**, if the file has two responsibilities (operator vs tests is the
  repo's established split — see the `size_overrides` reasons in
  `scope.json:17,22,26,30,34`).
- **`size_overrides`**, only for pre-existing debt that this change did not
  create, with a `reason` that names the follow-up. That is what every current
  entry is: "Pre-existing … the next review splits … rather than waiving the
  limit silently." A new file authored over the limit gets no override; it gets
  a split.

`skip_dirs` needs no change. `docs/research/` is not a source root, and the
walker only descends project source directories; `.devgate` is already skipped
(`scope.json:5`), which is why the framework's own 200 KB failure registry and
its 39 spec files do not appear in the scan.

If a future lane script writes a report or captures output, name the output
directory in `skip_dirs` before the first run — an artifact directory scanned
as source is the "hundreds of violations against code you did not write"
failure in `SUBMODULE_WIRING.md`.

---

## 7. Failure-registry policy

`.guardrails/failure-registry.jsonl` is 0 bytes (verified). Nothing in this
research drop qualifies, and adding a row anyway would be a false record: the
registry's contract is that a row describes a bug that was **fixed**, in
**this** repo, with a regression pattern that catches its return
(`OPEN-SPEC-WORK-PROCEDURE.md` Sec.8; `AGENTS.md` "When You Fix a Bug").

What would qualify later:

| Event | Qualifies? | Why |
| --- | --- | --- |
| A CUDA request ran on CPU because a fallback was added and shipped | Yes | Real defect, fixable, with a signature (`unwrap_or_else(\|_\| Cpu)`) |
| A lane job installed a driver because a step was copied from a host guide | Yes | Real defect; pattern `nvidia-installer\|modprobe nvidia` | <!-- guardrails-allow PREVENT-DRV-003: research prose naming the forbidden commands in a never-do-this / evidence context -->
| A docs claim said "supported" for an untested cell and was corrected | No | Prose, no runtime signature; the fix is a docs edit, and a `regression_pattern` over docs requires an explicit `file_glob` opt-in (`regression_check.py:44-46`) |
| A probe printed a fabricated driver version | Yes | Real defect with a signature (a default value in the probe) |
| This research finds that no device is available | No | A NOT_RUN, not a bug. It belongs in the evidence record with an owner. |

When one does qualify:

```sh
python3 .devgate/scripts/log_failure.py \
  --error-message "CUDA request silently ran on the CPU backend" \
  --category runtime --severity high \
  --root-cause "device construction error mapped to a CPU fallback in the backend selector" \
  --affected-files src/cuda.rs \
  --regression-pattern 'unwrap_or_else\(\|_\| Cpu\)' \
  --file-glob '*.rs' \
  --prevention-rule "PREVENT-DRV-001"
```

Rules: append only, never edit an existing row, and scope `--file-glob` so the
pattern does not fire on docs that quote it. A malformed row is completed with
a new row, not rewritten. The overlay file is the destination — not
`.devgate/.guardrails/failure-registry.jsonl`, which is the framework's own
200 KB registry and is upstream-owned (`base-write-01`).

---

## 8. Evidence honesty

### 8.1 Classification

`OPEN-SPEC-WORK-PROCEDURE.md` Sec.4 requires every implementation claim to carry
one of three classes. Applied to this change:

| Artifact | Class | What that permits |
| --- | --- | --- |
| `docs/research/alternate-driver-support/05-spec-guardrails-aiggp.md` (this file) and its four siblings | **DOC-DELIVERABLE** | The document is the product. It may be labelled complete as a document. It may not be cited as evidence of behavior. |
| `openspec/changes/alternate-driver-support/` (proposal/design/tasks/deltas) | **DOC-DELIVERABLE** (the contract) | The requirement text is the deliverable. It is not implementation evidence. |
| `.guardrails/prevention-rules/pattern-rules.json` | **RECORD-DELIVERABLE** | The rules are the product; the record of them is the file. Its honest label includes "0 findings on the tree at 464 files checked", which was measured. |
| `tests/driver_lane_policy.rs` | **WIRED** until it runs in CI | The test exists and asserts something; until `check-local.sh` runs it green at a recorded commit, it is asserted, not demonstrated. |
| Driver selection behavior on a real device | **BEHAVIOR-PENDING → NOT_RUN** | Nothing backs it. No record may label it EXERCISED. |
| nvdriver lane first execution | **NOT_RUN** | The lane does not exist yet; its precondition is a host that has a driver. |

### 8.2 Why hardware parity must stay NOT_RUN

A record stands in for behavior here. That is the exact definition of
BEHAVIOR-PENDING, which the framework calls "the red": either write the code
and its test, or demote the cell to NOT_RUN/ABSENT with the reason. This drop
does neither the code nor the test, so the only honest state is NOT_RUN.

Three reinforcing facts:

1. The engine's own README says device execution is unverified: "Driver JIT,
   GPU launch, numerical parity and performance are **not yet verified**"
   (`README.md:45`).
2. The parity inventory lists `DEV-01` as "**Hardware open**: fixture CUDA
   kernels built offline … real launch still unverified"
   (`docs/parity/strata-v0.2.38.md`, DEV-01 row).
3. This session ran no device command. The only commands executed were
   read-only: validation, greps, the three Python gates, and the scanner.

The NOT_RUN row therefore needs an owner and a blocker, in the `NOT-RUN.md`
shape:

```
nvdriver-lane-hardware-parity	NOT_RUN	-	no host with the pinned driver has run the lane [owner:@<name>] [expires:2027-03-31]
```

The monitor that enforces that shape (`not_run_monitor.py`) is not wired into
any workflow here, so this row is a record, not a gate. Say that; do not imply
enforcement that does not run.

### 8.3 What an acceptance claim may say

`OPEN-SPEC-WORK-PROCEDURE.md` Sec.5 is unambiguous: the claim verifies the
**bindings** (the artifact exists, the digest matches, the artifact names the
id), never the behavior, and it must not claim a gate run the seal did not
perform. For this change the claim is therefore:

> Verified that the listed artifacts exist at the recorded paths, that their
> contents are the ones reviewed, and that the specification deltas validate
> under `openspec validate --all --strict` (39 → 41 items, 0 failed). Did not
> verify device execution, driver parity, or support for any host; those are
> recorded NOT_RUN with an owner.

Never write "proven", "verified on hardware", "supported", or "the gate ran
green" unless the named command was executed and its exit code recorded.

### 8.4 The writer cannot certify

The acceptance claim is the audit role's (`seal-gap-acceptance.py` is absent
from this tree, so the claim lives in the audit report). The writer's own
report is a claim, not an acceptance. Sec.9 makes that operational.

---

## 9. The four gates, applied

`WRITE_AUDIT_REVIEW.md` defines the pipeline; `AGENTS.md` repeats it. Applied
to this change:

| Gate | Actor | What "done" means here |
| --- | --- | --- |
| 1. Write | Writer agent (this research pass) | Only `docs/research/alternate-driver-support/05-…md` (this drop) plus the package/overlay files in the follow-up wiring commit; self-run validation recorded |
| 2. Audit | A **different** agent, different session | Re-runs every command below, reads the artifacts, returns APPROVE / REQUEST-CHANGES / BLOCK |
| 3. Review | Lead | Reconciles writer claims against audit findings; re-runs the gates |
| 4. Commit | Lead only | Clean diff, conventional message, pushed |

### 9.1 Auditor checklist for this change

Correctness:

- [ ] Every requirement has ≥1 scenario with both bullets; paste the
      validation totals line.
- [ ] The delta header is `## ADDED Requirements` and the package id matches
      the directory name.
- [ ] Every factual claim about existing behaviour in `design.md` cites a real
      symbol or path; open each one and confirm.
- [ ] `pattern-rules.json` parses as JSON; each `rule_id` matches
      `^PREVENT(-[A-Z]+)?-\d+$`; no id collides with the 38 bundled ids.
- [ ] Each rule was tested against a positive **and** a negative sample, and
      the negative sample is a string that exists in the tree.
- [ ] The overlay rules produce zero findings on the current tree (run the
      scanner and quote the counts).
- [ ] The claim that `.sh`/`.yml` are not scanned is verified by a probe, not
      asserted (the probe is in this doc, Sec.5.3).

Consistency:

- [ ] No `.guardrails/openspec/gate-config.json` claim is made that the tool
      does not read (path check: `test -e openspec/gate-config.json`).
- [ ] No requirement is described as implemented in `tasks.md` while its
      scenario has no test.
- [ ] The research-doc series numbering and cross-links resolve.

Honesty:

- [ ] No "supported", "verified", "proven", or "parity" claim without a tested
      cell or a NOT_RUN label.
- [ ] The hardware row names an owner and a blocker.
- [ ] `NOT_RUN` appears where a check was not run, not a green.
- [ ] The acceptance claim speaks about bindings only.

Scope and size:

- [ ] `git status --short` shows only intended files.
- [ ] No edit inside `.devgate/` (`git status --short .devgate` empty).
- [ ] No new file over its size limit; no new `size_overrides` entry for a
      file this change authored.
- [ ] No secret, key, firmware blob or host address added.

### 9.2 What the auditor must re-run

```
openspec validate --all --strict                       # expect 41 passed, 0 failed
python3 .devgate/scripts/spec_traceability.py --root . --report   # expect exit 2, 0 IDs
python3 .devgate/scripts/spec_gap_scan.py --root .     # expect exit 2, unknown scope (advisory)
node .devgate/scripts/guardrails-scan.mjs              # expect clean, 464+ checked, 0 DRV findings
python3 .devgate/scripts/regression_check.py --all --pre-commit
bash .devgate/scripts/silent-success-scan.sh
cargo test --locked --test driver_lane_policy          # Phase-1 only
```

Record each exit code verbatim. A check that could not run is `NOT_RUN` with
the blocker, never a pass. If the auditor cannot run a command, the row says so.

### 9.3 Verdict format

`APPROVE` / `REQUEST-CHANGES` / `BLOCK`, with findings as
`[severity] path:line — observation`, and a one-line fix for each actionable
finding. Three write→audit cycles maximum before escalating.

---

## 10. CI wiring

### 10.1 What already covers this change

| Workflow | Runs | Effect on the new package |
| --- | --- | --- |
| `specs.yml` | pinned `@fission-ai/openspec@1.14.3` (`:62`), `validate --all --strict` (`:79-100`), negative control (`:115-116`), traceability report (`:118-130`), gap scan (`:132-143`) | Strict validation discovers `openspec/changes/*/specs/**/*.md` automatically: 41 items, hard gate. Negative control unchanged. Traceability stays advisory/exit 2. |
| `guardrails-compliance.yml` | forbidden-file check is the only blocking job (`:73-131`); scope, commit format, AI attribution advisory (`:30-71`, `:133-235`) | No effect. The overlay rules are read by `guardrails-scan.mjs`, which this workflow does **not** run. |
| `drift-scan.yml` | nightly full tree: `guardrails-scan.mjs`, `regression_check.py --all --fail-if-empty`, `silent-success-scan.sh` (`:44-62`) | This is where the new `pattern-rules.json` takes effect, nightly. It also proves the rules are live: the merge line names the overlay file. |
| `secret-validation.yml` | pinned gitleaks 8.30.1 (`:87-88`), pushed-range scan (`:111-138`), `.env` job (`:146-167`) | No effect; the allowlist already covers the four SHA-256 pin paths. |
| `ci.yml` | `scripts/check-local.sh` + the native-index suite (`:47-51`) | Becomes the runner for `tests/driver_lane_policy.rs` in Phase 1, with no workflow edit, because `check-local.sh` runs `cargo test --locked`. |

### 10.2 No workflow change is needed — and that is a finding, not laziness

- Strict validation is name-discovered; the new change needs no registration.
- The scanners load the overlay by fixed path (`guardrails-scan.mjs:69-70`), so
  adding the rules file is sufficient.
- The integration test runs under the existing `cargo test --locked` line in
  `check-local.sh:6`.

The one thing CI does **not** do is enforce traceability, correctly, until
markers exist (Sec.4.4). If Phase 2 wants blocking, the diff is small but must be
deliberate:

```diff
       - name: Requirement-ID traceability (adoption report)
         run: |
-          set -o pipefail
-          out="$(python3 .devgate/scripts/spec_traceability.py --root . --report 2>&1)" || true
-          printf '%s\n' "$out" | tail -8
-          if ! python3 .devgate/scripts/spec_traceability.py --root . >/dev/null 2>&1; then
-            echo "::warning::requirement-ID traceability is not yet adopted (0 markers); …"
-          fi
+          python3 .devgate/scripts/spec_traceability.py --root . --ratchet --report
```

Ship that in the same push as the markers and the ratchet file, never before.

### 10.3 Negative control and non-vacuity

`specs-validate-negative-control.sh` stages a known-malformed spec and requires
the validator to reject **and name the defect** (`:1-26`). It is independent of
the tree's content, so adding a package cannot weaken it. Leave it exactly as
is; it is the only proof that the strict gate can fail.

Non-vacuity on our side is the scanner's own counter: 464 files checked today
(`gate-report: pattern-scan OK — 464 checked`). A future run that reports 0
files is a failure, not a clean tree
(`guardrails-scan.mjs` NOT_RUN branch; `gate-vacuous-01`).

The gap scan will keep exiting 2 ("unknown scope") until `scope.json` declares
`inventory_dirs`. That is an honest "I looked and found no anchors", and the
workflow treats it as information (`specs.yml:137-139`). Do not add a Rust
inventory root merely to make the advisory report speak; if you want a gap
inventory, that is its own decision with its own evidence.

---

## 11. AIGGP and submodule boundary

AIGGP (the Agentic Framework) is the tooling in `.devgate/`. The boundary rules
and what this change may touch:

| Rule | Source | This change |
| --- | --- | --- |
| Never edit inside `.devgate/` | `AGENTS.md` "Adding Custom Rules"; `SUBMODULE_WIRING.md` | Nothing under `.devgate/` changes. `git status --short .devgate` must stay empty. |
| Overlay wins on `rule_id` collision | `gate_overlay.py:67-87` | Four new IDs, no collision. A future retune of a bundled rule belongs here, not upstream. |
| No checksum regeneration unless framework files change | `AGENTS.md` "Before You Commit" | `CHECKSUMS.sha256` covers framework scripts. No framework file changes → no regeneration. Running `gen-checksums.py generate` here would rewrite an upstream inventory and is wrong. |
| `PREVENT-SUB-001` | bundled rule | Inert (file type not walked, Sec.5.3). The repo's tracked submodule is an inherited condition. Do not "fix" the `.gitmodules` in this change: all four workflows initialise the submodule (`specs.yml:71` and the others), so removing it breaks CI in the same push. Owner decision D-3. |
| Do not run `regenerate_openspec.py` here | `OPEN-SPEC-WORK-PROCEDURE.md` Sec.9b | It is DevGate's own ceremony (gap manifest, acceptance seal, proof ledger, checksums). None of those surfaces exist for this repo, so running it would either fail or create framework-shaped files that nothing reads. Do not run it. |
| Two overlay files are additive, not id-keyed | `NEW_REPO_ONBOARDING.md` | `failure-registry.jsonl` (append-only) and `silent-success-allowlist.json` (coverage set). We touch neither. |

The correct posture is overlay-only: rules, scope, secret dispositions, and
eventually gate config, all under `.guardrails/`. The framework stays a pulled
checkout (or, as here, a pinned submodule) and is never edited to make a local
gate pass.

---

## 12. Documentation updates and archive ceremony

### 12.1 Documents to update (in the wiring commit, not this drop)

| File | Change | Why |
| --- | --- | --- |
| `README.md:29-45` ("CUDA acceptance on NVIDIA hardware") | Add one sentence: selection is fail-closed and a probe failure is not a parity failure; link this change | The section already says "Explicit CUDA requests fail rather than silently switching to CPU" (`:38`) — the spec now makes that a contract with IDs |
| `docs/architecture.md` ("Backends", `:18`) | Add: an explicit CUDA request never falls back; the probe reports observed facts only | The architecture paragraph is where backend selection is described |
| `docs/ci.md:48-60` ("Gates") | Add a paragraph: the nvdriver lane is advisory, gated on a pinned driver, and never installs one; hardware parity is NOT_RUN | `docs/ci.md` is the lane document |
| `docs/parity/strata-v0.2.38.md` DEV-01 row | Append: driver-selection contract specified; alternate-driver lane pending; still hardware-open | Keeps the parity row's honest label current |
| `docs/claude-code.md:5` | No change needed — it already forbids installing packages on a hardware host | Confirms the no-install rule is not new policy |
| `openspec/changes/alternate-driver-support/tasks.md` | Implementation tasks unchecked until their gate exists | `OPEN-SPEC-WORK-PROCEDURE.md` Sec.3: a state change and its row are one diff |

### 12.2 What not to write

- No "supports driver X". The tested cell does not exist.
- No benchmark or throughput number. The SmolLM2 benchmark doc
  (`docs/qa/2026-12-24-smollm2-cpu-benchmark.md`) is the model for how a
  measurement record states its limits; copy its "Limits" discipline, not its
  numbers.
- No "verified on nvdriver". The lane has not run.

### 12.3 Archive ceremony, and why not now

The documented ceremony is: mark tasks complete → `openspec archive <change>` →
`openspec validate --all --strict` → re-run traceability → update CHANGELOG
(`AGENTS.md` "OpenSpec Conventions").

Measured state against that list:

- `openspec/changes/archive/` **does not exist**; no package has ever been
  archived here.
- `openspec/specs/` **does not exist**; archiving would create the first
  published capability specs.
- There is no `CHANGELOG.md` or `VERSION` at the repo root (the 164 KB
  `CHANGELOG.md` is inside `.devgate/`), so the ceremony's last step has no
  target.
- `spec_index.py` exists in `.devgate/scripts/` but `openspec/INDEX.md` does
  not, so the index step is unwired too.

Archiving now would publish twelve unimplemented requirements as the source of
truth and re-base path-pinned records (the secret allowlist binds exact paths
and a commit). Recommendation: keep the change **active** with `tasks.md` split
into research (checked) and implementation (unchecked). Archive only after the
first lane run, green or NOT_RUN-with-owner, and in that push:

1. re-base every path-pinned record (`.guardrails/secret-allowlist.json`
   entries name `scripts/…` paths and a commit; the gap records do not exist
   here, so the exposure is smaller than the framework's four historical
   lessons);
2. run strict validation after the move (archived packages are skipped by
   `find_spec_files`, `spec_discovery.py:86-90`, so coverage changes);
3. re-run traceability and record the new totals;
4. write the archive routing record in the sprint note.

---

## 13. Wiring checklist

| File | Exact action | Gate that proves it |
| --- | --- | --- |
| `openspec/changes/alternate-driver-support/proposal.md` | Create; one paragraph + non-claim | `openspec validate --all --strict` (41 items) |
| `openspec/changes/alternate-driver-support/design.md` | Create; contract + lane rationale + NOT_RUN owner | same |
| `openspec/changes/alternate-driver-support/tasks.md` | Create; research checked, implementation unchecked, each naming its gate | same; auditor reads it for false completion |
| `openspec/changes/alternate-driver-support/sprints/01-research-and-wiring.md` | Create; exit criterion as a command + expected output | same |
| `openspec/changes/alternate-driver-support/specs/cuda-driver-selection/spec.md` | Create; six requirements, heading-only | strict validation; each requirement has ≥1 scenario (validator enforces) |
| `openspec/changes/alternate-driver-support/specs/nvdriver-ci-lane/spec.md` | Create; six requirements, heading-only | same |
| `.guardrails/prevention-rules/pattern-rules.json` | Create; four rules | `guardrails-scan.mjs` → 0 DRV findings, 464 checked |
| `tests/driver_lane_policy.rs` | Create; workflow/script policy assertions | `cargo test --locked --test driver_lane_policy` |
| `tests/support/driver_policy.rs` (optional split) | Create only if the test exceeds 600 lines | `regression_check.py` size gate |
| `docs/research/alternate-driver-support/05-spec-guardrails-aiggp.md` | This file | none (prose) |
| `README.md`, `docs/architecture.md`, `docs/ci.md`, `docs/parity/…` | One sentence each | auditor's docs review |
| `.guardrails/spec-dispositions.json` | **Phase 1 only**; NOT_RUN rows + owner | `spec_traceability.py --require-dispositions` → 0 unhandled |
| `openspec/changes/…/specs/*/spec.md` | **Phase 1 only**; add `<!-- id: -->` lines | strict validation still passes; traceability 0/N advisory |
| `src/cuda.rs`, `src/main.rs` | **Phase 1 only**; `// spec: drv-*` at enforcement sites | traceability covered count rises |
| `.guardrails/traceability-ratchet.json` | **Phase 2 only**; generated by `--ratchet` | floor recorded, committed in the same push |
| `openspec/gate-config.json` | **Phase 2 only**; `{"specs":{"cuda-driver-selection":"blocking"}}` | traceability exits 1 while uncovered |
| `.github/workflows/specs.yml` | **Phase 2 only**; make the traceability step fail on non-zero | the job goes red when a marker is removed |
| `.github/workflows/*` | **No change** in Phases 0–1 | — |
| `.devgate/**` | **Never** | `git status --short .devgate` empty |

---

## 14. Risk register

| ID | Risk | Likelihood | Impact | Mitigation |
| --- | --- | --- | --- | --- |
| R-1 | A `# spec:` marker is added at job indentation and believed to bind; coverage is silently 0 | High (8 existing examples) | Medium — a false coverage belief | Marker at column 0 in the preamble only; verify with `collect_markers`, not `grep` |
| R-2 | `gate-config.json` is written to `.guardrails/openspec/` and never read | High (file already there) | Medium — promotion has no effect | Use `openspec/gate-config.json`; verify with `test -e` and a deliberate exit-1 run |
| R-3 | "Blocking" is set but the workflow swallows the exit code | High (`specs.yml:128`) | Medium — a blocking label with no teeth | Change both in Phase 2; prove with the uncovered run |
| R-4 | A guardrail rule is added but cannot fire (wrong extension) | High (DRV-003, and `PREVENT-SUB-001` live) | Medium — false assurance | Probe the scanner's file types; keep the integration test as the real enforcement |
| R-5 | A docs claim drifts into "supported" and the scanner cannot see `.md` | Medium | High — the exact overclaim this research exists to prevent | Docs review item; DRV-002 as a backstop for code strings only |
| R-6 | Requirements land in the spec and are later quoted as implemented | Medium | High — the platform reads spec text as fact | `tasks.md` unchecked; design.md non-claim; evidence classes Sec.8 |
| R-7 | The change is archived prematurely and publishes unimplemented specs | Medium | High | Keep active; archive only after a lane run; record owner decision |
| R-8 | Someone "fixes" `.gitmodules` and breaks all four workflows | Low | Critical | Owner decision D-3; do not touch in this change |
| R-9 | The ratchet is initialised at 0 before markers and proves nothing | Medium | Low | Enable only in Phase 2 |
| R-10 | A new lane script exceeds the 300-line soft limit and is waived | Low | Low | Split (operator vs check), not override |
| R-11 | A device is touched during wiring on a shared host | Low | Critical | Lane work is CI-only; `docs/claude-code.md:5` forbids installs on a hardware host |
| R-12 | A new SHA-256 pin is flagged by the secret scanner and the rule is disabled instead of dispositioned | Medium | High | Disposition by rule+path+reason, as the four existing entries do |

---

## 15. Owner decisions

Each needs a name, a date, and a recorded answer. Defaults are what happens if
nobody decides.

| ID | Decision | Default if undecided | Needed by |
| --- | --- | --- | --- |
| D-1 | Adopt requirement IDs for this capability in Phase 1, or leave the tree heading-only indefinitely? | Leave heading-only (Phase 0 only) | Before the first code lands |
| D-2 | Which path holds gate config: `openspec/gate-config.json` or a symlink to the overlay? | `openspec/gate-config.json` (the path the tool reads) | Phase 2 |
| D-3 | Keep the tracked `.devgate` submodule (works with all four workflows, contradicts `PREVENT-SUB-001` and `SUBMODULE_WIRING.md`) or migrate to a local ignored checkout? | Keep; out of scope for this change | Separate change |
| D-4 | Who owns the hardware NOT_RUN row, and when does it expire? | Nobody → the row is anonymous and the monitor (when wired) fails it | This drop |
| D-5 | Is the nvdriver lane ever promoted to blocking, and on what green run? | Advisory indefinitely | After the first green run |
| D-6 | Archive `alternate-driver-support` after the research, or keep it active until the lane exists? | Keep active | At the next research drop |
| D-7 | Does the repo want a gap inventory (`scope.json` `inventory_dirs`) so the advisory gap scan speaks? | No; the scan stays an honest "unknown scope" | Optional |

---

## 16. Falsifiable verification plan

Every check below states the command, the expected observation, and what a
failure means. Run them at the head you intend to push
(`AGENTS.md` "Gate Honesty": a green run on an earlier commit is stale).

1. **Strict validation is unchanged in count and green.**
   `openspec validate --all --strict` → `Totals: 41 passed, 0 failed (41 items)`,
   exit 0. A failure names the file and the missing scenario; fix the delta, do
   not relax the gate.

2. **The package is discovered by name.**
   `openspec validate alternate-driver-support --strict` → "is valid". A
   failure means the directory name and the delta header disagree.

3. **The validator can still refuse.** `bash
   .devgate/scripts/specs-validate-negative-control.sh` → exit 0 with the
   designed defect named. A pass without the name is a misconfigured control.

4. **Traceability is honest about having no universe.**
   `python3 .devgate/scripts/spec_traceability.py --root . --report` → exit 2
   and the "39 → 41 spec file(s) … 0 requirement IDs" message. In Phase 1 this
   becomes exit 0 with `0/12 covered`; in Phase 2, exit 1 naming uncovered IDs.

5. **The gate config path is the one the tool reads.**
   `test -e openspec/gate-config.json` → present in Phase 2.
   `python3 .devgate/scripts/spec_traceability.py --root . --report | grep -c
   'mode=blocking'` → 12 in Phase 2. Zero means the config is inert (R-2).

6. **The ratchet cannot regress silently (Phase 2).**
   Delete one `// spec: drv-sel-01` marker in a scratch clone,
   `python3 .devgate/scripts/spec_traceability.py --root . --ratchet` → exit 1
   with `RATCHET REGRESSION`. Restore the marker.

7. **Overlay rules load and evaluate.**
   `node .devgate/scripts/guardrails-scan.mjs` → a merge line naming
   `.guardrails/prevention-rules/pattern-rules.json`, then
   `pattern-scan OK — 464 checked`, zero `PREVENT-DRV` findings.

8. **Each rule fires on its defect and not on legitimate code.**
   Copy `src/cuda.rs` to a scratch clone, add
   `let backend = Cuda::new(0).unwrap_or_else(|_| Cpu);`, run the scanner →
   exactly one `PREVENT-DRV-001` critical at that line. Remove it → zero.

9. **The scanner cannot see shell or YAML.**
   `GUARDRAILS_RULES=/tmp/probe.json node .devgate/scripts/guardrails-scan.mjs`
   with `pattern: "set -euo pipefail"` → zero hits; with `pattern: "fn main"`
   → one hit. If the first ever reports a hit, re-read Sec.5.3 before trusting
   DRV-003 again.

10. **The integration test is the real enforcement.**
    Add `modprobe nvidia` to a scratch `scripts/check-local.sh`, <!-- guardrails-allow PREVENT-DRV-003: research prose naming the forbidden commands in a never-do-this / evidence context -->
    `cargo test --locked --test driver_lane_policy` → fails naming the file and
    line. Remove it → passes. A test that still passes is asserting nothing.

11. **Dispositions cannot launder a claim (Phase 1).**
    Set one row to `WIRED` with no marker,
    `spec_traceability.py --root . --require-dispositions` → exit 1 with
    "WIRED but no source marker covers it". Set it back to `NOT_RUN` → exit 0.

12. **No driver was installed, loaded or reset.**
    `git status --short` clean except intended files;
    `git status --short .devgate` empty; the session log shows no `modprobe`,
    `insmod`, `rmmod`, `nvidia-installer`, `dkms`, package manager or <!-- guardrails-allow PREVENT-DRV-003: research prose naming the forbidden commands in a never-do-this / evidence context -->
    `/sys/bus/pci/.../reset` command. This is a record check, not a device
    check.

13. **Nothing claims hardware.**
    `grep -rniE 'verified on (nvdriver|the driver)|supported driver|driver parity (pass|verified)' docs/ README.md`
    → no hit outside a NOT_RUN/pending sentence. Zero is the expected result
    today.

14. **The change is not archived and the tasks are not falsely complete.**
    `test -d openspec/changes/alternate-driver-support` → present;
    `grep -c '^- \[ \]' openspec/changes/alternate-driver-support/tasks.md`
    → equal to the number of unimplemented requirements.

If any check cannot be run, record `NOT_RUN` with the blocker and an owner.
A gate reported green without having run is worse than one that never ran,
because it removes the reason to look.

---

## Appendix A — evidence log for this pass

All commands were read-only with respect to the repository; the only write was
this document. The throwaway validation copy lives under `/tmp/opstest` and is
disposable.

| Command | Observed |
| --- | --- |
| `<home>/.npm-global/bin/openspec validate --all --strict` | `Totals: 39 passed, 0 failed (39 items)`, exit 0 |
| same, in `/tmp/opstest` with the drafted package | `Totals: 40 passed, 0 failed (40 items)` |
| same, `alternate-driver-support` with one scenario deleted | `✗ [ERROR] nvdriver-ci-lane/spec.md: ADDED "Lane runs only on a pre-provisioned host" must include at least one scenario` |
| same, with six `<!-- id: drv-sel-0N -->` markers added | `Change 'alternate-driver-support' is valid` |
| `grep -rn '<!-- id:' openspec/ \| wc -l` | `0` |
| `collect_markers(Path('<engine-checkout>'))` via `spec_discovery` | `set()` |
| `grep -rn 'spec: rustilio-harness-01' .github/workflows/ \| wc -l` | `8`, all indented four spaces |
| `python3 .devgate/scripts/spec_traceability.py --root . --report` | exit 2, "39 spec file(s) … 0 requirement IDs" |
| same with `--ratchet` | exit 2 (0 IDs; ratchet not reached) |
| same against `/tmp/opstest` with IDs and no markers | `0/6 covered`, advisory, exit 0 |
| same with six `NOT_RUN` dispositions and `--require-dispositions` | `6 dispositioned, 0 unhandled`, exit 0 |
| same with one `WIRED` row and `--require-dispositions` | exit 1, `drv-sel-01: WIRED but no source marker covers it` |
| `python3 .devgate/scripts/spec_gap_scan.py --root .` | exit 2, `unknown scope (no anchors found)` |
| `node .devgate/scripts/guardrails-scan.mjs` | `1341 warning(s)`, `pattern scan clean`, `464 checked` |
| same with the four DRV rules only | clean, 0 DRV findings |
| probe rule `set -euo pipefail`, glob `*` | 0 hits |
| probe rule `runs-on`, glob `*` | 0 hits |
| probe rule `fn main`, glob `*` | 1 hit |
| `git ls-files -s .devgate` | `160000 8750192e… 0 .devgate` (gitlink) |
| `.guardrails/failure-registry.jsonl` | 0 bytes |
| `.guardrails/prevention-rules/` | empty |
| `openspec/changes` | 39 packages, 39 `spec.md`, 0 `package.json`, 0 archive |
| `docs/CHANGELOG.md`, `VERSION`, `openspec/INDEX.md`, `openspec/specs/` | absent |

Regex behaviour (positive and negative samples) was checked with Python `re`
using the exact patterns in Sec.5.1; results are in Sec.5.2.
