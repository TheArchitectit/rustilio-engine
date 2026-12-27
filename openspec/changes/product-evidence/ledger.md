# P0.1 baseline ledger — pin, provenance and snapshots

**Status:** draft, P0.1a writer evidence. Independent audit pending.
**Package:** `product-evidence` under `local-inference-2026`.
**Authoring date:** 2026-12-26.
**Scope:** documentation only. No model read or run, no download, no hardware,
driver, device or CI action, and no LLM use. Every row is `inspected` unless it
says otherwise; a document is not a measurement.

## 1. Evidence tree pin

| Item | Public identity | Pre-scrub label | Role |
| --- | --- | --- | --- |
| Evidence tree | `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5`; tree `fadc8872b0e10858efb96555345068954fee97d8`; 2026-12-25 02:15:35Z; subject "Wire the AIGGP gate overlay and register the size policy" | `188dfde` | The immutable P0.1 baseline |
| Docs-only successor | `258b785db9ba3a2cedd95996c3157655021e5675`; tree `2ffc8446403a1d22cc9d2a7122e740ae07e8c273`; 2026-12-25 03:03:07Z; subject "Add precommit review snapshots with verified HEAD distinctions" | `582794f` | Snapshot/review evidence only; not baseline |
| Audit-only tree | `6a8ef2c7143326d79bc1732b2d65b370d5ff9371`; tree `383927b4c12b3bc09a2cea0501d9c0d0f8c18031`; 2026-12-25 03:25:32Z; subject "Audit the 293 baseline documents and distinguish gaps from execution evidence" | `80db0c9` | Review audit evidence only; not baseline |
| Current branch tip when this ledger was written | `ed1a002` (the ledger commit); base review tip `86fefb0` | `9e56d36` | Drift evidence; not baseline |

The 2026-12-26 public history scrub replaced the pre-scrub commit ids. The
mapping above is the only accepted translation; the old ids no longer resolve
in the public repository. Author and committer identity is normalized by the
root `.mailmap` to `TheArchitectit <241862351+TheArchitectit@users.noreply.github.com>`.
The raw rewritten commit header carries the scrub workspace path as part of the
mapped address; that is a recorded rewrite artifact, not a second author.

Rebaselining rule: a new dated entry supersedes this one. This entry and its pin
are never overwritten, and no snapshot, branch tip, docs-only tree or working
tree becomes the evidence tree by implication.

## 2. Drift and historical refs

| Ref or tree | State at review | Treatment |
| --- | --- | --- |
| `188dfde` / public `1ad0c7c` | baseline tree | P0.1 pin |
| `582794f` / public `258b785` | docs-only successor | review evidence; excluded from baseline |
| `80db0c9` / public `6a8ef2c` | audit-only successor | review evidence; excluded from baseline |
| `gh/queue-wave2` (tip `37d35e86`, historical label) | off-HEAD branch: branch-only automated-run logs, engine code and queue docs; forked from the baseline line | history, not a merge candidate; branch copies are stale and no automatic merge is safe |
| `gh/openspec-automated-run` (tip `2f48f3c7`, historical label) | off-HEAD branch: requirement-ID tagging across 41 docs, with two non-ID edits | history, not a merge candidate; an ID pass would have to be rebased, not merged |
| `gh/openspec-overnight` (tip `ef99e8ec`, historical label) | off-HEAD queue/overnight docs | history, not a merge candidate |
| Working tree | clean at authoring; local metadata was the review input | excluded; never baseline |

The two off-branch changes that are not pure ID tagging are the stale
`docs/inkling2-native-index.md` copy and the forward-looking sprint-plan
pointers; both must stay out of a merge. The full file-level disposition belongs
to the P0.1b ledger extension and the review snapshots.

## 3. Reference provenance

| Reference | Source | Revision | Date | Retrieval | Label | Use |
| --- | --- | --- | --- | --- | --- | --- |
| Strata | https://github.com/Niko1221/Strata/releases/tag/v0.2.38 | release `v0.2.38`, tag object `f390221ab376ebcab06a9778c6a1984918aea957`, peeled commit `91eb3c22e7e3986030e2304a5d6c77d7672c3494` | 2026-12-22 08:24:13Z | release page and tagged README, INSTALL, MODELS, QUANTS, DETAILS, AI_REFERENCE, SAFETY, source tree, feeds and release grid read; tag resolved by `git ls-remote` | inspected, not run; feeds were read, not signature-verified as an update | product parity target |
| Basalt | https://github.com/jesdga95/basalt/releases/tag/v0.11.0 | release `v0.11.0`, tag object `64fb4681fa3ecdfc911a2b4589a127be35c0dccc`, peeled commit `14a54d72362ff3c92d15acc19fd3054cf20bc3b6` | 2026-12-23 04:11:09Z | release/tag and `docs/architecture.md` read; tag resolved by `git ls-remote` | inspected, not run | secondary model-execution and drafting reference |
| llama.cpp | https://github.com/ggml-org/llama.cpp/releases/tag/b13708 | rolling prerelease `b13708`, tag `237d04487aef89b40e1b564bda5843308ac71b48` | 2026-12-25 00:45:32Z | release page and tagged server, quantize and build docs read; tag resolved by `git ls-remote` | inspected, not run | secondary Vulkan/device and offload reference |
| Ollama | https://github.com/ollama/ollama/releases/tag/v0.40.26 | release `v0.40.26`, tag `e26e8ad74e547a85e3c723c7410cee2ffe87cedf` | 2026-12-24 04:43:37Z | release, API, OpenAI-compatibility and GPU docs read; tag resolved by `git ls-remote` | inspected, not run | secondary GPU-support and offload reference |

No upstream installer, binary or engine was downloaded or run in this pass.
Publisher claims are leads, not reproduced facts. The historical harness pin
llama.cpp `1deefcca3` in `snapshots/logs2.md` is a review observation, not a
baseline.

## 4. Snapshot index

All paths below are under `docs/review-2026/snapshots/`. Each snapshot document
was read at the audit-only tree `6a8ef2c7143326d79bc1732b2d65b370d5ff9371`
(2026-12-25 03:25:32Z), where its blob is the reviewed copy. The off-branch refs
the snapshots describe are historical labels, not the revision of the document.
Each row is non-baseline, and this pin supersedes it for any baseline question.

| Snapshot | Scope | Docs | Read at | Treatment |
| --- | --- | --- | --- | --- |
| `logs0.md` | queue-wave2 automated runs, indices 0–13 | 14 | `6a8ef2c` | off-HEAD evidence; not baseline |
| `logs1.md` | queue-wave2 automated runs, indices 14–27 | 14 | `6a8ef2c` | off-HEAD evidence; not baseline |
| `logs2.md` | queue-wave2 automated runs, indices 28–41 | 14 | `6a8ef2c` | off-HEAD evidence; not baseline |
| `logs3.md` | queue-wave2 Wave 4/5 logs, items 33d–39 | 14 | `6a8ef2c` | off-HEAD evidence; not baseline |
| `logs4.md` | queue-wave2 item 39 tail | assigned slice | `6a8ef2c` | off-HEAD evidence; not baseline |
| `queues.md` | openspec run/overnight queue docs | 35 | `6a8ef2c` | off-HEAD evidence; not baseline |
| `research.md` | research documents | 6 | `6a8ef2c` | off-HEAD evidence; not baseline |
| `spec-diffs.md` | off-branch spec/document deltas | 41 | `6a8ef2c` | review evidence; not baseline |
| `wave.md` | queue-wave2 wave documents | 14 | `6a8ef2c` | off-HEAD evidence; not baseline |

Snapshot counts are the review's reported counts. The snapshot files retain
historical ref labels that no longer resolve; they are evidence labels, not
pins.

## 5. Evidence state and open items

- P0.1a deliverables present: pin, drift record, reference provenance and
  snapshot index. Reviewer reproduction is still required before the task boxes
  can be checked.
- P0.1b (portfolio manifest, workload contracts) is not started and no asset is
  admitted as complete, fit, paired or usable.
- The review's coverage and secret-scan limitations remain in force; the four
  tokenizer SHA literals are an open review item, not waived.
- No gate result is claimed here. The gate inventory and safety matrix are P0.2.
