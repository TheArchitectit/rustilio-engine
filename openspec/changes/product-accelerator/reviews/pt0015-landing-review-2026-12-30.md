# Landing review — PT-0015 calibration parity and fit, rebased branch

- **Reviewer:** independent session, no writer context.
- **Reviewed revision:** `ff82d86b953b1d7fa138e233a8a33e1afadea993` on
  `work/2026-12-29-pt-0015-a9ada7a4ab5a`. This record's first pass was written
  pre-rebase at 0ddec77f85ad71d1625fb19cde4d71edecd5157e, which is replayed as
  this commit; every first-pass citation below names the replayed object.
- **Base:** `origin/main` = `dd6e7226a1da5d105b0a1b6a5db3477abe6a272b`
  (merge-base equals the base: the branch is a linear rebase, every commit has
  one parent, and no tag is reachable from any commit in
  `origin/main..HEAD`).
- **Verdict:** REVIEW FAIL. Two blocking findings: a red topology-hygiene gate
  on the tree and a stale proof-ledger digest for this partition's own rows.
  Both are small, mechanical fixes.

## 1. Scope

`git diff --stat origin/main...HEAD`:

```text
 .guardrails/openspec-proof-ledger.json             |  44 ++-
 docs/MODEL-CANDIDATES.md                           |  12 +
 docs/claude-code.md                                |   7 +
 docs/qa/2026-12-30-runner-scratch-sweep.md         |  89 +++++
 .../evidence/pt0015-calibration-backend-ruling.md  |  19 ++
 .../evidence/pt0015-calibration-parity.md          | 184 ++++++++++
 .../reviews/pt0015-calibration-parity.md           |  59 ++++
 .../specs/accelerated-inference/spec.md            |   4 +-
 .../reviews/pt0023-models-route.md                 |  12 +
 tests/calibration_parity.rs                        | 370 +++++++++++++++++++++
 10 files changed, 792 insertions(+), 8 deletions(-)
```

The PT-0015 requirement rows are `product-accelerator-10` (the partition's own
harness row) and `product-accelerator-13` (the tri-state / BEHAVIOR-PENDING
row); both are edited in place with `RECORD` state and a `NOT_RUN` verification
that names the harness and the evidence note, and main's
`product-accelerator-18` section is intact at spec.md:144-171 — the union of
this partition's rows with main's newer section holds.

| Path | In PT-0015 scope? |
| --- | --- |
| `tests/calibration_parity.rs` | yes — the partition's implementation |
| `evidence/pt0015-calibration-parity.md`, `evidence/pt0015-calibration-backend-ruling.md` | yes — the partition's evidence and its owner ruling |
| `reviews/pt0015-calibration-parity.md` | yes — the partition's earlier review record |
| `specs/accelerated-inference/spec.md` (-10, -13 rows) | yes — the two closure rows |
| `.guardrails/openspec-proof-ledger.json` | yes — derived rebuild, diff touches only ledger entries |
| `docs/MODEL-CANDIDATES.md`, `docs/claude-code.md`, `reviews/pt0023-models-route.md` | in scope by declaration — the three further owner notes the earlier review listed as riding this branch; not re-opened here |
| `docs/qa/2026-12-30-runner-scratch-sweep.md` | **no** — a CI-lane operation record, added after the earlier review, unrelated to calibration (finding F3) |

No path outside the declared set appears and no ignored private path entered the
tree. No task box is ticked and no status column is edited.

## 2. Gates, run fresh at `ff82d86b953b1d7fa138e233a8a33e1afadea993`

Clippy (`CARGO_TARGET_DIR=<worktree>-review-target
cargo clippy --locked --all-targets --all-features -- -D warnings`):

```text
    Checking rustilio-engine v0.1.0 (<worktree>)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 15.35s
```

Clean; no warning line and exit 0.

Tests (`cargo test --locked --all-features`):

```text
90 suites; test result lines with 0 failed: 90/90
passed 551, failed 0, ignored 133
```

The new suite's two tests are correctly inert without an artifact:

```text
running 2 tests
test the_device_reproduces_the_reference_within_the_declared_tolerance ... ignored, requires RUSTILIO_CALIBRATION_MODEL and a qualified stock-device cell; not a bare host
test the_pinned_reference_reproduces_from_the_artifact ... ignored, requires RUSTILIO_CALIBRATION_MODEL to name the pinned Q6_K artifact
```

Release cadence (`python3 -B scripts/check-release.py`):

```text
FAIL: cadence overrun: count=14 since v0.1.0-alpha.57 reached limit=5; create v0.1.0-alpha.58 now, without rewriting history
```

That is the expected O-REV-5 overrun and nothing else: no tag-lineage error is
reported, and `v0.1.0-alpha.57` is the newest tag reachable from HEAD.

Product plan (`python3 -B scripts/check-product-plan.py openspec/changes/product-accelerator`):

```text
ERROR TRACE_MISSING_REQ      traceability.md: requirement not named: The two driver arms never cross-credit
ERROR TRACE_MISSING_REQ      traceability.md: requirement not named: Device parity is judged within a predeclared tolerance
16 error(s), 0 warning(s)
```

The standing sixteen, none of them on a row this branch edits.

Citation policy (`cargo test --locked --test citation_policy`):

```text
running 4 tests
test detector_rejects_an_abbreviated_pin_and_accepts_a_full_one ... ok
test provenance_manifest_pin_columns_are_full_sha ... ok
test provenance_and_device_records_cite_no_abbreviated_sha ... ok
test no_abbreviated_sha_is_offered_as_a_pin ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.10s
```

The abbreviated-SHA failure seen on the runner-sweep record is fixed.

Topology hygiene (`scripts/topology_hygiene.py --tree`, deny-list outside the
tree, external-only mode):

```text
[topology] scope: tree; 1144 input(s); 7 rule(s)
[topology] FINDING rule=host docs/qa/2026-12-30-runner-scratch-sweep.md:65 [tree]
[topology] FINDING rule=host docs/qa/2026-12-30-runner-scratch-sweep.md:86 [tree]
[topology] FINDING rule=host docs/qa/2026-12-30-runner-scratch-sweep.md:87 [tree]
[topology] FINDING rule=runner docs/qa/2026-12-30-runner-scratch-sweep.md:84 [tree]
[topology] FAIL: 4 finding(s); values are withheld
```

`--range dd6e7226..HEAD` reports the same four, all introduced by commit
`ff82d86b953b1d7fa138e233a8a33e1afadea993`. Commit messages are clean (`--message-file`: no deny-list
matches). See F1.

Proof gate (`openspec_proof_gate.py --check`), this head against the same run at
`origin/main`:

```text
branch HEAD:  openspec-proof: hash-drift (28) … accelerated-inference/product-accelerator-02, accelerated-inference/product-accelerator-10 …
              HARD GATE FAILURE — 145 proof failure(s)
origin/main:  openspec-proof: hash-drift (25) … not-in-ledger (4) … unproven (115)
              HARD GATE FAILURE — 145 proof failure(s)
```

The gate is red at the base too (145 failures at both heads), so its failure is
not attributable to this change; the *composition* is: the branch's own two rows
now carry a drift the base did not. See F2.

Static records: `scripts/check-openspec-sync.py` OK (22 checked),
`scripts/check-gate-lines.py` PASS (7 matcher cases), `evidence_claim_check`
OK, `spec_traceability` OK with 116 advisory uncovered.

The mandatory nvdriver source gate is not engaged by this revision: nothing in
the diff touches the nvdriver or alternate-driver track — the only related text
is the calibration evidence note citing the already-landed driver-support
window record as a prerequisite source. No nvdriver identity is claimed or
relied on anywhere in this record.

## 3. PROC-11 — the merge commit's measured claims re-read against disk

`78fbfd92dbc92bb20ca2fb5b34fc2ad57de7faf3` (the pre-rebase merge commit
06185681f08297c9431339afe6b57f507414651d, replayed as this one) claims: `tests/calibration_parity.rs:1` gates on the renamed feature;
clippy clean; "90 suites, 551 passed, 0 failed"; auto-merge with no conflict.

- Disk at `78fbfd92dbc92bb20ca2fb5b34fc2ad57de7faf3` and at the tip: line 1 is
  `#![cfg(all(unix, feature = "gguf", feature = "qwen-tokenizer"))]`; a grep for
  the old spelling over `*.rs` and `*.toml` returns no line.
- Clippy: reproduced clean (section 2).
- Suite counts: reproduced exactly — 90 suites, 551 passed, 0 failed, 133
  ignored.
- Parent count of `78fbfd92dbc92bb20ca2fb5b34fc2ad57de7faf3` is one; no second parent carries a release tag.

Verified.

## 4. The earlier ACCEPT note and its two stale findings

`reviews/pt0015-calibration-parity.md` is not edited by this review; it is read
as history. It no longer describes the landing tree truthfully:

- It accepts at `86af5c6234d0f434c06105f54f1328cc19bcc726` and claims the
  "main-first merged head `6ad26896bc0a2f897df2aa7bf62ee33d191e6ad1`" carries
  identical code. Both commits exist in the object database but neither is an
  ancestor of the landing head (rebase). The `86af5c6..HEAD` delta for the test
  file is formatting (rustfmt, `947b4a534249e0d1552b76c73359ca41890e3e1d`; the
  pre-rebase rustfmt commit on the reviewed line, 19d67f6, is replayed as this
  one), the feature rename, one elided
  lifetime and one removed import — no semantic change — but the note's own
  claim of identity is now false and its ACCEPT is scoped to revisions this
  branch no longer reaches.
- It records `check-product-plan.py` "red with 59 pre-existing errors"; the
  current count is 16. Stale count.
- Its scope list predates the runner-sweep record.
- Its cited gates still reproduce: openspec-sync 22 PASS, gate-lines PASS.

The two findings carried from the earlier round:

- **Stale proof-ledger digest — NOT FIXED.** Disk
  `sha256sum tests/calibration_parity.rs` = `f480d382321860585fb05cb24c14bf48c49039740736e8ea72cbc713873641ef`;
  the ledger records `56d41ff7e51a0060008309ea72c8bf13d164933535467e9790aa1eedb5f2a3e9`
  for `product-accelerator-02` and `-10`. The rebuild landed pre-rebase at
  4e69759e7ac0d0ce3e42fc323b1be76e3b9a1720, the
  rename that changed the file landed afterwards at `78fbfd92dbc92bb20ca2fb5b34fc2ad57de7faf3`, and the ledger
  was never regenerated (`generated` still `2026-12-30T00:29:31Z`). That
  pre-rebase rebuild was not replayed; it is superseded by
  `5eb31e0940f0389bc56a98eac845ecd8a2fc951b`, the single rebuild at the landing
  head where §7 records this finding cleared. The proof
  gate names exactly these two rows as hash-drift. See F2.
- **Stale feature name in the evidence commands — FIXED.** The note's two
  commands read `--features gguf,qwen-tokenizer` and
  `--features gguf,qwen-tokenizer,cuda`, and `grep -n 'qwen36-tokenizer'` on the
  note exits 1 with no line.

## 5. Privacy sweep of the branch diff

Checked with the external deny-list in external-only mode, over the tree, over
`dd6e7226..HEAD`, and over the commit messages. Four findings, all in the new
runner-sweep record, all introduced by `ff82d86b953b1d7fa138e233a8a33e1afadea993`; values are withheld here
as the gate withholds them:

- three `host`-class matches (lines 65, 86, 87) — a lane's systemd unit name, a
  runbook script name and a bare host label;
- one `runner`-class match (line 84) — the repository's self-hosted runner
  label.

No IP addresses, internal DNS names, usernames or personal paths appear in the
record. The record is internally inconsistent about redaction: it already masks
the lane as `<lane>` / `<lane-id>` on lines 31, 49 and 51, then names the same
lane and its host on the four lines above. The GitHub registration id and run id
it quotes are not deny-list classes and are not findings.

## 6. Findings

**F1 — HIGH, blocking. Red topology-hygiene gate on the landing tree.**
Four deny-list matches in `docs/qa/2026-12-30-runner-scratch-sweep.md` (three
host-class, one runner-class), all added by the tip commit.
*Fix:* redact those four sites the way the record already redacts the lane on
lines 31/49/51 ("the lane", "the lane host", "the repository's runner label"),
then re-run `scripts/topology_hygiene.py --tree` and expect
`OK: no deny-list matches`. An allowlist entry is not an acceptable fix for a
real host or runner label; `.guardrails/topology-allowlist.json` holds only the
textbook tailnet-range fixture and should stay that way.

**F2 — MEDIUM, blocking. Proof ledger stale for this partition's own rows.**
`product-accelerator-02` and `-10` record `56d41ff7…`, disk is `f480d382…`.
*Fix:* regenerate the ledger at the final head (`openspec_proof_gate.py --build`,
then confirm `--check` no longer lists those two rows under hash-drift) and
re-quote the resulting `generated` stamp. The twenty-eight-vs-twenty-five drift
count and the total 145 must stay unchanged apart from those two rows.

**F3 — MEDIUM, scope and authorization. A CI-lane operation record rides this
calibration partition.** `docs/qa/2026-12-30-runner-scratch-sweep.md` is about a
runner's disk exhaustion and a runner registration deleted through the GitHub
API. It is not calibration work, it was added after the earlier review, and
runner enrollment/maintenance is named in `CLAUDE.md` as an action authorized
separately from agent work. Recording it as history is not the problem; landing
it on a calibration partition is.
*Fix:* either move the record to the partition that owns CI runner work, or keep
it with an owner statement that the runner-registration deletion was
operator-authorized and a pointer to the partition that owns it — plus F1's
redaction either way.

**F4 — LOW, record drift, no edit required.** The earlier ACCEPT note cites
three revisions that are no longer ancestors and a superseded plan-gate error
count (section 4). It stays readable as history at its exact SHAs; this review is
the acceptance that covers `ff82d86b953b1d7fa138e233a8a33e1afadea993`, and the
delta it misses is enumerated above.

**F5 — observation, not re-opened.** The three further owner notes
(`docs/MODEL-CANDIDATES.md` ordering decision, `docs/claude-code.md` AIGGP
protocol note, the PT-0023 holder follow-up) sit outside the calibration
requirements. They were adjudicated in the earlier review and carry no private
data; this review does not reopen them, and a future landing should not treat
that tolerance as precedent for unrelated records.

**Not findings.** The context-headroom repair (`prompt + expected + 1` at
tests/calibration_parity.rs:281), the feature gate, the tri-state wording and
the BEHAVIOR-PENDING label all match what the evidence note states; the
serving-path and pin identities the harness checks are the same
(1,606,323,584 bytes, `0c9fc69b…`) in the test, the note, and the documented
shared pin.

## Verdict at the first pass

reviewed at `ff82d86b953b1d7fa138e233a8a33e1afadea993` (the first pass ran
pre-rebase at 0ddec77f85ad71d1625fb19cde4d71edecd5157e, replayed as this commit)

REVIEW FAIL — fit to land after F1 and F2 are fixed on disk and re-gated; F3 is
a scope decision for the owning partition that must be recorded, not a code
defect.

## 7. Focused re-review at the landing head (2026-12-30)

- **Re-reviewed revision:** `3eda2008f926e4781f96aa1355f8dd2142003e24` on
  `work/2026-12-29-pt-0015-a9ada7a4ab5a`, tagged `v0.1.0-alpha.60`.
- **Scope of this pass:** the two blocking findings only, plus the citation and
  release state that the fixes sit on. Scope, clippy, the suite counts, the
  spec-row union and PROC-11 passed at the first pass and are not re-litigated.
- **Base unchanged:** `origin/main` = `25b3986706bf6e7157c7d25923a3b429feed20dc`;
  `dd6e7226a1da5d105b0a1b6a5db3477abe6a272b` is still the merge-base.

### F1 — FIXED

The real external deny-list (seven rules, external-only mode) scanned over the
landing tree:

```text
[topology] scope: tree; 1157 input(s); 7 rule(s)
[topology] OK: no deny-list matches
```

`docs/qa/2026-12-30-runner-scratch-sweep.md` produces no finding under any rule,
and the four classes the first pass named are placeholders now: the lane unit as
`<lane unit>` (line 65), the repository's self-hosted runner label as
`<lane label>` (line 84), the diskless host as `<diskless host>` (lines 86 and
87), and the lane script as `<lane reconfigure script>` (line 86). The record
keeps its earlier `<lane>` / `<lane-id>` masking. No allowlist entry was added;
`.guardrails/topology-allowlist.json` is unchanged.

The authorization note is present at the end (lines 91-97) and says what
happened: the stale registration removal is recorded as a fleet cleanup of a
server-deleted registration, made on the owner's direct request of 2026-12-30,
that "claims no new runner, issues no token and touches no device" — it claims
no runner enrollment and no re-registration.

### F2 — FIXED

Disk and ledger agree at this head:

```text
f480d382321860585fb05cb24c14bf48c49039740736e8ea72cbc713873641ef  tests/calibration_parity.rs
```

`product-accelerator-02` and `product-accelerator-10` both bind that digest for
`tests/calibration_parity.rs`, and the ledger stamp is
`generated 2026-12-30T19:44:44Z` (schema `devgate.openspec-proof/v1`, 265 rows,
152 proven). The framework's own gate at this head:

```text
openspec-proof: 152/265 requirements proven at the current head; ledger .guardrails/openspec-proof-ledger.json
openspec-proof: no acceptance claim — the manifest carries no independent acceptance of its entries … (1): __gap-manifest__
openspec-proof: unproven (113): accelerated-inference/product-accelerator-01, -03, -04, -09, -11, -12, -13, …
openspec-proof: HARD GATE FAILURE — 114 proof failure(s).
```

No `hash-drift` line at all, and neither `product-accelerator-02` nor `-10`
appears under `unproven`: the two rows the first pass named are proven.

The ledger is generator output, not hand-edited. Re-running the framework
generator (`--build`) on a clean export of this head reproduces the committed
file byte for byte; `cmp` differs only in the `generated` timestamp
(`2026-12-30T19:48:58Z` from the rebuild run versus `19:44:44Z` committed).

The remaining rows are not this branch's. At `origin/main`
`25b3986706bf6e7157c7d25923a3b429feed20dc` the same gate reports 150/265 proven
and the identical total:

```text
openspec-proof: 150/265 requirements proven at the current head
openspec-proof: hash-drift (29): …, unproven (115): accelerated-inference/product-accelerator-01, -02, -03, …
openspec-proof: HARD GATE FAILURE — 145 proof failure(s).
```

The `__gap-manifest__` acceptance-claim line and the 113 unproven rows are
pre-existing on main; the branch moves the total from 145 to 114 by proving its
own two rows and dropping the drift those two rows carried.

### Release and citation state at this head

`python3 -B scripts/check-release.py`:

```text
PASS count=0 limit=5 remaining=5 latest=v0.1.0-alpha.60 head=3eda2008f926e4781f96aa1355f8dd2142003e24 next=v0.1.0-alpha.61
WARNING: release v0.1.0-alpha.60 recovered an overrun: window count=11 reached limit=5
```

`README.md` carries exactly one alpha section, `## Latest alpha: v0.1.0-alpha.60`
at line 351, with exactly two plain fields in it — `Changed:` and `Verify:` — and
no older `## v0.1.0-alpha.N` section. `git rev-parse
v0.1.0-alpha.60^{commit}` is `3eda2008f926e4781f96aa1355f8dd2142003e24`, the
reviewed tip.

The pre-cut refusal the note's `Verify:` line claims was reproduced on a scratch
clone reset to this head with the tag removed: `--candidate v0.1.0-alpha.60`
prints

```text
FAIL: cadence overrun: count=11 since v0.1.0-alpha.59 reached limit=5; recover with v0.1.0-alpha.60 now, without rewriting history
```

and at the tagged head the same flag prints the designed post-cut
`candidate v0.1.0-alpha.60 is out of sequence; expected v0.1.0-alpha.61`. Both
the note and the tag are honest.

Citation policy at this head:

```text
running 4 tests
test detector_rejects_an_abbreviated_pin_and_accepts_a_full_one ... ok
test provenance_manifest_pin_columns_are_full_sha ... ok
test provenance_and_device_records_cite_no_abbreviated_sha ... ok
test no_abbreviated_sha_is_offered_as_a_pin ... ok
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

No 7-39 hex run is offered as a pin in the denylist-scanned records.

### The two non-blocking findings — still accurately recorded

- The earlier ACCEPT note (`reviews/pt0015-calibration-parity.md`) is unedited
  since `555f6cbf1a24c9386cb067bcd0f019f729db6984`; it still cites `86af5c6234d0f434c06105f54f1328cc19bcc726`
  and `6ad26896bc0a2f897df2aa7bf62ee33d191e6ad1`, still says "59 pre-existing
  errors" where the plan gate now reports 16, and still predates the runner
  record. F4 stands, no edit required.
- The disabled-thinking window and the untested detection branch are still
  recorded as PT-0024's low findings 2 and 3
  (`minicpm5-packed-moe/reviews/pt0024-landing-review-2026-12-30.md:209-219`,
  unedited since `d50710ff11b8a995953c4c53f80624695266c462`). Neither is required fixed here.

### F6 — LOW-blocking at the tag: this record's own local paths (found and fixed in this update)

A fresh tree scan at the tip reported two `host`-class matches, and they were
this review record, not the runner record: the clippy excerpt on lines 54 and 58
quoted a local worktree path that carries the account name. Replacing that path
in a scratch export is the whole fix — the two matches disappear and the tree
scans clean. The path is redacted to `<worktree>` in this update.

`origin/main` is clean at the same rule, so the class was introduced here. The
committed tag still carries it (history is not rewritten to hide it), and a full
history scan stays red for the redacted blobs, as it does for the runner
record's pre-redaction commit; the tree gate is the one this record can make
green.

## Verdict

reviewed at `3eda2008f926e4781f96aa1355f8dd2142003e24`

REVIEW PASS — fit to land at 3eda2008f926e4781f96aa1355f8dd2142003e24. F1 and
F2 are fixed on disk and re-gated with the quoted evidence; F6 is this record's
own path hygiene, repaired in this same uncommitted update; the licence to land
covers the record as amended.
