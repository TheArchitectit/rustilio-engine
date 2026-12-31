# Independent review: Bienenelfe layout and device proof, PT-0033 (2027-01-01)

Reviewed tip: `c2e48c403a76e83a7724e399c06936f0f1f56dfd`, base
`04a2f57ebf93f629ac20460cc4d2be0a80eca564`.

REVIEW PASS — fit to land at c2e48c403a76e83a7724e399c06936f0f1f56dfd

The reviewer's measured findings, transcribed without altering their substance:

1. The first finding from the previous review is cleared: the shared
   expert's down-projection is pinned through the same closure as every other
   tensor, with its name, its type and its shape checked; no direct index
   into the tensor map remains anywhere in the file. Pin coverage is 18
   tensors per layer across 50 layers plus 3 global tensors, 903 in all,
   matching the record. The five layout tests pass, and the new test covers
   three refusals on the shared down-projection: a wrong type at the same
   byte size refused by the layout pin by name, a wrong shape refused one
   step earlier by the file reader, and an absent tensor refused as missing
   rather than reached by a panic.
2. The second finding is cleared: the evidence record's header no longer
   claims a CPU-only run above a device table, it names the tip it is read
   back at instead of a commit outside the branch, and it states why the
   device digits equal the CPU digits and what the device run therefore
   shows. Both unproven rows stay not run with named blockers.
3. The third finding is cleared: the layout's doc comments say the value
   and down types are read from each layer's own tensor and not set by
   attention class.
4. The documentation alignment is sound: eighteen documents changed, each
   keeping its measurements and changing only the statement of what
   validates a model. No gate row, test, live-lane row or requirement was
   removed or weakened. The history records are untouched, and the one
   change under the QA notes is a single sentence in an undated ruling note,
   with no measurement touched.
5. The formatting check and Clippy with warnings denied both exit 0.
6. The tracker and gate-wiring suites pass with 115 subtests; every Python
   floor passes with no failure, which also confirms the earlier correction
   that removed a Rust test from the Python registry; strict validation
   reads 64 passed; checksums verify.
7. The release record has one latest-alpha section and the release gate
   passes; the tag points at the reviewed commit.
8. Scope is the adapter, its tests, the oracle, the evidence record, the
   three rule documents, the eighteen aligned documents, the release record
   and the checksums. No other engine source, and no task box ticked.
9. No host, account, personal path, serial or private address in the diff.

Non-blocking notes from the reviewer: the evidence record now names no
commit at all, so a reader resolves "the tip submitted for review" from the
branch; and one gap-register line still says "CPU oracle" where the plan now
says "independent oracle".
