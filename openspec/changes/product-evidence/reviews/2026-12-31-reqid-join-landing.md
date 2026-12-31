# Landing confirmation — request-id join (F1) at `fb963140708ac8dc9bc083e9b14a9b7c5c2fe55c`

- **CONFIRMED** for landing at `fb963140708ac8dc9bc083e9b14a9b7c5c2fe55c`
  (`work/2026-12-31-reqid-join`; reviewed code at
  `173c307b45bb6731679f9eb3595bfab60f0c3323`, ancestor of this tip).
- Read against my PASS at `173c307b` (`2026-12-31-reqid-join.md`, committed as
  `714c2d3`). Reviewer unchanged and independent; this file is the only thing
  this review adds, left uncommitted.
- One declared exception to "green": the wrapped pre-push pair at this tip
  **exits 1** on seven repository-wide gate rows that are inherited from
  `origin/main` and name no file this branch touches (see G3). The code, the
  record and the cargo gates are green; that baseline is not.

Labels: **[measured]** a command and its output re-run here · **[inspected]**
a committed log, record or source read at this SHA.

## Point 1 — the merge regressed nothing. CONFIRMED

| Check | Result |
| --- | --- |
| `origin/main` `2e688aa4de9fe7f7536c6e47de0f451cf96dd24c` is an ancestor | yes [measured] |
| `git diff 173c307..fb96314 -- src/` | **empty**, 0 lines — the reviewed source is byte-identical [measured] |
| merge commit shape | `c3e3263` parents `714c2d3 2e688aa`: a real merge of main into the branch, not a rebase or a squash [measured] |
| conflict markers in the tree | none [measured] |
| main's own content survives the merge | `git diff 2e688aa..fb96314` names **nine** paths and nothing else: the six `src/` files, `tests/reqid_join.rs`, the two F1 records, and one appended column in the battery record [measured] |
| main's gates and procedure intact | `scripts/check-release.py`, `docs/GPU-TEST-PROCEDURE.md`, `scripts/run-gpu-tests.sh`, `tests/test_release.py`, `tests/test_prevention.py` are byte-identical to main [measured] |
| exactly one `report_request_cache` | `src/local_chat_api/served.rs:127` only [measured] |
| first-review invariants | hold by the empty `src/` diff: 21-counter request row with `read_ahead_bytes` last, cumulative row unchanged, `ServedFacts` untouched, `-` only as the no-request fallback, no CPU backend or fallback added [inspected] |

Nothing of my own from the first review was reverted, and the merge brought no
`src/` change from main into this lane.

## Point 2 — the evidence is honest. CONFIRMED

- `e30e16d` closes my **M1**: the F1 note's header now names the change commit
  `173c307b45bb6731679f9eb3595bfab60f0c3323`, the merged tip
  `c3e32637badc0ad08a476adfced32b7442cbeef1` and the `origin/main` SHA, and the
  executed-tests line names the change SHA instead of "this SHA" [inspected].
- `e30e16d` records my **L2** as deliberate (`pub mod served` is the reporting
  contract reached by the integration test; `publish = false`) and names my
  **M2** as its own non-blocking limit: the three-adapter assertion "proves the
  qualified call is present … not that the call is the argument at a seam a
  comment could shadow" [inspected]. Both are worded as limits, not as proofs.
- `fb96314` adds one battery column, `e30e16d`, to
  `openspec/changes/product-evidence/evidence/gpu-battery-2026-12-31.md` and the
  matching section to the F1 note. I read the run summary
  `/var/tmp/reqid-join-tmp/gpu-battery.log` against both [inspected]: revision
  `e30e16d…`, branch `work/2026-12-31-reqid-join`, cell `pascal-control`, public
  device label `gpu-0`, class `supervised-fixture-parity-device-lane`,
  `failed:0`, **14 PASS and 5 NOT_RUN** across 19 rows, each NOT_RUN with its
  blocker — the column matches the log row for row, including `rows.request-id-join PASS` and
  `rows.residency-format PASS`. The measured row in the log is
  `residency-request: scope=request req=msg_rustilio-<pid>-<clock>-<seq> …` with
  the declared key order, redacted to its shape, which is what both records
  quote.
- The bracket is closed on one identity: run start
  `PASS nvdriver master a1362dd3… up to date` and
  `PASS rebuild verified nvdriver a1362dd3… rust 1.101.0 …` after the run, both
  naming the same nvdriver commit [inspected].
- No live-device claim is made anywhere: `served.device-request`,
  `model-workload.gpu`, `live-lane.LQ-016` and `LQ-018` stay NOT_RUN with their
  pinned-artifact blockers, and the F1 note says in words that the battery "does
  not become a claim that a served Qwen3.8 or MiniCPM5 request on a live lane
  joined its row" [inspected]. That is the boundary my first review set.
- The battery ran at `e30e16d`, one commit before the record at this tip; `src/`
  is byte-identical between the two, so no code row rests on a pre-merge
  revision [measured].
- Still not shown, and correctly not claimed: a `PROFILE v=1 req=msg_…` row
  printed beside that request row on the device build. The log carries the
  residency row only, so item 1 of my first review's GPU list (the request row
  *and* its `PROFILE` row under one id) remains open until a served device
  request exists. No record here asserts otherwise.

## Point 3 — gates at the tip

Re-run by this review at `fb96314` [measured]:

```
python3 -B scripts/check-release.py
  PASS count=2 limit=5 remaining=3 latest=v0.1.0-alpha.81 head=fb96314… next=v0.1.0-alpha.82
python3 -B .devgate/scripts/gen-checksums.py verify --repo .
  gen-checksums: VERIFY OK — 125 checksums match; gate-report: checksums OK — 1272 checked
cargo fmt --all -- --check                        exit 0
cargo test --locked --all-features                659 passed, 0 failed, 138 ignored
cargo clippy --locked --all-targets --all-features -- -D warnings   exit 0
cargo test --locked --all-features --test citation_policy            4 passed
```

The citation-policy suite passes with the committed review note in the tree, so
the note did not trip it and no one-line full-SHA expansion is needed.

Read from the lane's logs, not re-run by me [inspected], in
`/var/tmp/reqid-join-tmp/`:

- `check-local-final.log` — bracket closed on `a1362dd3…`, `PASS: fb963140708a
  is pushed; the checkout is clean`, `check-release PASS count=2 …`, and the
  wrapped cargo sequence; the file ends **`check-local exit=1`**.
- `aiggp-final2.log` — bracket closed on `07956c8a…` (the tip advanced between
  the two wrapped runs, and each bracket is internally consistent);
  `totals: 23 OK, 7 FAIL, 2 NOT_RUN`; the file ends **`suite exit=1`**.

**G3 — the wrapped pair is red at the tip on inherited rows.** The seven FAIL
rows are `semantic-scan`, `secret-scan`, `charset`, `manifest-join`,
`proof-gate`, `spec-index`, `completion-audit`. Every finding names content that
predates this work and is byte-identical to `origin/main` `2e688aa`: the
`generic-api-key` in `openspec/changes/product-loopback/contracts/pack-M-13.json`
and the two doubled-ellipsis rows in `…/product-loopback/evidence/p21b/02-suite.txt`
(last touched 2026-12-29), the unwired `test_text_contract` /
`test_transport_contract` floors, the `validator-conformance-corrections` index
drift, the systemic proof ledger (229) and completion audit [measured: the named
files are unchanged versus main]. `semantic-scan` fails because the gate's
`typescript` tool is absent from this host. None of the seven is registered in
`.guardrails/failure-registry.jsonl` (13 rows, none naming these gates)
[measured]. So the branch adds no failure, but it also lands on a baseline that
is red and unregistered: the lead must record these seven rows as inherited with
an owner rather than cite the pair as green.

## Point 4 — hygiene. CONFIRMED

- No task box ticked: `openspec/changes/product-efficiency/tasks.md` has 0
  `[x]`; 12.1-12.3 are still `[ ]` [measured].
- No tag at HEAD; `latest=v0.1.0-alpha.81` is main's tag, unmoved [measured].
- `.devgate` untracked (0 files in the index) [measured].
- `Slice: SL-0047` in `714c2d3`, `e30e16d`, `fb96314`; the merge `c3e3263`
  carries no trailer, which matches part of the main-line merge precedent rather
  than a hard rule [inspected].
- My review note committed: `714c2d3` adds exactly the 211-line file and nothing
  else, the blob at this tip equals the one it added, and its three distinctive
  lines are intact — committed verbatim, not edited [measured].

## Carried findings

**L3 (new, LOW) — one commit message miscounts the battery.** `fb96314`'s message
says "15 executed rows PASS … four rows NOT_RUN"; the run summary it records has
19 rows, **14 PASS and 5 NOT_RUN** [measured]. The committed records are right
(the row table and the five-entry NOT_RUN table agree with the log), so this is
prose in a message, not a claim in the evidence.

**L4 (new, LOW) — the battery record's title is now stale.** Adding the fifth
column left the heading `executed at four lane tips` above a table with five SHA
columns (`173c307`, `893366c`, `2c3c4fa`, `5db8740`, `e30e16d`) [measured]. One
word; either the title counts the columns or it stops naming a number.

**L1 (from the first review) is still open.** `pt0048-cache-attribution.md:156`
still reads `Per-request req join key | OPEN`; the new note points forward to
PT-0048, but the OPEN row does not point back [measured]. Amend it (or have the
auditor do so) so the record does not carry two states. Non-blocking.
