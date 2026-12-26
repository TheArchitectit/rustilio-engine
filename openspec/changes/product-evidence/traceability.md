# Traceability — product evidence (P0)

**State:** proposed. P0.1a was independently accepted on 2026-12-26 (tasks 1.1–1.2); P0.1b documents are authored as candidate evidence and no model/device gate has been executed. This table names exact requirement headings in the two specs and their artifacts. An authored artifact is not accepted evidence until the independent reviewer records it.

| Exact requirement | Sprint | Tasks | Evidence or test (planned) | Open gap |
| --- | --- | --- | --- | --- |
| `Baseline ledger pins 188dfde and separates reference provenance from snapshots` | P0.1a | 1.1–1.2 | `baseline-ledger.md`: pin record (§1, full `188dfde` identity + measured `582794f` docs-only distinction), evidence-class contract (§2), reference provenance (§3: Strata v0.2.38, Basalt v0.11.0, llama.cpp b13708, Ollama v0.40.26), snapshot index (§4, all nine `docs/review-2026/snapshots/*` files non-baseline with supersession), drift record (§5) | ledger authored 2026-12-26; independent reviewer attestation outstanding; no P0 gate changes state |
| `Portfolio manifest and workload contracts declare identity, coverage, quality and performance before results` | P0.1b | 1.3–1.4 | `portfolio-manifest.md`: all eight named candidate families plus distinct Qwen3.6 27B, full identity fields/unknowns, aliases, duplicates and rejection controls; `workload-contracts.md`: primary daily, second graph, calibration and beyond-memory targets declared 2026-12-26 before any result, plus `P0-WORKLOAD-SAMPLE-FLOOR`; corrected source citation at `docs/review-2026/local-models.md` and the design addendum | Independent reviewer attestation outstanding; private tuple values are withheld and whole-file SHA unverified, so no execution admission; numeric minimum floor remains open `NOT_RUN`, owner `rustilio maintainers`, expiry `2027-01-25` (D-8); headers do not prove completeness, fit, pairing or usable context |
| `Every gate is PASS, FAIL or NOT_RUN with scoped ownership and captured evidence` | P0.2a | 2.1–2.2 | gate schema and negative validation cases; command-output and attestation shapes | no gate record populated; all P0 gates are `NOT_RUN` |
| `Gate evidence is reproducible at the handed-off head and never weakened` | P0.2a and P0.2b | 2.2–2.3 | head, command and environment binding; gate inventory | no executed head or command; the stale-head case is untested |
| `Safety and support-claim bounds are recorded before execution` | P0.2b | 2.4 | safety record and claim matrix | LLMs off; no device, driver or model evidence; future approval absent |
| `A gate result rests on real behavior, never on a double` | P0.2a and P0.2b | 2.1–2.4 | negative-evidence boundary; rejected success-claim cases | no double inventory exists yet; all doubles must be removed or restricted to negative proof |
| `The definition of done counts tracked gate inputs only` | P0.2b | 2.2–2.4 | tracked gate inventory; optional local-extras table | `.devgate/` overlay runs are optional and not audited here |

**Focus coverage:** portfolio manifest and contracts (requirement 2, tasks 1.3–1.4), targets before results (task 1.4), provenance and pin (requirement 1, tasks 1.1–1.2), tri-state gates (requirements 1–2, tasks 2.1–2.3), safety (requirement 3, task 2.4), double boundary and tracked-input done (requirements 4–5, tasks 2.1–2.4).

## Open gaps

- No whole-file SHA verification or identity test exists; the manifest is header-coverage only.
- No model, hardware, device or driver run exists in P0. Qwen3.6 35B is absent and not required; the 27B asset is distinct; the DeepSeek 2/5 set is rejected; Flash-Next is beyond memory.
- No quality or performance result exists. P0.1b declares measurement dimensions before results; numeric performance and per-cell minimum-sample thresholds remain open under the specified D-8 record. No implementation or support claim is made; P0.1b independent review is outstanding.
