# Releasing an alpha

Use Python 3.11+ and Git. The release check runs offline; it needs neither a model nor a GPU. See the [release contract](../openspec/changes/alpha-release-discipline/specs/alpha-releases/spec.md) for the exact rules.

## What a release is here

An alpha release is a local Git tag named `v0.1.0-alpha.N`. It is a development label for a reviewed point on the main line's ancestry — the first-parent line, or a main-side tip that the mandated merge-before-land flow brought onto the line — not the crate version (`Cargo.toml` stays `0.1.0`), not a P6 milestone, and not a GitHub release. The gate reads local tags only: this checkout cannot prove what any remote server holds, so fetch tags and keep full history before relying on it.

A release conventionally carries one to three small, reviewed changes. The tracked policy file `scripts/release-policy.json` sets `max_changes` to `5`; there is no command-line override. Every release window between tags, including the first one after the base, needs at least one counted change, and a candidate needs a substantive change since the last release. An open window at or above `max_changes` with no validated tag is blocked.

Count one change per nonempty commit on the first-parent line. A merge counts once, not once per commit on the merged branch. Ordinary documentation counts. Only automated logs confined to `docs/qa/automated-runs/` and README-only changes confined to the release block are exempt. Mixed commits count.

Run `python3 -B scripts/check-release.py` to see the current count and next tag. In a shared checkout, make sure separately authorized tags have reached your clone; a local tag does not reset anyone else's counter.

## Before you start

- Keep full history and the complete local tag set. A shallow clone or a missing tag makes the check unreliable; unshallow and fetch tags first.
- Commit the work. The gate reads committed HEAD, and a dirty tracked working tree or index blocks it.
- The base is fixed at `c14714639a3c10e298026248d7d398d03fc423d7`; earlier work is not counted.

## Write the README release record

At every release cut, before candidate validation, remove every older per-release section headed `## v0.1.0-alpha.N`. Keep exactly one `## Latest alpha:` record and the `## Release history` pointer to the immutable tags. The committed-HEAD and candidate checks reject accumulated legacy sections; they do not rewrite or retroactively invalidate historical tags.

On the commit you intend to tag, add exactly one heading `## Latest alpha: v0.1.0-alpha.N` and exactly two plain lines. Leave a blank line between them so Markdown renders them as separate lines:

```markdown
## Latest alpha: v0.1.0-alpha.1

Changed: Add the local release cadence gate and document the alpha release steps.

Verify: `python3 -B scripts/check-release.py` passes at the tagged commit with `count=0 latest=v0.1.0-alpha.1`.
```

That is an example only; do not paste it until it is true. The section must change against the first parent and differ from the previous release's `Changed:` text. Placeholders, cosmetic edits, version-only edits and recycled summaries are rejected. The gate can prove the section is present, changed and distinct; it cannot judge whether it is useful, so human review is still required. Before the first tag the README must contain no `## Latest alpha:` heading.

## Validate before tagging

Commit first, then validate the candidate against committed HEAD:

```sh
python3 -B scripts/check-release.py --candidate v0.1.0-alpha.N
```

`N` must be the next number in sequence. A pass means the candidate is ready to tag; it is not authorization to tag. To run the full local gate as well, pass the same option through the wrapper:

```sh
bash scripts/check-local.sh --candidate v0.1.0-alpha.N
```

The wrapper runs the release gate first, then the unchanged formatting, test, Clippy, release-build and fixture checks.

## Tag under the standing release policy

Tagging is a separate reviewed step, authorized for this agent-operated
repository by the lead's standing policy in
[`CLAUDE.md`](../CLAUDE.md) (AI-first push and release workflow: the agent
cuts the cadence tag without asking, and only device/driver windows, CI image
builds, runner enrollment and GitHub Release objects wait on a human). The
gate still does not authorize anything by itself:

```sh
git tag v0.1.0-alpha.N
```

The tag must name a commit on the main line's ancestry after the base — the
first-parent line, or a main-side tip carried in by the mandated
merge-before-land flow — be contiguous with the previous tag, be a strict
descendant of the previous tag's commit, and carry the matching README
section. Do not move, delete or rewrite an existing tag to make a check pass.

Put the tag at the release-record commit, or make the record the landing's last
commit before you tag. The gate accepts a record introduced earlier in the same
window — a review note or a gate fix may land after it — but it requires the
record to be written inside the window since the previous tag and the tag's
commit to carry that exact block; a tag whose block was inherited from before
the window stays refused.

## Postcheck

Run the gate again at the tagged commit:

```sh
python3 -B scripts/check-release.py
```

Expect a pass with `count=0` and `latest=v0.1.0-alpha.N`. Confirm the tag is in the local list and that the HEAD README block still names the latest tag. If the tag list is incomplete or the history is shallow, fix the checkout, never the check.

## When the gate blocks

- **Dirty tracked work.** Commit or stash it; the gate does not read uncommitted work.
- **Shallow history or missing base.** Fetch full history and tags; do not fake the base.
- **Count at the limit.** The open window has reached `max_changes` with no validated release. Finish the reviewed release record and tag it under authorization, or reduce the change set.
- **Tag gap, duplicate or out-of-order.** Fix the tag sequence under maintainer review; do not silently retag an older commit.
- **README failure.** Fix the heading or the two plain lines, and remove any accumulated `## v0.1.0-alpha.N` sections named with their line numbers. Do not add a second latest-release heading or decorative fields.
- **Prevention failure.** Fix the named local regression test or its registry evidence in a reviewed change. Never delete, skip or weaken a named test to get green. The static workflow regression blocks any `.yml` or `.yaml` under `.github/workflows/` that carries the `cuda-nvdriver` basename or an `nvdriver` / `nvidia_rs` / GPU-lane marker, whatever its trigger; a relocated `.yml.disabled` template and unrelated CI are allowed.

The gate never rewrites history to hide an overrun. An open window or a candidate at or above the limit is refused, not warned; only a window already closed by a validated tag, which cannot be rewritten, is recorded as a labelled overdue-recovery notice.

## Record a failure

The gate does not write the failure registry. Record the defect and its negative test during review. Once the fix has a commit ID, append the resolved row in a follow-up commit in the same review. Never edit an earlier row. Each row uses the AIGGP shape — a unique `FAIL-<id>` `failure_id`, `timestamp`, `category`, `severity`, `error_message`, `root_cause`, `affected_files`, `fix_commit`, `regression_pattern`, `file_glob`, `prevention_rule`, `status`, `evidence` and `spec_path` — plus a `regression_test` naming a local `Class.method` in `tests/test_prevention.py`. `file_glob` is an optional list of file globs scoping where `regression_pattern` is scanned; a row without it does not scan prose files. The file is strict JSONL: one object per line, with no comments and no blank lines. `affected_files` must be a nonempty list of paths; `spec_path` must be a nonempty, existing, repo-relative path; a resolved row's `fix_commit` must be an ancestor of `HEAD`; and `regression_pattern` must be a nonempty regex that does not match an empty line. Malformed field types fail the gate with a named error, never a traceback. A recurrence gets a distinct ID that links to the earlier one; duplicate IDs block the gate. The loop is: capture the failure, state the root cause, write the OpenSpec scenario, add the negative test, scope the gate, record the proof, then review the next similar change.

## Boundaries

The release gate uses no network, CI, cargo, model or device. The full local wrapper still runs the unchanged cargo checks. Neither proves anything about hardware, and neither publishes anything.
