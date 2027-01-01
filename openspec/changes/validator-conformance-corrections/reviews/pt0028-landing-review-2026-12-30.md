# PT-0028 landing review — 2026-12-30

Reviewer: independent subagent reviewer (did not write this work).
Subject: commit `6130b2c5d47ae2ec200932a3e3dfee49c0d71793` on
`refs/heads/work/2026-12-30-pt-0028-8f965bf7e502`, tag `v0.1.0-alpha.62` at the
same commit.
Base: `origin/main` `846d6cf7f246459a23b6b1bbddab86d26ac8ff13`.

Method: private clone `git clone --no-local --no-tags` of the sibling
`integration-62` checkout, at a private review path (redacted to `<review-clone>`).
No existing checkout, branch, tag, claim ledger or record in any shared tree was
modified; nothing was pushed. Tags were fetched into the private clone only,
because `check-release.py` cannot compute a window without them. The private
clone is clean after every command below.

Labels: **measured** = a command was run in the private clone and its output is
quoted; **inspected** = the bytes were read; **inferred** = reasoning over the
two, with the step stated.

## 0. Identity and shape

**measured**

```
$ git rev-parse HEAD                     6130b2c5d47ae2ec200932a3e3dfee49c0d71793
$ git -C integration-62 ls-remote --tags   … refs/tags/v0.1.0-alpha.62 = 6130b2c5d4…
$ git -C integration-62 ls-remote --heads  refs/heads/main = 846d6cf7f2…
                                           refs/heads/work/2026-12-30-pt-0028-8f965bf7e502 = 6130b2c5d4…
$ git log --oneline 846d6cf..HEAD         6130b2c Close release window 62 with the validator corrections
                                          ba0a3b4 Bring two requirement statements inside the pinned validator limit
$ git diff --name-status 846d6cf..HEAD    M README.md
                                          M openspec/changes/product-loopback/specs/request-lifecycle/spec.md
                                          M openspec/changes/qwen36-local-chat-api/specs/local-chat-api/spec.md
                                          A openspec/changes/validator-conformance-corrections/evidence/pt0028.md
```

The tag is at the asked-for commit and the base is the current `origin/main`. The
range carries **two** commits, not three: the two spec edits and their evidence
are one commit (`ba0a3b4`), and the README record is the second (`6130b2c`). The
shape the brief declares (the two spec edits plus evidence, plus the alpha.62
README record) matches; the commit count in the brief is off by one and that is
a description error, not a defect in the tip.

## 1. Provenance — PASS

**measured**, `git show --stat ba0a3b4`: exactly three paths —
`openspec/changes/product-loopback/specs/request-lifecycle/spec.md`,
`openspec/changes/qwen36-local-chat-api/specs/local-chat-api/spec.md`,
`openspec/changes/validator-conformance-corrections/evidence/pt0028.md`.

**measured**, `git diff 846d6cf..HEAD | grep -E '^[-+].*id: '` → no match. The
requirement-id sets of both spec files are byte-identical between base and tip
(`diff` of the sorted `id:` lists is empty for each file). The edits are
statement and scenario text only.

**measured**, `openspec/slices/requirement-map.md` is not in the diff and still
carries `| product-loopback-08 | request-lifecycle | SL-0008 | …` plus the
standing note "PT-0028 … names … as structural edit targets, not as new
ownership. PT-0006 retains `product-loopback-08`". No `owner` field appears in
either spec file at base or tip. No requirement changed hands.

**measured**, digests in `evidence/pt0028.md` against the blobs at HEAD and the
worktree:

```
$ sha256sum <worktree files>            7d46224a9f29e8c6887d6850cdcec4a080bdcf3b0ed1df83bab78715f313939b  product-loopback spec.md
                                        c6123179962ba460c584b1dba62b42314689c11d4bfbd5a179f9ee1fed7a8fa2  qwen36-local-chat-api spec.md
$ git show HEAD:<file> | sha256sum      identical to the above
$ grep -oE '[0-9a-f]{64}' evidence/pt0028.md   7d46224a…3939b, c6123179962…a8fa2
```

Both quoted digests equal the staged files and the worktree bytes.

**measured**, the evidence's stated base `27f354827527ca142745040ea62ea8688a3e2c60`
carries the same two spec blobs as the review base (prefix digests equal), so the
`62 / 2` row remains reproducible from the declared base.

## 2. Behavior preserved — PASS

**inspected**, `product-loopback-08` at the tip (439 characters, measured with
`wc -c` on the statement line, inside the validator's 500 limit):

- "SHALL bind loopback by default" — the loopback default is kept, as the
  unchanged scenario "Default start stays loopback-only" also states.
- "Explicit exposure SHALL bind and admit clients only within one declared
  scope, never inferred from the bind address, interfaces or environment" — the
  declared-scope rule and the no-inference rule are kept; the four scopes and
  their definitions moved into the existing "Each scope admits only its own
  clients" scenario, with `allowlist` now spelled as "named client addresses or
  CIDRs". No scope was added, dropped or widened.
- "SHALL refuse startup without a resolvable scope, bearer credential or `Host`
  allowlist" — before any listener; the two startup scenarios ("An unresolvable
  scope is refused, never widened", "Exposure without a credential or allowlist
  is refused") are unchanged in substance and both still say the server refuses
  to start and never falls back to an unauthenticated listener.
- "check scope, credential and `Host` on every exposed request and reject
  violations before model work with a stable unauthorized or forbidden class" —
  per-request refusal precedes model work, and the class stays stable
  (`unauthorized` / `forbidden`).
- The closure row for `product-loopback-08` is untouched and still reads
  PARTIAL with the production binding NOT_RUN. The restructure did not upgrade a
  state.

**inspected**, `qwen36-local-chat-api-02` at the tip: it requires a positive
budget that fits the remaining served context per `-05`, requires agreement when
both spellings are present, and requires rejecting conflicting values before
inference without preferring one spelling. Scenarios cover the conflict
refusal, the one-or-two-equal acceptance, and a new scenario "The remaining
context supersedes the historical fixed ceiling" (97 admitted where the old 96
ceiling would have refused). The historical fixed ceiling is described as
superseded by the remaining-context rule in a note under the scenarios, with the
`ec04189a…` history cited; it is no longer stated as enforcement.

**measured**, the implementation agrees with the statement:
`src/local_chat_api/serve.rs:207` `budget()` computes
`remaining = context - count_prompt(messages)` and refuses only
`requested > remaining`, so no fixed ceiling remains; `src/local_chat_api/input.rs:141`
returns a `400 invalid_token_budget` when both spellings disagree, in input
validation before any model work. Statement, scenarios and code match.

## 3. Validation — PASS

**measured**, `openspec --version` → `1.14.3`, `openspec validate --all --strict`:

| Tree | Total | Passed | Failed |
| --- | ---: | ---: | ---: |
| tip `6130b2c` | 64 | 64 | 0 |
| base `846d6cf` | 64 | 62 | 2 |

At base the two failures are exactly `product-loopback` and
`qwen36-local-chat-api`, each the `>500 characters` requirement-text warning
("Host exposure is explicit, authenticated and bounded", "Token budget
precedence is rejection, not override"). At the tip both clear and nothing else
regressed. This reproduces the evidence table.

## 4. Other read-only gates — PASS

**measured**

```
$ python3 -B -m pytest -p no:cacheprovider -q tests/test_slices_tracker.py tests/test_gate_wiring.py
20 passed, 108 subtests passed in 0.11s

$ python3 -B scripts/check-openspec-sync.py --repo .
gate-report: openspec-sync OK — 22 checked; sets, claims, route and traceability maps
(subject sha256:16e39e18c2e7, standard sha256:b9760d6e1790)   exit 0

$ python3 -B scripts/check-release.py
PASS count=0 limit=5 remaining=5 latest=v0.1.0-alpha.62 head=6130b2c5d47… next=v0.1.0-alpha.63
total=477 excluded=34
WARNING: release v0.1.0-alpha.62 recovered an overrun: window count=6 reached limit=5
(plus the pre-existing warnings for older releases)   exit 0

$ python3 -B <overlay>/scripts/gen-checksums.py --repo . verify
gen-checksums: VERIFY OK — 115 checksums match
gate-report: checksums OK — 1161 checked (subject sha256:7fc63e674d79…, standard sha256:056a79d56ca7…)
exit 0
```

The checksum gate is **RUN**, not NOT_RUN: the `.devgate` overlay is absent from
the private clone, so it was invoked from the sibling `integration-62/.devgate`
in read-only `verify` mode against the private clone. Its `1161 checked` line
matches the commit message's claim.

`check-release.py` reports window `count=6` where `rev-list --first-parent
v0.1.0-alpha.61..6130b2c` returns seven commits; the gate counts substantive
commits only (`window_counts`, `ctx.substantive`), so the sixth is the excluded
record commit. The README quotes the gate's own figure and the gate's own line,
and both were reproduced.

## 5. README block — PASS

**measured**, `grep -c '^## Latest alpha: v0.1.0-alpha.62' README.md` → `1`;
`grep -n '^## v0.1.0-alpha'` → no accumulated older section. The block has one
`Changed:` line and one `Verify:` line.

**measured**, `rn.validate_note_section` from `scripts/check-release.py` over the
tip README returns the parsed note with no error, so the block satisfies the
release-note shape.

**measured**, the two quoted gate lines match the real gate output above
character for character:
`count=0 limit=5 remaining=5 latest=v0.1.0-alpha.62` and
`WARNING: release v0.1.0-alpha.62 recovered an overrun: window count=6 reached limit=5`.
The candidate-mode quote also matches the gate's own emitted wording: the gate
builds the message from `overrun()` and then applies
`.replace("create ", "recover with ", 1)`
(`scripts/check-release.py:343`), so a pre-tag candidate run prints
`… recover with v0.1.0-alpha.62 now, without rewriting history` exactly as quoted.
At the landed tip candidate mode now returns `candidate v0.1.0-alpha.62 is out of
sequence; expected v0.1.0-alpha.63` (measured), which is the expected state once
the tag exists.

No device, model, speed or fit claim: the Changed line ends "No device, model,
speed or fit claim is made." and states only validator totals and code-level
behaviour. The two spec restructures are stated as behaviour kept, not measured.

**measured**, hygiene scan of every added line in the range for `/home/`,
`/mnt/`, the account name, `user@host`, `.local`/`.lan`/`.internal`, `serial`,
IPv4 literals, `hostname`, `ssh ` and MAC-like pairs → no match. The diff names
only repository paths, requirement ids, the `ec04189a…` and `724e340f…` commit
ids, and the pinned tool version.

## 6. Citation policy and the rejected submission are absent — PASS

**measured**, the range touches no citation-policy path (`git log
--name-only 846d6cf..HEAD | grep -i citation` → no match) and no citation-policy
file is in `git diff --name-status`.

**measured**, `724e340ff250ee3de246257a91c3759500c062f3` is not an ancestor of
the tip. The only occurrence in the diff is the disclaimer sentence in
`evidence/pt0028.md` ("This replaces only the validator portion of the rejected
submission `724e340f…`. Its other changes and release record are not part of
these results."), which is the required scoping statement, not a reinstatement.

## Notes, not defects

1. The brief says the tip carries three commits; the range has two. See Sec. 0.
2. The evidence note records that the published PT-0028 binding names the Qwen
   target with an empty spec digest and is not evidence of source identity, and
   substitutes the two file digests. That is self-consistent and the digests were
   reproduced here; whoever closes TK-0134 should still record the version and
   totals line it asks for.
3. No task box was inspected for ticking; per this repository's rule a writer
   does not tick and the independent post-commit audit owns the ticks.
4. No nvdriver or alternate-driver surface is touched by this range, so the
   nvdriver source gate does not apply to this review.

## Verdict

Every required check was run in a private clone: provenance and requirement
ownership unchanged, the two target digests match the staged files, behaviour
preserved in statement, scenarios and code, 64/0 strict at the tip against 62/2
at base with the failures exactly the two corrected changes, the pytest, sync,
release and checksum gates green with the release gate's exact quoted lines
reproduced, one clean README block with no overclaim and no identifying data, and
no citation-policy or rejected-submission content in the tip. The two recorded
discrepancies are a commit-count error in the reviewing brief and an internal
count convention in the release gate, neither of which touches the work.

REVIEW PASS — fit to land at 6130b2c5d47ae2ec200932a3e3dfee49c0d71793

---

Redaction (lead, 2026-12-30): the Method line originally quoted the reviewer's
private local path. It is replaced with `<review-clone>`; no other word of the
review is changed.
