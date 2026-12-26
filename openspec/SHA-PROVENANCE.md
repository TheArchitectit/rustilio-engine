# OpenSpec change-package SHA provenance

Started by hand at 2026-12-25 on branch `work/review-addenda-2026-12-25` from
base `d489d6ec1ccb878b50d10f41217a9404e61bbea4`, after the wave landed at
`36ebf8bc7cf4b7b66dea07dd5737239dea830369`. **Completed by task 5.1 at the
release commit `0feaba0753ccb52d0b001f899c73848c39e49f7a`** — the commit the
release tags `v0.1.0-alpha.1` (alpha cadence) and `v0.1.0` (doc-version-01,
strict semver) point at, cut and pushed 2026-12-25. Every row below is the
state **as of that release commit**: a value is `UNSET` only until its commit
exists, never invented (tasks 2.8/5.1). One package was authored after that
commit: `driver-offline-preflight` was re-derived by the 2026-12-25 post-commit
audit to its last authoring commit
`7eeb14d4101a74a3ce888921788b8681cd29dbb1`, which is that row's pinned state.
`nvrtc-pin-first-only` is newer still: it landed at
`22c34bccff7bda05936388c050b73b2f553c409a`, and the release commit contains that
pin. `cuda-loader-interposer-bound` is the newest: it landed at
`8b1d3d59b4ff29b8b93b26f4e75fec74674f9f2b` after the release commit and records
its authored-at commit as `recorded-no-citations`. `orev-ruling-bindings` is
newer still, new in this uncommitted wave, cut from
`4f585775a6dd01b485ee83fb473724cea87d9c8e`; it has no authored-at commit yet and
records `new-this-wave`.

A later commit that touches a package moves that package's last-commit SHA past
its row here; the next regeneration (task 5.11 discipline) records the movement.
This manifest is carried by the post-release record commit that follows the
tags; that commit touches `openspec/changes/evidence-governance-addenda` only
(post-release status notes in `tasks.md`), so exactly that one row is advanced
by the record commit itself (its last-commit SHA moves, and its notes cite the
release commit). Its row below still pins the state at the release commit,
which is the audited state.

This is a **status manifest of git SHAs**. It is a human-readable inventory of
which commit each change package was last authored at and which full commit
SHAs each package's markdown cites as evidence. It is **not** a competing
digest format: the enforced digest format for requirements is the framework's
proof ledger (`.guardrails/openspec-proof-ledger.json`, schema
`devgate.openspec-proof/v1`, requirement -> source file -> sha256). This file
records provenance, not proof.

## How to read the table

- **Package** — the directory name under `openspec/changes/`.
- **Last-commit SHA** — `git log -1` for `openspec/changes/<package>` as of the
  release commit `0feaba0753ccb52d0b001f899c73848c39e49f7a`. A package that is
  new in an uncommitted wave has no authored-at commit; its row names the base
  it was cut from and is marked `new-this-wave`.
- **Date** — the author date of that last commit.
- **Cited evidence SHAs** — a standalone **full 40-character** git SHA found in
  the package's `*.md` files (proposal, design, tasks, traceability, specs,
  sprint plans, evidence). Abbreviated SHAs (7-39 characters) are deliberately
  **not** listed: an abbreviation cannot be resolved to a commit, so it cannot
  pin provenance, and a state of `pinned` requires a full SHA. A package whose
  markdown cites only abbreviated SHAs therefore shows `none`. `none` means no
  full-SHA citation; it does not mean the package cites nothing.
- **Provenance state** — one of:
  - `pinned` — an authored-at commit SHA is recorded **and** the package cites
    at least one full 40-character evidence SHA;
  - `recorded-no-citations` — an authored-at commit SHA is recorded, but the
    package cites no full 40-character evidence SHA (it may cite abbreviated
    SHAs or none);
  - `new-this-wave` — the package is new in an uncommitted wave; it has no
    authored-at commit yet, only the base it was cut from.

## Summary

60 packages: **10 pinned**, **47 recorded-no-citations**, **3 new-this-wave**.

- pinned: `alpha-release-discipline`, `alternate-driver-support`,
  `driver-offline-preflight`,
  `evidence-governance-addenda`,
  `nvrtc-pin-first-only`,
  `inkling2-raw-tokenizer`, `product-evidence`, `product-measurement`,
  `recover-cpu-verification`, `recover-packed-dense`.
- `nvrtc-pin-first-only` is pinned at its landed commit
  `22c34bccff7bda05936388c050b73b2f553c409a`; the wave it was cut from is
  `80e3fe59271c5650111e9a72659288ab3fead2d5`.
- `cuda-loader-interposer-bound` landed at
  `8b1d3d59b4ff29b8b93b26f4e75fec74674f9f2b` (cut from
  `085079c336e31a0ee079fc385cf158fc6362587c`); it cites no full 40-character
  SHA, so it records the authored-at commit as `recorded-no-citations`.
- `orev-ruling-bindings` landed at
  `d76f2f77479113993140cb4c93981375aeb9893f`; it cites no full 40-character
  SHA, so it records the authored-at commit as `recorded-no-citations`.
- `review-wave2-corrections` is new this wave: cut from base
  `afeffd2f0b81c77c24d93b2de7105b54081b4149`, with no authored-at commit and no
  full-40-character citation yet, so it records `new-this-wave` (base only).
- `external-audit-wave3-corrections` is new this wave: cut from base
  `4a0b1b56b0403ec96582bc88dd96582afcee4ea9`, with no authored-at commit and no
  full-40-character citation yet, so it records `new-this-wave` (base only).
- `external-audit-wave4-remediation` is new this wave: cut from base
  `489347b5649ef88b686f322e96fae8de2f4b3448`, with no authored-at commit and no
  full-40-character citation yet, so it records `new-this-wave` (base only).
- driver-offline-preflight advances to `pinned` at its last authoring commit
  `7eeb14d4101a74a3ce888921788b8681cd29dbb1`; the four full-SHA identity-chain
  citations were already present. The post-commit audit corrected the stale
  `new-this-wave` state (the package was authored after the release commit but
  before this row was re-derived).
- Task 5.1 delta over the first generation: 16 rows now carry the Wave 2 commit
  `a6aba72f9654be58d655c8beb643e0d9e24331f9` as their last commit;
  `inkling2-raw-tokenizer` flips to `pinned` on the Wave 2 full-SHA citation
  `4dc94d6a8687b66997fa958204cf8f863efd9fd2`; `evidence-governance-addenda`
  and `recover-cpu-verification` gained additional full-SHA citations. The
  abbreviated SHAs the waves also added remain unlisted by contract.

## Manifest

| Package | Last-commit SHA | Date | Cited evidence SHAs | Provenance state |
| --- | --- | --- | --- | --- |
| alpha-release-discipline | a6aba72f9654be58d655c8beb643e0d9e24331f9 | 2026-12-25 | c14714639a3c10e298026248d7d398d03fc423d7 | pinned |
| alternate-driver-support | a6aba72f9654be58d655c8beb643e0d9e24331f9 | 2026-12-25 | 6c90caa1d2140725a9cfecef1ae25d03c288249f | pinned |
| cuda-loader-interposer-bound | 8b1d3d59b4ff29b8b93b26f4e75fec74674f9f2b | 2026-12-25 | none | recorded-no-citations |
| driver-offline-preflight | 22c34bccff7bda05936388c050b73b2f553c409a | 2026-12-25 | 526f1d916d6c9eb6f981f4cbe8e168ec9f361e10, e7edb3195ac005f44141638325e726735cdc3973, a03e4123f42357c3dded2f2abe719704ac4284ce, 107c1110a4d2defad8a6c8e91f38e81ead25d367 | pinned |
| evidence-governance-addenda | a6aba72f9654be58d655c8beb643e0d9e24331f9 | 2026-12-25 | 188dfdea0f5a984d3d601fccac968eb017c4ef3e, 36ebf8bc7cf4b7b66dea07dd5737239dea830369, 526f1d916d6c9eb6f981f4cbe8e168ec9f361e10, 83edd9a2f5f139ac4c22f6a15d306fd7907cd5d8 | pinned |
| inkling2-coda-continuation | 4ca27d0816dfddf81c70ebdc2612c471d5b3f696 | 2026-12-22 | none | recorded-no-citations |
| inkling2-coda-entry | c6f2d5ff24f1ce4c8337e2855c4ae6feb4e3d66f | 2026-12-22 | none | recorded-no-citations |
| inkling2-coda-exit | d6ed581d0327e627dd9fc597fe5e7f45a13832a0 | 2026-12-22 | none | recorded-no-citations |
| inkling2-coda-head-link | a6aba72f9654be58d655c8beb643e0d9e24331f9 | 2026-12-25 | none | recorded-no-citations |
| inkling2-coda-q8 | 61afafaaba98d55f1808ca3e7c60b09a9b33459a | 2026-12-22 | none | recorded-no-citations |
| inkling2-coda-tail-static | e949255d3b8ded31b9813ffe956fbd99ea63e091 | 2026-12-22 | none | recorded-no-citations |
| inkling2-first-core-global | 5cb5b70c0f6786df7a21b972ff2625b457086611 | 2026-12-22 | none | recorded-no-citations |
| inkling2-first-core-static | 16544cbb5aab69cf425fe3cdfe179dcc6145c864 | 2026-12-22 | none | recorded-no-citations |
| inkling2-first-core-visit | 2e36f58d6676a88467ca70fd006ceef5de68e107 | 2026-12-22 | none | recorded-no-citations |
| inkling2-first-pass-completion | 8b737e870d9b5b2be3a96c7df7d7c8648017f04b | 2026-12-22 | none | recorded-no-citations |
| inkling2-first-swa | 7fab9a7e5b2caeac83f5b39ed9be66a4f5fa330f | 2026-12-22 | none | recorded-no-citations |
| inkling2-full-output-head | 354a6fa1247989dad44c5aef93e30df1f1ee3dc6 | 2026-12-22 | none | recorded-no-citations |
| inkling2-global-prelude | a6aba72f9654be58d655c8beb643e0d9e24331f9 | 2026-12-25 | none | recorded-no-citations |
| inkling2-layer-zero | 303807e357202b8564cbb47a835b05da321430cd | 2026-12-22 | none | recorded-no-citations |
| inkling2-packed-moe | c6e44992c2b6aafbca5fbcc030eeb73390097993 | 2026-12-22 | none | recorded-no-citations |
| external-audit-wave3-corrections | 4a0b1b56b0403ec96582bc88dd96582afcee4ea9 (base) | 2026-12-26 | none | new-this-wave |
| external-audit-wave4-remediation | 489347b5649ef88b686f322e96fae8de2f4b3448 (base) | 2026-12-26 | none | new-this-wave |
| inkling2-raw-tokenizer | a6aba72f9654be58d655c8beb643e0d9e24331f9 | 2026-12-25 | 4dc94d6a8687b66997fa958204cf8f863efd9fd2 | pinned |
| inkling2-repeat-entry-controller | 487e3ecfe3bf852f9617131de4fbc7dbc205c7e5 | 2026-12-22 | none | recorded-no-citations |
| inkling2-sampled-output-head | 8ead60811a3b447ba7eca98deb4cc084f7a43b8c | 2026-12-22 | none | recorded-no-citations |
| inkling2-second-core-block-boundary | a6257f44cc46be12a280cc5af715502338f7be81 | 2026-12-22 | none | recorded-no-citations |
| inkling2-static-prelude | caf8d3409875b524be07d9a70b549eb28c2d2ba3 | 2026-12-22 | none | recorded-no-citations |
| inkling2-text-chat-prompt | ad52f0694753b4ceab60a90348e14abd22ceab7d | 2026-12-22 | none | recorded-no-citations |
| inkling2-text-output-dialect | 278c5e16e5c6e2c3ea3483480ac382f977baf09d | 2026-12-22 | none | recorded-no-citations |
| local-inference-2026 | a6aba72f9654be58d655c8beb643e0d9e24331f9 | 2026-12-25 | none | recorded-no-citations |
| nvrtc-generation-selection | 22c34bccff7bda05936388c050b73b2f553c409a | 2026-12-25 | none | recorded-no-citations |
| nvrtc-pin-first-only | 22c34bccff7bda05936388c050b73b2f553c409a | 2026-12-25 | none | pinned |
| orev-ruling-bindings | d76f2f77479113993140cb4c93981375aeb9893f | 2026-12-25 | none | recorded-no-citations |
| product-accelerator | a6aba72f9654be58d655c8beb643e0d9e24331f9 | 2026-12-25 | none | recorded-no-citations |
| product-core | a6aba72f9654be58d655c8beb643e0d9e24331f9 | 2026-12-25 | none | recorded-no-citations |
| product-efficiency | a6aba72f9654be58d655c8beb643e0d9e24331f9 | 2026-12-25 | none | recorded-no-citations |
| product-evidence | a6aba72f9654be58d655c8beb643e0d9e24331f9 | 2026-12-25 | 188dfdea0f5a984d3d601fccac968eb017c4ef3e, 582794fc72b19f0fb77e66dae95a6e46bb49c48a | pinned |
| product-loopback | a6aba72f9654be58d655c8beb643e0d9e24331f9 | 2026-12-25 | none | recorded-no-citations |
| product-measurement | a6aba72f9654be58d655c8beb643e0d9e24331f9 | 2026-12-25 | 188dfdea0f5a984d3d601fccac968eb017c4ef3e | pinned |
| product-release | a6aba72f9654be58d655c8beb643e0d9e24331f9 | 2026-12-25 | none | recorded-no-citations |
| qwen36-anthropic-local-messages | 36ebf8bc7cf4b7b66dea07dd5737239dea830369 | 2026-12-25 | none | recorded-no-citations |
| qwen36-attention-recurrence | 36ebf8bc7cf4b7b66dea07dd5737239dea830369 | 2026-12-25 | none | recorded-no-citations |
| qwen36-chat-continuation | 36ebf8bc7cf4b7b66dea07dd5737239dea830369 | 2026-12-25 | none | recorded-no-citations |
| qwen36-decoder-block | 36ebf8bc7cf4b7b66dea07dd5737239dea830369 | 2026-12-25 | none | recorded-no-citations |
| qwen36-file-backed | 36ebf8bc7cf4b7b66dea07dd5737239dea830369 | 2026-12-25 | none | recorded-no-citations |
| qwen36-four-block-stack | 36ebf8bc7cf4b7b66dea07dd5737239dea830369 | 2026-12-25 | none | recorded-no-citations |
| qwen36-gguf-foundation | 36ebf8bc7cf4b7b66dea07dd5737239dea830369 | 2026-12-25 | none | recorded-no-citations |
| qwen36-greedy-generation | 36ebf8bc7cf4b7b66dea07dd5737239dea830369 | 2026-12-25 | none | recorded-no-citations |
| qwen36-local-chat-api | 36ebf8bc7cf4b7b66dea07dd5737239dea830369 | 2026-12-25 | none | recorded-no-citations |
| qwen36-local-chat-stream | 36ebf8bc7cf4b7b66dea07dd5737239dea830369 | 2026-12-25 | none | recorded-no-citations |
| qwen36-packed-text-chat | 36ebf8bc7cf4b7b66dea07dd5737239dea830369 | 2026-12-25 | none | recorded-no-citations |
| qwen36-standard-sdk-interop | 36ebf8bc7cf4b7b66dea07dd5737239dea830369 | 2026-12-25 | none | recorded-no-citations |
| qwen36-streamed-base | 36ebf8bc7cf4b7b66dea07dd5737239dea830369 | 2026-12-25 | none | recorded-no-citations |
| qwen36-vocabulary-head | 36ebf8bc7cf4b7b66dea07dd5737239dea830369 | 2026-12-25 | none | recorded-no-citations |
| recover-cpu-verification | a6aba72f9654be58d655c8beb643e0d9e24331f9 | 2026-12-25 | 1ee096d8e685f5eacebc09af0e607bdf87cac447, 3614cc4b973120b9315d75fd5e964e48d39eb78e, 3d0d44fbf1f2759b8c5a9bc2e020f9549640d8b9, 5ae33acae0270b97c8da6d4e6f441541a709b685 | pinned |
| recover-packed-dense | a6aba72f9654be58d655c8beb643e0d9e24331f9 | 2026-12-25 | 3614cc4b973120b9315d75fd5e964e48d39eb78e, 5ae33acae0270b97c8da6d4e6f441541a709b685 | pinned |
| review-wave2-corrections | afeffd2f0b81c77c24d93b2de7105b54081b4149 (base) | 2026-12-25 | none | new-this-wave |
| session-resident-activations | 36ebf8bc7cf4b7b66dea07dd5737239dea830369 | 2026-12-25 | none | recorded-no-citations |
| smollm2-cpu | 71deb2f7f9663df7d970ab1f2436ae62eea3f61d | 2026-12-22 | none | recorded-no-citations |
| strata-parity-baseline | 36ebf8bc7cf4b7b66dea07dd5737239dea830369 | 2026-12-25 | none | recorded-no-citations |

## What this does not do

- It does **not** replace `.guardrails/openspec-proof-ledger.json`. That ledger
  exists and is the proof instrument: the enforced requirement -> source-file ->
  sha256 binding (schema `devgate.openspec-proof/v1`), verified entry-by-entry at
  `--check`. It was rebuilt at the 2026-12-25 GAP-DRV-09 exit pass: 59
  requirements, 27 proven, 32 unproven. The proof gate is ledger-backed and
  honestly red on those 32 unproven requirements plus the unaccepted
  `__gap-manifest__` (33 proof failures): a recorded absence is a gap record, not
  a proof, so the seal instrument refuses to seal it. This file records which commit a package was
  authored at and which full SHAs it cites; it binds no requirement to its coded
  work and proves no requirement.
- It does **not** replace `CHECKSUMS.sha256`. That inventory hashes the shipped
  tree for the framework CI (77 digests over `git ls-files scripts/`); its
  checksums gate is OK. It is generated at end-of-diff, not by this manifest.
- The **AIGGP gate that enforces this tracking is not yet wired**. The 30-gate
  suite carries no provenance gate; the requirement that every change package
  carry recorded SHAs is the architect ruling D-REV-5, recorded in the
  `evidence-governance-addenda` change package. The gate that consumes this
  manifest and the proof machinery that binds it are scheduled as
  `evidence-governance-addenda` implementation tasks; its absence is one of the
  named "gates not wired" gaps. This manifest is the tracking record those
  gates will read, not the enforcement of it.
- The **full-SHA citation column is a grep of package markdown**, not a claim
  that each cited SHA resolves to a tree this checkout can see. A cited SHA is
  provenance evidence as written; resolving it (and its diff) against the
  commit graph is the reader's next step, and is out of scope for this
  status manifest.
