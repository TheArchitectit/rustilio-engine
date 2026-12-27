# Snapshot: research docs (`research` partition)

Sanitized 2026-12-25 (D-REV-1): host identity and absolute paths removed; unredacted copy in the local infra-info drop.

- **HEAD verified:** `188dfdea0f5a984d3d601fccac968eb017c4ef3e` ("Wire the AIGGP gate overlay and register the size policy", 2026-12-25 02:15:35 +0000).
- **Unique docs in this partition:** 6, all off `gh/queue-wave2`. 2 already exist on HEAD (differ only by gate annotations); 4 are branch-new.
- **Method:** read-only `git show`/`git diff`/`git ls-tree` + in-memory analysis. Read the 4 new docs in full; read 01/05 headers + the full HEAD↔branch diff (small). Spot-checked every source-ledger line claim I could reach against the tree; cross-checked HEAD source tree layout. Nothing was run against hardware, network, CI, `.devgate`, or a model.

## Divergence context (branch vs shipped HEAD)

`git merge-base HEAD gh/queue-wave2` = `c4059b55cb74f056844e89f515a4beab4d4f2f66`; neither ref is an ancestor of the other. They forked and moved in different directions:

- **HEAD moved the engine structure.** HEAD has `src/nvrtc_compat/` as a *module dir* (`mod.rs`, `discovery.rs`) and adds `src/cuda_soname.rs` ("Split out of `cuda` (AIGGP size gate)"). The branch has a single `src/nvrtc_compat.rs` and no `cuda_soname.rs`.
- **The branch moved the feature work.** It adds `async_ring, bank_ceiling, dense_text, ffn_shard, quant_codecs, shard_manifest, smollm2/{batch,speculative}` — none on HEAD.
- Net: **every `src/*.rs:line` citation in these research docs is branch-local and must be re-resolved against HEAD before anyone trusts it as "shipped".**

## Manifest (one row per unique doc)

| Ref:path | Status | Note |
| --- | --- | --- |
| `gh/queue-wave2:docs/research/alternate-driver-support/01-nvdriver-platform.md` | exists on HEAD; branch copy **stale** | Content identical to HEAD except **one** line: the branch lacks HEAD's `<!-- guardrails-allow PREVENT-DRV-003 -->` annotation (HEAD adds it at the "no autoload" paragraph, ~L134). Do not merge the branch copy. |
| `gh/queue-wave2:docs/research/alternate-driver-support/05-spec-guardrails-aiggp.md` | exists on HEAD; branch copy **stale** | Identical to HEAD except **6** sites (12 diff lines) where HEAD added `<!-- guardrails-allow PREVENT-DRV-003 … -->` (spec table, rule JSON, regex test table, regression table, checklist steps 10/12). Do not merge the branch copy. |
| `gh/queue-wave2:docs/research/driver-matrix.md` | **branch-new** (queue 31), 2026-12-24 | Driver×userspace×NVRTC matrix. Only C1/C2 are `[M]` green ([workstation] ADA + stock 580.196.07 + 12.4). Rest `NOT_RUN`/red-by-construction, each with an exact blocker. **Its `/opt/cuda` premise is reversed on HEAD** (see below). Good honest "NOT_RUN register". |
| `gh/queue-wave2:docs/research/nvdriver-ada.md` | **branch-new** (queue 27), 2026-12-24 | Source audit of pinned nvdriver `1980a84`. Ada = silicon-verified (RTX 4060 77/77, 4090 37/37). GB20x = wired but only smoke-observed; **`cuDevicePrimaryCtxRetain` and attr 115 unpinned** — the two open cells. Citations target `/tmp/nvdriver-src` (external; not re-checkable here). |
| `gh/queue-wave2:docs/research/vfio-nvdriver-runbook.md` | **branch-new** (queue 28), 2026-12-24 | Owner-only VFIO window for [workstation] Ada. **Nothing executed** (ssh banner timeout; all Phase A `[U]`). Primary rollback = reboot, not sysfs. Explicitly keeps L12 ("[workstation] is not a CI host"). Closes the two nvdriver-ada open cells via a Sec.6.3 probe. |
| `gh/queue-wave2:docs/research/ci-driver-reconciliation.md` | **branch-new** (queue 38), 2026-12-24 | Merge note: gates-line → driver-line. `git merge-tree` = 6 conflicts (all add/add because `origin/main` `.github` is empty) + `.gitignore`. Rule: **driver file wins where policy overlaps; import gates asset only with its dependency**. Union OpenSpec = 42 pass @1.13.0. Four-CI gate **NOT_RUN** on driver line; dispatch reachable; `CI` run `51683259435` red at Clippy. |

## Critical divergences / obsolete instructions

1. **Gate-annotation regression (highest priority).** HEAD `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5` added `<!-- guardrails-allow PREVENT-DRV-003 … -->` comments to 01 and 05 because HEAD's `.guardrails/prevention-rules/pattern-rules.json` sets PREVENT-DRV-003 `file_glob: ["*"]` (it scans `.md`), and HEAD's `.guardrails/scope.json` does **not** skip `docs/`. The branch copies of 01/05 predate that commit and omit the comments. **Bringing the branch copies forward verbatim re-introduces PREVENT-DRV-003 false-positive errors on legitimate "never do this" research prose.** HEAD's annotated versions must win; this is exactly the PREVENT-003 FP class already logged.
2. **`/opt/cuda` claim is now false on HEAD.** `driver-matrix.md` cell C10 and ledger S12 state the engine searches five dirs and "does not find `/opt/cuda`". True on the branch (`src/nvrtc_compat.rs` `discover()` = `/usr/local/cuda/lib64`, `/usr/local/cuda/targets/x86_64-linux/lib`, `/usr/lib/x86_64-linux-gnu`, `/usr/lib64`, `/usr/local/lib`). **False on HEAD**, where `src/nvrtc_compat/discovery.rs:137` seeds `/usr/local/cuda` **and** `/opt/cuda` and adds `dladdr`-based introspective discovery. So on shipped HEAD a 13-only toolkit under `/opt/cuda` **is** found and tried (falls into C9, not C10). Re-derive C10/S12 against HEAD or mark them branch-only.
3. **Rule-2 survival still holds on HEAD**, just relocated: candidate-walking lives in `nvrtc_compat::select`/`candidates` (`src/cuda.rs:35,52,97`), so the "engine survives a rejected PTX by walking candidates and fails closed" claim is accurate for HEAD — but the cited `cuda.rs` line numbers (54/59/66/98) are branch-only; on HEAD the same calls sit at different lines and in the `nvrtc_compat` module.
4. **Stable, re-verifiable evidence (do not lose):** `src/driver.rs` is byte-identical HEAD↔branch; ledger S17 `driver.rs:21` (`NVDRIVER_MARKER`), S18 `:156` (marker before `NVRM version:` prefix), S19 `:101` (`summary()` = `kind (source)`) all match HEAD exactly. `driver-matrix`'s green cells C1/C2 are backed by QA artifacts that exist on the branch (docs/qa/2026-12-24-cuda-device-parity.md, docs/qa/2026-12-24-nvrtc-generation-selection.md; a third candidates record exists only on the automation branch).
5. **Obsolete/latent-hazard instruction:** `ci-driver-reconciliation.md` embeds an exact mutating recipe — `sed -i '/^\.devgate\/$/d' .gitignore` plus a `git merge`/`git rm --cached drift-scan.yml` block — explicitly marked owner-only and "none were run here". Keep it quarantined; do not let an automation or a workflow copy read it as a step. The note's own rule (driver policy wins, `.devgate` gitlink lands, `.gitignore` `.devgate/` line is *removed* on merge) is the durable decision.

## Product implications

- **No nvdriver hardware evidence exists anywhere.** Ada is the only silicon variant; C7/C8 (any nvdriver cell) and the 803/primary-context/attr-115 cells are all `NOT_RUN` with owner-scheduled blockers. No doc claims nvdriver support — keep it that way; a green `check-cuda` under nvdriver does **not** create a CI lane (L12 stands).
- **Toolkit ceiling is real and recorded:** every fleet driver is 580.x → PTX ISA ≤ 9.0 → a CUDA 13.1+ toolkit is rejected (`CUDA_ERROR_UNSUPPORTED_PTX_VERSION`, [workstation] recorded). A toolkit pin, not a driver swap, is the mitigation.
- **Attr 115 / primary context are the two cells that gate "will the engine run".** The engine hard-branches on attr 115 (`cuMemAllocAsync` vs `cuMemAlloc_v2`, no CPU fallback `src/cuda.rs:122`) and uses only the primary context. Both are unsettled on AD10x and GB20x. The closing probe (standalone `cuDeviceGetAttribute(115)` + primary-ctx retain, or print it from `check-cuda`) is specified in `nvdriver-ada.md Sec.7/Sec.8` and `vfio-nvdriver-runbook.md Sec.6.3` — evidence not to lose.
- **[workstation] window cost:** the model service holds ~15.7/16 GB, so any VFIO window is a full model outage; rollback primary path is a reboot. Any automated attempt would be wrong by the docs' own rules.

## Limitations

- **`/tmp/nvdriver-src` is external and not in the repo.** The bulk of `nvdriver-ada.md`'s and part of `vfio-nvdriver-runbook.md`'s citations point there; they are `[I]` per the doc and were **not re-verifiable** in this audit. Treat those as author-asserted, not re-checked.
- No hardware, PCI/IOMMU, `nvidia-smi`, CI run IDs, or GitHub state were re-run (out of scope); the green-run/dispatch facts in `ci-driver-reconciliation.md` are quoted, not reproduced.
- Line-number fidelity is branch-local; a few already drift (e.g. `driver-matrix` S8 says `cuda.rs:98` — the `format!` starts at branch line 98, but `description()` is at 104). Do not cite these lines against HEAD.
- I audited only the `research` partition (6 docs); the 5 other partitions are out of scope here.

## Counts

- Unique docs: **6** (2 on HEAD with branch-only annotation regressions; 4 branch-new).
- Critical divergences: **2** (gate-annotation regression on 01/05; `/opt/cuda` premise reversed on HEAD) + **1** latent-hazard mutation recipe.
- Confirmed re-verifiable evidence sets: **2** (`driver.rs` ledger; C1/C2 QA artifacts).
- Unverifiable-here citations: **all `/tmp/nvdriver-src` refs** in nvdriver-ada + vfio runbook.
