# Independent review — PT-0022 MiniCPM5 routed experts

- **Reviewer:** independent session, no writer context.
- **Reviewed revisions:** `52742ec` (round 1), `97d4c6a` (round 2), then
  `3f35959` (accepted head).
- **Verdict:** ACCEPT at `3f35959`.
- **Scope:** `src/minicpm5.rs`, `tests/minicpm5.rs`, the `src/lib.rs` module
  declaration, `scripts/minicpm5-layer-oracle.py`, the requirement spec and its
  closure rows, the real-range evidence record, the two `requirement-tasks`
  rows, the provenance section and the checksum manifest.
- **Rounds:** round 1 ACCEPT at `52742ec` with one medium evidence-envelope
  finding (the oracle lived only on the authoring host) plus two low
  traceability findings and one nit; round 2 ACCEPT at `97d4c6a` with two nits
  (the reproduction command lacked its redirection; the oracle holds the pack
  resident); ACCEPT at `3f35959`.

## What the reviewer verified

- The gating matches `design.md`: selection score `sigmoid(logit) + bias`,
  top-16 descending with ties toward the lower id, mixture weights from the raw
  sigmoids normalized over the selection, the routed sum scaled by
  `expert_weights_scale` and the shared expert added after the scale,
  activation `silu(gate) * up`.
- The per-expert row spans are right for expert-major GGUF rows: `id * inner`
  rows of `hidden` for gate/up and `id * hidden` rows of `inner` for down, both
  confirmed against an independently parsed header of the pinned pack.
- The metadata and tensor expectations in `bind` hold for the pack (arch
  `minicpm5_moe`, hidden 2048, inner 512, 160 experts, top-16, scale 3.66, one
  dense block, gating function 2), and the eight touched layer-1 tensors cover
  exactly the recorded byte range `437,327,392..767,056,032`.
- The test tolerances match the evidence (max error 8.23e-7 against 1e-3 atol /
  1e-4 rtol; weights 2e-4/2e-4), the cover refuses reads outside the pinned
  ranges, and the largest-magnitude guard is present.
- Both `requirement-tasks` rows carry the `sha256` of the committed spec; the
  provenance section cites the upstream commit and every backticked hex token is
  40 characters.
- The in-tree oracle is stdlib only, its digest reproduces the pinned
  `out_sha256`, and its JSON matches the contract the test consumes. The writer
  re-ran the tracked oracle from its committed path and reproduced
  `be14512b03f17dff6cac79c87fb118a8df35a18074951df1e63ad652de5fe7ac`; the
  reviewer took that re-run as the writer's record rather than repeating it
  beside an active battery on the 15 GB host.
- Size limits: `src/minicpm5.rs` 281 (soft 300), `tests/minicpm5.rs` 84, the
  touched `src/lib.rs` inside its existing override, the oracle 276 lines.

`check-openspec-sync.py` and the checksum manifest verify PASS at the accepted
head; `spec_index.py --check` fails at the repo-wide baseline of packages that
lack provenance sections, and `minicpm5-packed-moe` is not among the findings.
The compile and suite disposition is the writer's battery record at the code
under review; the reviewer ran no cargo or rustc. This note is a review record,
not a measurement or a release claim.
