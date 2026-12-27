# Driver-scope semantic audit — alternate-driver-support + nvrtc-generation-selection

Sanitized 2026-12-25 (D-REV-1): host identity and absolute paths removed; unredacted copy in the local infra-info drop.

**Pinned HEAD:** `188dfdea0f5a984d3d601fccac968eb017c4ef3e` (docs read via `git show HEAD:`). This is the historical review pin; later revisions are outside this audit.
**Scope:** k='driver' = driver + NVRTC docs outside `docs/research/` (21 paths). Research
texts are separate assignments and were not audited here.
**Method:** every listed markdown read completely; implementation sampled at
`src/main.rs`, `src/cuda.rs`, `src/driver.rs`, `src/driver/probe.rs`,
`src/nvrtc_compat/`, `tests/driver.rs`, `tests/driver_lane_policy.rs`,
`.github/workflows/cuda-nvdriver.yml`, `ops/ci/nvdriver-lane/Containerfile`,
`.guardrails/prevention-rules/pattern-rules.json`, `openspec/gate-config.json`.
Local docs only; no commands executed beyond read-only `git show`/`git grep`.

## Package verdicts (semantic, not box-counts)

- **alternate-driver-support** (`cuda-driver-selection`, `nvdriver-ci-lane`): PARTIALLY
  CONSISTENT — GAP/BLOCKED. Requirements↔design mostly aligned, but `drv-sel-04`
  overstates what the probe reports; `drv-lane-01`'s "record NOT_RUN" scenario is not
  what the workflow does; the lane preflight (`cuda-nvdriver.yml:55-58`, sprint 04:76-80,
  tasks 4.4, README:54-57) asserts mutually exclusive conditions, so Sprint 05's "first
  green run" is unachievable as written. `traceability.md` evidence states are stale
  against `docs/qa/` records at the same HEAD.
- **nvrtc-generation-selection**: IMPLEMENTED AND PROVEN BUT PLANNING UNRECONCILED —
  code (`src/nvrtc_compat/*`, `src/cuda_soname.rs`) and a device-proof QA doc exist,
  yet its `tasks.md` is entirely unchecked, it has no traceability/sprint/capability
  docs, and its spec markers are placed inconsistently.

## Ranked gaps (path:line — correction)

1. **[BLOCKER · contradiction] Lane preflight is unsatisfiable.** `test "$(cat
   /sys/module/nvidia/initstate)" = live` and `test "$(cat /sys/module/nvidia_uvm/initstate)"
   = live` require `nvidia`/`nvidia_uvm` live, while `! lsmod | grep -qE
   '^nvidia(_uvm|_modeset|_drm)?\b'` forbids exactly those names, and
   `lsmod | grep -q '^nvidia_rs'` requires a third module name. Ref
   `.github/workflows/cuda-nvdriver.yml:55-58`; `sprints/04-lane-provisioning.md:76-80`;
   `tasks.md:151`; `ops/ci/nvdriver-lane/README.md:54-57`. Correction: establish
   nvdriver's real `MODULE_NAME`/sysfs layout; if the module is `nvidia_rs`, read
   `/sys/module/nvidia_rs/initstate` and drop `nvidia*`; if it genuinely registers
   `nvidia`/`nvidia_uvm`, drop the catch-all `! grep` and distinguish stock by
   `srcversion`, not name. Until fixed, Sprint 04/05 cannot reach green.

2. **[HIGH · documentation drift] The "exact" pass-line literal never matches output.**
   Sprints demand grep for `CUDA parity PASS (atol=1e-5, rtol=1e-5)`, but
   `src/main.rs:89-90,176` prints `atol=0.00001, rtol=0.00001` (`ATOL=RTOL=1e-5f32`,
   Rust Display). Ref `sprints/02:47-48`, `sprints/03`, `sprints/05:22-23`,
   `README:58-60`, `design.md:38` ("frozen line"). Correction: quote the observed
   `0.00001` form (as `docs/qa/...cuda-device-parity:22` and `...nvrtc...:30` already
   do) or grep the stable prefix `^CUDA parity PASS ` like the workflow (`:95`) does.

3. **[HIGH · spec-vs-implementation] `drv-sel-04` is not met as written.**
   `specs/cuda-driver-selection/spec.md:43-56` requires reporting "driver version and
   CUDA runtime version". `Cuda::description` (`src/cuda.rs:116-118`) prints
   `driver=<kind> (<source>)` via `DriverInfo::summary()` (`src/driver.rs:100-103`) and
   `nvrtc=<maj>.<min>`; `detail()` (the NVRM banner that carries the version number) is
   never printed, and no CUDA runtime version is read anywhere (`git grep` for
   `cudaVersion|runtime version|driver version` = 0 hits). `traceability.md:25` marks
   it EXERCISED. Correction: either weaken the requirement to "driver kind/source +
   NVRTC generation", or emit `detail()`/version and a real CUDA runtime version.

4. **[HIGH · stale evidence] Traceability contradicts the QA records at the same HEAD.**
   `traceability.md:36-37` says "all recorded CUDA evidence is offline Ada (compute_89)
   compilation" and "No cell … hardware-verified"; `docs/qa/2026-12-24-cuda-device-parity.md`
   documents a real device run (rc=0, every delta 0, "closes the 'no device execution'
   gap") and `...nvrtc-generation-selection...` a second device run. `traceability.md`
   rows drv-sel-02/-05 say "no device run" while those docs exist. Correction:
   reconcile; distinguish "no Pascal/nvdriver cell" from "no Ada device execution", and
   cite the QA docs in the table.

5. **[MEDIUM · unreconciled change] nvrtc-generation-selection is implemented but not
   planned.** Code `src/nvrtc_compat/{mod,discovery}.rs`, `src/cuda_soname.rs`,
   markers in `src/cuda.rs:92`, and the device proof in
   `docs/qa/2026-12-24-nvrtc-generation-selection.md` (reports `nvrtc=12.4`)
   exist, yet `openspec/changes/nvrtc-generation-selection/tasks.md` is all `[ ]`,
   and there is no `traceability.md`, `sprint-plan.md`, `sprints/`, capability plan, or
   `spec-dispositions.json` row for `nvrtc-sel-*`; `gate-config.json` is empty
   (`specs:{}`). Correction: check tasks with evidence, add a traceability + capability
   plan, decide archive; also normalize marker placement — `nvrtc-generation-selection/spec.md`
   puts `<!-- id: ... -->` after the body text (lines 7,16,26,36) whereas ADS specs put
   it directly under the heading; verify the gate parser accepts both.

6. **[MEDIUM · contradiction] A shared CI host is both forbidden and recommended.** `sprints/04:17`
   "Never … [that host]"; `sprints/04:41` "use the podman host, e.g. [that host]". Correction: state
   the host is forbidden as a GPU target but permitted as an image-build host, or name a
   different podman host.

7. **[MEDIUM · historical drift] Multiple branch-base/evidence SHAs.** `sprint-plan.md:44`
   and `sprints/01:7,11` say `origin/main` `e56141429d717fccb29237f02e6ee4af7dcee616` / rebased `591ffd6d96e22e9445182222564050d1f3780385`;
   `docs/qa/...cuda-device-parity:4` cites `a669997e38c5da746ed969f322f409cfe17b9a5a` rebased onto main `1ca0548a42cb8e37f30d71d1c3a0c0219dda302a`; HEAD is
   `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5`. The QA evidence predates HEAD, so it does not validate the audited
   revision. Correction: record current HEAD and re-cite/re-run.

8. **[MEDIUM · inventory mismatch] "Development host" GPU referent conflicts.** `README:18-21`
   says the dev host has GP102 (`[pci-id-0]`) + GP104 (`[pci-id-1]`) and they are NOT
   valid CI targets; the only host with execution evidence (`docs/qa/*`) is the recorded
   the 16 GiB Ada product GPU `sm_89` host. Correction: name the actual host(s) and current card
   inventory; reconcile "no valid CI target" with Sprint 04's dedicated host.

9. **[LOW · spec/impl] `drv-lane-01` "record NOT_RUN" not implemented.** `nvdriver-ci-lane/spec.md:13-16`
   and `design.md:43-45` say a missing device yields a NOT_RUN record; the workflow
   (`:52-54`) hard-fails (`test -c` exit 1) and emits no NOT_RUN record. Correction:
   align the scenario with fail-closed behavior or add a NOT_RUN record step.

10. **[LOW · command validity] Host-specific/unportable commands in runbooks.**
    an absolute per-user `openspec` path (`sprints/01:44`, `tasks.md:50`) and
    `git -C <external-infra-checkout> apply --check` (`sprints/01:45`) only work on one
    box; `sprints/02:34` mixes `pacman -Q cuda` (Arch-family) with `dpkg -l`
    (Ubuntu-family). Correction: require `openspec` on PATH, pass the infra checkout as a
    variable, and note both package managers.

11. **[LOW · missing evidence] Asserted-but-transcriptless gates.** "OpenSpec 40/40"
    (`sprint-plan.md:13`, `sprints/01:44`, `tasks.md:80`) and "9/12 covered, 3
    dispositioned" (`traceability.md:11-12`, `tasks.md:105`, `sprints/01:60`) are stated
    as facts with no committed tool output; the DevGate gates are correctly marked
    NOT_RUN with a blocker. Correction: attach the transcripts or mark NOT_RUN likewise.

12. **[LOW · missing datum] No expected firmware digest.** `sprints/03:44-52` / `tasks.md:3.3`
    require SHA-256 verifying `gp10x.fw` (580.178.04) but never state the expected hash,
    so "verify its hash" has no reference. Correction: record the pinned digest.

13. **[LOW · contradiction] "not on code" is false.** `design.md:54-56` says Sprints 02–06
    are "blocked on hardware, infrastructure, or a recorded owner decision, not on
    code"; gap #1 is a defect in tracked code/config that blocks 04/05. Correction:
    acknowledge the preflight defect as a code blocker.

## Missing documents

- `nvrtc-generation-selection`: `sprint-plan.md`, `sprints/`, `traceability.md`,
  `openspec/sprints/capabilities/nvrtc-generation-selection.md`, and `nvrtc-sel-*`
  disposition rows.
- alternate-driver-support: committed gate transcripts (40/40, 9/12); optional D-7 gap
  inventory. No document folds `docs/qa/` results back into `traceability.md`.

## Coverage table (21/21 read in full)

| `path` | status | evidence / issue |
| --- | --- | --- |
| `docs/qa/2026-12-24-cuda-device-parity.md` | reviewed | real Ada device PASS; source `776354e` ≠ HEAD; pass-line uses correct 0.00001 form (gap #7) |
| `docs/qa/2026-12-24-nvrtc-generation-selection.md` | reviewed | proves nvrtc=12.4 cell; the change's tasks stay unchecked (gap #5) |
| `openspec/changes/alternate-driver-support/design.md` | reviewed | "frozen line" literal wrong (#2); "not on code" wrong (#13) |
| `openspec/changes/alternate-driver-support/proposal.md` | reviewed | scope/non-claims consistent; impact "probe only executed evidence" stale vs QA (#4) |
| `openspec/changes/alternate-driver-support/specs/cuda-driver-selection/spec.md` | reviewed | drv-sel-04 overstates version/runtime reporting (#3); others aligned |
| `openspec/changes/alternate-driver-support/specs/nvdriver-ci-lane/spec.md` | reviewed | drv-lane-01 NOT_RUN scenario ≠ hard-fail preflight (#9) |
| `openspec/changes/alternate-driver-support/sprint-plan.md` | reviewed | route/deps coherent; 40/40 unverified (#11); base SHA drift (#7) |
| `openspec/changes/alternate-driver-support/sprints/01-research-and-wiring.md` | reviewed | host-specific paths (#10); base SHA drift (#7); 40/40 unverified (#11) |
| `openspec/changes/alternate-driver-support/sprints/02-proprietary-baseline.md` | reviewed | exact-line literal wrong (#2); pin-12.8-vs-12.9 drift honestly recorded |
| `openspec/changes/alternate-driver-support/sprints/03-vfio-nvdriver-experiment.md` | reviewed | no expected firmware SHA (#12); deps on 02 sound |
| `openspec/changes/alternate-driver-support/sprints/04-lane-provisioning.md` | reviewed | unsatisfiable preflight (#1); shared-CI-host contradiction (#6) |
| `openspec/changes/alternate-driver-support/sprints/05-first-green-and-evidence.md` | reviewed | blocked by #1; literal pass-line wrong (#2); Sec.7.6 ref is research text |
| `openspec/changes/alternate-driver-support/sprints/06-promotion-and-archive.md` | reviewed | coherent; correctly defers specs.yml/.devgate to wiring branch |
| `openspec/changes/alternate-driver-support/tasks.md` | reviewed | 4.4 repeats #1; 3.3 lacks hash (#12); 40/40/9-12 unverified (#11) |
| `openspec/changes/alternate-driver-support/traceability.md` | reviewed | stale "offline Ada" claim (#4); drv-sel-04 coverage overstated (#3) |
| `openspec/changes/nvrtc-generation-selection/design.md` | reviewed | consistent with `nvrtc_compat` implementation |
| `openspec/changes/nvrtc-generation-selection/proposal.md` | reviewed | acceptance met per QA but no sprint/traceability exist (#5) |
| `openspec/changes/nvrtc-generation-selection/specs/nvrtc-generation-selection/spec.md` | reviewed | marker placement inconsistent with drv-* specs (#5) |
| `openspec/changes/nvrtc-generation-selection/tasks.md` | reviewed | all unchecked despite implemented+proven change (#5) |
| `openspec/sprints/capabilities/alternate-driver-support.md` | reviewed | "no hardware run" stale vs QA (#4); "6/6 marker-covered" = marker count, not proof (#3) |
| `ops/ci/nvdriver-lane/README.md` | reviewed | initstate/stock-module contradiction (#1); GP102/104 vs Ada host (#8); shared CI build host (#6) |

## Limitations

- Local docs only. Could not run `cargo`, `openspec validate`, or the DevGate gates
  (`spec_traceability.py` etc.); `.devgate/` and `.github/workflows/specs.yml` are
  absent on this main-based branch, so 40/40 and 9/12 are unverified here (documented
  NOT_RUN, not passes).
- The audit read committed revision `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5` via `git show`; uncommitted
  working-tree edits present at audit time were excluded, not assessed.
- External citations (nvdriver banner marker, GP106 "999 on master 2294243b", firmware
  hashes, `infra-info.patch` apply check) cannot be verified offline and were treated as
  claims, not facts.
- Sampled (not exhaustive) implementation: `src/cuda.rs`, `src/driver*.rs`,
  `src/main.rs`, `src/nvrtc_compat/`, two test files, workflow, Containerfile, rules.
