# Independent review: MiniCPM5 per-layer quantization types, PT-0034 (2027-01-01)

Reviewed tip: `e45fa256edc95f57587df563b9df392857287b19`, base
`59a6251032144b63e472da62f0e40af9239d1bd4`.

REVIEW PASS — fit to land at e45fa256edc95f57587df563b9df392857287b19

The reviewer's measured findings, transcribed without altering their substance:

1. The blocker from the previous review is cleared: the formatting check
   exits 0 at this tip.
2. The change since the previous tip is the formatted source file, the
   completed evidence record, the new unit test and regenerated checksums;
   the source change is formatting only, with no logic, condition or
   literal changed.
3. The unit test builds a synthetic index with both down-projections at
   each of the two stored types and checks both bind, then at a type the
   file never uses and checks the refusal names the tensor; it passes.
4. The evidence record's defect paragraph names both down-projections,
   both stored types, the first layer the old pin refused, and that the
   refusal came at bind before any tensor byte was read.
5. The change reads each layer's down-projection at its stored type,
   accepts exactly the two types, refuses any other by name inside bind
   (index only), and leaves every other pin untouched.
6. Tracker and gate-wiring suites pass; strict validation reads 64
   passed; checksums verify.
7. The release record has one latest-alpha section and the release gate
   passes with the tagged commit.
8. No host, account, personal path, serial or private address in the diff.

Non-blocking notes from the reviewer: the shared expert's refusal by name
is covered by the success cases but not by its own assertion; the record
is dated one day after the commits it describes; a wrong type still reads
"invalid or missing" for a present tensor.
