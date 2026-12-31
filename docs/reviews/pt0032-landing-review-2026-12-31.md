# Independent review: served measurement instrumentation, PT-0032 (2026-12-31)

Reviewed tip: `f20e8d441205fb8597e8113c9b5a397668ed8c76`, base
`6b9c62887ca05d8fd2c112f75bcad7d6d7576de0`.

REVIEW PASS — fit to land at f20e8d441205fb8597e8113c9b5a397668ed8c76

The reviewer's measured findings, transcribed without altering their substance:

1. Scope: 38 paths under the source, test, QA-document and script
   directories, the manifest, the Cargo features, the generated checksums
   and one limits manifest whose hunks only re-anchor line numbers. No task
   box and no requirement owner changed; the owned requirement's closure
   row stays partial with its verification not run until this partition's
   evidence is reviewed.
2. Opt-in counters: the feature is not a default; without it the counter
   carrier has no state, passes every call through and snapshots a zero.
   The default fixture output is byte-identical to base.
3. Reference arm: one environment variable, resolved once at session start
   before the source is opened; unset selects the batched arm, the two
   named values select their arms, any other value is refused with a named
   message, a build without the feature refuses the variable, and a
   non-UTF-8 value is refused. The arm cannot change per request and no
   reachable path falls back silently.
4. With all features on, 603 tests pass with none failing; the live-lane
   policy suite passes 12; formatting and Clippy with warnings denied both
   exit 0.
5. The manifest has 21 unique rows; the three new rows are opt-in with
   named blockers and carry no device result field; each marker matches its
   row once. The description states it is validated on the CPU suite only,
   with no device, model, served or timing run.
6. The Python suites pass (48 tests, 112 subtests); checksums verify; the
   measurement script is executable and compiles.
7. No host, account, personal path, serial or private address in the diff
   or the commit messages.
8. The gate battery fails the same standing gates at base and at tip; the
   exec-bit failure present at the body commit is gone at the tip.

Non-blocking notes from the reviewer: the test that a build without the
feature refuses the variable is not executed by any gate build, because
the file needs a feature the default set does not enable and the
all-features build compiles the test out, though it passes when run
explicitly; the served test file's traceability marker named the wrong
requirement, which the lead corrected to the owned requirement before
landing; and the body commit's message describes a live-lane check as not
run that in fact passes.
