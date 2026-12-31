# AIGGP pin bump: 3990af58 to 6616fd90 (2026-12-31)

[measured] The untracked framework overlay `.devgate/` moved from the pin that
`CONTRIBUTING.md` carried,
`3990af58bf649cff9b334025f81f38b182135d25`, to the upstream `main` tip at sync
time, `6616fd9045cf7603915d11befe3c22e72a1ee14b` (upstream commit date
2026-12-31), and the gate battery was re-run at the new pin against main
`cd8ac6948aebc2d19f3f584b4cf98a6cab258d7a`. The gate verdict set did not
change: `totals: 23 OK, 7 FAIL, 2 NOT_RUN` before and after, with the same
seven red rows. One row's findings grew, and it is recorded below with its
owners. Nothing here is a support claim: a passing gate is not a release, and
the red rows are results, not waivers.

## Why this pin

[inspected] `git log --oneline 3990af58bf649cff9b334025f81f38b182135d25..6616fd9045cf7603915d11befe3c22e72a1ee14b`
in the local framework clone reports 54 commits, including releases
`v1.11.0` (`b7814f0513c10d28292bb8d83ab0c7838a68f579`), `v1.11.1`
(`11ab55a6cce43ceaf26bfc14b1dc0783637f8c41`) and `v1.11.2`
(`66a8fb413e8e63c9a30c0546dbbfaf4b5939da54`), the collaborative-slices
claim-ref ledger and generated work branches
(`0dc093d4565f02f584d2a5a3b114cf9775c82026`,
`b754716f0ea99db4756e46bdd0975397338e8c5f`), merge discipline for
agent-written work (`3fadb80e19b4a50d85c586315c36246ba34c643a`),
push-before-checks (`1f55a8b21335aa75aea58dfcdbf93c9439f3b88a`), the runner
scratch-sweep repairs and hook-path fix
(`c13131bff0f08914345a7df881d21ceec8c7d7cd`,
`01320e6893ffe0f387a0c5fa0562fadd5b425d6d`,
`d0bc5fd44c7a921dd9db4266b9cd1071259a31d2`,
`dd95a200b79bc0940134242e95aaa15d9f756222`) and the three collaboration-suite
test floors (`12e6007be6e2c5fb434804df98e63797aa4f492b`).

[measured] The tip was chosen over the newest tag because no gate-relevant file
differs between them: `git diff --stat 66a8fb413e8e63c9a30c0546dbbfaf4b5939da54..6616fd9045cf7603915d11befe3c22e72a1ee14b -- scripts/`
touches only the collaborative-slices and runner scripts, and every gate tool is
byte-identical (`spec_index.py`, `topology_hygiene.py`, `gen-checksums.py`,
`log_failure.py`, `openspec_proof_gate.py`, `implementation_audit.py`,
`check_manifest_join.py`, `regression_check.py`,
`failure_registry_check.py`: zero diff lines each). The post-release commits are
therefore not gate-affecting WIP, and the policy of pinning the main tip at sync
time applies. Framework `VERSION` at the tip is still `1.11.2`.

[inspected] `git diff --stat` across the whole pin range shows exactly two gate
tools changed: `scripts/spec_index.py` (+76) and `scripts/topology_hygiene.py`
(-40/+16); the uniform gate-suite data
`.guardrails/openspec-gate-suite.json` is unchanged (31 gates, same ids), and
the bundled baseline inputs `baseline_ownership_check.py` reads
(`.guardrails/silent-success-allowlist.json`, `.guardrails/prevention-rules/`)
are unchanged.

## Before and after

The documented baseline is the seven red rows in
[`2026-12-30-aiggp-gates-debt.md`](2026-12-30-aiggp-gates-debt.md). The
re-measured state [measured, command `bash scripts/check-local.sh && DEVGATE_ROOT="$PWD/.devgate" python3 -B scripts/rebuild.py -- bash scripts/run-aiggp-gates.sh`,
revision `cd8ac6948aebc2d19f3f584b4cf98a6cab258d7a`, framework overlay at the new
pin, own full nvdriver clone and own rustup, cargo and target trees]. The table
carries 32 data rows (23 OK, 7 FAIL, 2 NOT_RUN); the landing commit message calls
it 31, which the message does not get to keep — the file is right and history is
not rewritten.

| Gate | Old pin | New pin | Detail at the new pin |
| --- | --- | --- | --- |
| pattern-scan | OK | OK | 1263 checked |
| semantic-scan | FAIL | FAIL | unchanged: TypeScript compiler API absent, gate evaluated nothing |
| secret-scan | FAIL | FAIL | 1 undispositioned finding: `openspec/changes/product-loopback/contracts/pack-M-13.json:22` |
| topology-hygiene | NOT_RUN | NOT_RUN | no deny-list configured; named blocker, exit 3 |
| silent-success | OK | OK | 3506 checked |
| regression | OK | OK | 9 checked |
| artifact-hygiene | OK | OK | 1263 checked |
| baseline-ownership | OK | OK | 3506 checked |
| boundary | OK | OK | 1263 checked |
| charset | FAIL | FAIL | 2 doubled-ellipsis rows in `openspec/changes/product-loopback/evidence/p21b/02-suite.txt` |
| corruption | OK | OK | 1263 checked |
| encoding | OK | OK | 1263 checked |
| exec-bits | OK | OK | 1263 checked |
| manifest-join | FAIL | FAIL | `test-suite-floor`: `test_text_contract`, `test_transport_contract` declared, not wired |
| version-truth | OK | OK | 1263 checked |
| failure-registry | OK | OK | 1263 checked |
| negative-controls | OK | OK | 3506 checked |
| rules-check | OK | OK | 48 checked |
| allowlist-health | OK | OK | 0 entries |
| evidence-claim | OK | OK | 1263 checked |
| proof-gate | FAIL | FAIL | 159/287 proven; hash-drift 93, no-acceptance 1, not-in-ledger 22, unproven 113 = 229 hard failures |
| proof-negative-control | OK | OK | 3 checked |
| traceability | OK | OK | 1263 checked |
| spec-state | NOT_RUN | NOT_RUN | no published specs at HEAD; named blocker |
| spec-index | FAIL | FAIL | INDEX drift unchanged, plus 61 new provenance findings (below) |
| gap-scan | OK | OK | 1263 checked |
| id-inventory | OK | OK | 3506 checked |
| checksums | OK | OK | 1263 checked |
| completion-audit | FAIL | FAIL | 289 requirements, 585 scenarios: IMPL-MISSING 1, TEST-MISSING 242, UNCITED-BINDING 4, SCENARIO-UNBOUND 6, EVIDENCE-ONLY 98 |
| openspec-validate | OK | OK | 64 passed, 0 failed |
| rust-warnings | OK | OK | 385 checked, pinned toolchain |
| not-run-monitor | OK | OK | 2/2 NOT_RUN rows carry a reason |

**No row turned green and no row turned red.** One row's contents moved, and it
is the only gate change attributable to the pin:

- `spec-index` [measured, command `python3 -B <overlay>/scripts/spec_index.py --repo . --check`,
  revision `cd8ac6948aebc2d19f3f584b4cf98a6cab258d7a`, both pins]: 1263 checked
  and FAIL at both pins. At the old pin the only finding is the carried
  `openspec/INDEX.md` drift; at the new pin the gate also enforces change-package
  provenance and reports 61 more: 64 active change packages against 3
  package-section citations in `openspec/SHA-PROVENANCE.md`
  (`product-efficiency`, `alpha-release-discipline`, `minicpm5-packed-moe`), so
  64 − 3 = 61 packages have no `Authored-at` date, full-hex `Authored-against`
  and `### Citations` block. What the gate checks, per active package: a
  `## <package>` section, an `Authored-at` ISO date, a full-hex
  `Authored-against` and a full-SHA citation under `### Citations`; its only
  whole-file rule is that every backticked hex run is a full 40-hex SHA. The
  file's other four `##` headings are not package sections and no check reads
  them. The gate's own remedy: "pin 'Authored-at' + full-SHA citations per
  active package". Owner: each requirement's own package for its section. It is
  not fixed from this record.
- the `openspec/INDEX.md` drift the same row reports at both pins has no owner in
  the 2026-12-30 note, whose red-gate list does not name `spec-index` at all.
  Owner: lead, the index file's owning surface; remedy location
  `openspec/INDEX.md`, regenerated from the tree with the gate's own `--write`
  and reviewed as a diff — re-derived here, not run from this record.

The other six red rows are the same content as the 2026-12-30 note's rows, for
the same reasons. The `proof-gate` and `completion-audit` counts differ from that
note because the tree moved since it was written, not because of the pin: the
two gate tools behind those rows are byte-identical between the pins.

## Interface changes that touch this repository

- `scripts/log_failure.py` [inspected; zero commits touch it in the whole pin
  range]: **unchanged at the new pin**. It still has no `--evidence`,
  `--spec-path` or `--regression-test` flag, and its `build_entry` emits neither
  field, so registry rows here continue to carry those three fields by hand or
  by `build_entry` plus a post-extend update, exactly as the earlier lane found.
  Its surface is `--error-message`, `--category`, `--severity`, `--root-cause`,
  `--affected-files`, `--fix-commit`, `--regression-pattern`, `--file-glob`,
  `--prevention-rule`, `--status`, `--failure-id`, `--seed`, `--stream-id`,
  `--input-trace`, `--gameplay-crash`, `--registry` and the `--upstream` /
  `--baseline` alias. No sentence in [`docs/RELEASING.md`](../RELEASING.md)
  became false, so it is untouched.
- `scripts/topology_hygiene.py` [inspected]: an unconfigured `--suite` run now
  prints its named blocker and returns exit 3 directly instead of raising
  `NotConfigured` into `main()`. The runner already maps exit 3 to `NOT_RUN`, and
  the row is identical at both pins (measured above).
- The uniform gate-suite runner here (`scripts/run-aiggp-gates.sh`) needs no
  change: gate ids, the suite data and every invoked tool path are the same at
  both pins.
- [measured] The protocol copies in `scripts/` against the new pin are identical
  except the framework-side requirement pragmas in `slice_partitions.py`,
  `slice_ledger.py` and `collaboration_claim.sh`, and the retirement scripts
  `check-work-branches.py`, `finish-work.sh` and `retire-work.sh`, plus the
  board's `Blocked on` column. The three retirement scripts are byte-identical
  to the framework copies at
  `0dc093d4565f02f584d2a5a3b114cf9775c82026` and three upstream commits touch
  them between that commit and the tip (`b7814f0513c10d28292bb8d83ab0c7838a68f579`,
  `0176689c5664ef30374181d9c9d5e278b111f5fc`,
  `30faf2fc857e26e2c4815ee42331eed2ef392474`: preserved branch tips, the
  atomic archive and receipt transaction, and `--recover`), so the shipped
  behavior is that commit's, not the tip's. Those scripts and the board column are this repository's own work,
  not the pin, and are reported here rather than refreshed from this record.
  Owner: the collaborative-slices partition that owns the retirement path.

## Overlays refreshed to the new pin

[measured] Detached checkouts of
`6616fd9045cf7603915d11befe3c22e72a1ee14b`, origin unchanged
(`https://github.com/TheArchitectit/AIGGP-Agentic-Framework.git`), trees clean:

- this work branch's own `.devgate/` (was the old pin)
- the integration checkout's `.devgate/` (was the old pin)
- the finished request-id lane's `.devgate/` (was
  `3fadb80e19b4a50d85c586315c36246ba34c643a`, already tip-era)

Left alone because running agents own them: the tested-before-done and
GPU-battery lanes' `.devgate/` (both still at the old pin), and the separate
framework checkout at `28f43e365effa08c0d8b21699d0a88b380237737`, which is not
this repository's overlay.

## Identity note

[measured] The first battery bound nvdriver run-start
`2ba8066d52c5c607ceb4e8fbd61542c29fb3e7ce` and failed its post-run check:
upstream advanced to `db950189360bba3a9ccf43222c4ecb2409781dc4` while the run
was in flight, which the wrapper reports as a FAIL and never as green. The gate
rows above are that run's results; the wrapper refused to certify the identity,
so the battery was re-run from the advanced source. No row was retried into
green and no gate was weakened.
