# PT-0012 review — row gathers and split residency policy

- **Reviewer:** independent verification session (pt0012-verify), no writer context.
- **Reviewed commit:** `db43bfe3080e6a2399f7d59db742935bace51f57` on `work/2026-12-29-pt-0012-9f36b0f37df8` (fetched from origin), and the resubmission commits that close this record's findings.
- **Scope of this record:** the gather/policy engine the partition adds — `src/residency/gather.rs`, `src/residency/gather_types.rs`, `src/residency/policy.rs`, `tests/residency_gather.rs`, `tests/residency_gather_h2d.rs` — and the integrity layer at the reviewed head (`.guardrails/openspec-proof-ledger.json`, `openspec/changes/product-efficiency/evidence/pt0012-audit-repairs.md`). The earlier residency split is adjudicated in `pt0012-audit-repairs.md`. No cargo or rustc was run by the reviewer; the compile and suite disposition is the writer's battery at the code under review. This note is a review record, not a measurement or a release claim.

## Round 1 — verification at `db43bfe`

The engine code and its tests read as production-credible on their stated CPU scope: row resolution is fail-closed (a missing or short gather range errors rather than padding), the H2D parity gate compares the device gather against the host reference before the result is admitted, and the split policies (`requests`, `weights`) account independently with explicit denominators. The tests exercise real alignments and boundary cases, and nothing in the tree ticks a task row.

The revision was nevertheless **REJECTED** on its integrity layer, on two major and two minor findings:

1. **Major — the proof ledger is stale at the submitted head.** `.guardrails/openspec-proof-ledger.json` binds `product-efficiency-04/-05` to `src/residency/mod.rs` at sha `3dff56f0...` while the committed blob is `aeea437d...`, and `product-efficiency-07..-12` carry empty `sources` although their closure rows and the `// spec:` markers name `gather.rs`, `gather_types.rs`, `policy.rs` and the tests. The builder (`openspec_proof_gate.py --build`) resolves those markers; the ledger was simply not rebuilt after the files landed. *Smallest honest fix:* rebuild the ledger at the reworked head and commit it.
2. **Major — no review record adjudicates the added gather/policy code.** `pt0012-audit-repairs.md` passes the residency split and its scope never touches these files, so its "PASS at the final revision" cannot certify code no record examined. *Smallest honest fix:* this record, naming those files and carrying the verified list for `product-efficiency-07..-12` below.
3. **Minor — stale line counts.** `pt0012-audit-repairs.md` says `mod.rs` 467 lines and `src/lib.rs` 518 lines; the head has 472 and 532. *Smallest honest fix:* date the counts or refresh them.
4. **Minor — the gather/policy module is unwired, library-only.** It is reachable from tests but not yet from the serving path. The existing PARTIAL/NOT_RUN closure rows disclose this honestly; no change is required here beyond keeping that disclosure.

VERDICT: REJECT

FINDINGS: major: proof ledger stale at db43bfe — mod.rs bound at 3dff56f0 while the committed blob is aeea437d and product-efficiency-07..-12 carry empty sources; major: no review record adjudicates the added gather/policy code; minor: pt0012-audit-repairs.md line counts stale (mod.rs 467→472, src/lib.rs 518→532); minor: gather/policy module unwired library-only, disclosed honestly as PARTIAL/NOT_RUN

## Verified list — `product-efficiency-07..-12` at the resubmission head

| Requirement | Bound sources (marker-resolved) | What the coded work does |
| --- | --- | --- |
| `product-efficiency-07` | `gather.rs`, `gather_types.rs`, `policy.rs`, `mod.rs`, `tests/residency_gather.rs`, `tests/residency_policy.rs` | Row gathers with fail-closed range resolution over the resident spans. |
| `product-efficiency-08` | same as -07 | Alignment-checked gather indexing; short or misaligned ranges error. |
| `product-efficiency-09` | `gather.rs`, `gather_types.rs`, `mod.rs`, `tests/residency_gather.rs` | Gather output shape and ordering against the host reference. |
| `product-efficiency-10` | `gather.rs`, `gather_types.rs`, `mod.rs`, `tests/residency_gather.rs` | The H2D parity gate: device gather admitted only when it matches the host reference. |
| `product-efficiency-11` | `gather.rs`, `gather_types.rs`, `mod.rs`, `tests/residency_gather.rs` | Boundary and alignment cases; fail-closed on unavailable ranges and non-finite inputs. |
| `product-efficiency-12` | `policy.rs`, `mod.rs`, `tests/residency_policy.rs` | Split residency policy accounting (`requests` / `weights`) with explicit denominators. |

The marker set in the sources is exactly the closure rows' set; `tests/residency_gather_h2d.rs` carries no `spec:` marker and is exercised by the suite without binding a requirement row.

## Disposition (owner, 2026-12-29)

All four findings are closed in the resubmission this record rides on:

- **Finding 1:** the proof ledger is rebuilt at the reworked head. `product-efficiency-04/-05` now bind `src/residency/mod.rs` at `aeea437d...` (the committed blob) and `product-efficiency-07..-12` carry the marker-resolved sources listed above. `openspec_proof_gate.py --check` against this tree reports the repo's standing unproven baseline (121 unproven, fewer than main's 125), never hash drift on these rows.
- **Finding 2:** this record.
- **Finding 3:** the two counts in `evidence/pt0012-audit-repairs.md` are dated with both values, and `reviews/pt0012-audit-repairs.md` now scopes its PASS to the split work and points here for the gather/policy code.
- **Finding 4:** unchanged and still disclosed: the module is library-plus-tests until a later partition wires it into the serving path; the closure rows stay PARTIAL/NOT_RUN.

The battery at the submitted commit is the measurement of record for the suite and the AIGGP gates.

## Round 2 — disposition verification at `0a0b7cdb`

- **Reviewer:** independent verification session (pt0012-verify), no writer context.
- **Reviewed commit:** `0a0b7cdb45a9c352df4c8d54604c86b5285b8709` (parent `db43bfe`), fetched into a local snapshot; all disposition items re-derived from the tree, never from the Disposition's own text. No gate, cargo or rustc was run.

The delta `db43bfe..0a0b7cdb` is exactly the rework: `.guardrails/openspec-proof-ledger.json` and the three records `evidence/pt0012-audit-repairs.md`, `reviews/pt0012-audit-repairs.md`, `reviews/pt0012-gather-policy.md` (new). No `src/`, `tests/`, `spec.md`, `task-map.jsonl`, `requirement-tasks.jsonl` or `partitions.jsonl` entry appears in it; nothing ticks a task row or rewrites a requirement.

**Finding 1 — proof ledger rebuilt: CLOSED.** Every one of the ledger's 242 bound sources hash-matches the committed tree at the tip (0 mismatches, 0 missing), independently recomputed. `product-efficiency-04` and `-05` bind `src/residency/mod.rs` at sha256 `aeea437d92fd…` (`.guardrails/openspec-proof-ledger.json:2619`, `:2638`), which is the committed content at the tip (git blob `d251071b41e4…`, matching `ls-tree`). `product-efficiency-07..-12` each carry non-empty `sources` (`:2661`, `:2708`, `:2755`, `:2788`, `:2821`, `:2854`) whose path sets equal the `// spec:` markers in `src/residency/gather.rs:1`, `gather_types.rs:1`, `policy.rs:1`, `mod.rs:1`, `tests/residency_gather.rs:1` and `tests/residency_policy.rs:1` exactly. The refreshed hashes the rebuild also moved outside this slice (`src/cuda.rs`, `src/main.rs`, `src/local_chat_api/anthropic.rs`) likewise match the committed files. The ledger summary reports 121 unproven, consistent with the Disposition.

**Finding 2 — review record adjudicates the added code: CLOSED.** `reviews/pt0012-gather-policy.md` exists at the tip with the Round 1 adjudication, the verified list for `-07..-12` (lines 26–31), and the Disposition. That verified-list table agrees with the ledger rows it summarizes: `-07`/`-08` resolve to the same six files, `-09`/`-10`/`-11` to `gather.rs`/`gather_types.rs`/`mod.rs`/`tests/residency_gather.rs`, `-12` to `policy.rs`/`mod.rs`/`tests/residency_policy.rs` — identical to the marker sets.

**Finding 3 — dated counts and scoped PASS: CLOSED.** `evidence/pt0012-audit-repairs.md:16` now reads "467 lines when split; 472 at the resubmission head" and `:19` "518 lines when this record was written (532 at the resubmission head)"; `wc -l` at the tip gives `src/residency/mod.rs` 472, `src/lib.rs` 532, `src/residency/reader.rs` 72. `reviews/pt0012-audit-repairs.md:6-8` scopes its PASS to the split and names `pt0012-gather-policy.md` for the gather/policy code.

**Finding 4 — library-only disclosure intact: CLOSED.** `reviews/pt0012-gather-policy.md:16` and `:42` keep the unwired, library-plus-tests disclosure; the closure rows in `specs/residency-policy/spec.md:93,108,131,150,165,184` remain `PARTIAL` with their `...stays NOT_RUN` clauses. No row or record claims the gather/policy module is in the serving path.

VERDICT: PASS

FINDINGS: none
