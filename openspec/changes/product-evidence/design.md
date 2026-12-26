# Design — product evidence

## Decisions

1. **The evidence tree is immutable.** The baseline is `188dfdea0f5a984d3d601fccac968eb017c4ef3e` (`188dfde`). `582794fc72b19f0fb77e66dae95a6e46bb49c48a` (`582794f`) adds review snapshots only and is not a baseline. Historical package state, snapshots, branch tips and the uncommitted working tree are evidence with labels, never the pin. Rebaselining is a new dated ledger entry; it never overwrites the old one. The ledger cites repo-relative paths only; host names, account names, absolute private paths, serials and machine topology live in infra-info, never in tracked files or tracked filenames. This package and its ledger define which commit is the baseline; where another document labels a different tree, that label is evidence or drift only and never overrides the pin.
2. **Reference provenance is explicit.** Each external reference records source, revision, retrieval method and evidence class. Every row carries exactly one evidence class, drawn from `measured`, `inspected`, `inferred` or `unverified` — these four are the only classes, and no fifth class exists; a coverage state is a separate field, and `NOT_RUN` is a gate disposition, never an evidence class. Strata v0.2.38 is the product parity target; Basalt, llama.cpp and Ollama are secondary references. Publisher claims are leads, not reproduced facts.
3. **Manifest identity precedes workload claims.** A candidate row carries `(dev, ino, len, mtime/ctime, whole-file SHA-256 where available, header-coverage state)`, apparent size, declared geometry, aliases, unknown fields and admissibility. Hardlink aliases identify one backing file, not one allocation; a same-size different-inode asset requires separate verification.
4. **The workload contract declares targets first.** Fields: `workload_id`, candidate, graph class, footprint, context, precision, quality target, performance target, minimum sample count, `declared_at`, evidence class and coverage state. Quality covers exact deterministic tokens, stops and EOS against an independent same-artifact oracle, finite teacher-forced logits within predeclared tolerances, template and tool behavior, and vision only for projector-bearing families. Performance covers prefill, TTFT and decode percentiles plus measured resident, active, KV, state and IO bytes. An empty target means `NOT_RUN`; a target added after a result is invalid. The minimum sample count is declared before the run; a single sample is a smoke result and never performance evidence. The numeric floor per cell class is undeclared and carries the D-8 settlement's owner `rustilio maintainers` and expiry `2027-01-25` until the owner sets it.
5. **Gates are tri-state.** A gate record carries `gate_id`, head, command or check, environment, result in `{PASS, FAIL, NOT_RUN}` and evidence path. Every `NOT_RUN` row names an owner role and a reason (its blocker) and records an expiry, all on `NOT_RUN` rows and on no other row; a `PASS` or `FAIL` row carries no owner, blocker or expiry, and no row carries an invented owner, blocker or expiry. Where a required owner role or expiry is not yet supplied, the `NOT_RUN` row carries the D-8 settlement's owner `rustilio maintainers` and expiry `2027-01-25` rather than inventing one. `BLOCKED` is a workflow status, not a gate value: a blocked gate is recorded `NOT_RUN` with blocker, owner role and expiry. There is no `SKIP`, no blank and no implied pass. `PASS` records the evidence its gate type produces at the recorded head: captured command output for a runtime gate, and inspected evidence for a documentation-review gate — a reviewer attestation naming the reviewer session, pinned head and reviewed artifacts — which is not captured runtime output. `FAIL` retains its evidence (captured output for a runtime gate, the reviewer attestation for a documentation-review gate) and a written diagnosis. An audit verdict of PASS WITH FINDINGS is not a fourth gate state, and affected gates stay `FAIL` or `NOT_RUN`. Owner, blocker and expiry are never invented.
6. **Safety is an evidence constraint.** LLMs stay off. P0 performs no device or driver action, no negative test on a device, no model read or run and no download. Future hardware or live-model work needs separate authorization and is not implied here.

## Review decisions (2026-12-25)

Recorded from the 2026-12-25 full-tree review. The addenda package `evidence-governance-addenda` carries the owner-facing detail; this table binds how the decisions apply to P0.

| ID | Decision |
| --- | --- |
| D-REV-1 | Sensitive operational data goes to infra-info and any gitignored `infra-info/` drop; the tracked tree carries sanitized text only, and tracked filenames never carry hostnames. |
| D-REV-2 | Test doubles are permitted only to prove fail-closed, refusal, negative or error-boundary behavior. No success, parity, throughput, quality or acceptance claim may rest on a double. |
| D-REV-3 | The Pascal GP102 card is the research-control cell (G2); the 16 GiB Ada card is the product-qualification cell. They are separate gates and are never cross-credited. |
| D-REV-4 | A same-cell nvdriver PASS is a hard requirement of every P5 qualification, in addition to the stock P5.1a/b controls. Execution stays blocked until the alternate-driver contract and hardware are separately approved. |
| O-REV-1 | P5.2 owns device-path second-graph qualification; P6.2a owns release-envelope second-graph qualification (CPU/runtime contract). Each records its own evidence; neither cross-credits the other; with no device claim the P5.2 row stays `NOT_RUN`. |
| O-REV-2 | The definition of done counts tracked gate inputs only. `.devgate/` overlay runs are optional local extras; absence is a `NOT_RUN` row, never a pass and never a blocker to done. |
| O-REV-3 | Docs-only P3.2 exercises use labelled nameplate-plus-margin inputs and never claim observed capacity; "observed, not nameplate" binds real measurement cells. |
| O-REV-4 | The evidence class vocabulary is exactly measured / inspected / inferred / unverified. `NOT_RUN` is a gate disposition, never an evidence class. |
| O-REV-5 | The release cadence limit blocks in every mode, including candidate mode; an over-limit batch is refused, not warned. |
| O-REV-6 | Token-budget conflict behavior is code-as-truth: a conflicting `max_completion_tokens`/`max_tokens` pair is rejected. |

## Interfaces

Document contracts, not code: a ledger entry records pin, drift, references, snapshots and supersession; a manifest row records the identity tuple, coverage state (`complete candidate`, `header-coverage candidate`, `partial`, `absent`, `rejected`), design role and unknowns; a contract row records the targets above with `declared_at` before `result_at`; a gate record uses the tri-state schema, and the auditor reads artifacts rather than the writer's reasoning.

## Portfolio seed (design input)

| Candidate | Header/metadata seed | State | Design role |
| --- | --- | --- | --- |
| Qwen4 35B-A3B | 38.58 GB single GGUF, three hardlinks to one inode; 8/256 experts; SSM plus attention; embedded nextn | header-coverage candidate | primary daily tool and long-context workload |
| Muse Glimmer 30B | dense mixed-quant single-file variants; windowed attention | header-coverage candidate | second-graph candidate, dense long context |
| Inkling-2-Mini | GGUF 16.53 GB plus native 19.37 GB; 8/128; loop plus sliding-window attention | header-coverage candidate | second-graph candidate, native container |
| Ling 3.0 | 8.41 GB Q8_0; 8/128 hybrid | header-coverage candidate | small hybrid MoE isolator |
| Compact Qwen3 | 0.64 / 1.36 / 2.50 GB, separate dense candidates | header-coverage candidates | dense calibration |
| Qwen3.8 2B Q6_K | 1.61 GB hybrid | header-coverage candidate | hybrid calibration and oracle |
| Flash-Next | about 94 GB, two 3-shard sets, 10/512, mixed type | header-coverage candidate; beyond memory | tiering and read-ahead stress |
| DeepSeek V4.1 | 116.84 GB across three shards, 6/384; no `engram_embd` in those headers | manifest required; separate 2/5 tables rejected as a base | beyond-memory stress |

Header evidence is not proof of completeness, fit, pairing or usable context. Quant names are labels, not tensor-level verification. A compact Qwen3 model is a distinct header-coverage candidate and is not the Qwen3.8 2B Q6_K calibration artifact. The absent Qwen3.6 35B historical artifact is not required and is not admitted; a 27B asset is a different identity and needs its own row.

## Tradeoffs

- Strict pinning costs a rebase when work moves, and tri-state gates produce visible red and `NOT_RUN` rows; that is the price of not claiming unexecuted work.
- The manifest includes beyond-memory and partial sets, contracts declare targets before results, and no loader support or capability is implied; a candidate is a design input until identity, whole-file verification and a qualified run exist.

## Source-provenance addendum (2026-12-26, P0.1b)

The portfolio source review `docs/review-2026/local-models.md` formerly said
that its repo-relative citations were reads at baseline `188dfde`. Measured
2026-12-26: `git cat-file -e 188dfde:docs/review-2026/local-models.md` and
`git cat-file -e 188dfde:docs/review-2026/platform-charter.md` both fail;
neither path existed in the pinned tree. The review documents are post-pin
material and cannot be promoted to baseline inputs by their own headers. The
former statement is corrected in `local-models.md`; `docs/architecture.md` at
`188dfde` supplies pinned architecture context where needed. The immutable
pin, the four reference roles and the P0 no-model-read safety boundary do not
change.

The manifest therefore binds its reviewed portfolio to the exact authoring
head and Git blob. Private `(dev, ino, len, mtime/ctime)` values unavailable
in the tracked source are explicit unknowns, not invented identities or
admission to execution. No whole-file digest is inferred from apparent size.
The workload targets are dated before any result; the numeric sample floor
remains the D-8 open `NOT_RUN`, not an invented pass threshold.

## Audited sub-sprint lifecycle addendum (2026-12-26)

The persisted P0.1a reviewer record accepted its document content but could
not tick tasks 1.1–1.2: `scripts/check-product-plan.py` rejected every checked
row in any proposed package. That behavior conflicts with this package's
sprints, which independently accept P0.1a, P0.1b and then P0.2 work while the
package as a whole remains proposed. It also created a false lead message and
README anticipation of P0.1b acceptance before the corresponding files were
written. The persisted audit, not an anticipated verdict, is authoritative.

The existing offline structural check and its tests are therefore corrected,
without adding a parallel package or changing any model/device gate. A checked
task outside a declared sub-sprint remains `TASK_CHECKED`. A declared
sub-sprint may be audited only when its `tasks.md` section carries the exact
marker `**Audited sub-sprint acceptance:** P0.0a at \`<full-40-hex-head>\`.` —
where `P0.0a` is replaced by the actual declared child ID. The marker is
written by the independent reviewer only, after the sprint's pass conditions,
and links the report in its accompanying text. It never publishes or archives
a proposed package, turns a model/device `NOT_RUN` green or substitutes for
report evidence. Negative tests retain the old default rejection and cover a
different unreviewed sub-sprint beside a valid marker.

Tagged alpha.16 is immutable. Its note's claim of P0.1a task acceptance and its
anticipated P0.1b acceptance are superseded only by this addendum and the
persisted auditor verdict: document content was reviewed, the old structural
guard prevented P0.1a ticks, and P0.1b receives no tick without an accepted
P0.1a. The note also predicts no recovered warning at five changes, but the
actual tagged postcheck counts six and emits `release v0.1.0-alpha.16 recovered
an overrun: window count=6 reached limit=5`. The tag remains at
`ad72999e5832548b24ae3135ae0f267210585f1d`; neither text nor tag is rewritten.
A stale generated `openspec/INDEX.md` at the tagged head is regenerated and
re-checked, not omitted from the gate set. These errata do not claim that any
P0.1b task is accepted.