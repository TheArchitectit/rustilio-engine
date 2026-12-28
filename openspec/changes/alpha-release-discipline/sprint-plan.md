# Sprint plan — alpha release discipline

**Work queue:** [tasks.md](tasks.md); a checked box there is the only completion truth. **Capability spec:** [alpha-releases](specs/alpha-releases/spec.md). **Design:** [design.md](design.md). **Traceability:** [traceability.md](traceability.md).

## Route

Order: A1 → A2 → A3. A1 establishes the committed-HEAD gate, the tracked policy file and the count. A2 adds release identity, the README record, the read-only candidate and the release guide. A3 adds failure feedback, the first prevention regression and the local gate wiring. A3 depends on A1 because the gate must exist before it can fail closed on prevention or be called by `check-local.sh`. Nothing in this plan writes a tag or creates a release.

| Sub-sprint | Depends on | Owner / separate reviewer | Effort | Observable pass / stop | Rollback / evidence |
| --- | --- | --- | --- | --- | --- |
| A1 Offline gate, policy and cadence count | none | Gate engineer / independent QA auditor | M, 3-5 sessions | Pass: committed-HEAD summary, dirty/shallow/missing-base blocks, policy-supplied limit, every-window rule and first-parent count with only the two exclusions. Stop: working-tree counting, second-parent walk, a CLI limit override, or an exclusion beyond the two named. | Script and policy removed with their fixtures; command logs and fixture histories |
| A2 Tags, README records, candidate preview and guide | A1 | Release engineer / independent release auditor | M, 4-6 sessions | Pass: every tag after the base validated, contiguous first-parent identity, exactly-one-heading README with plain Changed/Verify lines and distinct summaries, current HEAD rejecting accumulated per-release sections in default and candidate modes while historical tags stay immutable, a candidate run whose before/after refs and hashes are identical, and a guide that matches the gate. Stop: gap/duplicate/off-line tag accepted, placeholder or recycled summary accepted, accumulated current history accepted, any write in candidate mode, or a guide that promises a different interface. | Prior README and tags remain; validation output and before/after captures |
| A3 Failure feedback, first prevention and wiring | A1 | Guardrail engineer / independent QA auditor | M, 3-5 sessions | Pass: maintainer-written append-only registry row with the unique AIGGP ID and local `Class.method`, `tests/test_prevention.py` blocking on missing/skipped/zero-test names, the renamed lane-marker fixture blocked, and `check-local.sh` forwarding only `--candidate VERSION`. Stop: gate-written registry, rewritten history, duplicate id, a skip counted as pass, or a weakened cargo step. | Registry append is additive; row, test output and history hash; shell diff |

## Rules

- Owner and reviewer are roles, not assignments. The reviewer is a different session and never the writer.
- Every result names the committed HEAD it ran at. A pass at another head or on uncommitted work is stale and non-comparative.
- Default mode is committed HEAD. Dirty tracked work, shallow history or a missing base is a failure, never an implicit skip.
- The limit is `max_changes` in the tracked `scripts/release-policy.json`, a positive integer with no default; an absent, malformed or non-positive value blocks. No CLI switch overrides it.
- The count is first-parent only, the base is zero, a merge counts once, and the only exclusions are automated log-only commits under `docs/qa/automated-runs/` and README changes confined to the dedicated release-note section. Every release window, including the first, needs at least one counted change; a candidate needs a substantive change since the last release.
- Every window is checked against the limit, and the limit blocks in every mode including candidate mode. An open window at or above it with no validated tag, or a candidate at or above it, is refused, not warned; a window already closed by a validated tag records any over-limit release as a labelled overdue-recovery notice; nothing is rebased, reset, amended or rewritten.
- Tags are local `v0.1.0-alpha.N`, contiguous on the first-parent line from 1, and every tag after the base is validated. The crate stays `0.1.0`; P6 is untouched; this is not GitHub publication, and the gate cannot prove a remote tag set.
- Candidate mode is read-only and still enforces the limit: a candidate at or above it is refused. A candidate pass is not tagging authorization; tagging is a separate reviewed step.
- Every release cut prunes visible legacy per-release sections before candidate validation. Default and candidate modes reject them at committed HEAD with heading and line details; fenced/commented examples and immutable historical tag layouts are not current-history violations.
- The gate never writes the failure registry. A maintainer appends one committed row in the reviewed fix using the AIGGP shape (a unique `FAIL-<id>` `failure_id`, `timestamp`, `category`, `severity`, `error_message`, `root_cause`, `affected_files`, `fix_commit`, `regression_pattern`, `prevention_rule`, `status`, `evidence`, `spec_path`) plus a local `Class.method` regression test.
- `scripts/check-local.sh` calls the gate first and forwards only an optional `--candidate VERSION`; the cargo checks are not weakened.
- A gate failure is `FAIL`, an unrun prerequisite is `NOT_RUN` with blocker, owner and expiry. No missing evidence is green.
- No tag, release, dispatch, cargo run, device action, service action or network access is part of this plan. LLMs remain off.
- No private project name, hostname, username or absolute path enters the package, and no external enforcement is claimed.

## Definition of done

The package is done when `scripts/check-release.py` passes and blocks on the named fixtures at a committed HEAD, its policy limit, every-window rule and exclusions match design.md, every tag after the base and the HEAD README block are validated, candidate mode leaves refs and files identical, a maintainer-written registry row names a passing local regression that fails when the unsafe lane returns under a new filename, `tests/test_prevention.py` blocks on a missing, skipped or zero-test name, `docs/RELEASING.md` matches the gate, and `check-local.sh` runs the gate first while forwarding only `--candidate VERSION`. Completion is local tooling, tests and documentation only: no alpha tag, release, publication or external enforcement results from it.
