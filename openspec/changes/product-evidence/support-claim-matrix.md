# P0.2b support-claim matrix — the exact tested cell or no support

**Status:** P0.2b working record. It admits **zero** support claims at this
head. No task box is ticked by this file.
**Package:** `product-evidence` under `local-inference-2026`.
**Rules inherited:** [gate-contract.md](gate-contract.md) Section 3.2 and
[specs/gate-integrity/spec.md](specs/gate-integrity/spec.md) requirements
`product-evidence-13` and `product-evidence-14`.
**Scope:** documentation only; no device, driver, model read, model run,
download or CI action.

---

## 1. Rule

A support claim is valid **only** when a measured same-cell `PASS` names all
six cell coordinates together with the recorded `head` and `evidence_path`:

1. `model_identity` — exact artifact id and whole-file digest;
2. `quant` — the exact tensor quantization, not a filename label;
3. `backend` — the exact backend and its build identity;
4. `os_and_driver` — host class, OS, driver kind and version;
5. `settings` — exact context, precision, sampling/seed and runtime settings;
6. `input` — the exact prompt/corpus identity.

Metadata, headers, upstream releases, historical snapshots, prototype slices
and unexecuted targets are **non-supporting** by construction. A document that
claims support from one is rejected and recorded as an open gap. A claim that
differs in any coordinate — only the quant, only the driver — is withheld until
that new cell is independently measured.

## 2. Concrete rows at this head

| Class | Concrete source | Model identity | Quant | Backend | OS & driver | Settings & input | Head & evidence | Verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Metadata / header inspection | [portfolio-manifest.md](portfolio-manifest.md) rows M-10, M-11, M-12: header-coverage candidates; identity and digest `unavailable-in-tracked-source` | Header-only, not admitted | Declared label only | None | None | None | Inspected manifest line; no run | **REJECT — non-supporting; open gap** |
| Metadata / header inspection | Header fields of rows M-01..M-09, M-13..M-16, including the digested rows | Digested identity exists for M-01..M-09 and M-13..M-16, but identity is not a run | Declared label only | None | None | None | Manifest digest pass only; no execution | **REJECT — non-supporting; identity is not performance or parity evidence** |
| Upstream release / publisher claim | O-REV-10 preferred catalog and any upstream release note or publisher table | Upstream artifact name | Publisher table | Upstream | Upstream | Upstream | Release link only | **REJECT — non-supporting; open gap** |
| Historical snapshot | `docs/review-2026/snapshots/*`, the review-only ref `258b785db9ba3a2cedd95996c3157655021e5675`, and the 2026-12-24 QA parity line in `docs/qa/` | Historical artifact | Historical | Historical | Historical / out-of-envelope | Historical | Snapshot path and its own historical head | **REJECT — non-supporting as current; retained as history at its exact head** |
| Prototype slice | WC-03 CPU reference execution ([evidence/wc03](evidence/wc03/commands.md)) and the CPU integer fixtures / independent oracle | M-13 calibration artifact | Q6_K (declared) | CPU test-phase reference | CPU dev host, no driver | Fixed corpus declared before the run | Measured CPU output at its recorded head | **REJECT for product support — the CPU is a test-phase oracle only, never a product backend, serving mode or fallback; usable only as the CPU side of a future same-artifact comparison** |
| Unexecuted target (`NOT_RUN`) | Qwen4-35B-A3B primary (M-01) and Muse 1.5 30B second graph (M-02..M-06) | Manifest identity | Declared | Planned | Unprovisioned | Planned | None; the gate rows are `NOT_RUN` | **REJECT — non-supporting; open gap** |
| Measured same-cell `PASS` | None at this head | — | — | — | — | — | No device cell, window or head | **NO ROW — zero support claims admitted** |
| Test double / fake / injected source | `tests/driver.rs` injected sources, offline fakes and refusal fixtures | — | — | — | — | — | Offline test path | **ADMISSIBLE ONLY as negative evidence** (fail-closed, refusal, error boundary); never for success, parity, throughput, quality or acceptance |

**Verdict.** Zero support claims are admissible. The only measured artifact at
this head is the CPU test-phase reference, which supports the CPU side of a
future comparison and nothing about the product path. The primary and second
graph remain unexecuted targets. Any document that reads support out of the
manifest, a header, an upstream table, a snapshot or the CPU slice is rejected
and recorded as an open gap, not reconciled by prose.

## 3. The double boundary

A gate result rests on real behavior, never on a double
(`product-evidence-14`). A test double is admissible **only** as evidence of
fail-closed, refusal, negative or error-boundary behavior, and the record names
the behavior proven. A double used for a success, parity, throughput, quality
or acceptance claim is removed or replaced before the result is accepted. The
offline refusal tests are labelled negative evidence only; they do not become a
support claim and they are never run against a device.

## 4. What this matrix does not do

It does not measure, run, load or download anything, does not clear a `NOT_RUN`
gate and does not admit a cell. It is the claim-rejection record the independent
auditor checks against [specs/gate-integrity/spec.md](specs/gate-integrity/spec.md)
scenario by scenario.
