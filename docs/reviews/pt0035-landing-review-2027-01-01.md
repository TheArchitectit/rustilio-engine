# Independent review: push-before-checks gate, PT-0035 (2027-01-01)

Reviewed tip: `ba488d0ff57b7cf0208524281741c4cad08c8352`, base
`062bbc2b8138dd9d5cebe418897206574744ab8c`.

REVIEW PASS — fit to land at ba488d0ff57b7cf0208524281741c4cad08c8352

The reviewer's measured findings, transcribed without altering their substance:

1. The first blocker from the previous review is cleared: the push gate is
   the first action of `check-local.sh`, ahead of the release dispatch, the
   candidate branch, the usage error and every later check; the workflow
   runs it before every later step as well.
2. The second blocker is cleared: the suite has five tests. The reviewer
   removed the ahead-of-remote rule in a private clone and the new test
   failed while the other four passed; restored, all five passed. The test
   attributes its refusal by message, so it cannot pass on the neighbouring
   not-on-any-remote rule.
3. A failed remote-branch query now reports "could not tell" and exits 2,
   as the docstring states; that path is exercised by inspection only, with
   no test simulating the failure.
4. The README release section is byte-identical to the section at the
   `v0.1.0-alpha.66` tag, and the release gate passes.
5. The evidence record states the five measured cases with the rule named,
   the coverage proof, the three paths that run the gate, the correction to
   the tagged note, and a gate-battery line matching the submission.
6. Scope is the ten expected paths, with no engine source change and no task
   box ticked.
7. Tracker and gate-wiring suites pass (20 tests, 115 subtests); strict
   validation reads 64 passed; checksums verify.
8. No host, account, personal path, serial or private address in the diff.

Non-blocking notes from the reviewer: the gate's presence check in
`check-local.sh` would skip the gate silently if the file were removed, the
same pattern the other optional gates there use; the record is dated one day
after the commits it describes; and the exit-2 path has no test.
