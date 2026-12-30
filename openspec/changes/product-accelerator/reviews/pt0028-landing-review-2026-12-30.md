# Landing review — PT-0028 requirement-limit corrections and the citation repair

Independent landing review; writer and reviewer are different sessions. The
writer is the lead session; this reviewer took no part in the work.

| Field | Value |
| --- | --- |
| Reviewed commit (full SHA) | `8a73310df9388bf1e1532dc0ab210888cdba8b57` |
| Subject | `Land the requirement-limit corrections and close window 62` |
| Branch | `work/2026-12-30-pt-0028-eba79eb0020b`, seven commits |
| Base (main side) | `27f354827527ca142745040ea62ea8688a3e2c60` |
| Tag at this commit | `v0.1.0-alpha.62`, lightweight, `v0.1.0-alpha.62^{commit}` = the reviewed commit |
| Review checkout | its own clone of the local bare repository, this session only |
| Review target dir | session-owned `CARGO_TARGET_DIR=<review target>` |
| Working tree at review start | clean |
| Tool versions | `openspec --version` prints `1.14.3`; the wrapper's Rust identity is the lead's, quoted separately |

Labels below: **measured** (a command ran here, output quoted), **inspected**
(read in source), **inferred** (follows from inspected code, not executed),
**unverified** (not checked here). Every result is evidence for the exact
revision it names.

## 0. Mandatory nvdriver gate — run-start and handoff, with one drift event

Run-start (**measured**):

```text
PASS nvdriver master eed101f49ad4a17f27d1a384154ff05a1d859d98 up to date
```

The handoff check at that identity failed (**measured**), because live upstream
advanced while this review ran:

```text
FAIL: live upstream tip 3b1ed00904686b73257f12cee92893228b823274 is not expected eed101f49ad4a17f27d1a384154ff05a1d859d98
```

Rerun to refresh and record a new run-start identity (**measured**):

```text
PASS nvdriver master 3b1ed00904686b73257f12cee92893228b823274 advanced from eed101f49ad4a17f27d1a384154ff05a1d859d98
```

Handoff at the new identity (**measured**):

```text
PASS nvdriver master 3b1ed00904686b73257f12cee92893228b823274 matches expected 3b1ed00904686b73257f12cee92893228b823274
```

Nothing in this review cites nvdriver, a driver object or a device result, so the
drift invalidated only the gate line and not a reviewed claim; the affected
review was the gate line itself and it was repeated at the new SHA. The
`eed101f…` line stays history at its exact SHA.

## 1. The two requirement-statement splits (0016, 0017)

Base red (**measured**, `openspec validate --all --strict` in a worktree of
`27f354827527ca142745040ea62ea8688a3e2c60`):

```text
✗ change/product-loopback
  ⚠ [WARNING] request-lifecycle/spec.md: ADDED "Host exposure is explicit, authenticated and bounded": Requirement text is very long (>500 characters). Move examples and edge cases into scenarios, or split it into separate requirements that each state one behavior.
✗ change/qwen36-local-chat-api
  ⚠ [WARNING] local-chat-api/spec.md: ADDED "Token budget precedence is rejection, not override": Requirement text is very long (>500 characters). Move examples and edge cases into scenarios, or split it into separate requirements that each state one behavior.
Totals: 62 passed, 2 failed (64 items)
```

Tip (**measured**, `openspec validate --all --strict` in the review checkout):

```text
Totals: 64 passed, 0 failed (64 items)
```

The item count is 64 at both revisions, and the two failing rows are exactly the
two that now pass: the delta is these two rows and nothing else.

Structure (**measured** by reading the diff of the two spec files):

- `git log -p --format='=== %h %s' 27f3548..HEAD -- openspec/ | grep -E '^[+-].*id: '`
  returns no line: no requirement id was minted and none was retired. Both
  statements keep one id each — `product-loopback-08` and
  `qwen36-local-chat-api-02` — and the `### Requirement:` headings are unchanged.
- `product-loopback-08`: the four scope definitions and the stable
  unauthorized/forbidden class moved out of the statement and into the existing
  scenarios *Exposed start demands a credential and an allowlist* and *Each scope
  admits only its own clients*. No new scenario, no re-owned requirement.
- `qwen36-local-chat-api-02`: the two dated 2026-12-29 correction paragraphs
  moved into two scenarios under the same requirement, and both keep their
  reference to `docs/review-2026/corrections-2026-12-29.md` and to
  `qwen36-local-chat-api-05`.
- Statement lengths at the tip (**measured**, text between the heading and the
  first scenario): 482 characters for the loopback statement and 302 for the
  budget statement, both inside the validator's 500-character rule.
- The citation-surface expansion of the batched-prefill closure row (`0f6dfd19cb12831942b47f86fc3c1f65ef3b3f53`)
  touches one table cell: the three trial SHAs now resolve as commits and their
  subjects match the row (`f9b5d783…` split-reduction, `6bbbc206…` reuse/order
  control, `84ff1968…` root-cause record). No requirement, ledger byte or
  behaviour changed.

## 2. The citation-policy hardening and the repair (0012b, then the record repair)

Policy suite at the tip (**measured**, `cargo test --locked --test
citation_policy`, exit 0):

```text
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.11s
```

Before the repair the same suite read `5 passed; 2 failed` at `1e5f204c8aecec50e6a5569f48998dd31b525634` per the
repair commit's own message; that red is history and is not re-runnable in this
checkout, so it is **unverified** here and the tip's green is what this review
measures.

The hardening itself (**inspected**, `tests/citation_policy.rs`): a review
record outside the shrink-only debt table cites no abbreviated SHA
(`review_records_carry_no_new_abbreviated_sha`, 13 debt rows, 79-token ceiling);
every backticked 40-hex in a review record resolves by `git cat-file -t` to the
object kind the citation claims (`every_full_sha_citation_in_a_review_record_resolves`);
and one negative control proves both directions with a fabricated expansion, the
real commit, a real tree and an abbreviated token
(`the_record_scans_refuse_a_fabricated_and_an_abbreviated_citation`). The scan
reads the tracked set through `git ls-files`, so an unlanded draft is neither
gated nor silently accepted, and a `git ls-files` failure panics instead of
passing.

### The errata mappings, spot-checked against the live graph

Dead pre-rebase objects cannot be opened in this checkout, so each mapping was
judged the way the repair states: by subject and position in the landed
first-parent line. **Measured** `git log -1 --format=%s <live-sha>`:

| Dead claim (pre-rebase) | Live SHA named | Live subject | Verdict |
| --- | --- | --- | --- |
| pt0025 reviewed revision `37ce4b5…` | `bd73d6169877c50bfcbf6d9d8b3f9ff00998b590` | `Record the CPU test-suite consolidation as a tracked debt` | matches the record's own `Subject` field |
| pt0025 ledger rebuild, pre-rebase c98ae99 | `271e6412e0fb852661f26c036663793dd417813a` | `Rebuild the proof ledger at the PT-0025 merged head` | matches F4's "the rebuild in …" |
| pt0015 merge commit `06185681…` | `78fbfd92dbc92bb20ca2fb5b34fc2ad57de7faf3` | `Merge origin/main into work/ before landing (D6) with the feature rename` | matches; its parent count is one, as the record claims |
| pt0015 rustfmt, pre-rebase 19d67f6 | `947b4a534249e0d1552b76c73359ca41890e3e1d` | `Apply rustfmt to the partition sources` | matches; the replayed merge is its descendant, as the order implies |
| pt0015 reviewed revision `0ddec77…` | `ff82d86b953b1d7fa138e233a8a33e1afadea993` | `Record the runner scratch-sweep diagnosis and its upstream mechanism` | matches "all introduced by …" in the runner-sweep record |
| pt0015 rebuild `4e69759…` (not replayed) | superseded by `5eb31e0940f0389bc56a98eac845ecd8a2fc951b` | `Rebuild the proof ledger once at the PT-0015 landing head` | matches "the single rebuild at the landing head" |
| pt0024 abandoned tip `c57f851…` (not replayed) | superseded by `d50710ff11b8a995953c4c53f80624695266c462` | `Land PT-0024 and close window 58 as the alpha.58 recovered overrun` | matches the landing commit |

The expanded abbreviations spot-checked the same way: `ca2156ca…` *Read
file-backed Q6_K projections up to MAX_ROW_ELEMENTS per tile*, `155aa878…`
*Allow the scaling harness to select prompt lengths*, `03fc34a1…` *Bisect device
prefill parity by prompt length*, `b2024ec9…` *Exercise the 8-wide batch fast
path and tail in the device unit tests*, `5a7387b5…` *Record the device prefill
parity failure at one token* — each matches the sentence that cites it.

**Foreign labels — none.** No commit of this repository is relabelled as
nvdriver, upstream, rustc/toolchain, huggingface, hf.co, llama.cpp or ggml.
**Measured**: `git diff 27f3548..HEAD | grep '^+' | grep -iE
'nvdriver|upstream|rustc|toolchain|huggingface|hf\.co|llama\.cpp|ggml'` with a
40-hex token on the line returns exactly one added line, the negative-control
fixture string inside `tests/citation_policy.rs`. The errata clauses name the
dead SHA as *ours*, state it was not replayed where that is so, and carry the
live SHA — no foreign word is used to smuggle one of our objects past
resolution. No abbreviated citation remains in a record outside the debt table,
and no abbreviation is expanded into a fabricated 40-hex.

## 3. Gates at the reviewed tip

All commands ran in this session's checkout at
`8a73310df9388bf1e1532dc0ab210888cdba8b57` with
`CARGO_TARGET_DIR=<review target>`. **Measured**.

`python3 -B scripts/check-openspec-sync.py --repo .` (exit 0):

```text
gate-report: openspec-sync OK — 22 checked; sets, claims, route and traceability maps (subject sha256:16e39e18c2e7, standard sha256:b9760d6e1790)
```

`python3 -B scripts/check-release.py` (exit 0):

```text
PASS count=0 limit=5 remaining=5 latest=v0.1.0-alpha.62 head=8a73310df9388bf1e1532dc0ab210888cdba8b57 next=v0.1.0-alpha.63
total=480 excluded=34
```

`cargo test --locked --all-features` (exit 0), aggregated over the run's own
`test result:` lines: **92 suites, 567 passed, 0 failed, 134 ignored**.

`cargo clippy --locked --all-targets --all-features -- -D warnings` (exit 0). The
full run that compiled the crate reported `Finished `dev` profile [unoptimized +
debuginfo] target(s) in 9.32s` with no warning and no error line; the immediately
repeated cached run reported in 0.20s.

`python3 -m pytest tests/test_slices_tracker.py tests/test_gate_wiring.py -q`
(exit 0):

```text
13 passed, 104 subtests passed in 0.08s
```

The lead's wrapped pair (184 suites / 905 passed / 0 failed, 17 floors ok, AIGGP
23 OK / 7 FAIL / 2 NOT_RUN) is quoted separately by the lead and was not re-run
here; 905 is consistent with the all-features half this review measured (567)
plus the default-features half. This review is the second pair of eyes on the
tree, not on that wrapper's own live queries.

## 4. Release record truth — the `Verify:` line, line by line

The `Verify:` line in `README.md` at this commit claims four things. **Measured**
against `python3 -B scripts/check-release.py` at the tip:

| Claim in the record | Gate output | Match |
| --- | --- | --- |
| `count=0 limit=5 remaining=5 latest=v0.1.0-alpha.62` | `count=0 limit=5 remaining=5 latest=v0.1.0-alpha.62` | yes |
| `recovered an overrun: window count=9 reached limit=5` | `WARNING: release v0.1.0-alpha.62 recovered an overrun: window count=9 reached limit=5` | verbatim, including the warning the previous window wrongly denied |
| tag is a lightweight tag at this commit | `v0.1.0-alpha.62^{commit}` = `8a73310df9388bf1e1532dc0ab210888cdba8b57` | yes |
| no GitHub Release object | not checkable from the repository; **unverified** here, as the record states | consistent |

The candidate-mode sentence is a pre-tag measurement and is not re-runnable now
that the tag exists (**measured**, exit 1):

```text
FAIL: candidate v0.1.0-alpha.62 is out of sequence; expected v0.1.0-alpha.63
```

That is the designed post-cut behaviour, not a contradiction: 9 first-parent
changes sit between `v0.1.0-alpha.61` and the release commit, and the quoted
pre-tag `count=8` plus the release commit itself is exactly the 9 in the warning.
The record also labels the sentence as the pre-tag state, which is the wording
the previous window's wrong claim lacked. The window count of 9 is confirmed
independently by the gate's own recovered-overrun line above.

## 5. No device claim, and privacy

- **No device claim (**inspected**).** `git diff 27f3548..HEAD | grep '^+' |
  grep -iE 'tokens/s|tok/s|GB/s|bandwidth|speed|fit'` returns two lines, both
  the negative sentence "makes no device result, model support, speed or fit
  claim", in the README note and the QA record. No PASS, cell, model-support
  row, speed, bandwidth or fit number is created, altered or implied; the P5
  and P6 rows keep their `NOT_RUN` state and the hardware/driver HOLD is
  untouched. No test was un-ignored: the all-features run reports 134 ignored
  and the device tests keep their reasons.
- **Privacy (**measured**).** No added line in the diff carries a hostname, a
  username, an absolute personal path, a serial, a private address or a
  hardware topology. Per-file review target dirs and checkouts are placeholders
  (`<session temp>`, `<session target>`, `<worktree>`). The seven commit
  messages are clean of the same classes. The `host`-class deny-list inventory
  is not in this repository by design, so its exact rules were NOT_RUN here;
  the generic pattern scan above stands in and is reported as the weaker check
  it is.

## 6. Findings

**None blocking.**

**N1 — LOW, documentation. A review-time count now travels with a live range.**
`openspec/changes/qwen36-local-chat-api/reviews/pt0025-landing-review-2026-12-30.md:12`
reads `` `dd6e7226a1da5d105b0a1b6a5db3477abe6a272b..bd73d6169877c50bfcbf6d9d8b3f9ff00998b590`: 11 first-parent commits ``,
and **measured** `git rev-list --first-parent --count
dd6e7226a1da5d105b0a1b6a5db3477abe6a272b..bd73d6169877c50bfcbf6d9d8b3f9ff00998b590`
prints `19`. The field is review-time scoped — the same cell also asserts
`dd6e7226… = origin/main`, which is no longer true, and 11 is exactly the
partition's own commit count — so it is not a fabricated claim, but it is now a
count a reader cannot reproduce from the SHAs beside it. The errata pass that
next touches this record should say so in one clause. No gate, spec or verdict
depends on it.

**N2 — LOW, documentation. A stale count in the policy docstring.**
`tests/citation_policy.rs` states "Measured at this tree, tracked: … 66 in the
review records and none absent". **Measured** at the tip: 26 review records and
143 backticked full-SHA tokens, 87 of them distinct. At `1e5f204c8aecec50e6a5569f48998dd31b525634`, where the
sentence was written, the same scan finds 110 tokens, 72 distinct, of which 64
resolve as commits, 1 as a tree and 7 were absent. The tip's green suite and its
8-pin foreign bound do not depend on the number; only the docstring's currency
does.

**N3 — observation. Dead pre-rebase SHAs are kept outside backticks.** The
resolution clause scans backticked tokens, and every not-replayed pre-rebase SHA
now appears as plain prose immediately followed by "not replayed" and the live
SHA. That is honest and it is the right errata shape, but the convention is
unstated in the requirement closure row, so a future reader of the policy may
believe pre-rebase history cannot appear in a record at all. Worth one sentence
in the closure row at the next edit.

**N4 — observation, pre-existing at the base. The PT-0028 binding row carries no
spec digest.** In `openspec/slices/requirement-tasks.jsonl` the added row for
`qwen36-local-chat-api-02` / PT-0028 has `"spec_path":
"openspec/changes/qwen36-local-chat-api"` (a directory) and `"spec_sha256": ""`,
where the other 61 rows name `…/specs/<capability>/spec.md` and a digest
(**measured**: 62 rows, 1 empty). The registration landed at `65f4fc655f96bbf64a02936c5d3dc9f0f95d64fa`, one
commit before this base, so it is outside this tip's diff, and no wired gate
reads the column. It means spec drift for this requirement is not detectable.

**N5 — observation. One SHA in the pt0027 four-SHA list is undescribed.**
`product-accelerator/reviews/pt0027-landing-review-2026-12-30.md` introduces four
SHAs as "the batch/tail device unit tests, the parity bisect and the recorded
device prefill failure at one token" — three descriptions for four commits;
`b0a3403aee31f3af9ec3f4f473070657c57604f0` is *Mark residency enforcement as
declared-only*. The prose predates this tip and was not changed by it.

**N6 — observation. The prevention wiring guard is structural.** The new
`CitationSurfaceTests` in `tests/test_prevention.py` asserts that named strings
exist in the Rust source; it runs no cargo, as its docstring says. The executable
control is the Rust negative control, so the guard cannot itself regress into a
vacuous pass, but it also cannot fail for the reason the policy exists.

## 7. Verdict

Every wired gate this review ran is green at the reviewed commit: `openspec
validate --all --strict` 64/0 with the delta attributable to exactly the two
split rows, the policy suite 7/0, `cargo test --locked --all-features` 567/0
across 92 suites, Clippy clean with warnings denied, `openspec-sync` 22 checked,
the release gate PASS with a verbatim-exact `Verify:` line including the
recovered-overrun warning, and the two Python gates 13 passed. The errata
mappings I spot-checked bind our own commits to their own subjects with no
foreign label, and no device, speed, fit or privacy claim entered the tree. The
findings are documentation currency and one pre-existing binding row; none of
them blocks a landing.

REVIEW PASS — fit to land at 8a73310df9388bf1e1532dc0ab210888cdba8b57
