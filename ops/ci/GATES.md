# AIGGP gate suite — CI runner wiring contract

Reviewed 2026-12-25 (close-out rewrite). This is the document the infrastructure
operator consumes to run the AIGGP gate suite on the rustilio fleet runner. It
states how the suite is wired on CI, and the honest status of every gate as of
the 2026-12-25 lead close-out run against this checkout — locally run, and
wired-but-not-yet-enrolled on CI. It is a wiring contract, not gate proof.

## Current rebuild prerequisite

The dated commands and results below are historical. For a current run, use
[Before every rebuild](../../CONTRIBUTING.md#before-every-rebuild). The Rust
checks and the suite's `rust-warnings` profiles compile code. They require the
paired live source and stable compiler checks, even on a CPU-only test runner.
Use `bash scripts/check-local.sh` for the local sequence. For a standalone
suite run use `DEVGATE_ROOT=.devgate python3 -B scripts/rebuild.py -- bash scripts/run-aiggp-gates.sh`.
The offline release check alone never refreshes build inputs.

For local runs, expose a clean per-session source clone through
`NVDRIVER_SOURCE`. For CI, set the repository variable `RUSTILIO_UPSTREAM_URL`
to `https://github.com/nvdriver/nvdriver.git`; the workflow creates a separate
full clone under that job's temporary directory and passes it through
`--source`, without storing a private host path. The runner must be a distinct
repository-scoped CPU-fleet registration with no hosted fallback. Supply an
image built for the resolved stable release and compiler commits; if either live
check is unavailable, stop the rebuild, and if the image is stale, rebuild it
rather than upgrading a shared runner in place. Image construction is a separate
Podman-host operation followed by an operator-controlled image transfer; the
ordinary containerized fleet runners cannot build nested images. The workflow
copies the pinned framework into `.devgate/`; the historical `/opt/devgate`
layout limitation below concerns runs without that copy. The private topology
list belongs only to the scanning step. No device access, image build or runner
enrollment is authorized by this contract.

## What this document claims and does not claim

- It claims what the suite is, how it is invoked locally and on CI, and the result
  each gate produced in the 2026-12-25 full-suite lead close-out runs against this
  checkout (run 7 at the `v0.1.0-alpha.2` tagged commit is the latest: 24 OK /
  2 FAIL / 4 NOT_RUN at 695 checked; the table below
  records run 2: 23 OK / 4 FAIL / 3 NOT_RUN at 688, kept as history).
- It does **not** claim any gate is green on CI. Every gate's CI status below is
  `wired-unenrolled` until the fleet runner is enrolled and a run emits real
  `gate-report:` lines. Green is never assumed from configuration.
- A green run of `.github/workflows/gates.yml` is not proof on its own; the gate
  run's report lines are the evidence.

## The suite

The 31-gate suite is DATA at `$DEVGATE_ROOT/.guardrails/openspec-gate-suite.json`
(schema `aiggp-gate-suite/v1`). Every gate terminates with a report line:

```
gate-report: <name> <result> — <N> checked; <surfaces> (subject sha256:…, standard sha256:…)
```

A repository that cannot run a gate reports `NOT_RUN` with a named reason. It
never drops a gate silently. Exit status is 0 when every gate is OK or an honest
NOT_RUN, 1 when a gate FAILs, 2 on usage/config error.

The local runner is `scripts/run-aiggp-gates.sh`. Two runner contracts matter
operationally:

1. **cwd is the subject.** The gate-report subject commitment resolves from the
   process CWD, not `--repo`; the runner `cd`s to the repository root before any
   gate runs. A wrong cwd yields "evaluated zero inputs" or "the subject
   commitment is unavailable".
2. **`DEVGATE_ROOT` is canonicalized.** A relative `DEVGATE_ROOT` (the documented
   local form is `DEVGATE_ROOT=.devgate`) used to break every gate that runs with
   its cwd inside the framework checkout, because the script paths resolved as
   `.devgate/.devgate/scripts/...` against that cwd. The runner now canonicalizes
   `DEVGATE_ROOT` with `cd … && pwd` exactly like `REPO`; the close-out run
   surfaced and fixed this defect (see the close-out record).

## How the suite runs on the fleet runner

| Element | Value |
| --- | --- |
| Runner labels | `self-hosted`, `Linux`, `X64`, ``RUSTILIO_GATE_RUNNER``, `fleet` (docs/research/alternate-driver-support/04-ci-runner-infra.md Sec. 1.1) |
| `runs-on` in the workflow | `[self-hosted, Linux, X64, `RUSTILIO_GATE_RUNNER`]` — the documented CPU gate label; `fleet` is left off because a repo-scoped runner only needs its own label |
| Workflow | `.github/workflows/gates.yml` (push + workflow_dispatch; concurrency per ref, cancel-in-progress) |
| Framework checkout (image path) | `/opt/devgate` |
| `DEVGATE_ROOT` | `/opt/devgate` (set on the suite step) |
| Runner script | `scripts/run-aiggp-gates.sh` (invoked as `bash scripts/run-aiggp-gates.sh`) |
| Fleet image definition | `ops/ci/fleet-image/` |
| Rust toolchain used by the pre-suite steps | the fleet image's Rust requirements (fmt, test, clippy, release build) |
| Secrets / deploy / device work | none — this workflow carries no secrets, dispatches nothing device-related, and deploys nothing |

The workflow runs the Rust build/test gates the fleet image's toolchain serves,
then the full AIGGP suite:

1. `cargo fmt --all -- --check`
2. `cargo test --locked`
3. `cargo test --locked --all-features`
4. `cargo clippy --locked --all-targets --all-features -- -D warnings`
5. `cargo build --locked --release --all-features`
6. `DEVGATE_ROOT=/opt/devgate bash scripts/run-aiggp-gates.sh`

The image and workflow are written in parallel with this document; the local
invocation and the exact 31 gates are the same script the fleet invokes.

### Known layout limitation of `DEVGATE_ROOT=/opt/devgate`

`scripts/run-aiggp-gates.sh` derives the layout repo from `DEVGATE_ROOT/..`. When
`DEVGATE_ROOT` is not `REPO/.devgate` (the fleet image keeps the framework at
`/opt/devgate`, so `DEVGATE_ROOT/..` is `/opt`, not the checked-out repo), four
layout-rooted scanners cannot be aimed at the repo and report `NOT_RUN` with that
named reason instead of a wrong-tree green: `pattern-scan`, `semantic-scan`,
`regression`, `failure-registry`. This is honest, not a pass. The operator can
later bind the framework inside the checkout (`REPO/.devgate`) or pass
`AIGGP_REPO` at a framework checkout so those four evaluate a real tree; until
then their CI status below is `wired-unenrolled` and their first-enrollment
result will be NOT_RUN with that layout reason, not green.

`semantic-scan` additionally needs the TypeScript compiler API on the runner
(`npm install --no-save typescript@5`; the fleet image should pin it alongside
the other toolchain versions — tracked with the image pins).

## Gate status — 30 gates, 2026-12-25 close-out (run 2 column; runs 3-7 in the run record below)

Local column: the lead's full 30-gate suite close-out run 2 against this work
checkout — `23 OK / 4 FAIL / 3 NOT_RUN`, counts quoted as-is from the run's
summary. **Run 7 (at the `v0.1.0-alpha.2` tagged commit `c475c96`) is the
current state**: `24 OK / 2 FAIL / 4 NOT_RUN` at 695 checked — version-truth
and checksums OK at the tag, and proof-gate / completion-audit stay the two
tracked FAILs. The fourth NOT_RUN is `regression` at zero inputs: the gate is
scoped to changes since the last tag (`--all`), and at the tagged commit that
scope is empty by construction — the same honest disposition run 4 recorded at
the release #1 tag. Run 6 (the post-commit audit's independent re-run at the
ceremony commit `67ed423`: `25 OK / 2 FAIL / 3 NOT_RUN`) is the tick evidence
for the audit pass; run 5 (at the LI-04 fix `d751ba8`) caught the checksum
digest the fix staled. The run record below carries all of them. The 688-count rows below are run 2 history, not the final count. CI column: `wired-unenrolled` (step wired in `gates.yml`, runner not
yet enrolled, no report line exists) — never green without a run. Where a gate is
known to stay NOT_RUN or FAIL even after enrollment, the named reason is given.

| # | gate | local (2026-12-25 run 2) | CI (2026-12-25) | note |
| --- | --- | --- | --- | --- |
| 1 | pattern-scan | OK 688 | wired-unenrolled | with `/opt/devgate`, first-enrollment result is NOT_RUN (layout) |
| 2 | semantic-scan | OK 688 | wired-unenrolled | first-enrollment result is NOT_RUN (layout); needs typescript@5 on the runner |
| 3 | secret-scan | NOT_RUN — "gitleaks pinned release not installed" | wired-unenrolled | NOT_RUN until the gitleaks pinned release is in the image; do not skip the scan |
| 4 | silent-success | OK 3438 | wired-unenrolled | — |
| 5 | regression | OK 341 | wired-unenrolled | run 4 supersedes: NOT_RUN (evaluated zero inputs — inert multi-line patterns, PREVENT-DRV-004 invalid regex); first-enrollment result is also NOT_RUN (layout) |
| 6 | artifact-hygiene | OK 688 | wired-unenrolled | green once `gates.yml` existed (run 1 caught the empty-scan case) |
| 7 | baseline-ownership | OK 3438 | wired-unenrolled | — |
| 8 | boundary | OK 688 | wired-unenrolled | runs against `fleet-manager/manifest.json` (BSD-3-Clause per D-REV-7; product-tiers boundary declared empty) |
| 9 | charset | OK 688 | wired-unenrolled | allowlist present at `.guardrails/charset-allowlist.json` |
| 10 | corruption | OK 688 | wired-unenrolled | U+FFFD literals re-encoded as `\u{FFFD}` escapes (behavior-identical) before this run |
| 11 | encoding | OK 688 | wired-unenrolled | — |
| 12 | exec-bits | OK 688 | wired-unenrolled | 83 shebang'd files at 100755 (lead applied via chmod + `git update-index`); a staging pass had silently reverted the index modes — both sides now set and verified `check-exec-bits: OK — 83 shebang'd file(s), all 100755` |
| 13 | manifest-join | OK 688 | wired-unenrolled | joins declared at `.guardrails/manifest-joins.json` |
| 14 | version-truth | FAIL 688 — "VERSION is missing; doc-version-01 owns it and it must exist" | wired-unenrolled | unblocked by the 2026-12-25 release cut; run 4 OK (see named blocked row) |
| 15 | failure-registry | NOT_RUN rel-fixcommit-02 — bundled rows' `fix_commit` claims unverifiable in the shallow framework clone | wired-unenrolled | "the verdict on them is 'not checked', never 'clean'" |
| 16 | not-run-monitor | OK 3 — "3/3 NOT_RUN rows carry the required reason" | wired-unenrolled | runs last; reads the run's fresh fleet report |
| 17 | negative-controls | OK 3438 | wired-unenrolled | — |
| 18 | rules-check | OK 48 | wired-unenrolled | — |
| 19 | allowlist-health | OK 1 — "0 allowlist entries; net +0 (budget +25)" | wired-unenrolled | — |
| 20 | evidence-claim | OK 688 — "every mock/stub/deferred marker carries evidence" | wired-unenrolled | — |
| 21 | proof-gate | FAIL 688 — 33 proof failure(s): 32 unproven + `__gap-manifest__` unaccepted | wired-unenrolled | tracked debt, never a green (see Proof-gate disposition) |
| 22 | proof-negative-control | OK 3 — "canary, unproven refusal, hash-drift refusal" | wired-unenrolled | — |
| 23 | traceability | OK 688 (advisory) | wired-unenrolled | advisory only |
| 24 | spec-state | NOT_RUN — "no published specs found at HEAD — an empty scan is a failure, not a pass" | wired-unenrolled | specs live under `openspec/changes/*/specs/**` until a change is published |
| 25 | spec-index | OK 688 | wired-unenrolled | `openspec/INDEX.md` bootstrapped through the generator at close-out |
| 26 | gap-scan | OK 688 | wired-unenrolled | — |
| 27 | id-inventory | OK 3438 | wired-unenrolled | — |
| 28 | checksums | FAIL 688 at run 2; **OK after end-of-diff generation** — 77 digests, `gen-checksums VERIFY OK` | wired-unenrolled | generated over the git index (`gen-checksums.py generate --repo .`) after staging, then verified; the run-2 FAIL is kept here because it is what that run honestly reported |
| 29 | completion-audit | FAIL 46 — "46 requirement(s), 83 scenario(s) — 0 named test(s)" | wired-unenrolled | the closure rows landed in `6f0f06f`; the gate stays red on the 43 non-DONE rows plus framework-convention findings (see the completion-audit disposition) |
| 30 | openspec-validate | OK 53 | wired-unenrolled | runs via the openspec CLI (`openspec validate --all --strict`); the suite's `openspec-validate.sh` is not shipped |
| 31 | topology-hygiene | added 2026-12-26, after these runs | wired-unenrolled | needs an AIGGP checkout at `3990af58` or later (the image pin predates it); this workflow carries no secrets, so here it reports NOT_RUN (no deny-list) and the `topology-hygiene` workflow does the enforcing |

Counts above are the lead's, quoted as-is. The checksums row flipped from FAIL to
OK inside this change (end-of-diff generation, 77 digests verified), and the
exec-bits row is verified green at end-of-diff (83 files, index 100755); every
other non-green row stays non-green until its named blocker clears.

## Close-out run record (2026-12-25)

Seven full-suite runs, all against this work checkout:

- **Run 1 (defect discovery): 15 OK / 5 FAIL / 10 NOT_RUN.** The run surfaced
  three real wiring/tooling defects, none of them fabricated greens:
  1. a relative `DEVGATE_ROOT` broke the six framework-cwd gates
     (`silent-success`, `baseline-ownership`, `negative-controls`,
     `rules-check`, `proof-negative-control`, `id-inventory`) with a
     `.devgate/.devgate/scripts/...` double join — fixed by canonicalizing
     `DEVGATE_ROOT` in `scripts/run-aiggp-gates.sh`;
  2. `openspec/INDEX.md` did not exist (`spec_index.py --write` refuses to
     create a missing index) — bootstrapped through the generator's stdout and
     then rewritten clean with `--write`;
  3. `semantic-scan` could not load the TypeScript compiler API — installed
     `typescript@5` project-locally (the tool's named remedy).
- **Run 2 (the table column above): 23 OK / 4 FAIL / 3 NOT_RUN** at 688 checked.
  Every remaining non-green is a named, honest blocker: version-truth (no tag),
  proof-gate (32 unproven + unaccepted manifest), checksums (end-of-diff),
  completion-audit (0 named tests — task 5.9), secret-scan (gitleaks), 
  failure-registry (rel-fixcommit-02), spec-state (no published specs at HEAD).
- **Run 3 (the final close-out): 24 OK / 3 FAIL / 3 NOT_RUN** at 693 checked.
  Run after the D-REV-1 residual scrub (placeholder sweep over the review and
  research sets) and the infra-info.patch move (see the redaction note). The
  checksums FAIL from run 2 flipped to OK (77 digests, generated over the index
  and verified); exec-bits stayed OK (83 shebang'd files at 100755). The three
  FAILs are the honest tracked ones and unchanged: version-truth (blocked on the
  first tag), proof-gate (32 unproven + unaccepted gap manifest), completion-audit
  (0 named tests at unticked boxes). NOT_RUNs unchanged with their named reasons:
  secret-scan (gitleaks), failure-registry (rel-fixcommit-02), spec-state (no
  published specs). Subject count 693.
- **Run 4 (release cut, at the tagged commit `0feaba0`): 24 OK / 2 FAIL / 4
  NOT_RUN** at 695 checked (the subject grew by `VERSION` and `CHANGELOG.md`).
  version-truth flipped FAIL→OK — `VERSION 0.1.0 == newest tag v0.1.0, 1 tag(s)
  all documented in CHANGELOG.md` — when tags `v0.1.0-alpha.1` (cadence) and
  `v0.1.0` (strict semver, doc-version-01) were cut on the release commit.
  proof-gate stays FAIL (`openspec-proof: 14/46 requirements proven at the
  current head`; `HARD GATE FAILURE — 33 proof failure(s)`) and completion-audit
  stays FAIL (`46 requirement(s), 83 scenario(s) — 0 named test(s), 0
  evidence-only implementation(s), 0 NOT_RUN verification(s)`) — the two honest
  tracked FAILs. The NOT_RUN set is four, each with its named reason: secret-scan
  (gitleaks pinned release not installed), failure-registry (`NOT_RUN
  (rel-fixcommit-02)` — the bundled rows' `fix_commit` claims cannot be verified
  from this checkout; "the verdict on them is 'not checked', never 'checked and
  clean'"), spec-state (no published specs found at HEAD), and regression — new
  in this run — `regression evaluated zero inputs — an empty scan is a failure,
  never a green pass`, with an invalid-regex warning on rule PREVENT-DRV-004
  ("global flags not at the start of the expression at position 35") and seven
  inert multi-line `regression_pattern` warnings (FAIL-2026091907,
  FAIL-2026091910, FAIL-ce1e1ff1, FAIL-307bc0ae, FAIL-7b7e34c7, FAIL-7e860baf,
  FAIL-5fd37bfd — "the behavioral test is the guard"). The run-2 `OK 341`
  regression result is superseded by this zero-input disposition, not retracted
  as fabricated: the tree state between the runs differs, and the honest reading
  of this run is NOT_RUN. not-run-monitor confirms `4/4 NOT_RUN rows carry the
  required reason`.
- **Run 5 (at the LI-04 fix `d751ba8`): 24 OK / 3 FAIL / 3 NOT_RUN** at 695
  checked. `regression` flipped the run-4 zero-input NOT_RUN to `OK — 8
  checked` (its named `PREVENT-DRV-004` invalid-regex warning and
  size-override WARNING rows remain in the report). `checksums` flipped
  OK→`FAIL — 1 DIGEST MISMATCH`: the LI-04 fix staled
  `scripts/check-release.py`'s digest, so the 5.11 same-diff ceremony was owed
  in that commit and landed one commit late (`67ed423` — the deviation is
  recorded there; history is never rewritten). proof-gate and completion-audit
  stay FAIL; NOT_RUN set = secret-scan, failure-registry, spec-state.
- **Run 6 (the post-commit audit's independent re-run, at the ceremony commit
  `67ed423`): 25 OK / 2 FAIL / 3 NOT_RUN** at 695 checked. `checksums` OK after
  the ceremony (77 digests VERIFY OK). The two FAILs are the honest tracked
  ones: proof-gate (`openspec-proof: 14/46 requirements proven at the current
  head`; `HARD GATE FAILURE — 33 proof failure(s)`) and completion-audit
  (`46 TEST-MISSING`). NOT_RUN set, each with its named reason: secret-scan
  (gitleaks pinned release not installed), failure-registry
  (`NOT_RUN (rel-fixcommit-02)`), spec-state (no published specs at HEAD);
  not-run-monitor confirms `3/3 NOT_RUN rows carry the required reason`. This
  re-run is the tick evidence for tasks 2.3-2.7, 5.1 and 5.7 of
  `evidence-governance-addenda`; the audit's one refutation (stale
  candidate-mode claims in `alpha-release-discipline`) is remediated in the
  tick commit. Companion checks measured in the same audit: `python3 -B
  tests/test_release.py` 33 tests OK, `tests/test_prevention.py` PASS,
  `openspec validate --all --strict` 53/53, version-truth OK, deny sweep clean
  over 665 tracked files.
- **Run 7 (post-release, at the `v0.1.0-alpha.2` tagged commit `c475c96`): 24
  OK / 2 FAIL / 4 NOT_RUN** at 695 checked. version-truth OK at the tag
  (prerelease tags are development labels; the bare-semver comparison still
  holds `VERSION 0.1.0 == newest bare tag v0.1.0`) and checksums OK (77
  digests). proof-gate and completion-audit stay the two tracked FAILs. The
  NOT_RUN set is four, each with its named reason: secret-scan (gitleaks),
  `regression` (`evaluated zero inputs — an empty scan is a failure, never a
  green pass`; the gate is scoped to changes since the last tag, and at the
  tagged commit that scope is empty — the same disposition run 4 recorded at
  the release #1 tag; its `PREVENT-DRV-004` invalid-regex warning and inert
  pattern warnings are unchanged), failure-registry (`rel-fixcommit-02`),
  spec-state (no published specs); not-run-monitor confirms `4/4 NOT_RUN rows
  carry the required reason`.
- **Release gate record (window #1).** Candidate:
  `python3 -B scripts/check-release.py --candidate v0.1.0-alpha.1` → `PASS
  count=9 limit=5 remaining=0 latest=none head=0feaba0… next=v0.1.0-alpha.1
  candidate=v0.1.0-alpha.1` with `WARNING: cadence overrun: count=9 after the
  fixed base reached limit=5; recover with v0.1.0-alpha.1 now, without rewriting
  history` — the window honestly held 9 substantive first-parent changes against
  a limit of 5. Postcheck at the tag: `PASS count=0 limit=5 remaining=5
  latest=v0.1.0-alpha.1 head=0feaba0… next=v0.1.0-alpha.2` with `WARNING: release
  v0.1.0-alpha.1 recovered an overrun: window count=9 reached limit=5`.
  LI-04 supersedes the candidate over-limit warn-then-pass quoted above as history
  only: the current gate refuses such a candidate rather than warning, per
  `openspec/changes/alpha-release-discipline/specs/alpha-releases/spec.md`, and
  that refusal is measured by `python3 -B tests/test_release.py`.
  Prevention marker: `PASS prevention gate: rows=1 named_tests=1`. Both tags are
  cut on the release commit `0feaba0753ccb52d0b001f899c73848c39e49f7a` and
  pushed to the private repository. Tags are never moved or rewritten; a GitHub
  Release *object* is a separate authorization and was not created.
- **Release gate record (window #2).** Pre-tag state: `PASS count=4 limit=5
  remaining=1 latest=v0.1.0-alpha.1 head=6b5c280… next=v0.1.0-alpha.2`. The
  window held 4 substantive first-parent changes (post-release record,
  LI-04 fix, 5.11 ceremony, post-commit audit tick pass) against limit=5. The
  release-note commit is well-formed and free: candidate
  `--candidate v0.1.0-alpha.2` → `PASS count=4 limit=5 remaining=1
  latest=v0.1.0-alpha.1 head=c475c96… next=v0.1.0-alpha.2
  candidate=v0.1.0-alpha.2` with `total=13 excluded=1` and the read-only
  preview note. Postcheck at the tag: `PASS count=0 limit=5 remaining=5
  latest=v0.1.0-alpha.2 head=c475c96… next=v0.1.0-alpha.3` — window #3 open
  with a full budget. Tag `v0.1.0-alpha.2` is cut on the release-note commit
  `c475c962b8b75b4b1493bd20eb83f7ffe75a9f63` and pushed; no GitHub Release
  object was created.
- **Release gate record (window #3).** The window held 5 counted first-parent
  changes against limit=5 (`e802a3b`, `31286d6`, `d8b8845`, `0c54cad`,
  `7eeb14d`), so it closed at the cadence limit. Postcheck at the tag: `PASS
  count=0 limit=5 remaining=5 latest=v0.1.0-alpha.3 head=0d1ba972… next=v0.1.0-alpha.4`
  with `WARNING: release v0.1.0-alpha.3 recovered an overrun: window count=5
  reached limit=5` and `total=18 excluded=2`. Tag `v0.1.0-alpha.3` is cut on the
  README-note commit `0d1ba972fcd91b1df58389f96608d55111b75aa4` and pushed; no
  GitHub Release object was created. No candidate-mode line is recorded for this
  window.

- **Release gate record (window #4).** The window held 6 counted first-parent
  changes against limit=5 (`9d786a3`, `22c34bc` in the GAP-DRV-07 exit wave, on
  top of the four window-#4 changes already counted), a two-commit overrun
  recovered at the gate rather than rewritten. Postcheck at the tag: `PASS
  count=0 limit=5 remaining=5 latest=v0.1.0-alpha.4 head=af8bc72c… next=v0.1.0-alpha.5`
  with `WARNING: release v0.1.0-alpha.4 recovered an overrun: window count=6
  reached limit=5` and `total=24 excluded=3`. Tag `v0.1.0-alpha.4` is cut on the
  README-note commit `af8bc72c5064e5867a8ef754a4e1a038bf64e815` and pushed; no
  GitHub Release object was created. No candidate-mode line is recorded for this
  window.
  Correction note on the alpha.4 README sentence: the seam tests are always-run
  by construction (`#[cfg(test)]`, no `#[ignore]`) but were not executed under
  builds-paused, so the note's "proving" describes their designed property; the
  exit's measured proof row is `NOT_RUN(builds paused)` in the package tasks.

- **Release gate record (window #5).** The window held 5 counted first-parent
  changes against limit=5: the window-#4 record commit `6506d15`, the GAP-DRV-07
  post-commit audit round `085079c`, and the GAP-DRV-09 wave `929a51b` (bounded
  interposer code and tests), `8b1d3d5` (the `cuda-loader-interposer-bound`
  package and registers) and `8327a7f` (post-audit corrections: the one-symbol
  test, GAP-DRV-03 location, the 27/59 proof disposition). The cadence gate
  instructed the cut at the limit (`FAIL: cadence overrun: count=5 since
  v0.1.0-alpha.4 reached limit=5; create v0.1.0-alpha.5 now`); the README-note
  commit is free. Postcheck at the tag: `PASS count=0 limit=5 remaining=5
  latest=v0.1.0-alpha.5 head=a9fe192… next=v0.1.0-alpha.6` with `total=29
  excluded=4`. Tag `v0.1.0-alpha.5` is cut on the README-note commit
  `a9fe19209dac72ba45bc8c8adc6fffe0d9f1838a` and pushed; no GitHub Release
  object was created. No candidate-mode line is recorded for this window.

The run 1 defect fixes are part of this change and are subject to the same
post-commit independent audit as every other task checkbox: a task is never
complete merely because a script exists.

## 2026-12-27: first CI enrollment run and the compiler-warnings gate

The fleet runner is enrolled. The push of `d1d2256` produced the first CI run
whose suite step emitted real `gate-report:` lines (run `52062770244`, job
`AIGGP gate suite`, 8m46s). The pre-suite steps all went green — `cargo clippy`
for the first time, after `0140462` — and the suite ran to completion at
**21 OK / 4 FAIL / 6 NOT_RUN**. The evidence is the report lines, not the
workflow color:

- `secret-scan OK — 739 checked` — the pinned gitleaks 8.30.1 runs with the
  three reviewed `generic-api-key` allowlist entries in place;
- the four FAILs are the tracked pre-existing ones: `manifest-join`,
  `openspec-proof`, `completion-audit`, `openspec-validate`;
- the six NOT_RUNs name their blockers: `pattern-scan`, `semantic-scan`,
  `regression`, `failure-registry` (layout-rooted, zero inputs under
  `DEVGATE_ROOT=/opt/devgate` — the limitation above), `topology-hygiene` (no
  deny-list in this workflow, the row-31 disposition), `spec-state` (no
  published specs at HEAD);
- `not-run-monitor OK — 6 checked` — every NOT_RUN row names its blocker.

Every `wired-unenrolled` cell in the 2026-12-25 table above is superseded by
this run; the table stays as the close-out history it claims to be.

### Repo-local gates (upstream candidates)

| gate | where it runs | current result |
| --- | --- | --- |
| `rust-warnings` | inside the suite (`run-aiggp-gates.sh`) | `OK — 127 checked` (4 profiles) |
| `claim-ledger` | `gates.yml` step and `check-local.sh` (runs `scripts/slice_ledger.py check`) | `OK — 22 checked` at the last recorded run; the step and gate-report prefix are now `claim-ledger` |
| `work-branches` | `gates.yml` step and `check-local.sh` | `OK — 1 checked; 1 open with a live claim, none landed or stale` in the `gates` run at `a13aff3` (run `52347824407`; the job's rebuild step stopped at its driver-source identity recheck because upstream moved mid-run). A local run the same day, before the undated branch was renamed, was `FAIL — 1 checked; 1 finding(s)` |

`rust-warnings` (`scripts/gate-rust-warnings.py`) counts every rustc, clippy
and rustdoc warning or error across four profiles — default features,
`--all-features`, `--all-features --release`, and `cargo doc` — the surfaces the
pre-suite steps do not enforce (clippy covers the all-features debug profile
only). Findings are deduplicated across profiles and fail above
`--max-warnings` (default 0), so a burn-down ratchets to zero. Negative
control (2026-12-27): a canary unused-variable warning and a canary broken
intra-doc link each flip the gate to `FAIL`. The tree is currently clean on all
four profiles — the gate holds that line rather than burn anything down.

Both gates are proven in this repository first and move to the AIGGP
framework's suite as the canonical source once they earn their place (the
claim-ledger porting rule).

## 2026-12-27 burn-down: CI run at `dac96ae` and the two tracked FAILs

The latest `gates` run at `dac96ae` ("gate-wire-01: assert the CI and local
suite wiring") is run **52069520537**, event `push`, 7m8s, conclusion
**failure**. The evidence is its `gate-report:` lines, copied verbatim (the
per-line `subject sha256:…` digests are elided here; they are in the run log):

```
pattern-scan               OK       750      gate-report: pattern-scan OK — 750 checked
semantic-scan              OK       750      gate-report: semantic-scan OK — 750 checked
secret-scan                OK       750      gate-report: secret-scan OK — 750 checked
topology-hygiene           OK       750      gate-report: topology-hygiene OK — 750 checked
silent-success             OK       3451     gate-report: silent-success OK — 3451 checked
regression                 OK       58       gate-report: regression OK — 58 checked
artifact-hygiene           OK       750      gate-report: artifact-hygiene OK — 750 checked
baseline-ownership         OK       3451     gate-report: baseline-ownership OK — 3451 checked
boundary                   OK       750      gate-report: boundary OK — 750 checked
charset                    OK       750      gate-report: charset OK — 750 checked
corruption                 OK       750      gate-report: corruption OK — 750 checked
encoding                   OK       750      gate-report: encoding OK — 750 checked
exec-bits                  OK       750      gate-report: exec-bits OK — 750 checked
manifest-join              OK       750      gate-report: manifest-join OK — 750 checked
version-truth              OK       750      gate-report: version-truth OK — 750 checked
failure-registry           OK       750      gate-report: failure-registry OK — 750 checked
negative-controls          OK       3451     gate-report: negative-controls OK — 3451 checked
rules-check                OK       48       gate-report: rules-check OK — 48 checked
allowlist-health           OK       1        gate-report: allowlist-health OK — 1 checked; 0 allowlist entries; net +0 (budget +25)
evidence-claim             OK       750      gate-report: evidence-claim OK — 750 checked; 750 file(s) scanned; every mock/stub/deferred marker carries evidence
proof-gate                 FAIL     750      gate-report: openspec-proof FAIL — 750 checked
proof-negative-control     OK       3        gate-report: proof negative control OK — 3 checked; canary, unproven refusal, hash-drift refusal
traceability               OK       750      gate-report: spec-traceability OK — 750 checked
spec-state                 NOT_RUN  750      spec-state: no published specs found at HEAD — an empty scan is a failure, not a pass
spec-index                 OK       750      gate-report: spec-index OK — 750 checked
gap-scan                   OK       750      gate-report: spec-gap-scan OK — 750 checked
id-inventory               OK       3451     gate-report: spec-id-inventory OK — 3451 checked
checksums                  OK       750      gate-report: checksums OK — 750 checked
completion-audit           FAIL     64       gate exited 1
openspec-validate          FAIL     62       gate exited 1
rust-warnings              OK       133      gate-report: rust-warnings OK — 133 checked
not-run-monitor            OK       1        not-run: 1/1 NOT_RUN rows carry the required reason
totals: 28 OK, 3 FAIL, 1 NOT_RUN
```

The two repo-local gate steps that run before the suite emitted:

```
gate-report: openspec-sync NOT_RUN — 0 checked; openspec maps absent (sets.md, sprint-plan.md or traceability.md missing)
gate-report: slice-ledger OK — 22 checked; 0 finding(s); tip 24f076fdf3a5
```

`spec-state` is the one NOT_RUN and it names its reason; `not-run-monitor`
confirms the row carries it. The two tracked FAILs are unchanged in kind but
smaller in count than the 2026-12-27 baseline:

- **proof-gate / openspec-proof — tracked debt, improved.** The ledger is at
  **36/62 requirements proven, 26 unproven**, plus the unaccepted
  `__gap-manifest__` = **27 proof failures** (baseline recorded 33 unproven).
  The three seam-test commits (`bfb6ae4`, `a0f6e38`, `dac96ae`) moved
  `drv-pf-01`, `td-01` and `gate-wire-01` into the ledger. The remaining 26 are
  the implementation-binding and hardware-blocked rows; the manifest still
  cannot be sealed while any absence remains. Never papered over.
- **completion-audit — tracked debt, improved.** `64 checked`, **32
  TEST-MISSING**, 24 EVIDENCE-ONLY, 7 NOT-RUN (baseline recorded 35
  TEST-MISSING). The 7 NOT-RUN rows are the Python verifications the audit
  cannot start because pytest is absent in this image; they are not counted as
  missing.
- **openspec-validate — red in CI only, out of the two-row tracked set.** The
  pinned 1.14.3 validator (`41 passed, 21 failed` at 62 items) escalates
  pre-existing content warnings under `--strict` (long requirement text,
  `## Closure` not archived). It is red in every enrollment run, not caused by
  these commits, and the local 1.13.2 CLI reports 62/62. Fixing it means spec
  content remediation or a pin downgrade (a gate weakening), so it stays open
  for the operator; it is not claimed green.

## 2026-12-28: the two enrollment breaks behind the failure runs

Two wiring breaks kept every `gates` run from reaching the suite after the
`be97fd9` landing; they were found from the runs' own log lines, not assumed:

- **Detached tag checkout.** `actions/checkout` attaches a branch on a branch
  push but leaves a tag push (and a pull request ref) detached. `rebuild.py`
  binds a run to an attached branch and re-queries it after the command, so the
  `v0.1.0-alpha.34` run stopped at `FAIL: the engine checkout is a detached
  HEAD` in five seconds. The job now attaches the triggering ref in its own
  clone (`git checkout -B ci/$GITHUB_REF_NAME $GITHUB_SHA`); nothing is pushed.
- **Unset `RUSTUP_TOOLCHAIN`.** On the branch run the same landing stopped at
  `FAIL: CI requires an explicit RUSTUP_TOOLCHAIN matching the active
  toolchain` — the runner no longer carries the fleet-image `ENV` for it. A new
  step names the runner's active toolchain into the job environment; the
  wrapper still refuses a mismatch and still requires the live stable release
  with every compiler commit. Nothing is installed.

`--ci` is explicit in the step and the `CI` environment variable no longer
selects it (`d8054f5`), so the job means what the command line says.
`tests/test_gate_wiring.py` guards both steps. A green workflow is still not
gate proof: the next run's `gate-report:` lines are the evidence.

### The run that proves the fixes (2026-12-28, `e7de30e`, run 52330338424)

Both fixes above went green together and the full suite ran to completion on
the fleet runner. The totals line, copied verbatim:

```
totals: 28 OK, 3 FAIL, 1 NOT_RUN
```

Every pre-suite step passed for the first time in this window: `cargo fmt`,
both `cargo test` profiles, `cargo clippy`, the release build and the suite.
The three FAILs are the tracked debt, unchanged in kind from the 2026-12-27
baseline: `proof-gate` (`gate-report: openspec-proof FAIL — 980 checked`),
`completion-audit` (`259` checked), `openspec-validate` (`63` checked). The one
NOT_RUN is `spec-state` with its reason ("no published specs found at HEAD —
an empty scan is a failure, not a pass"), and `not-run-monitor` confirms
`1/1 NOT_RUN rows carry the required reason`. A green workflow still needs
those three rows resolved on their own evidence; this run proves enrollment, not
gate health.

Two environment notes from the same audit, neither a repo red: an ambient
`.devgate` newer than the pin (`34f9f1a`, v1.10.1) reports `spec-index FAIL`
because it expects a different `openspec/SHA-PROVENANCE.md` section format;
run from the pinned `3990af58` it reports the same OK line and standard digest
the CI run recorded. And `CHECKSUMS.sha256`'s header cites
`python3 scripts/gen-checksums.py verify`; the tool lives at
`.devgate/scripts/gen-checksums.py`. Both are recorded, not waived.

The fleet image now carries a tag contract instead of the floating `:local`
tag: `localhost/devgate-runner-rustilio:<RUST_VERSION>-aiggp<first 8 of
AIGGP_COMMIT>`, plus OCI labels for the rustc/Cargo commits, the framework
commit and the toolchain, and a build assertion that exactly one toolchain is
installed. The GPU lane requires an explicit exact base tag and refuses a
floating one. A runner therefore reports its toolchain by tag and by
`podman inspect`, and a job that finds `RUSTUP_TOOLCHAIN` absent on a runner is
evidence the runner is not the fleet image — the step above names it, but the
right fix is deploying the tagged image. This supersedes the `:local` value in
the 04-ci-runner-infra deployment table, which stays as the design history it
is.

### The tag run (2026-12-28, `v0.1.0-alpha.35`, run 52332640065)

The first tag push after the enrollment fixes now gets past both breaks: the
log shows `Switched to a new branch 'ci/v0.1.0-alpha.35'` and `runner
toolchain: stable-x86_64-unknown-linux-gnu`, and the full suite ran. Totals
line, verbatim:

```
totals: 27 OK, 3 FAIL, 2 NOT_RUN
```

The same three FAILs as the branch run. The second NOT_RUN is `regression`,
which is OK on a branch push and empty at the tag itself:

```
regression                 NOT_RUN  0   gate-report: regression evaluated zero inputs — an empty scan is a failure, never a green pass
```

At the tag no commit follows the tagged checkpoint, so the gate has no range to
evaluate; that is the documented tagged-commit disposition, and the gate still
says so rather than passing. `not-run-monitor` confirms both rows carry their
reason: `not-run: 2/2 NOT_RUN rows carry the required reason`. So the tag event
is enrolled exactly as a branch push is, and the only difference in the totals is
this zero-input disposition — one OK moved to NOT_RUN.

## Proof-gate disposition (tracked debt, never a green)

Current ledger state (`dac96ae`, 2026-12-27): **36/62 requirements PROVEN**
from source markers; **26 UNPROVEN** (tracked debt — the implementation-binding
and hardware-blocked rows), plus the gap manifest itself unaccepted (27 proof
failures). The 2026-12-26 snapshot at `7755611` was 29/62 proven with 33
unproven + manifest (34 failures); the seam-test commits moved `drv-pf-01`,
`td-01` and `gate-wire-01` into the ledger. (The close-out snapshot was 14/46
with 32 unproven; the later waves raised the totals to 64 requirement rows over
62 distinct ids; the GAP-DRV-09 exit added the proven `drv-sel-07` bound to
`src/cuda_soname.rs`.) The gate FAILS on exactly those,
and it must:

- `seal-gap-acceptance.py` REFUSES to seal a manifest whose entries are absences
  ("a recorded absence is a gap record, not a proof"). An absence-only manifest
  can never carry an acceptance claim; the refusal is the honest audit answer,
  not a missing step. Acceptance can be sealed only after the waves convert the
  absences into implementation bindings (document-side implementations that NAME
  the requirement id are legitimate proof surfaces).
- **Never bind a spec file as an implementation (F3).** The mechanical
  circularity check rejects only `openspec/specs/**` and the two ledger/manifest
  basenames; this repo keeps specs under `openspec/changes/*/specs/**`, which
  would slip past the mechanism — the discipline is manual and absolute.
- Three requirements the ledger surfaced are **pre-existing and unmarked** —
  `drv-lane-01`, `drv-lane-03`, `drv-lane-05` of `nvdriver-ci-lane` — outside
  this change's 29-id gap-manifest scope. They are tracked here and in
  `tasks.md` task 3.6 (marker binding wherever the lane tooling carries their
  coded work); they are never smuggled into the gap manifest to make a count
  look better.

## Named blocked rows

These gates cannot honestly go green on their current blocker; each carries a
named reason, never fabricated data, never a silent skip.

- **secret-scan** — NOT_RUN until the gitleaks pinned release is in the fleet
  image. Do not skip the scan. (Operator task: pinned release install, image +
  local.)
- **version-truth** — **unblocked 2026-12-25 by the release cut.** The gate
  requires `VERSION` == newest `v*` tag == CHANGELOG sections, and that now
  holds: tags `v0.1.0-alpha.1` (cadence) and `v0.1.0` (strict semver) sit on the
  release commit `0feaba0753ccb52d0b001f899c73848c39e49f7a`, and run 4 reports
  OK. The first tag carried the architect's authorization; the standing rule
  from here is that a cadence release is cut when the window demands it, without
  waiting to ask. Tags are never moved or rewritten. A GitHub Release *object*
  remains a separate authorization and was not created. (Release cadence:
  `evidence-governance-addenda` was change #5 of window #1, closed by this cut;
  a release is required before any further change package.)
- **failure-registry** — NOT_RUN rel-fixcommit-02: the bundled framework rows'
  `fix_commit` claims cannot be verified from the shallow framework clone; the
  verdict on them is "not checked", never "clean".
- **spec-state** — NOT_RUN "no published specs found at HEAD": this change's
  specs live under `openspec/changes/*/specs/**` until the change is published;
  an empty scan is a failure, not a pass.
- **completion-audit** — red on findings, no longer on an empty scan: at
  `dac96ae` the audit reads 64 requirement rows over 62 distinct ids, 123
  scenarios, 260 named tests, and reports 32 TEST-MISSING / 24 EVIDENCE-ONLY /
  7 TEST-NOT-RUN. (At `7755611` the same audit read 253 named tests and 43
  TEST-MISSING / 24 EVIDENCE-ONLY / 3 TEST-NOT-RUN; the seam-test commits added
  the three named verifications and the 7 NOT-RUN rows are the Python
  verifications the audit cannot start without pytest.) The closure rows landed
  in `6f0f06f`; row-state semantics are defined in
  `openspec/STATE-VOCABULARY.md`; task 5.9 stays open for the
  framework-convention findings and the wired-scan half owned by task 5.2.
- **openspec-validate** — runs via the openspec CLI (`openspec validate`), not
  via the suite's `openspec-validate.sh`, which is not shipped in the framework
  scripts.

## CI status vocabulary

- `wired-unenrolled` — the step exists in `.github/workflows/gates.yml`, the
  runner is not yet enrolled, and no `gate-report:` line exists. This is not
  green.
- `NOT_RUN: runner not enrolled` — same condition stated on the gate itself.
- A real result (OK / FAIL / NOT_RUN with reason) is copied from the run's report
  lines once the runner produces them; nothing else is used to fill the column.

## Redaction note (D-REV-1)

This document carries no hostnames, usernames, absolute private paths, machine
topology or serials. Any unredacted original for a future edit is preserved in
the gitignored `infra-info/` drop at the mirrored path before tracking.

The 2026-12-25 residual scrub extended the placeholder vocabulary across the
review and research sets: CI-node hostnames and short forms become `[ci-node]`,
the workstation hostname becomes `[workstation]`, the secondary-host identifier
becomes `[host-2]`, the runner-host name becomes `[gpu-node]`, PCI BDFs become
`[BDF-0]`/`[BDF-1]`, PCI device IDs become `[pci-id-0]`/`[pci-id-1]`, our GPU
marketing names become cell references (the GP102 cell, the GP104 cell) or "the
16 GiB Ada product GPU", and the host kernel/server/CPU/RAM/GPU classes become
`[host-kernel]`/`[server-class]`/`[cpu-class]`/`[ram-class]`/`[gpu-class]`.
Upstream public artifact names and third-party product names in coverage
citations are kept as citations, not scrubbed. The operable `infra-info.patch`
(infra-namespace unit and script names) is not tracked: it lives in the gitignored
drop at `ops/ci/nvdriver-lane/infra-info.patch` (mirrored path), and the tracked
tree carries only schematic names. External `infra-info` wholesale sync remains
under task 2.1.
