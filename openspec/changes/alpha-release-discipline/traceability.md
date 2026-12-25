# Traceability

Requirement names below are the exact headings in [specs/alpha-releases/spec.md](specs/alpha-releases/spec.md). Task IDs refer to [tasks.md](tasks.md); sprint routes are in [sprint-plan.md](sprint-plan.md). Every status here is a plan state, not a result.

| Requirement (exact heading) | Sprint | Tasks | Evidence / test | Open gap |
| --- | --- | --- | --- | --- |
| Release gate runs offline on committed HEAD | A1 | 1.1-1.4 | `scripts/check-release.py`; tracked policy file; human summary; dirty, shallow and missing-base blocks | The gate, policy and fixtures are committed at HEAD; the task boxes stay unchecked pending review at a recorded head |
| Release cadence counts nonempty first-parent changes | A1 | 2.1-2.5 | Fixture histories for merge-once, empty, excluded-only, mixed and section-confined README diffs; zero-change release windows and candidate | The gate is committed at HEAD; the post-base cadence count is computed by the release gate at the head you run, not fixed here |
| The cadence limit fails closed at the threshold | A1 | 3.1-3.4 | Policy values; open-window threshold; every-window check; closed-window overdue-recovery notice; a default-mode and a candidate over-limit batch both refused | The every-mode refusal is the contract; no limit behavior is observed at a recorded head yet |
| Alpha identities are contiguous first-parent tags | A2 | 4.1-4.4 | Tag-set fixtures; every tag after the base; unchanged `0.1.0`; HEAD block equals latest or absent | No alpha tag exists and none is created here |
| Each release records a distinct README summary on its tagged commit | A2 | 5.1-5.4 | Heading-count, plain-line, change, distinctness and placeholder fixtures; human-review notice | No release README exists; human review is never automated |
| Candidate mode validates committed HEAD without writes | A2 | 6.1-6.3 | Candidate pass; before/after refs, index, HEAD and file hashes; over-limit refusal and the other negative candidates | Candidate mode is defined and committed, not run at a recorded head |
| Recorded failures are committed append-only in a reviewed change | A3 | 7.1-7.4 | Maintainer-written registry row; gate-writes-nothing check; `tests/test_prevention.py` missing/skipped/zero-test cases; duplicate-id and history hash | The registry row and prevention test are committed at HEAD; not yet reviewed at a recorded head |
| The first recorded failure prevents reactivation | A3 | 8.1-8.3 | One registry row naming `461c9ca` and the moved path; renamed lane-marker fixture blocks; open-defect note | Reactivation prevention is not yet observed at a committed HEAD; the underlying safety defects are not fixed by this package |
| Local tooling and tests add no release | A1, A2, A3 | 9.1-9.3 | `check-local.sh` wiring; `docs/RELEASING.md`; unchanged tag/ref list; private-data scan | Scope is asserted by review, not externally enforced |

The package creates no tag, release, publication, workflow dispatch, build or device run; it claims no external enforcement and no fixed safety defect. The post-base cadence count is computed by the release gate at the head you run, so no stale figure is quoted here; that count is a starting measurement, not a release. The release guide and the local gate wiring are preparation for a future authorized tag, not authorization to tag.
