# Inkling-2 coda audit (k=inkling-a)

Semantic audit of 46 pinned-HEAD paths: 10 coda/core evidence documents and 6 OpenSpec packages
(entry 18, continuation 19, q8 20, tail-static 21-22, exit 23, head-link). Read-only; no proof test,
oracle, provider byte, OpenSpec CLI or network was executed. All numeric range counts and byte totals in
the docs were recomputed from `scripts/inkling2-coda*-ranges.tsv` and match exactly.

## Ranked gaps

1. **[high] Parity baseline contradicts the recorded coda evidence.** `docs/parity/strata-v0.2.38.md:46`
   lists "coda" among what "remain open" and links none of the six coda docs or the head-link doc.
   The docs record controlled operator proofs for layers 18-23 plus a six-visit head transaction.
   Correction: link `docs/inkling2-coda-entry.md` through `docs/inkling2-coda-head-link.md` and narrow the
   open clause to "whole-coda binding to the real repeated pass, generation, devices".
2. **[high] Documented rejection behavior contradicts the code.** `docs/inkling2-coda-exit.md:5` says the
   adapter "does not read or reject a contradictory `attention.sliding_window_pattern`". Every coda binder
   calls `validate_profile` (`src/inkling2/coda_entry.rs:138-140`), which fails any pattern that is not the
   pinned 24-value array (`src/inkling2/schedule.rs:85-93`). Correction: say the binder fails closed on a
   contradictory pattern and simply does not reclassify visits on near-match checkpoints; align
   `docs/inkling2-coda-tail-static.md:9`.
3. **[high] Spec acceptance criteria are not normative.** All six `spec.md` files say "within the stated
   bounds" / "oracle field bounds" at line 10 and never state a bound. Bounds live in test arrays
   (e.g. `tests/inkling2_coda18.rs:105-107`) and doc prose peak-error measurements
   (`docs/inkling2-coda-exit.md:7`). Correction: add a per-field tolerance table to each design/spec, or
   cite the test constant, and label doc numbers as measurements.
4. **[high] Proofs cannot be re-verified from the checkout.** Every proof test is `#[ignore]` with
   env-pointed bundles (`tests/inkling2_coda18.rs:86-90`, `tests/inkling2_coda_head_link.rs:176-196`),
   wrappers run `--ignored` (`scripts/check-inkling2-coda18.sh:24`), and acquisition is a live Hugging Face
   ranged fetch (`scripts/inkling2-gguf-oracle.py:13,22-37`). Docs commands show only `PYTHON=...` and omit
   the network prerequisite and the offline `--prefix` option (`scripts/inkling2-swa-oracle.py:118-129`).
   "Two independent provider acquisitions matched" (`docs/inkling2-coda-entry.md:7` and siblings) is an
   unverifiable external claim. Correction: commit per-layer proof manifests (prefix SHA, oracle SHA,
   range-TSV hash) or an offline fixture path, and label acquisition claims unverified.
5. **[high] Sprint and exit state are not auditable.** Each package has one prose-only sprint file with no
   entry, dependency, exit or feasibility section, and no `sprint-plan.md`, although
   `openspec/SPRINTS.md:5-7` says the route lives there; the six changes are absent from the "Active
   changes" table (`openspec/SPRINTS.md:9-13`). Task 1.3 ("independent review and exact-tree acceptance
   gates") is unchecked in all six `tasks.md`, and `.guardrails/spec-dispositions.json` contains only
   drv-lane entries. State: implementation claim present, exit gate open/unverified.
6. **[medium] Traceability ids are wrong or unmapped.** `openspec/changes/inkling2-coda-head-link/traceability.md:1`
   assigns head logits to INF-06, but INF-06 is "Lossless speculative drafting" (`docs/parity/strata-v0.2.38.md:18`);
   `inkling2-full-output-head/traceability.md:5-6` maps the same work to INF-01/INF-03. The other coda rows
   use INF-01/INF-05 as loose buckets with no requirement/scenario IDs, and two files use prose instead of
   the table `inkling2-coda-continuation/traceability.md:3-9` and `inkling2-coda-entry/traceability.md:3-9` use.
7. **[medium] The whole-coda path has no owner.** Every package excludes the real repeated-pass predecessor
   (`docs/inkling2-coda-entry.md:3`, `docs/inkling2-coda-head-link.md:3`).
   `openspec/changes/inkling2-coda-entry/sprints/01-coda-boundary.md:2` asserts a separate gate for
   "completing the repeated core and visiting all six coda layers with a live shared session", but no
   change, task or spec defines it. All six changes can close while an Inkling coda still cannot run.
8. **[medium] Missing documents.** No coda overview/index (`docs/` has six per-layer docs and no index), no
   published `openspec/specs/` baseline at all, no `sprint-plan.md` per change, and
   `openspec/OVERNIGHT-QUEUE.md:34` promises `openspec/proposals/tree-inventory/inkling2.md`, which does not
   exist in HEAD. Correction: add layer->doc->spec->test->golden-SHA index; run queue item 1.
9. **[medium] Historical vs current claims are unmarked.** `docs/inkling2-coda-q8.md:3` ("Only layer 20 is
   implemented here") and `docs/inkling2-coda-tail-static.md:9` ("does not implement ... layer 23") are
   slice-scoped and superseded by the later docs. Correction: label them "at this slice" or point to the
   superseding doc.
10. **[low] Oracle SHA published only for layers 18/19.** `docs/inkling2-coda-entry.md:7` and
    `docs/inkling2-coda-continuation.md:7` publish `0e36...`/`d68e...`; q8, tail-static, exit and head-link
    omit the oracle SHAs their tests pin (`59dacf54...`, `039688d0...`, `c6ed54ed...`, `24bd0f85...`,
    `tests/inkling2_coda_tail_static.rs` and `tests/inkling2_coda23.rs`). Add a SHA block per doc.
11. **[low] Unexplained arity change for global attention.** `docs/inkling2-core-global.md:3` describes
    layer 11 global attention with three depth inputs; `docs/inkling2-coda-exit.md:3` and
    `src/inkling2/coda_entry.rs` (`attention_mix: [[f32; 5]; 3]`) use five (four bank + current) at layer 23.
    Verify against the pinned `ink_cpu_backend.cpp` and state the reason.
12. **[low] No doc<->package links.** No coda proposal/traceability cites its `docs/inkling2-coda-*.md`
    evidence path; core docs map to differently named packages
    (`docs/inkling2-final-core-global.md` vs `openspec/changes/inkling2-first-pass-completion` and
    `inkling2-first-core-global`, out of this slice's scope). Add an "Evidence" link in each proposal.

## Document verdicts (evidence docs)

- Layer numbers, virtual visits, range counts and byte totals match the TSVs and the schedule table
  (`docs/inkling2-cpu-visit-schedule.md:8-11`, 48 visits) for all six coda layers and the three core docs.
- Coda entry/continuation/q8/tail/head numbers and claim boundaries are internally consistent with each
  other and with `src/inkling2/coda_entry.rs` staging/commit behavior; the exit doc's pattern sentence is
  the one direct contradiction (gap 2).
- `docs/inkling2-core-global.md:9` and `docs/inkling2-core-static.md:13` correctly preserve the earlier
  layer-5 raw K misses; no cross-doc erasure found.
- Exact-run commands match wrapper usage for all coda scripts and the three core scripts; the missing
  prerequisite is the live provider fetch (gap 4), not argument shape.

## OpenSpec package verdicts

| Package | Spec vs design | Tasks vs evidence | Sprint | Traceability | Verdict |
| --- | --- | --- | --- | --- | --- |
| inkling2-coda-entry | consistent (4/5-state boundary, no additive residual) | 1.1-1.2 checked, tests exist but ignored; 1.3 open | prose only | table; INF buckets loose | gap (exit gate, bounds) |
| inkling2-coda-continuation | consistent (additive interior) | same | prose only | table; INF buckets loose | gap |
| inkling2-coda-q8 | consistent (side-scale rejection tested, `tests/inkling2_coda20.rs:117-124`) | same | prose only | prose, no IDs | gap |
| inkling2-coda-tail-static | consistent (pair atomic, reuses layer-20 oracle at `scripts/inkling2-coda-tail-static-oracle.py:8`) | same | prose only | prose, no IDs | gap |
| inkling2-coda-exit | consistent (3 query rows, dynamic taps tested) | same | prose only | prose, no IDs | gap (plus doc gap 2) |
| inkling2-coda-head-link | consistent (atomic six visits + optional scoring, verified in `src/inkling2/coda_entry.rs` step) | same | prose only | INF-06 wrong | gap |

No package has a numerically testable SHALL, an entry/exit sprint contract, an independent-review record,
or a disposition entry. Checked boxes are implementation claims, not proof.

## Coverage table

| `path` | status | specific brief evidence or issue/reference |
| --- | --- | --- |
| `docs/inkling2-coda-continuation.md` | reviewed, consistent | 76 ranges/150,961,152 B match TSV; oracle `d68e...` matches test; acquisition claim unverified |
| `docs/inkling2-coda-entry.md` | reviewed, consistent | 72 ranges/142,003,200 B match TSV; oracle `0e36...`; line 7 acquisition unverified |
| `docs/inkling2-coda-exit.md` | reviewed, gap | numeric evidence matches test; line 5 pattern-rejection claim false vs `schedule.rs:85-93` |
| `docs/inkling2-coda-head-link.md` | reviewed, consistent | atomic six-visit step matches `src/inkling2/coda_entry.rs:511-586`; no oracle SHA published |
| `docs/inkling2-coda-q8.md` | reviewed, consistent | 76 ranges/266,915,840 B match TSV; line 3 slice-scoped wording; no oracle SHA |
| `docs/inkling2-coda-tail-static.md` | reviewed, consistent | 74/258,455,552 B and 78/275,376,128 B match; line 9 wording needs align |
| `docs/inkling2-core-global.md` | reviewed, consistent | 74 ranges/137,856,000 B match; 4 raw K misses preserved |
| `docs/inkling2-core-static.md` | reviewed, consistent | 288 ranges/568,012,800 B match; layer table is measurement, not bound |
| `docs/inkling2-cpu-visit-schedule.md` | reviewed, consistent | 48-visit and cache-slot claims match `src/inkling2/schedule.rs`; no owning spec package |
| `docs/inkling2-final-core-global.md` | reviewed, consistent | 58 ranges/102,024,192 B match; package link is out-of-scope mismatch |
| `openspec/changes/inkling2-coda-continuation/design.md` | reviewed, consistent | shared private coda implementation matches `coda_entry.rs` |
| `openspec/changes/inkling2-coda-continuation/proposal.md` | reviewed, consistent | scope matches docs; no doc link |
| `openspec/changes/inkling2-coda-continuation/specs/inkling2-coda-continuation/spec.md` | reviewed, gap | line 10 "stated bounds" undefined |
| `openspec/changes/inkling2-coda-continuation/sprints/01-first-interior-visit.md` | reviewed, gap | no entry/deps/exit/feasibility |
| `openspec/changes/inkling2-coda-continuation/tasks.md` | reviewed, gap | 1.3 open; 1.1-1.2 rest on ignored external proofs |
| `openspec/changes/inkling2-coda-continuation/traceability.md` | reviewed, gap | INF-01/05 loose buckets; no requirement/scenario IDs |
| `openspec/changes/inkling2-coda-entry/design.md` | reviewed, consistent | 4-state attention, 5-state MLP matches `stage_entry` |
| `openspec/changes/inkling2-coda-entry/proposal.md` | reviewed, consistent | scope matches docs; no doc link |
| `openspec/changes/inkling2-coda-entry/specs/inkling2-coda-entry/spec.md` | reviewed, gap | line 10 bounds undefined; scenarios otherwise implemented/tested |
| `openspec/changes/inkling2-coda-entry/sprints/01-coda-boundary.md` | reviewed, gap | asserts live-session gate with no owning change |
| `openspec/changes/inkling2-coda-entry/tasks.md` | reviewed, gap | 1.3 open; negative-case test exists but ignored |
| `openspec/changes/inkling2-coda-entry/traceability.md` | reviewed, gap | INF-01 "block boundary" not a parity category |
| `openspec/changes/inkling2-coda-exit/design.md` | reviewed, consistent | three query rows match `attention_mix [[f32;5];3]` |
| `openspec/changes/inkling2-coda-exit/proposal.md` | reviewed, consistent | scope matches docs; no doc link |
| `openspec/changes/inkling2-coda-exit/specs/inkling2-coda-exit/spec.md` | reviewed, gap | line 10 bounds undefined |
| `openspec/changes/inkling2-coda-exit/sprints/01-final-global-coda.md` | reviewed, gap | one sentence, no exit/deps |
| `openspec/changes/inkling2-coda-exit/tasks.md` | reviewed, gap | 1.3 open; external evidence |
| `openspec/changes/inkling2-coda-exit/traceability.md` | reviewed, gap | prose format; no IDs |
| `openspec/changes/inkling2-coda-head-link/design.md` | reviewed, consistent | bank threading and `want_scores=false` match code |
| `openspec/changes/inkling2-coda-head-link/proposal.md` | reviewed, consistent | scope matches docs; no doc link |
| `openspec/changes/inkling2-coda-head-link/specs/inkling2-coda-head-link/spec.md` | reviewed, gap | line 10 bounds undefined |
| `openspec/changes/inkling2-coda-head-link/sprints/01-coda-to-head.md` | reviewed, gap | no entry/deps/exit |
| `openspec/changes/inkling2-coda-head-link/tasks.md` | reviewed, gap | 1.3 open; ignored six-visit proof |
| `openspec/changes/inkling2-coda-head-link/traceability.md` | reviewed, gap | line 1 INF-06 mislabeled (speculative drafting) |
| `openspec/changes/inkling2-coda-q8/design.md` | reviewed, consistent | explicit Q8_0 binder matches side-scale rejection test |
| `openspec/changes/inkling2-coda-q8/proposal.md` | reviewed, consistent | scope matches docs; no doc link |
| `openspec/changes/inkling2-coda-q8/specs/inkling2-coda-q8/spec.md` | reviewed, gap | line 10 bounds undefined |
| `openspec/changes/inkling2-coda-q8/sprints/01-first-q8-coda-visit.md` | reviewed, gap | one sentence, no exit/deps |
| `openspec/changes/inkling2-coda-q8/tasks.md` | reviewed, gap | 1.3 open; external evidence |
| `openspec/changes/inkling2-coda-q8/traceability.md` | reviewed, gap | prose format; no IDs |
| `openspec/changes/inkling2-coda-tail-static/design.md` | reviewed, consistent | pair staging and layer-20 oracle reuse match code/script |
| `openspec/changes/inkling2-coda-tail-static/proposal.md` | reviewed, consistent | scope matches docs; no doc link |
| `openspec/changes/inkling2-coda-tail-static/specs/inkling2-coda-tail-static/spec.md` | reviewed, gap | line 10 bounds undefined |
| `openspec/changes/inkling2-coda-tail-static/sprints/01-static-tail.md` | reviewed, gap | one sentence, no exit/deps |
| `openspec/changes/inkling2-coda-tail-static/tasks.md` | reviewed, gap | 1.3 open; external evidence |
| `openspec/changes/inkling2-coda-tail-static/traceability.md` | reviewed, gap | prose format; no IDs |

## Limitations

- External artifacts (provider GGUF, two acquisitions, oracle JSONs, golden digests beyond in-repo pins)
  were not accessible; all acquisition, error-magnitude and distinct-expert counts are unverified. Only
  in-repo range counts, byte sums, pinned SHAs and code/doc/test consistency were checked.
- No test, oracle, script or OpenSpec CLI was executed (read-only audit); ignored proof tests were read, not run.
- inkling-b and core packages were sampled only to check linkage and parity drift; their contents are out
  of this slice's scope. Working-tree edits were deliberately ignored; only pinned HEAD was audited.
