# Independent landing review — PT-0024 served MiniCPM5 graph (slice SL-0023)

- **Reviewer:** independent session, read-only checkout, no writer context.
- **Reviewed revision:** `be11ba3b001c31086bbd722317384dcd3aaeabb6` on
  `work/2026-12-29-pt-0024-f6370275844f`; the seven partition commits are a linear
  rebase onto `origin/main` `dd6e7226a1da5d105b0a1b6a5db3477abe6a272b`
  (`git merge-base --is-ancestor origin/main HEAD` succeeds).
- **Scope:** the ten paths of `git diff --stat origin/main...HEAD`.
  Requirement `minicpm5-packed-moe-03`, partition PT-0024, slice SL-0023.
- **Verdict:** the code, tests, evidence record and scope are fit; the submitted
  tip is not landable as-is because the release-cadence gate is red and the
  landing commit must carry the `v0.1.0-alpha.58` release record and tag.
  Finding 1 blocks; findings 2–10 are small and can ride the same landing commit.

## 1. Scope

`git diff --stat origin/main...HEAD` reports ten files, +1418/−2:

| path | why it is in scope |
| --- | --- |
| `src/minicpm5_graph.rs` (686, new) | the 28-block identity-gated graph (task 2.2) |
| `src/minicpm5_chat.rs` (265, new) | template binding and renderer |
| `src/local_chat_api/minicpm5.rs` (161, new) | loopback backend over the bound graph |
| `src/local_chat_api.rs` (+7) | `mod minicpm5` and `bind_minicpm5` |
| `src/lib.rs` (+4) | module declarations behind `gguf` / `local-chat-api` |
| `src/main.rs` (+36/−1) | `serve-minicpm5` arm and its usage line |
| `src/minicpm5.rs` (+1/−1) | `project` widened to `pub(crate)` for the graph |
| `tests/minicpm5_graph.rs` (138, new) | identity refusal plus the ignored parity test |
| `openspec/changes/.../evidence/pt0024-served-graph.md` (117, new) | the requirement's evidence record |
| `.guardrails/scope.json` (+4) | size override for the new 686-line source |

Every path is inside the partition. `git diff --diff-filter=D --stat` prints
nothing (no deletions), no ignored or private path enters, no CI or unit file
changes, and no task box is ticked: all five rows of `tasks.md` section 2 remain
`- [ ]`, which is correct — the independent post-commit audit owns the ticks.
The spec closure row is unchanged against `main` and still reads
`NOT_RUN - registered for PT-0024`, and the slice row's `spec_sha256`
(`44220ea0…6492`) equals `sha256sum` of the committed spec. **In bounds.**

## 2. The three reasoning-token fixes

`fe15315284c6ea409b41cb6003acae05b9d13a38` → `15584a9ea18648c3432aa187e14c1b3117d9fbc8` → `be11ba3b001c31086bbd722317384dcd3aaeabb6` (rebases of `798a05d1c377fb681d3410354a550d92934174d6`, `006862f156fe25e5aa0171817fee7941458a112f`, `ae794c7da28963e81d699fc63e5d0ef0e34f8e75`)
are one progression, not a revert pair: `<thinking\n` (letters the pack does not
carry) → `<think\n` (letters dropped, closing bracket still missing) →
` thinking\n`, token 8 emitted whole. At the tip `src/minicpm5_chat.rs` uses
`" thinking\n"` / `"\n</think>\n\n"` in the generation window (`:150-154`), the
same pair in the history path (`:188-190`), and `contains(" thinking")` in the
detection branch (`:192`).

- **Cross-file consistency with the shared pin: PASS on the tags themselves.**
  The two markers are byte-identical to the markers the shared template emits
  (`src/chat_template.rs:222` and `:257-258`), so the two files no longer
  disagree on the tag spelling.
- **One divergence remains in the disabled case.** For a generation prompt with
  thinking off, `src/chat_template.rs:260` emits `" thinking\n\n\n\n"` — a window
  opened and immediately closed — while `src/minicpm5_chat.rs:153` emits
  `" thinking\n\n\n\n"`, an open window that is never closed. Only the pack's own
  template can settle which is right, and that comparison is the recorded
  `NOT_RUN` gap ("Renderer vs pinned template"). The divergence should either be
  removed or named in that gap row. Finding 2.
- **Consistency with the pack's token 8: `inferred`, not measured.** Only the
  template digest is pinned (`TEMPLATE_SHA`, `:20`); nothing compares the
  rendered marker to the pack's token 8 and the publisher `tokenizer.json` is
  not pinned. The commit subjects' "token-8 exact" phrasing is therefore an
  inference; the evidence record does not repeat it, and the closing subject
  ("Emit token 8 whole …") states the change, not a measurement.
- **Opening-tag angle-bracket coverage: covered.** Three tests assert the closing
  bracket on the open marker:
  `bare_assistant_content_gets_the_window`
  (`"<|im_start|>assistant\n thinking\n\n\n\nhello<|im_end|>\n"`),
  `reasoned_assistant_content_keeps_its_reasoning`
  (`"...\n thinking\nplan\n</think>\n\nanswer<|im_end|>\n"`) and
  `generation_prompt_follows_the_thinking_flag`
  (`ends_with("<|im_start|>assistant\n thinking\n")`).
- **Gap carried forward:** the detection half has no test. No case drives
  `content.contains(" thinking")` at `:192`; `markers_in_content_are_refused`
  covers only `<|im_end|>`. Finding 3.

## 3. Fresh gates at `be11ba3b001c31086bbd722317384dcd3aaeabb6`

Run by this reviewer in this checkout, `CARGO_TARGET_DIR` pointed at a private
review target directory.

| gate | result |
| --- | --- |
| `cargo clippy --locked --all-targets --all-features -- -D warnings` | **PASS** |
| `cargo test --locked --all-features` | **PASS** |
| `python3 -B scripts/check-release.py` | **FAIL — cadence overrun only** |
| `python3 -B scripts/check-product-plan.py openspec/changes/minicpm5-packed-moe` | not a PT-0024 gate (see below) |
| `cargo test --locked --test citation_policy` | **PASS** |
| conflict markers | none |
| `python3 -B scripts/check-openspec-sync.py` | **PASS** |
| `cargo check --locked --no-default-features --features local-chat-api` | **PASS** (2 pre-existing warnings in `src/kv_cache/blocks.rs`) |

```
Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.59s
```

Clippy exit status 0, no warning line.

```
suites=90 passed=561 failed=0 ignored=132
```

Summed from the 90 `test result: ok` lines of the run; exit status 0.

```
running 4 tests
test detector_rejects_an_abbreviated_pin_and_accepts_a_full_one ... ok
test provenance_manifest_pin_columns_are_full_sha ... ok
test provenance_and_device_records_cite_no_abbreviated_sha ... ok
test no_abbreviated_sha_is_offered_as_a_pin ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.13s
```

```
gate-report: openspec-sync OK — 22 checked; sets, claims, route and traceability maps (subject sha256:16e39e18c2e7, standard sha256:b9760d6e1790)
```

`grep -rn '^<<<<<<<\|^>>>>>>>' --include='*.rs' --include='*.md' . | grep -v target`
prints nothing. As a landing check the graph module also compiles with only
`local-chat-api` selected, because that feature pulls `qwen-tokenizer`, which
pulls `gguf`.

```
FAIL: cadence overrun: count=10 since v0.1.0-alpha.57 reached limit=5; create v0.1.0-alpha.58 now, without rewriting history
```

**That single line is the whole failure: the tag-lineage error the abandoned
merge-first tip produced is gone.** At the rebased tip the alpha tags sit on the
first-parent line (`v0.1.0-alpha.57` = `ab3dd713fae3e10fc9533a5289e43ae121e95ee9`, fifth on
`git rev-list --first-parent HEAD`). `origin/main` alone measures 4 first-parent
changes since that tag; the seven partition commits take it to 10 against
`limit=5`.

The product-plan gate is not a PT-0024 gate: its `PLAN` map covers the eight
`product-*` umbrella changes, and a family change reports

```
ERROR UNKNOWN_CHANGE         openspec/changes/minicpm5-packed-moe: not part of the product plan map

1 error(s), 0 warning(s)
```

which is the map's scope, not a regression in this delta.

`bash scripts/check-local.sh` and the AIGGP battery were not run here: the
`.devgate` overlay is absent from this checkout, so the size gate is `NOT_RUN`
with that blocker. The release cadence, floors and fixtures that script owns are
quoted through the gate above; the size override is visible in
`.guardrails/scope.json`.

## 4. PROC-11 — the measured claims against disk

No commit at this tip carries a measured gate claim: the seven rebased commits
have no test or clippy line in their bodies, and the merge commit that used to
carry it is not in this history. PROC-11 is therefore discharged by this
reviewer's fresh measurement, and the numbers handed over hold exactly:
"clippy `-D warnings` clean" → exit 0; "90 suites, 561 passed, 0 failed" →
`suites=90 passed=561 failed=0`. Nothing in the handed-over claim is overstated
at this SHA.

The fleet battery result quoted for this tip (`totals: 25 OK, 6 FAIL, 1
NOT_RUN`) is not recorded on disk in this tree and this reviewer cannot read the
runner, so it stays `unverified` here; it is consistent with the one red gate
measured above.

## 5. Privacy sweep

All 1418 added lines of `git diff origin/main...HEAD` were scanned against every
class in `infra-info/topology/topology-denylist.json` (host literals, the
`ai0N` / `kioskNN` / `devgate-*` patterns, the tailnet and LAN CIDRs, the
internal DNS suffixes) plus a supplementary scan for absolute home, root and
mount prefixes and serial-like strings: **no hits in any class**. The one
supplementary match is the word "serde" in `use serde::Deserialize;`, not a
serial. The record names no host and quotes only public artifact facts: the
upstream repository, file name, byte count, LFS digest and template digest.

## 6. Earlier PT-0024 records and drift

The branch carries no PT-0024 review record. `openspec/changes/minicpm5-packed-moe/reviews/`
holds only the tracked `pt0022-routed-experts.md`, whose statements still hold —
this partition changes one token of `src/minicpm5.rs` (a visibility widening).
Commit `1daa0e2efb7dc26d6710c6858d9fb2d4b6d1b7d7`'s subject ("Address the PT-0024 review …") therefore had no
on-disk review behind it, and the fixes in `fe15315284c6ea409b41cb6003acae05b9d13a38`…`be11ba3b001c31086bbd722317384dcd3aaeabb6` inherit that.

Drift, recorded without editing anything: the predecessor of this file was an
uncommitted working-tree note written at the abandoned pre-rebase tip
c57f851cab49f12f535fc772102f56d1685efc5e, not replayed and superseded by
`d50710ff11b8a995953c4c53f80624695266c462` (the landing commit; the same date
and path, never committed). Two of its dispositions have since been executed, and are confirmed
here — land linearly (the tag-lineage failure it proved is gone) and re-cut the
cadence (still required). Its remaining low findings are re-checked in section 7:
the scope-override wording was partly fixed, the `screen()` boolean, the
duplicated prompt/tolerances, the untested detection branch and the Slice trailer
are unchanged. This record replaces that note at its path; nothing was committed.

## 7. Findings

1. **High — the release-cadence gate is red at the submitted tip and needs the
   `v0.1.0-alpha.58` cut in the landing commit.**
   `python3 -B scripts/check-release.py` fails with `count=10 … limit=5`.
   `scripts/check-local.sh` runs that gate before every push and
   `scripts/finish-work.sh` lands by fast-forward, so the tip cannot reach `main`
   without it. Smallest fix: write the alpha.58 README release record (status and
   reference-check lines for this window) and tag `v0.1.0-alpha.58` at the
   landing commit, per the cadence rule, then re-run the gate and expect
   `count=0 latest=v0.1.0-alpha.58`. No code change is involved.
2. **Low — the disabled-thinking window disagrees with the shared pin.**
   `src/minicpm5_chat.rs:153` emits `" thinking\n\n\n\n"` where
   `src/chat_template.rs:260` emits `" thinking\n\n\n\n"`. The file's own doc says
   it implements the pack template's subset, so one of the two is wrong; either
   align them or add this case to the "Renderer vs pinned template" gap row so a
   reader is not told the renderers agree.
3. **Low — the detection branch of the tag fix has no test.** No case exercises
   `content.contains(" thinking")` at `src/minicpm5_chat.rs:192`; the same
   predicate at `:188-192` is what the three commits changed. One unit test that
   passes an assistant history string already carrying ` thinking` and asserts no
   second window closes the gap.
4. **Low — no commit in the series carries `Slice: SL-0023`.**
   `git log --format='%h %s%n%b' origin/main..HEAD | grep 'Slice:'` exits 1, so
   the collaboration trailer lives only in commit subjects' memory of the
   partition id. The landing commit is the moment to add it.
5. **Low — the two superseded reasoning commits are still unfolded.**
   `fe15315284c6ea409b41cb6003acae05b9d13a38` lands `<thinking` and `15584a9ea18648c3432aa187e14c1b3117d9fbc8` lands `<think`, neither of which is
   the pack token, and `be11ba3b001c31086bbd722317384dcd3aaeabb6` completes them. Nothing at the tip is wrong and
   no gate ran at the interim SHAs, but a reader sees two claims their successor
   reverses. Fold the three into one on the landing rebase.
6. **Nit — the scope override's reason is still ungrammatical.**
   `.guardrails/scope.json` now honestly says the entry was "Added by the
   2026-12-29 PT-0024 served-graph window (686 lines at this head)", which fixes
   the earlier honesty nit; the clause "split the bind/attention/ffn surfaces
   into submodules is the named follow-up review" still does not parse.
7. **Nit — `screen()` cannot return `false`.** `src/minicpm5_chat.rs:163-170`
   returns `Ok(true)` on every path, so both `if screen(s)?` guards are always
   taken. Return `bool` for the reject case or drop the boolean.
8. **Nit — the pinned prompt and the tolerances are written twice.** `vec![0, 13,
   902, 4_242]` and `PARITY_ATOL`/`PARITY_RTOL` appear both in
   `tests/minicpm5_graph.rs:35-36,105` and in the evidence record's prose. They
   agree today; one constant would keep them agreeing.
9. **Nit — the graph module doc counts the MoE blocks loosely.**
   `src/minicpm5_graph.rs:5` says "routed-plus-shared MoE on blocks 1..28", which
   reads as 28 MoE blocks; the record's "blocks 1..27" is the accurate count.
10. **Nit — the ignored parity test's `Covered` reader rejects a legal read that
    spans two adjacent tensor ranges.** `tests/minicpm5_graph.rs:56-65` requires
    each `read` to sit inside a single range. This matches the existing
    precedent at `tests/gguf.rs:241`, so it is not a defect against the tree, but
    a boundary-crossing read at the lead's run would surface as a spurious
    failure. Merging touching ranges before the run removes the risk.

Not findings, recorded so the next reader does not re-derive them: identity is
refused on byte count and whole-file SHA-256 before any tensor is read
(`require_pinned`), and again on the index byte count at `prepare`; the
empty-cover `Covered` reader proves the graph cannot bind over a sparse hole; the
gated-attention element order and the RoPE convention stay `inferred` with a
named gap row and owner; and no throughput, quality or device claim appears
anywhere in the delta.

## Disposition requested

Make the landing commit the alpha.58 release commit (Finding 1); Findings 2–10
can ride it. The code, tests, evidence record, closure row and slice rows are
otherwise fit at `be11ba3b001c31086bbd722317384dcd3aaeabb6` and need no edit.
Nothing here ticks a task box.

REVIEW FAIL
