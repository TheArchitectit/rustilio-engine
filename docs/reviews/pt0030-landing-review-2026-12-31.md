# Independent review: repeated-L6 capture runner, PT-0030 (2026-12-31)

Reviewed tip: `2737447a9ecfc18cf325d6660f3e546c23b5b093`, base
`8c84523f9292903b643d52e01a6424e3aa56d78d`.

REVIEW PASS — fit to land at 2737447a9ecfc18cf325d6660f3e546c23b5b093

The reviewer's measured findings, transcribed without altering their substance:

1. Scope: exactly four paths (the runner at mode 100755, its pin table, the
   native-index record, the generated checksums). No task box is ticked.
   The record adds no result claim: its PASS line is conditional, and its
   status row still reads that no device run exists and device rows are
   `NOT_RUN`.
2. All four required behaviors are present and fail closed: selection by
   module-qualified name on the lib target; three separate assertions for
   one running test, the named test `ok`, and the one-passed count line,
   each printing the observed line and exiting 1; a zero-test match fails
   those assertions even though the harness exits 0; the pinned capture
   set is hashed and compared before any harness call.
3. The pin table mirrors the test's own ten digests and its five-name
   order; the one unpinned line is the unselected-remainder count, which
   is not a captured value.
4. Offline paths, run without a capture tree or a device: no arguments,
   two arguments and a missing root exit 2 with usage; an empty root
   names the 15 missing files and one missing directory and exits 1; a
   fake root with empty files names all ten digest mismatches and exits 1.
   Both capture failures stop before the harness.
5. Static checks: the shell syntax check passes; the shell linter is not
   installed, so that check is `NOT_RUN`.
6. Tracker and gate-wiring suites pass (20 passed, 112 subtests); checksums
   verify (1171 checked); strict validation reads 64 passed, 0 failed.
7. The seven failing gates fail identically at base and tip with the same
   reasons; the one `NOT_RUN` gate has a named blocker.
8. No host, account, personal path, serial or private address in the diff.

Non-blocking note from the reviewer: the body commit's message carries no
slice trailer, following the precedent of the live-lane body commit.
