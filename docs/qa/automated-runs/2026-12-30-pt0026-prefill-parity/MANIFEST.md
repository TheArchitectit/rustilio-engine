# PT-0026 raw-run evidence - manifest

Prepared 2026-12-30 for TK-0128 (raw-sample retention) on partition PT-0026.
This directory holds the sanitized session transcripts behind the measured rows
in `openspec/changes/product-accelerator/evidence/pt0026-batched-prefill.md`.

Scope: it makes the record's quoted rows re-verifiable from the repository. It
proves nothing about a device cell from this repository alone beyond what the
transcript shows - a transcript records what the harness printed, not a re-run.

## What was done

1. The seven session stdout/stderr logs were copied byte for byte and re-emitted
   with personal and machine-identifying path components replaced (categories
   only, listed in each file's header). Every test name, `PREFILL_*` row, exit
   line, timing and count is unchanged; the sanitizer asserts that only lines
   carrying a substituted path may differ.
2. The exact as-run commands were recovered from the session's tool records
   (not reconstructed from memory) and are reproduced below, sanitized, with
   the feature name each revision actually had.
3. Every line the record quotes was checked against these transcripts
   (`verify-quotes.py`): 20 quoted block lines plus 3 inline spans, 0
   mismatches. That count is the record as amended by the same change that
   adds artifact 07; against the unamended record the check is 19 block lines
   plus 3 spans, also 0 missing.
4. Location recommendation and the do-not-commit list are at the end.

Artifact 07 arrived after the first six were prepared, as a late background run
of the same session: both arms plus the reuse control at the revision already
cited for the exactness probe. It is the transcript that carries a
`PREFILL_PARITY_EXACT` row for the CPU arm, so the record's exactness paragraph
now cites it for both arms. Everything the earlier pre-commit check concluded
about the retention gaps still holds except that one point, corrected in
`Verification against the record` below.

## Manifest

`exit` is read from the transcript, not from a retained numeric status: the
harness did not store one for backgrounded jobs, and three of the seven pipelines
ended in `| tail`, which would mask cargo's status in any case. Where the
transcript shows `test result: ok` and no `error:` line the command exited 0;
the one failure row is marked `FAIL`. This is recorded rather than smoothed
over, because a numeric exit is exactly what TK-0128 asks to retain.

| # | Artifact | Record rows it backs | Revision (full SHA) | Revision proof in transcript | Exit | Bytes | sha256 (of the re-emitted file) |
|---|---|---|---|---|---|---|---|
| 1 | `01-device-cell-kernel-controls-and-parity.txt` | `packed_q6k_rows_match_the_cpu_reference`, `packed_q6k_split_reduction_is_repeatable`, the four parity/guard rows, `device_prefill_is_repeatable_within_each_path` | `f9b5d7836f1a6804ab6fbe5145078a2d76a972d2` | yes - `Note: switching to '...'` and the echoed 40-hex rev at line 45 | 0 | 8815 | `d600c01717125f4d673a789b43457d77e092c2563eadd9d5e9a1c4b8fa24d48c` |
| 2 | `02-matrix-device-and-cpu-arms.txt` | the fourteen `PREFILL_PARITY_TILE` rows (7 cuda, 7 cpu) and the `PREFILL_REUSE` row at this revision | `6bbbc2069692524be5ea3b1d35224c8547cb56ef` | yes - `Note: switching to '...'` and the echoed 40-hex rev at line 45 | 0 | 11556 | `4e4fd618c5e742434a9b3e5b9b759e0887742376955471e26fbb627f1f700df5` |
| 3 | `03-reuse-control-isolated.txt` | the second `PREFILL_REUSE outcome=pass runs_per_path=4` row (isolated reuse control) | `84ff196897101467c9f895f8e1ee893cd01cbea9` | **no** - the log has no revision header (see gap G2) | 0 | 1739 | `4af7e6aafb487bdf22e33317e581ebfeab1fd706afc0a609367b1490fad40d72` |
| 4 | `04-device-matrix-and-exactness.txt` | the fourteen tile rows on the device cell at this revision, `PREFILL_PARITY_EXACT backend=cuda inexact_lengths=[]`, the device repeatability control | `c0c88094a10b4f38c577908ebaf624531c52ac41` | **no** - no revision header in this log (see gap G2) | 0 | 5263 | `7d2dc3e561cd8fcab359b51a152aa3a6bcdd0e299a1ae09fc3f0381f7b00b07c` |
| 5 | `05-research-control-cell-kernel-controls.txt` | the research-control-cell kernel-control paragraph (two PASS lines) | none retained (the record already says `[unverified]`) | **no** - no header at all (see gap G3) | 0 | 2081 | `c00c19ad3aaf60af197cc8616d789938b131c4d328fab1c593e37ef41746273e` |
| 6 | `06-same-path-failure-transcript.txt` | the four-line panic quote that opens the root-cause section | `46ba189f01f4c6b78dfb97083d98019da6e9090a` | **no** - no header (the record's known gap G1) | FAIL (`test result: FAILED`, `error: test failed`; cargo would exit 101 - not retained) | 2022 | `24bb90e16ec02bb08998f29529f74a484ca4d7ad82d8099c8eefc1b94bc32f6b` |
| 7 | `07-head-both-arms-and-cpu-exactness.txt` | the seven `PREFILL_PARITY_TILE backend=cpu` rows at this revision, `PREFILL_PARITY_EXACT backend=cpu inexact_lengths=[]`, the seven `PREFILL_PARITY_TILE backend=cuda` rows, `PREFILL_PARITY_EXACT backend=cuda inexact_lengths=[]`, the third `PREFILL_REUSE outcome=pass runs_per_path=4` row | `c0c88094a10b4f38c577908ebaf624531c52ac41` | yes - `Note: switching to '...'` and the echoed 40-hex rev at line 45 | 0 | 11655 | `c20ae13f84de6b60a302e75faf531dd5509787149339f1e399cebb6abaa92e71` |

Every SHA above is a full 40-hex commit id and every one was re-read from the
repository with `git rev-parse` and `git rev-parse --disambiguate` (each
resolved to exactly one object) [measured]. No abbreviated commit id appears
anywhere in this directory: not in a file name, not in a header, not in this
manifest. A citation that cannot be resolved is not a citation. The remaining
hex runs the transcripts unavoidably carry are cargo build-fingerprint
directory names (16 hex, for example in `target/release/build/...`) and the
digits of a printed logit, neither of which names a commit.

Names are revision-free on purpose. An ordinal prefix carries the manifest row
number, so a reader matches file to row without opening it, and the revision
lives in the table and in the transcript body instead of in a path.

Both scripts take their paths on the command line and hard-code none, so they
are safe to commit beside the artifacts. Adding artifact 07 changed exactly two
lines in them, one list entry each: a `JOBS` row in `sanitize.py` and an
`ARTIFACTS` entry in `verify-quotes.py`. No substitution pattern, no header
text and no check was added or relaxed; the raw log was in the same session
directory, so no per-job path override was needed either.

```sh
python3 -B sanitize.py      <session-log-dir>            <this-directory>
python3 -B verify-quotes.py .../evidence/pt0026-batched-prefill.md <this-directory>
```

Rerunning the sanitizer against the same session logs rewrites the same bytes:
the header/footer template and the label in it are part of the script, so the
re-emission is defined rather than a one-off. Re-run 2026-12-30 for artifacts
02-06 after artifact 07 was added: byte-identical, same five hashes as the rows
above [measured]. Artifact 01's raw log is no longer in the session store, so
that one file's header is the only part of this set a rerun cannot re-measure
[measured 2026-12-30: six of the seven sources are present, the first is not].
Artifact 07 itself came from the same session directory through the same
script, one job entry later.

## Commands as run (sanitized)

Substitutions in this section only: `[device-cell]` host, `[checkout]` a build
checkout, `[bundle]` the transferred bundle, `[artifact]` the model GGUF,
`[toolchain]` the Rustup/Cargo home, `[build-dir]` a target directory.

### 1. Device cell, kernel controls and parity

```sh
timeout 1800 ssh [device-cell] 'set -e
rm -rf [checkout]
git clone -q [bundle] [checkout]
cd [checkout]
git rev-parse HEAD                      # echoes the revision printed at line 45
export PATH=[toolchain]/bin:$PATH RUSTUP_HOME=[toolchain]/rustup CARGO_HOME=[toolchain]/cargo \
  RUSTILIO_Q35_MODEL=[artifact] LD_LIBRARY_PATH=/usr/lib/x86_64-linux-gnu CARGO_BUILD_JOBS=1
cargo test --locked --release --features "cuda gguf qwen36-tokenizer" --lib packed_q6k -- --ignored --nocapture
cargo test --locked --release --features "cuda gguf qwen36-tokenizer" --test prefill_batched_parity -- --ignored --nocapture'
```

Release build, artifact named, feature `qwen36-tokenizer` (the name at this
revision). Kernel-control binary ran the test build; the parity binary ran the
four output tests.

### 2. Tile and tail matrix, device and CPU arms

```sh
timeout 3000 ssh [device-cell] 'set -e
rm -rf [checkout]
git clone -q [bundle] [checkout]
cd [checkout]
git rev-parse HEAD                      # echoes the revision printed at line 45
export PATH=[toolchain]/bin:$PATH RUSTUP_HOME=[toolchain]/rustup CARGO_HOME=[toolchain]/cargo \
  RUSTILIO_Q35_MODEL=[artifact] LD_LIBRARY_PATH=/usr/lib/x86_64-linux-gnu CARGO_BUILD_JOBS=1
RUSTILIO_Q35_BACKEND=cuda cargo test --locked --release --features "cuda gguf qwen36-tokenizer" --test prefill_batched_parity batched_prefill_matches_at_tiles_and_tails -- --ignored --exact --nocapture
RUSTILIO_Q35_BACKEND=cpu  cargo test --locked --release --features "cuda gguf qwen36-tokenizer" --test prefill_batched_parity batched_prefill_matches_at_tiles_and_tails -- --ignored --exact --nocapture
RUSTILIO_Q35_BACKEND=cpu  cargo test --locked --release --features "cuda gguf qwen36-tokenizer" --test prefill_batched_parity session_reuse_and_order_leave_each_path_unchanged -- --ignored --exact --nocapture'
```

Three runs in one job: device arm, CPU arm, then the reuse control.

### 3. Isolated reuse control

```sh
CARGO_TARGET_DIR=[build-dir] RUSTILIO_Q35_MODEL=[artifact] RUSTILIO_Q35_BACKEND=cpu \
  cargo test --locked --release --features "gguf qwen-tokenizer" --test prefill_batched_parity \
  session_reuse_and_order_leave_each_path_unchanged -- --ignored --exact --nocapture 2>&1 | tail -8
```

Feature `qwen-tokenizer`: this is the post-rename tree, matching the record's
note that its test code is the matrix test after `1639fe5d74ee1c97d13a12795de62a85e6ee1351`.
Not a device run.

### 4. Device matrix, exactness probe, repeatability, controls

```sh
timeout 1500 ssh [device-cell] 'set -e
cd [checkout]                           # existing checkout, no re-clone
export PATH=[toolchain]/bin:$PATH RUSTUP_HOME=[toolchain]/rustup CARGO_HOME=[toolchain]/cargo \
  RUSTILIO_Q35_MODEL=[artifact] LD_LIBRARY_PATH=/usr/lib/x86_64-linux-gnu CARGO_BUILD_JOBS=1
RUSTILIO_Q35_BACKEND=cuda cargo test --locked --release --features "cuda gguf qwen-tokenizer" --test prefill_batched_parity batched_prefill_matches_at_tiles_and_tails -- --ignored --exact --nocapture
cargo test --locked --release --features "cuda gguf qwen-tokenizer" --test prefill_batched_parity device_prefill_is_repeatable_within_each_path -- --ignored --exact --nocapture
cargo test --locked --release --features "cuda gguf qwen-tokenizer" --lib packed_q6k -- --ignored --nocapture'
```

Three runs again, in that order, and that order is visible in the transcript's
three `running 1 test` / `running 2 tests` blocks.

### 5. Research-control cell - kernel controls

```sh
cargo test --locked --release --features "cuda gguf" --lib packed_q6k -- --ignored --nocapture 2>&1 | tail -20
```

No artifact variable, no tokenizer feature: a different cell and a different
feature set, which is why the record keeps this row separate and floors it at
`[unverified]` for the cell and feature label.

### 6. The same-path failure

```sh
timeout 1800 ssh [device-cell] 'cd [checkout] && export PATH=[toolchain]/bin:$PATH \
  RUSTUP_HOME=[toolchain]/rustup CARGO_HOME=[toolchain]/cargo RUSTILIO_Q35_MODEL=[artifact] \
  LD_LIBRARY_PATH=/usr/lib/x86_64-linux-gnu CARGO_BUILD_JOBS=1 RUSTILIO_PARITY_PROMPT_LEN=1 \
  && cargo test --locked --release --features "cuda gguf qwen36-tokenizer" \
  --test prefill_batched_parity device_prefill_is_repeatable_within_each_path \
  -- --ignored --exact --nocapture 2>&1 | tail -14'
```

This is the as-run form recovered from the session record, so the record's
reconstruction is now confirmed in substance (same test, same feature list, same
`RUSTILIO_PARITY_PROMPT_LEN=1`) and differs only in the transport wrapper and
the `| tail -14`.

### 7. HEAD tree, both arms and the CPU exactness row

```sh
timeout 3300 ssh [device-cell] 'set -e
rm -rf [checkout]
git clone -q [bundle] [checkout]
cd [checkout]
git rev-parse HEAD                      # echoes the revision printed at line 45
export PATH=[toolchain]/bin:$PATH RUSTUP_HOME=[toolchain]/rustup CARGO_HOME=[toolchain]/cargo \
  RUSTILIO_Q35_MODEL=[artifact] LD_LIBRARY_PATH=/usr/lib/x86_64-linux-gnu CARGO_BUILD_JOBS=1
RUSTILIO_Q35_BACKEND=cpu  cargo test --locked --release --features "cuda gguf qwen-tokenizer" --test prefill_batched_parity batched_prefill_matches_at_tiles_and_tails -- --ignored --exact --nocapture
RUSTILIO_Q35_BACKEND=cuda cargo test --locked --release --features "cuda gguf qwen-tokenizer" --test prefill_batched_parity batched_prefill_matches_at_tiles_and_tails -- --ignored --exact --nocapture
RUSTILIO_Q35_BACKEND=cpu  cargo test --locked --release --features "cuda gguf qwen-tokenizer" --test prefill_batched_parity session_reuse_and_order_leave_each_path_unchanged -- --ignored --exact --nocapture'
```

Three runs in one job on a fresh clone of the HEAD bundle, CPU arm first: the
transcript's 2181.79 s / 81.79 s / 147.10 s blocks appear in exactly that
order. Feature `qwen-tokenizer` (the name at this revision), unlike sections
1, 2 and 6. This is the run that prints `PREFILL_PARITY_EXACT` for both arms at
zero tolerance, so the record's exactness paragraph cites it for the device
cell and the CPU oracle alike.

## Revision provenance

G1. The same-path failure recording - no header in the transcript; the record
    already states this gap. The as-run command is now recovered (above); the
    revision rests on the session record's own attribution, not on the log.
G2. The isolated reuse control and the device matrix - these two transcripts
    carry no revision line. For the device matrix the checkout identity is
    closed by a sibling retained log in the same session (a `git rev-parse HEAD`
    run in the same checkout minutes earlier printed the same revision), so the
    attribution is [inferred, strong] rather than [measured in this file]. For
    the isolated reuse control the revision is the record's assertion about a
    working tree with an uncommitted README edit; nothing in the log bounds it.
    A one-line `git rev-parse HEAD` in the job would have removed this gap -
    recommend it for every future cell job.
    Artifact 07 narrows this for the device matrix: it is the same revision,
    the same test binary and the same fifteen-row device output with a measured
    header, so the row values are now [measured] at c0c88094a10b4f38c577908ebaf624531c52ac41
    even though artifact 04's own header stays lost.
G3. The research-control transcript has no header, no revision and no feature
    echo beyond the compile lines. Its feature set is inferable from the build
    (no tokenizer crate) but not stated; the record keeps it `[unverified]` and
    that is correct.
G4. The isolated reuse control at 84ff196897101467c9f895f8e1ee893cd01cbea9 stays
    the only artifact whose revision nothing in the file bounds - but the
    control it exercises is now measured at 07's c0c88094a10b4f38c577908ebaf624531c52ac41 as well,
    so the control's [measured] status no longer depends on that attribution.

None of these gaps affects a quoted row: the rows themselves are verbatim, and
the ambiguity is about which revision printed them, which is exactly how the
record already labels it.

## Verification against the record

Run from this directory: `python3 -B verify-quotes.py`. Result:

- 20 quoted block lines matching the run-output pattern (14 tile rows, the two
  reuse rows, the two exactness rows, and the panic quote's `thread`, `test`
  and `note` lines) plus the panic quote's continuation line and 3 inline
  `PREFILL_*` spans: **0 missing**, 24 quoted spans resolved [measured
  2026-12-30, against the record as amended by the same change]. Against the
  unamended record the same check is 23 spans, also 0 missing - the one added
  span is the `backend=cpu` exactness row.
- The panic quote's 4 lines resolve in the same-path failure transcript.
- The fourteen tile rows resolve in the matrix transcript; the cuda seven also
  in the device-matrix and HEAD-both-arms transcripts, and the cpu seven also
  in the HEAD-both-arms transcript (the same matrix at the later revision) - the
  record's attribution to the matrix revision is correct and the duplicates are
  expected.
- `PREFILL_REUSE outcome=pass runs_per_path=4` resolves in three transcripts
  (matrix, isolated reuse and HEAD both-arms), matching the record's "passing
  independently at two builds" and strengthening it to three retained runs.
- `PREFILL_PARITY_EXACT backend=cuda inexact_lengths=[]` resolves in the
  device-matrix and HEAD-both-arms transcripts; `PREFILL_PARITY_EXACT
  backend=cpu inexact_lengths=[]` resolves **only** in the HEAD-both-arms
  transcript [measured 2026-12-30]. The earlier pre-commit note that no
  CPU-arm exactness row was retained is superseded by artifact 07.

No correction items for content. Three wording items the record may want to
update once these files are committed:

1. The "reconstructed" qualifier on the failure-command reconstruction can be
   dropped in favour of a citation to this transcript and the recovered
   command.
2. The seven `cuda` `PREFILL_PARITY_TILE` rows are byte-identical between the
   two device revisions (the CPU seven ran only at the matrix revision); the
   record currently reads as if the matrix ran once. The device arm ran twice,
   which strengthens the row - worth one clause.
3. The exactness paragraph cites the device cell only; artifact 07 shows the
   same zero-tolerance row for the CPU oracle in the same run. Stating both is
   supported by retained bytes and by nothing else in the record.

## Gates run against this payload

Run the way a push would see it: a scratch tree from `git archive HEAD`, the
ten files above placed in this directory, and the record amendment staged as a
second commit, so the push scope and the tree scope are both exercised
[measured 2026-12-30]. Every cargo run below used a target directory of its
own, created empty for that tree; a reused target directory reports a stale
test binary and is not evidence.

- `topology_hygiene.py --range <base>..HEAD` (the push scope) with a class
  deny-list (home paths, private mounts, RFC1918 ranges, PCI addresses, serial
  markers, ssh targets, toolchain homes, account names, internal DNS suffixes,
  GGUF paths): OK, 11 inputs over the payload commit (10 added files plus the
  commit message) and 2 over the record commit, no matches. The same list and
  the same commit messages scanned separately as messages: OK. A full-tree scan
  with that list does report 139 findings, all of them pre-existing lines
  elsewhere in the tree - none in this directory, and the pristine HEAD tree
  reports the same pre-existing set.
- A planted-disclosure control on the same list fails as it must (9 rules fire
  on the planted lines), and the repository's placeholder deny-list fixture
  values produce no match on the same control, so the gate is not vacuous.
- `check_charset.py`: OK on the payload (21 tracked text files in a
  payload-only tree: the ten here plus the copied guardrail lists). A
  tree-wide run fails on an unrelated pre-existing HEAD defect
  (`openspec/changes/product-loopback/evidence/p21b/02-suite.txt`, doubled
  ellipsis substitution artifact) with or without this payload - reproduced on
  a pristine HEAD tree.
- `secret-scan.sh --repo . --tree` (gitleaks): OK, 0 findings over the payload.
  Tree-wide it reports one pre-existing finding outside this directory
  (`openspec/changes/product-loopback/contracts/`), which also reproduces on
  pristine HEAD.
- `cargo test --test citation_policy`: 4 of 4 pass with this directory and the
  amended record in the tree; every commit id in the manifest table is full
  40-hex and the record's new exactness line adds none.
- `cargo test --test evidence_envelope_policy`: 3 of 3 pass. Its surface is
  `docs/qa/*.md` non-recursively, so this subdirectory is outside it - the
  comparable checks here are topology_hygiene and the personal-path sweep in
  the audit note.

`sanitize.py` carries the sanitizer's own match patterns as regex sources, so
the path shapes `/mnt/` and `/home/` appear in it. They are class patterns
followed by a character class, not values, and no gate in the tree matches
them; a deny-list written as a bare literal string would, and that is the
review point rather than a defect.

## Where these files should live, and what it costs

Two candidates, with the different counting consequence each one has.

**A. `docs/qa/automated-runs/` - the exempt location.** The directory does not
exist at HEAD (`git ls-tree HEAD docs/qa/` lists 24 notes, no subdirectory), so
creating it is a one-line first commit. `docs/RELEASING.md:11` says "Only
automated logs confined to `docs/qa/automated-runs/` and README-only changes
confined to the release block are exempt", and `scripts/check-release.py`
implements it as: a commit is exempt when every changed path starts with
`docs/qa/automated-runs/` (`AUTOMATED = "docs/qa/automated-runs/"`, the
`all(path.startswith(AUTOMATED))` branch). Consequence: a commit that touches
**only** this directory does not consume one of the window's 5 change slots
(`max_changes: 5` in `scripts/release-policy.json`); mixing in any other path -
including the evidence record that cites them - makes the whole commit count.

**B. `openspec/changes/product-accelerator/evidence/` - next to the record.**
Consequence: it is ordinary documentation, so every commit that adds it counts
as a change in the release window. It also ages out with the change directory.

Recommendation: **A, `docs/qa/automated-runs/`,** with the record linking to it.
Reasons, in order:

1. `docs/RELEASING.md:11` names automation logs outside this directory as not
   exempt. These are automation logs; keeping them where the rule expects them
   keeps the cadence honest without a reviewer having to argue about it.
2. It costs no release slot, and the record's own edit can land in a separate
   commit that pays its slot once.
3. The evidence directory is the argument; `docs/qa/` is the raw material. The
   repo already separates them for every other window (24 notes there cite runs
   whose logs were never retained - this is the first retention, so set the
   convention now).

Layout:

```
docs/qa/automated-runs/2026-12-30-pt0026-prefill-parity/
  MANIFEST.md
  01-device-cell-kernel-controls-and-parity.txt
  02-matrix-device-and-cpu-arms.txt
  03-reuse-control-isolated.txt
  04-device-matrix-and-exactness.txt
  05-research-control-cell-kernel-controls.txt
  06-same-path-failure-transcript.txt
  07-head-both-arms-and-cpu-exactness.txt
  verify-quotes.py
  sanitize.py
```

Ship `sanitize.py` and `verify-quotes.py` with the payload so the next window
can reproduce the redaction and the quote check instead of re-inventing them;
both are offline, take every path as an argument, and hard-code no machine path
other than the sanitizer's own class patterns.

## Do not commit

- **The unsanitized session logs themselves.** They carry the account name in
  build-checkout paths, the shared workspace path, and the model artifact's
  absolute path on a private mount. Only the sanitized copies belong in the
  tree; the originals stay in the session store.
- **The absolute model artifact path and its mount.** Not in any of the seven
  transcripts after sanitization, and it must not be pasted into the record,
  an issue or a commit message. The record's `sha256sum` identity for the
  artifact is fine; the path is not.
- **Host names and the ssh inventory.** The commands above ran over `ssh` to a
  named host with a named per-run checkout. Host, account and bundle paths are
  substituted here; they must not be reintroduced when these commands are
  pasted into a document.
- **`CARGO_TARGET_DIR` / `RUSTUP_HOME` / `CARGO_HOME` session paths** and the
  `.cargo` bin path - replaced with `[build-dir]` / `[toolchain]` above.
- **The `(225378)` thread id** in the panic quote, if a reader is tempted to
  treat it as a PID: it is a thread id and is kept only because the record
  quotes the line byte-exactly. Do not add surrounding process or host detail.
- **Device identity.** No serial, PCI address, driver version or GPU model
  appears in these seven logs, and none should be added when citing them: the
  product-cell and research-control-cell rows are separate gates, and a cell
  descriptor is exactly the kind of topology the documentation rules keep out.
