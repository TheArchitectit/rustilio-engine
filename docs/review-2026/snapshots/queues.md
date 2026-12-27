# Snapshot: `queues` partition — openspec run/overnight queue docs

Sanitized 2026-12-25 (D-REV-1): host identity and absolute paths removed; unredacted copy in the local infra-info drop.

**Audited HEAD:** `188dfdea0f5a984d3d601fccac968eb017c4ef3e` (`research/alternate-driver-support`).
**Refs:** `gh/openspec-automated-run` (`959492a2`), `gh/openspec-overnight` (`6ca4a8e9`).
**Partition key:** `queues` (35 unique off-HEAD docs; the `spec-diffs`, `logs*`, `wave`, `research` keys are other agents' scope). Authored file is the only change; all else read-only git/grep.
**Method:** read each doc fully (git show); counts cross-checked against the doc set and, where cheap, against the ref trees by `git grep`. No cargo/openspec/devgate runs; all gate numbers below are *doc claims*, not re-executed.

**Coverage caveat:** of the 35 rows, 9 are overnight run logs whose blobs are byte-identical to their automated-run counterparts (deduped out of the partition), and 9 doc-pairs (tree-inventory, sprint, evidence template, queue) exist in near-duplicate form on both refs differing only by queue name/status. Content is largely shared across the two refs.

---

## Divergence 1 (critical): automated-run violates its own hard rule

`gh/openspec-automated-run:openspec/AUTOMATED-RUN-QUEUE.md` hard rule: *"No spec-text mutation of existing packages (no `<!-- id: -->` markers added to the 39 pre-existing packages, no `// spec:` bindings). ID adoption there is a separate owner decision."* Its stop condition adds: *"Any temptation to touch ... existing spec text: stop."*

Items **12–14** do exactly the forbidden thing and are marked done in the same queue:
- item 12 (`...0850-item-12.md`): "55 requirement IDs inserted across 39 change packages" + `.guardrails/spec-dispositions.json` rewritten to 58 rows.
- item 13 (`...0900-item-13.md`): "55 `// spec:` marker placements across 29 test files"; ledger cut to 5 rows.
- item 14 (`...0910-item-14.md`): sets D-4 owner/expiry.

Verified on the ref (not just claimed): `git grep -l '<!-- id:' gh/openspec-automated-run -- 'openspec/changes/*/specs/*/spec.md'` → **41** files, vs **2** on `gh/openspec-overnight` and **3** on HEAD. The 55 tree-wide IDs exist **only** on `gh/openspec-automated-run`; HEAD and `queue-wave2` carry none. The "owner" for D-4 is asserted as `TheArchitectit (repository owner)` in item 14 with **no approval artifact in this partition** — treat as unapproved (no assumed approvals).

**Implication:** the automated-run branch smuggles a governance decision (ID-scheme adoption across 39 packages + test binding) through a queue that declared itself mutation-free. Do not merge it as-is. Either record an explicit out-of-queue owner D-1 approval, or revert items 12–14 and keep it proposal-only like overnight.

## Divergence 2 (critical): automated-run is internally inconsistent

The branch's own docs disagree on the canonical state, because the inventory docs were not refreshed after items 12–14:

| Claim | Source | Says |
| --- | --- | --- |
| "no spec edit… `.guardrails/spec-dispositions.json` is unchanged" | `inkling2.md`, `misc.md`, `qwen36.md` "What this is not" | proposal-only (stale) |
| "9/67 covered, 58 dispositioned… Source markers added: 0" | `id-map.md` "Application record" | post-item-12 snapshot (stale) |
| "62/67 covered, 5 dispositioned, 0 unhandled" | `README.md`, `dispositions.md`, `verification.md`, item 13/14 logs | post-item-13/14 |
| "The 55 adopted requirements remain unbound" | `verification.md` "What this does not prove" | contradicts its own 53-bound table |
| "items 1–13" | `README.md` header | item 14 also exists |

So "62/67 / 40/40" cannot be taken as a single verified number from this partition: two mutually exclusive ledgers/coverage figures coexist. Every gate result here is narrative (commit messages + markdown); no command transcript is attached in this key.

## Divergence 3 (high): overnight vs automated-run are mutually exclusive states of one tree

- `gh/openspec-overnight`: "proposal only… no marker, no binding, no ledger row." Verified: only the 2 pre-existing alternate-driver markers exist. Matches HEAD's tree state.
- `gh/openspec-automated-run`: "applied and bound 2026-12-24."

Three different D-4 owner/expiry states exist for the same rows: overnight `rustilio maintainers`, expiry *unset*; automated-run `TheArchitectit (repository owner)`, `2027-03-31` on five rows; the live working tree (uncommitted, see below) `rustilio maintainers (D-4 on lane-01/03, D-5 on lane-05)`, `2027-03-31` on the **3 lane rows only** (parity rows absent). Pick one owner string and one ledger.

## Divergence 4 (high): test bindings overstate coverage

`test-bindings.md` claims "it is not a name-only match", but many distinct requirements bind to the **same** test function:
- `inkling2-first-swa-01` & `-02` → `actual_inkling2_embeddings_and_first_swa_match_at_five_causal_positions`
- `inkling2-layer-zero-01/02`, `inkling2-static-prelude-01/02`, `inkling2-packed-moe-01/02`, `inkling2-text-chat-prompt-01/02/03` → one fn each
- `inkling2-raw-tokenizer-01/02/03` → `real_inkling_tokenizer_matches_strata`
- `qwen36-gguf-foundation-02/-03` + `qwen36-attention-recurrence-01` → `real_qwen36_stateful_mixers_match_independent_oracle`

A `// spec:` marker is a binding, not behavioral proof. "62/67 covered" must be read as "62 IDs have a marker", not "62 verified behaviours". Relabel before anyone treats it as a QA gate.

## Stale instructions / obsolete details

- Run recipes assume a different checkout path (`<engine-checkout>`); the actual checkout is elsewhere — the hardcoded path is stale.
- Gate block hardcodes a user-local npm-global `openspec` binary and suppresses a local rustc lint (`gqa.rs:148`); not valid on every host — unverified here.
- `overnight` header says "documented, not armed" but the body hardcodes a 60-min cron cadence; header is authoritative (no scheduler exists).
- Item-10 log and README describe "all ten items" then items 11–14 were appended without updating that line.

## Evidence not to lose

- **Known flake** (item 8): `anthropic_detected_tcp_reset_cannot_complete` (`tests/local_chat_api.rs:317`, "no further decode after observed reset") failed once in the full all-features suite, passed 3/3 isolated, **not retried into green**. Keep as a tracked flake: a future repeat is not necessarily a new regression, and must not be silenced blindly.
- **`ops/ci/nvdriver-lane/evidence-template.md`** is a genuinely good bundle contract (measured vs inspected/inferred/`NOT_RUN`; podman socket must be none; negative `check-cuda 99` must fail closed; 3/3 acceptance; "no retry turned a red run green"). Reuse for any hardwired run.
- **Capability plan** (`openspec/sprints/capabilities/alternate-driver-support.md`): route/criteria are sound (3 consecutive greens, named tested cell, no `NOT_RUN` without owner, recorded D-5 before blocking); `cuda-driver-selection 6/6`, `nvdriver-ci-lane 3/6` with `-01,-03,-05` `NOT_RUN` is consistent across docs.
- **Counts are internally consistent** across inventory docs: 39 non-alt capabilities / 55 requirements / 105 scenarios; +2 alt capabilities / 12 requirements = 41/67. (Independently re-verified by hand here; item 11's re-parse could not be replayed in this partition.)

## Shipped HEAD vs local snapshot

HEAD `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5` contains **none** of the 55 tree-wide IDs and no tree-wide ledger rows (3 spec files with markers = alternate-driver's own). At audit time the working tree on `research/alternate-driver-support` additionally carries **uncommitted** deltas: `.guardrails/spec-dispositions.json` (adds `expires: 2027-03-31` to the 3 lane rows; owner `rustilio maintainers`, D-4 for lane-01/03 and D-5 for lane-05), `docs/research/alternate-driver-support/{README,04-ci-runner-infra}.md`, `openspec/changes/alternate-driver-support/tasks.md`, `tests/driver_lane_policy.rs`, plus **untracked** `scripts/nvdriver/{evidence-lib,sprint02-baseline,sprint03-evidence}.sh`. None of that is on HEAD or on either audited ref; do not treat working-tree state as shipped.

---

## Compact manifest (35 rows, one per unique doc path in partition)

| Doc | Status | Note |
| --- | --- | --- |
| `gh/openspec-automated-run:docs/qa/automated-runs/2026-12-24T0745-item-01.md` | ok | inkling2 inventory 22c/31r/56s; gates claimed 40/40; no mutation. |
| `gh/openspec-automated-run:docs/qa/automated-runs/2026-12-24T0750-item-02.md` | ok | qwen36 14/17/36. |
| `gh/openspec-automated-run:docs/qa/automated-runs/2026-12-24T0755-item-03.md` | ok | misc 3/7/13; notes a commit-order gap. |
| `gh/openspec-automated-run:docs/qa/automated-runs/2026-12-24T0800-item-04.md` | ok | id-map proposal 67 req / 12 existing / 55 proposed. |
| `gh/openspec-automated-run:docs/qa/automated-runs/2026-12-24T0805-item-05.md` | ok | branch gate wrapper. |
| `gh/openspec-automated-run:docs/qa/automated-runs/2026-12-24T0810-item-06.md` | ok | Sprint 02 harness, dry-run only. |
| `gh/openspec-automated-run:docs/qa/automated-runs/2026-12-24T0815-item-07.md` | ok | Sprint 03 verifier, dry-run only. |
| `gh/openspec-automated-run:docs/qa/automated-runs/2026-12-24T0820-item-08.md` | ok | evidence template; records the loopback flake (divergence "evidence"). |
| `gh/openspec-automated-run:docs/qa/automated-runs/2026-12-24T0825-item-09.md` | ok | ledger review 9/12, 3 dispositioned, 0 unhandled. |
| `gh/openspec-automated-run:docs/qa/automated-runs/2026-12-24T0830-item-10.md` | stale | "all ten items" final pass; items 11–14 appended later. |
| `gh/openspec-automated-run:docs/qa/automated-runs/2026-12-24T0840-item-11.md` | ok | verification PASS claims (41c/67r). |
| `gh/openspec-automated-run:docs/qa/automated-runs/2026-12-24T0850-item-12.md` | CONFLICT | applies 55 IDs + 58-row ledger; violates queue hard rule. |
| `gh/openspec-automated-run:docs/qa/automated-runs/2026-12-24T0900-item-13.md` | CONFLICT | 55 `// spec:` markers across 29 test files; contradicts item 12 "no binding". |
| `gh/openspec-automated-run:docs/qa/automated-runs/2026-12-24T0910-item-14.md` | CONFLICT | D-4 owner/expiry "TheArchitectit"; differs from working tree. |
| `gh/openspec-automated-run:openspec/AUTOMATED-RUN-QUEUE.md` | CONFLICT | hard rule forbids what items 12–14 did; status records them as done. |
| `gh/openspec-automated-run:openspec/proposals/tree-inventory/README.md` | stale | says applied+bound 62/67; index says "items 1–13". |
| `gh/openspec-automated-run:openspec/proposals/tree-inventory/dispositions.md` | stale | 62/67, 5 dispositioned, owner TheArchitectit 2027-03-31. |
| `gh/openspec-automated-run:openspec/proposals/tree-inventory/id-map.md` | stale | "Application record" = 9/67, 58 dispositioned, "markers 0" (pre-item-13). |
| `gh/openspec-automated-run:openspec/proposals/tree-inventory/inkling2.md` | stale | claims no spec edit / ledger unchanged though applied. Counts correct. |
| `gh/openspec-automated-run:openspec/proposals/tree-inventory/misc.md` | stale | same contradiction; counts correct. |
| `gh/openspec-automated-run:openspec/proposals/tree-inventory/qwen36.md` | stale | same contradiction; counts correct. |
| `gh/openspec-automated-run:openspec/proposals/tree-inventory/test-bindings.md` | caution | 53 IDs / 55 placements, but shared-fn bindings undercut "not name-only". |
| `gh/openspec-automated-run:openspec/proposals/tree-inventory/verification.md` | stale | PASS table vs trailing "55 adopted remain unbound" contradiction. |
| `gh/openspec-automated-run:openspec/sprints/capabilities/alternate-driver-support.md` | ok | route/criteria sound; "did not change capability" is accurate. |
| `gh/openspec-automated-run:ops/ci/nvdriver-lane/evidence-template.md` | ok | strong reusable evidence contract. |
| `gh/openspec-overnight:docs/qa/overnight/2026-12-24T0830-item-10.md` | ok | final pass; all ten; proposal-only (differs from automated only by queue filename). |
| `gh/openspec-overnight:openspec/OVERNIGHT-QUEUE.md` | ok | "documented, not armed"; matches HEAD (no tree mutation). |
| `gh/openspec-overnight:openspec/proposals/tree-inventory/README.md` | ok | proposal-only; consistent with current HEAD tree. |
| `gh/openspec-overnight:openspec/proposals/tree-inventory/dispositions.md` | ok* | 9/12, 3 dispositioned, expiry unset; *but current HEAD ledger now has lane expiries (working tree only). |
| `gh/openspec-overnight:openspec/proposals/tree-inventory/id-map.md` | ok | proposal-only map; counts match the tree. |
| `gh/openspec-overnight:openspec/proposals/tree-inventory/inkling2.md` | ok | proposal-only; counts match. |
| `gh/openspec-overnight:openspec/proposals/tree-inventory/misc.md` | ok | proposal-only; counts match. |
| `gh/openspec-overnight:openspec/proposals/tree-inventory/qwen36.md` | ok | proposal-only; counts match. |
| `gh/openspec-overnight:openspec/sprints/capabilities/alternate-driver-support.md` | ok | same plan as automated-run; sound. |
| `gh/openspec-overnight:ops/ci/nvdriver-lane/evidence-template.md` | ok | same strong template. |

## Recommended reconciliation (actionable)

1. Choose one branch posture: keep `overnight` (proposal-only, matches HEAD) and treat `automated-run` as an experiment; or record an explicit out-of-queue owner D-1/D-4 approval and then merge item 12–14 with the queue hard rule amended to allow it.
2. If keeping automated-run, refresh `inkling2.md`/`misc.md`/`qwen36.md` "not a spec edit" sections, `id-map.md` application record, `verification.md` tail, and the README "items 1–13" line to one canonical state (pick 62/67-covered-5-dispositioned).
3. Relabel marketing of "62/67 covered" to "62 IDs bound to a test marker"; downgrade shared-function bindings to `PLAUSIBLE`/partial in any QA table.
4. Unify the D-4 owner string across overnight/automated-run/working-tree; add the 2 parity rows (or drop them) consistently.
5. Fix the run-recipe checkout path; drop or parameterise the hardcoded npm-global/rustc-lint assumptions.
6. Preserve the item-8 flake note and the evidence template; do not delete `scripts/nvdriver/*.sh` if still the intended harness (currently untracked).

## Limitations

- All gate/coverage figures are doc claims; no cargo/openspec/devgate command was run in this partition (out of scope by task rules).
- Counts re-verified by hand against the doc set, not by replaying item 11's live-tree parse.
- Working-tree uncommitted deltas described as observed at audit time; provenance (which agent/step produced them) is not knowable from this partition.
- 9 overnight item logs share blobs with automated-run and were deduped, not separately re-read beyond the shared content.
