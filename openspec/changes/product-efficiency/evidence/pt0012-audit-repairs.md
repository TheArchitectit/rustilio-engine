# PT-0012: post-land audit repairs for the PT-0011 tier-plan landing

The post-commit audit of `43a45a2` (the PT-0011 landing and its accepted review)
raised six findings. This record carries the corrections. It is a record-only
and library-test repair: no device run, no throughput number and no quality
claim is made here.

## Findings and corrections

| Finding | Correction |
| --- | --- |
| F1 the corrected read-ahead wording stopped at the evidence record; the alpha.43 release record in `README.md` still carries the earlier description | The corrected wording goes into the **next** release record. The alpha.43 tag and its record are not amended: a published tag is never rewritten. |
| F2 the evidence record claimed an oversized artifact is bypassed | The record now says the threshold is a declared artifact-size figure: no code compares the artifact against it, no bypass counter is reported, and an oversized artifact's ordinary-sized reads still fill and evict. |
| F3 the spec closure rows still said NOT_RUN / RECORD for product-efficiency-04 and -05 | Both rows are PARTIAL with the implementation path, the wiring file, the evidence record and the review note named, and the remaining NOT_RUN work listed. No task row is ticked. |
| F4 the review note said the two requirements were held | It says requirements touched, partially, and names what stays open in the evidence. The round-1 finding split is restated as R-01..R-04 code, R-05..R-10 carried as notes. |
| F5 `src/residency.rs` was 527 lines against the 500 hard limit | Split into `src/residency/mod.rs` (467 lines when split; 472 at the resubmission head) and `src/residency/reader.rs` (72 lines); the public surface is unchanged (`mod reader; pub use reader::CachedReader;`). The review note's scope names both paths. |
| F6 the round count in the record did not match the review history | Round 1 REJECT, round 2 REJECT (narrow), round 3 PASS at `9844e6a`; the record and the review note agree. |

`src/lib.rs` at 518 lines when this record was written (532 at the resubmission head) is pre-existing oversize debt this diff does not
touch; the size gate reports it as a warning, not a block, and its split is a
separate follow-up.

## Gates at the submitted head

- `cargo fmt --check`: clean.
- `cargo clippy --locked --all-features --all-targets -- -D warnings`: clean.
- `cargo test --locked --all-features residency`: 12 passed, 0 failed.
- `regression_check.py --all`: `regression OK`, 0 scope gaps; every hard-limit
  breach reported is pre-existing and untouched by this diff.
- Proof ledger rebuilt at the submitted head from the local overlay: proven
  rows move 129 to 132. Two of the three are this slice's
  product-efficiency-04 and -05 (the markers now sit in
  `src/residency/mod.rs`, whose hashes the rebuild binds to the committed
  files). The third, product-loopback-05 (`tests/test_text_contract.py`, a file
  this commit does not touch), flips because the newer overlay discovers its
  marker; it is disclosed here rather than hidden. The `--check` failures
  remain the pre-existing unproven rows and the gap manifest.

## What this does not show

- `NOT_RUN`: any device effect. This branch changes records and file layout
  only; the tier-plan behaviour is what PT-0011's evidence describes.
- `NOT_RUN`: the F1 release-record correction, which lands with the next
  release, outside this record.
