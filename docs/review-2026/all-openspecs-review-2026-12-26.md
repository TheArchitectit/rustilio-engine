# All-OpenSpec review and progress record — 2026-12-26

The owner sequenced this review: after the wave-11 landing and documentation
items, "we will need to re view all openspecs and progress and then resume".
This record is that review. It is a RECORD deliverable: it changes no
requirement, ticks no task row (the next post-commit audit adjudicates), and
makes no new claim. Review base `2a6155a2b19eec78a8d7b05c6f845baca4f45944`
(post-alpha.10, tag at `3b52a00`); findings re-verified at that base.

## Method

Nine Sonnet reviewer agents, one per package cluster, covered all 62 OpenSpec
packages in `openspec/changes/` against the tree at the base commit. Every
cited fact was checked in the working tree (grep/read/gate runs), every count
was recomputed, and findings were merged into global issue classes plus a
ranked resume queue. The queue ranks by distance to the named resume goal — a
working GPU on the nvdriver lane before any public opening — not by age.

## Progress at the base commit

What is actually proven is narrow but real:

- Offline alpha-release cadence tooling is green: `scripts/check-release.py`
  PASS, `tests/test_release.py` 34 tests OK, `tests/test_prevention.py` PASS.
- Builds resumed 2026-12-26; `cargo build --features cuda --tests` is a
  measured pass. No vetted GPU test-suite run has yet landed its evidence.
- One supervised fixture-parity window on the A16 stock lane is recorded in
  `docs/BENCH.md`: `check-cuda 0` PASS with 14 deltas at `0.00000000e0`
  (0.18/0.19/0.18 s), prepared-logit fixtures exact, and an NVRTC
  compile-success matrix against real toolkits 12.4.127/13.1.115 (3 PASS,
  1 expected FAIL because discovery selects 13.1).
- The nvdriver lane is NOT_RUN in every row: no pre-provisioned cell exists.
  No executed qualification, model-parity, transfer or performance result
  exists; the NOT_RUN placeholder rows sit in `docs/BENCH.md`.
  P5.2 (second graph) is NOT_RUN.

Gate state at the base commit: proof gate red with an honest baseline (62
requirement rows over 67 capabilities — 13 of which carry ids — with 29
proven, 33 unproven, 34 failures
including the `__gap-manifest__` row); `openspec validate --all --strict` red
(58 passed, 4 failed of 62 — all four "Change must have at least one delta");
SHA-PROVENANCE manifest rows largely `recorded-no-citations` (now 14 pinned,
47 recorded, 1 new-this-wave at the base).

Task counts quoted in the review (ticked/total): local-inference-2026 0/86,
alpha-release-discipline 0/34, evidence-governance-addenda 25/40,
driver-offline-preflight 3/22, cuda-loader-interposer-bound 12/14,
nvrtc-pin-first-only 1/10, orev-ruling-bindings 12/15,
review-wave2-corrections 11/13, external-pr4-integration 8/11,
alternate-driver-support 8/40, device-parity-window 10/12.

The two-line state: hardware evidence exists for the stock A16 fixture gate
under the amended supervised class; nothing exists yet for nvdriver, and the
immediate blockers to that goal are the red gates, the unrun G0 cargo rows,
the stale D-REV-4 prose in the planning parents, and the unprovisioned
nvdriver cell.

## Global issues

1. **Stale "builds paused" blockers** across roughly eight packages. Every
   cargo row they gate is now actionable; the reason they carry is no longer
   true (`README.md:66`, `docs/BENCH.md` record resumed builds).
2. **`openspec validate --all --strict` red**: 58/62 require a `specs/` delta
   or a `skip_specs` `.openspec.yaml` (external-audit-wave3-corrections,
   external-audit-wave4-remediation, review-wave2-corrections,
   external-pr4-integration), while plan docs claim "53/53".
3. **PREVENT-DRV-002/003 are silently dead**: the JS scanner compiles rules
   with Node's `RegExp`, which rejects inline `(?i)`; the compile error is
   swallowed (`guardrails-scan.mjs`), and `tests/test_prevention.py` only runs
   Python `re.compile`, so it stays green. This is the AUD-05 class.
4. **`.gitleaks.toml` allowlist lacks `condition = "AND"`**; the default is OR,
   so one matching condition allowlists a 64-hex secret.
5. **Two-class envelope not propagated**: `SPRINTS.md`, alternate-driver-support
   `tasks.md`, and the product-accelerator spec and sprint plan still state
   the pre-ruling absolute bare-metal ban; gpu-cell closure rows say "both
   cells have no run" while `docs/BENCH.md` records an A16/stock supervised run.
6. **D-REV-4 superseded prose** in local-inference-2026 and product-efficiency
   ("nvdriver not required"/"not a dependency"); the same-cell nvdriver PASS
   is missing from the P5 gate task lists.
7. **SHA-PROVENANCE lags reality** (rows stale against `git log -1`) and the
   enforcing gate (ops-sha-01/02) is unwired; qwen36-local-chat-stream's pin is
   a model revision, not a repo commit.
8. **No requirement ids/closure tables** in most inkling2/qwen36/product-*
   packages: only 62 ids over 13 capabilities are visible to the id gates.
9. **Stale "every task open" prose** in package preambles and `SPRINTS.md`
   against recounted ticks.
10. **Stale counts**: `test_release` 33→34, validate 53/53 vs 58/62, release
    state alpha.1 vs alpha.1..alpha.10.
11. **D-REV-2 success-path doubles** (AnthropicFixture and the local-chat-api
    ChatBackend nozzle) asserted as success evidence; several ticks overstate
    NOT_RUN requirements.
12. **O-REV-4 vocabulary misuse**: `NOT_RUN` used as an evidence class in
    product-accelerator; SPRINTS is missing product-measurement,
    product-release, smollm2-cpu and all inkling2 rows.
13. **qwen36 tolerances.md is all BLOCKED: architect** while tests embed
    5e-4/5e-5 thresholds — the gates rest on unapproved constants.
14. **Audit-adjudication backlog**: many rows whose only blocker is "the
    post-commit audit has not looked yet" are now actionable.

## Resume queue (ranked)

1. **external-audit-wave3-corrections** — make PREVENT-DRV-002/003 flagless or
   JS-safe in `.guardrails/prevention-rules/pattern-rules.json`; extend
   `tests/test_prevention.py` to compile every enabled pattern with Node's
   RegExp; add `condition = "AND"` to `.gitleaks.toml` (gitleaks itself is
   absent — record NOT_RUN until installed); cite predecessor full SHAs.
2. **external-audit-wave3-corrections / -wave4-remediation /
   review-wave2-corrections / external-pr4-integration** — make
   `openspec validate --all --strict` pass (skip_specs or a delta on each),
   then correct the "53/53" claims in alternate-driver-support and the sprint
   docs.
3. **driver-offline-preflight** — run the now-unblocked G0 cargo rows
   (`cargo test --locked --features cuda`, `cargo clippy --locked --features
   cuda`), record the real-toolkit NVRTC matrix against drv-pf-03/04,
   re-adjudicate drv-pf-01..11, and drop the "builds paused" text.
4. **alternate-driver-support** (the nvdriver-lane package) — drv-lane-02
   DONE→PARTIAL; reword "no in-envelope device run" to "no qualification run";
   stop calling the landed G0 preflight "planned"; carry the two-class envelope
   into its tasks; align EXERCISED/WIRED with the closure tables.
5. **nvdriver cell provisioning** (the named resume goal) — its own package
   with a pre-provisioned cell, or a recorded owner decision with owner and
   expiry; nvdriver rows stay NOT_RUN in `docs/BENCH.md` until then.
6. **local-inference-2026** — correct the parent to D-REV-4 (same-cell
   nvdriver PASS is a P5 requirement alongside stock controls), add it to the
   P5 gates and the P5.2 second-graph task, cite full SHAs, add RECORD rows.
7. **device-parity-window-2026-12-26** — regenerate its SHA-PROVENANCE row
   (UNSET→pinned), let the audit adjudicate the NVRTC record row, reconcile
   the gpu-cell rows with `docs/BENCH.md`.
8. **evidence-governance-addenda** — wire ops-sha-01/02 provenance
   enforcement, regenerate its SHA row, fix the window-count and preamble text,
   re-derive the gpu-cell closure rows.
9. **session-resident-activations** — replace the stale hardware hold with the
   measured A16/stock result, add an explicit hardware-exit task with owner and
   expiry, cite resolving full SHAs, mint ids.
10. **review-wave2-corrections / cuda-loader-interposer-bound** — run the two
    unblocked cargo rows each, refresh stale line citations and tick-state
    prose, let the audit tick.
11. **nvrtc-pin-first-only / nvrtc-generation-selection** — assert the
    accepting-pin scenario (or downgrade nvrtc-sel-02/-04 to PARTIAL), add the
    test-level `// spec:` markers the ledger needs, refresh shifted citations.
12. **orev-ruling-bindings / external-pr4-integration** — align prose with the
    DONE/RECORD closure rows; split `tests/gguf.rs` (size cap), land the Q5_0
    fixture hardening and the four over-width `assert!` fixes; audit-tick the
    completed registration row.
13. **product-accelerator / product-efficiency** — re-derive to the two-class
    envelope, add the owning task for the same-cell nvdriver PASS, remove
    NOT_RUN from the evidence-label lists, cite full SHAs.
14. **qwen36 cluster (14 packages)** — replace success-path doubles with the
    real packed route or mark NOT_RUN; mint ids + closure rows; add tolerance
    rows and route every tolerance through qwen36-gguf-foundation's
    tolerances.md (itself BLOCKED: architect — surface for decision); cite
    repo-commit SHAs.
15. **alpha-release-discipline** — run the audit tick pass over its 34 rows,
    add ids for the nine spec headings, fix 33→34 and the release-state prose.
16. **product-measurement** — register in SPRINTS, mint ids/closure rows; all
    docs-only and unblocked.
17. **inkling2 legacy packages (3 MEDIUM + ~a dozen LOW)** — reconcile the
    task/doc contradictions, add ids, full-SHA evidence, SPRINTS rows.
18. **Systemic LOW housekeeping wave** — the remaining packages share "no ids,
    recorded-no-citations, unregistered"; batch into one addendum once the
    owner settles X-01 (id convention) and X-02 (D-REV-2 scope).
    *Settled 2026-12-27 (owner ruling O-REV-7): X-01 is closed — new ids follow
    the recorded D-1 change-slug scheme, legacy hand-clipped ids stay
    grandfathered. X-02 remains open; the housekeeping wave's id and
    registration half is unblocked.*

## How this record is consumed

Work proceeds down the queue, one workflow at a time, each item landing its own
commit with no task tick (the post-commit audit owns ticks). Items 1–4 and the
G0 rows are the direct path to item 5, the nvdriver cell the owner named as the
gate before any public opening.
