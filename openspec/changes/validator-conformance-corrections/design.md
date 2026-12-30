# Design: validator-conformance corrections

## D1 — Closure rows live inside their requirement block

The validator's remedy for the 39 warnings is to move `## Closure` out of the
delta surface. The constraint that shapes the move: `implementation_audit.py`
parses closure rows with a whole-text regex
(`^\| <id> \| <STATE> \| <impl> \| <ver> \|`, `implementation_audit.py:49-51`),
so the rows must remain markdown table rows containing the requirement id —
their position in the file does not matter. Verified: a row table placed
directly under its `### Requirement:` block matches.

The move therefore dissolves each `## Closure` section and places each row in a
`#### Closure` mini-table under the requirement it describes, keeping the row
shape byte-for-byte. The section heading disappears (that is what the validator
objects to); the rows and their cells stay. `openspec/STATE-VOCABULARY.md`'s
sentence that expects the table in the delta's `## Closure` section is updated
to name the new home.

Edge case: a `## Closure` row for a requirement defined in ANOTHER package
(two renditions of `gate-int-05` exist) moves to wherever that row's id is
defined in the file being edited; if the file defines no such requirement, the
row moves to the package's `design.md` with a pointer (the validator's second
named remedy).

## D2 — Long requirements shed examples into scenarios

The 34 warnings name requirements whose text exceeds 500 characters. The
remedy's preferred branch ("move examples and edge cases into scenarios") needs
no new ids; the splitting branch would mint ids and id naming is a pending
owner decision (review issue 18). Therefore: examples, edge cases and quoted
outputs move into `#### Scenario:` blocks under the same requirement; the SHALL
sentence keeps exactly its force. Where the text is long because it states two
independent behaviors, the case is named in the task list as `SPLIT-NEEDED` and
left for the owner rather than minting an id.

### P0.3c scope

PT-0028 owns the structural correction only. The scope generator binds the
two target IDs to their actual files and SHA-256 digests, separately from
canonical ownership. TK-0132 targets `product-loopback-08` (PT-0006);
TK-0133 targets `qwen36-local-chat-api-02` (no prior runtime partition).
TK-0134 records validation. Citation-policy code and unrelated review edits
are outside this scope.

The target digests bind the **before** bytes at the registry revision
`27f354827527ca142745040ea62ea8688a3e2c60`. Evidence records the after
bytes. Regeneration verifies target markers but never substitutes the
edited file for a claimed input. Existing task states, titles and binding
hashes are historical inputs, not current proof. The maintainer may refresh
an individual binding only through a separately reviewed scope change after
its holder releases the claim; this includes PT-0016. The generator needs
full history and reports NOT_RUN if the input revision is unavailable.

## D3 — Size findings: one reasoned override, two splits

The size policy (`regression_sizes.py`) distinguishes hard limits (blocks when
the diff touches the file) from pre-existing oversize (warning), and provides
reasoned per-file overrides (`gate_common.load_size_overrides`).

- `scripts/slice_ledger.py` (521 vs 500): the porting spec constrains the tool
  to ONE stdlib file ("One stdlib file. rustilio gets it first"), and its bytes
  were verified against the appendix hash when created. Splitting it breaks the
  porting constraint; compacting it silently rewrites a verified artifact. A
  reasoned size override (500 -> 525) with that reason is the honest fix, and
  the override is the mechanism the policy provides.
- `src/local_chat_api.rs` (1153 vs its 1150 override): 3 lines over an override
  that already exists. Either the module sheds three lines of real debt (the
  preferred fix) or the override is raised with a reason; the task records which
  was done and why.
- `tests/preflight.rs` (506 vs the limit applied to it): split the oversized
  test module at a natural seam (the coverage map at the top already names the
  requirement groups) or trim; tests are not behavior, so splitting is safe
  there.

## D4 — Archive-refused deltas

Five deltas carry MODIFIED operations against specs that do not exist at HEAD
(`gate-integrity`, `local-chat-api`, `alpha-releases` in `orev-ruling-bindings`,
`device-qualification` in `device-parity-window`, and the
`nvrtc-generation-selection` rendition in `nvrtc-pin-first-only`). Archiving
would refuse them. (An earlier count of four missed the `alpha-releases`
rendition; the pinned validator names five.) Each is
dispositioned in its own task: where the requirement text is new in substance,
convert the operation to ADDED (same id, same text); where the target genuinely
exists elsewhere, record the pairing. No requirement text changes.

## D5 — Validation of record is the pinned CLI

Evidence lines for this package name the validator version
(`/tmp/openspec143`-style pinned 1.14.3 or the fleet image's `openspec`). A
local `openspec --version` reading 1.13.2 is not evidence for this package.
The task list includes a check that the pinned version is what ran.
