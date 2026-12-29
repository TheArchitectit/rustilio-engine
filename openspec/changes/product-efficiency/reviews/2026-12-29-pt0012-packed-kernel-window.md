# Independent review — PT-0012 packed-kernel window

- **Reviewer:** independent session, no writer context.
- **Reviewed revisions:** `8173cdb` (first submission), then `125c267`, then
  `9f195ee` (accepted head).
- **Verdict:** ACCEPT at `9f195ee`.
- **Scope:** the packed Q6_K matvec and fused Q4_0 attention window
  (`src/cuda.rs`, `src/cuda/packed.rs`, `src/cuda/pipeline.rs`,
  `src/cuda/tests.rs`, `src/kv_cache.rs`, `src/kv_cache/blocks.rs`,
  `src/gguf.rs`), the window records
  (`docs/qa/2026-12-29-packed-kernel-window.md`,
  `openspec/changes/product-efficiency/evidence/pt0012-device-q6k.md`),
  `.guardrails/scope.json`, `README.md` and the regenerated spec index.
- **Rounds:** round 1 REJECT at `8173cdb` (release-note row understated the
  before column; six source files over the 500-line hard limit; the record's
  before column mixed epochs unstated; `packed_blocks` did not pin the packed
  length to the declared shape; a Q4_0 layout comment said 32 apart). Round 2
  REJECT at `125c267` on one item (`src/local_chat_api.rs` 1324 against its
  existing override hard 1150). ACCEPT at `9f195ee`.

## What the reviewer verified

- The alpha.46 note cannot be edited in place (immutable tag, and
  check-release compares HEAD's note block against the tag), so the corrected
  numbers ship in `v0.1.0-alpha.47`; the note and status rows read 45.8 s to
  3.4 s and 116.3 s; `check-release.py` passes with count 0 at the tag and 1 at
  HEAD.
- The split is coherent: `kv_cache.rs` 451 plus `blocks.rs` 145, `cuda.rs` 476
  plus `packed.rs` 50, `pipeline.rs` 112, `tests.rs` 82, with `pub(super)`
  wiring that compiles; the four capped families (`gguf`, `lib`,
  `packed_operators`, `local_chat_api`) all sit inside reasoned overrides and
  the framework size gate reports zero hard errors on the window's touched set.
- Both records footnote the epochs their before column mixes.
- `gguf::packed_blocks(rows, cols, packed_len)` rejects a packed length that
  does not match the declared shape; three call sites updated.
- The Q4_0 comment now states the two values 16 apart; the traceability wording
  records a resident packed head on one device and leaves the gather rows
  4.2a.6-4.2a.10 open.

The compile and suite disposition is the writer's battery record at the
accepted head (all pre-gates PASS, cargo rebuild PASS, AIGGP at the documented
six-FAIL baseline); the reviewer re-ran only the read-only release and size
gates. This note is a review record, not a measurement or a release claim.
