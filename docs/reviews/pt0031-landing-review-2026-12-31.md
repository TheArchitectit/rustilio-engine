# Independent review: chat dialect and tier plan fixes, PT-0031 (2026-12-31)

Reviewed tip: `ed2259347ff6046b870c0a8134301b29ccecd522`, base
`a926ec4cb0f1d11a345e9bf76fc9dbf3b7cc8418`.

REVIEW PASS — fit to land at ed2259347ff6046b870c0a8134301b29ccecd522

The reviewer's measured findings, transcribed without altering their substance:

1. Scope: 20 files. The chat-dialect change (a family dialect value with a
   checked binding, each adapter owning its architecture string, template
   digest and stop row, the renderer holding a dialect reference only);
   the tier-plan change (device bytes known or unknown, threshold as the
   sum of admitted budgets, bounded summing segments) with its tests; the
   new record; two manifest-bound files changed only in the two line
   numbers the moved code requires; generated checksums. No task box is
   ticked and no requirement owner changed.
2. All three tier-plan scenarios are asserted by a test: an undeclared
   device set prints a dash and never a zero and admits no device bytes;
   the reject threshold equals the sum of the admitted tier budgets, the
   plan's own threshold admits the set it declares, and a placement over
   the declared set is refused naming the tier; segments short by one
   byte, over by one, larger than the artifact, or leaving no room are
   each refused. The residency suites pass 22 tests, and the placement
   suite 3 more when its feature is on.
3. Chat rendering: with all features on, 586 tests pass with none
   failing; the rendered-prompt contract passes; the dialect literals are
   moved verbatim; the six refusal texts changed only their wording and
   nothing pins them; the old binding call is gone and the renderer module
   holds no architecture string, digest, stop row or end-of-text id.
4. Formatting and Clippy with warnings denied both exit 0.
5. The record's measured row count is stated as 18. The reviewer found
   five abbreviated commit references in it, a known standing style
   rather than a new regression, and reported them as a follow-up. The
   lead repaired four of them to full-length ids before landing and
   marked the fifth, which resolves to nothing in this repository's
   history, as unresolvable in the record itself.
6. Transport contract 28 passed; tracker and gate-wiring 20 passed with
   112 subtests; checksums verify.
7. No host, account, personal path, serial or private address in the diff.
8. The seven failing gates fail at base as well; the proof-gate drift count
   grows with the new record and the ledger is to be rebuilt at landing.

Non-blocking notes from the reviewer: the segment test file runs no tests
unless its feature is enabled; the proof-gate drift must be rebuilt at
landing.
