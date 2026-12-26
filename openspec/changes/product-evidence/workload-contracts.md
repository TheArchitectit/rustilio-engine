# Workload contracts — product evidence (P0.1b)

**Declared before results:** 2026-12-26, at artifact commit `05d65a823657a2f5e314e3dcc59076979c3b013a`, task 1.4 of `product-evidence`. No model or device result is present in, produced for or imported into these contracts. **`result_at`: none** for every row. The independent reviewer adjudicates the declarations; the writer ticks no box.

**Candidate evidence:** `portfolio-manifest.md` (same artifact commit) and its cited inventory blob `9af7285f07c47c76d19f56409bd15683e6c9ef7b` at source revision `36ebf8bc7cf4b7b66dea07dd5737239dea830369`. Every candidate's evidence class is **inspected**; every coverage state is **header-coverage candidate**, not a verified complete asset. None is admitted to execution under P0. Hardware/device cells are separate from CPU oracle cells.

## 1. Contract rules fixed before any run

1. **Exact-artifact quality.** Against an independently implemented reference
   using the same verified artifact, prompt, template, precision and settings,
   require exact deterministic output tokens, stop reason and EOS behavior.
   Teacher-forced logits must be finite at every evaluated position and within
   per-position absolute/relative tolerances **declared in that run's cell
   before its first observation**. No tolerance or target may be fitted to an
   observed difference. Cross-quant token equality is never required; quality
   across quants needs a separately declared task/perplexity protocol.
2. **Structured behavior.** Parse one non-streamed and one streamed structured
   tool call, including exact arguments and the post-tool stop token. Template
   presence is not compliance. Vision requires an identity-bound projector:
   image-to-token count and projector embeddings must match the independent
   reference. Name-only or partial vision material remains `NOT_RUN`; a
   text-only response is not vision evidence.
3. **Context and state.** Use a bounded ladder of **4096, 16384, 65536 and
   one-eighth of header-declared context**, removing duplicate rungs and never
   starting at declared maximum. For Qwen4, Muse, Inkling and DeepSeek the
   final rung is 131072; for Qwen3.8 and Flash-Next it is 32768; for Ling it is
   16384 (deduplicated). Compact Qwen3 A/B/C use the nonempty prefix below
   their declared context. A failed rung is evidence, not permission to hide a
   downgrade. Record first divergence, EOS vs cap-only stop, actual resident,
   active, KV and recurrent/repeat-state bytes. A declared header context is
   never claimed as usable context without the corresponding measurement.
4. **Performance.** Record raw prefill throughput, TTFT and decode throughput
   distributions, including p50/p95/p99, together with resident/active/KV/
   recurrent-state and physical/logical IO bytes. Name cache state, backend,
   driver, precision, graph settings and batch geometry for each sample. An
   on/off read-ahead comparison requires identical artifact, settings,
   hardware and cache state; cold-vs-warm alone is non-comparative. An IO ratio
   is undefined when its logical denominator is zero.
5. **Minimum sample count and smoke.** Each cell has a mandatory `minimum
   sample count` field below. Its **numeric floor is currently undeclared**;
   `1` means smoke only, never performance evidence, never a percentile band
   and never acceptance. Until the owner fixes a numeric floor per cell class,
   all performance gates remain `NOT_RUN`. No single sample from another
   engine, an earlier session or a different artifact can satisfy these cells.
6. **Precision and placement.** Same-artifact parity uses fixed precision and
   placement with no silent fallback or precision change. A drafter on/off
   comparison must prove unchanged output and separately measure acceptance;
   acceptance rate is not quality. Record a bounded-memory fit/reject plan
   before the run. Nothing here is a placement or fit claim.
7. **No invented results or admission.** A candidate without its verified full
   identity and required whole-file checks does not become admissible because
   targets now exist. Dates in this header precede every permitted result;
   later edits must append a newly dated, independently reviewed contract.
   Historical speeds, daily-driver observations or reference-engine outputs
   are not results under these contracts.

## 2. Workload rows

The quality field in each row supplements, never replaces, section 1. Every
performance target is explicitly a **measurement target**, not a performance
pass. Its numeric target and sample floor are open; no result or support claim
is made.

| `workload_id` | Candidate, graph class and footprint | Context / precision | Quality target | Performance target | Minimum sample count | Coverage, evidence class, `declared_at` |
| --- | --- | --- | --- | --- | --- | --- |
| `primary-daily-qwen4` | **Qwen4 35B-A3B**, 41-block hybrid recurrent + attention + 256/8 expert graph, 30 SSM blocks and embedded nextn. One 38,576,714,016 B backing file with three hardlink aliases, deduplicated for storage; Ada-generation 16 GiB product cell with a separate written placement plan, never an observed-fit claim. | 4096 → 16384 → 65536 → 131072 input-token ladder within declared 1048576. Same exact verified base and settings; embedded-nextn behavior fixed before the cell. No mixed-artifact substitution. | Exact deterministic tokens/stops/EOS and finite parity logits; structured tool-call arguments and stop; recurrent + attention state isolated across sessions; nextn on/off output unchanged. No projector claim. | Prefill, TTFT and decode distributions; resident/active/KV/SSM bytes; expert tier hit/miss and physical/logical IO; read-ahead paired on/off. Numeric target: open, dependent performance gate `NOT_RUN`. | Numeric floor undeclared: `NOT_RUN`, D-8 row below. `1 = smoke only`; `result_at: none`. | Header-coverage candidate; not admitted to execution; inspected; **2026-12-26**. |
| `second-graph-inkling` | **Inkling-2-Mini**, 24-block loop/repeat + sliding-window-attention + 128/8 expert graph. Native indexed container (~19.37 GB) is the primary second-container arm; ~16.53 GB GGUF is a separate identity and cannot serve as an exact-artifact oracle for it. Ada-generation 16 GiB product cell with independently budgeted container/state storage. | Same 4096 → 16384 → 65536 → 131072 ladder within declared 1048576. Precision and native/index settings fixed by exact artifact. | Exact tokens/stops/EOS and parity logits against a same-exact-artifact independent reference; loop/repeat state and sliding-window retention; correct head domain of 200058 text scores, excluding 966 reserved padding rows; structured tool behavior. Vision only after projector binding and parity, currently `NOT_RUN`. | Native/index read and prefill costs, TTFT/decode distributions, resident/active/KV/repeat bytes and IO. If a GGUF arm is later added it gets a separate contract and reference; no cross-quant equality. Numeric target open: performance gate `NOT_RUN`. | Numeric floor undeclared: `NOT_RUN`, D-8 row below. `1 = smoke only`; `result_at: none`. | Both containers header-coverage candidates; no base/sidecar pair implied; not admitted to execution; inspected; **2026-12-26**. |
| `calibration-qwen38-first` | **Qwen3.8 2B Q6_K**, 25-block SSM+attention hybrid, nextn 1, approximately 1.61 GB. This is the first calibration artifact required by the README milestone, not a daily-driver scale claim. CPU independent-oracle cell precedes any device claim. | 4096 → 16384 → 32768 ladder within declared 262144; declared Q6_K label held fixed, with no tensor-verified quant claim until verified. | Exact independent same-artifact token/stop/EOS parity; finite teacher-forced logits with predeclared tolerances; correct recurrence and nextn behavior; structured tool-call behavior. This is the early deterministic oracle, not proof of Qwen4 scaling. | End-to-end raw runtime, prefill, TTFT, decode and resident/active/KV/SSM bytes on each named backend; actual nextn-output invariance when tested. Numeric target open: performance gate `NOT_RUN`. | Numeric floor undeclared: `NOT_RUN`, D-8 row below. `1 = smoke only`; `result_at: none`. | Header-coverage candidate; not admitted to execution; inspected; **2026-12-26**. |
| `calibration-compact-qwen3` | Three **independent dense Qwen3 candidates**: ~0.64 GB, 28 blocks/context 32768; ~2.50 GB, 36 blocks/context 262144; ~1.36 GB, 28 blocks/context 40960. No candidate is an alias of another or of Qwen3.8. CPU oracle first; separate cell each. | 4096 → 16384 for candidate A (deduplicated final 4096); 4096 → 16384 → 32768 for B; 4096 → 16384 → 5120 (one-eighth of 40960) for C, ordered as 4096 → 5120 → 16384. Precision/geometry fixed per candidate. | Exact independent same-artifact token/stop/EOS parity and finite logits; dense-KV/state isolation and structured tool behavior per candidate. No transfer of a pass between candidates or graphs. | Raw prefill, TTFT/decode and resident/active/KV/IO measurements per candidate; numeric target open: performance gate `NOT_RUN`. | Numeric floor undeclared per candidate and cell class: `NOT_RUN`, D-8 row below. `1 = smoke only`; `result_at: none`. | All three header-coverage candidates; not admitted to execution; inspected; **2026-12-26**. |
| `beyond-memory-flash-next` | Two distinct three-shard **Flash-Next** sets, 94,525,391,424 B / 93,944,958,144 B totals; 48-block 512/10 expert hybrid graph, deliberately beyond the Ada-generation 16 GiB product envelope. One set per cell; conversion carriers and alternate set are not interchangeable identities. | 4096 → 16384 → 32768 within declared 262144. Declared mixed file type (28 or 23) recorded per exact set; no single-quant or silent precision assumption. | Only after a written memory/admission plan and full-set verification: exact independent same-artifact tokens/stops/EOS and finite logits at reachable rungs; explicit fit/reject/overflow behavior; no quality inference from a carrier. No drafter pairing or vision claim. | Admission/reject correctness; per-(layer,expert) read-ahead/hit/miss, physical/logical IO, resident/active/KV/SSM bytes and prefill/TTFT/decode if execution is later admissible. Numeric target open: performance gate `NOT_RUN`. | Numeric floor undeclared: `NOT_RUN`, D-8 row below. `1 = smoke only`; `result_at: none`. | Both sets header-coverage candidates and beyond memory; not admitted to execution; inspected; **2026-12-26**. |
| `beyond-memory-deepseek` | **DeepSeek V4.1 full three-shard set**, 116,838,698,912 B, 40-block 384/6 expert/indexer graph with engram gate/kv, deliberately beyond the Ada-generation 16 GiB envelope. The separate two-of-five engram fragments are **partial and rejected as a base**; possible companion relation requires a manifest. | 4096 → 16384 → 65536 → 131072 within declared 1048576. YaRN behavior is part of a declared run, never silent context extrapolation. Full topology/component manifest and precision policy must precede execution. | Exact independent same-artifact tokens/stops/EOS and finite logits with required engram topology established; no indexer/engram substitution. One-of-48 vision tower must refuse vision. No pairing/fit/usable-context claims. | Fit/reject/overflow and exact topology/accounting; expert/engram locality, IO and read-ahead on/off; prefill/TTFT/decode only if admitted. Numeric target open: performance gate `NOT_RUN`. | Numeric floor undeclared: `NOT_RUN`, D-8 row below. `1 = smoke only`; `result_at: none`. | Three-shard base header-coverage candidate, beyond memory; two-of-five engram set partial/rejected as base; one-of-48 vision rejected; not admitted to execution; inspected; **2026-12-26**. |

Muse and Ling are retained as separately identified design candidates in the
portfolio manifest. They have no measured result and no performance/quality
claim here; any later activation adds a dated row to this same artifact family,
never a target retrofitted to a result. The four named workload classes above
are primary daily, second graph, calibration and beyond-memory as required;
calibration's two ladders are distinct and Flash-Next/DeepSeek are independent
beyond-memory cells.

## 3. Open sample-floor record and claims check

The following is the task-1.4 open gate record. It uses the design's tri-state
values without turning `NOT_RUN` into evidence. Its complete gate-command/
environment binding belongs to P0.2a/P0.2b.

| `gate_id` | Result | Blocker | Owner role | Expiry | Evidence |
| --- | --- | --- | --- | --- | --- |
| `P0-WORKLOAD-SAMPLE-FLOOR` | **NOT_RUN** | Numeric minimum sample floor per cell class is undeclared; one sample is smoke only, so no performance measurement can satisfy the floor | `rustilio maintainers` (D-8 settlement) | **2027-01-25** | This row and section 1 rule 5; `result_at: none` |

**Claims check:** no header-only, partial, aliased or absent asset may be
called complete, fit, paired or usable. This contract's table contains no such
claim. Every performance gate remains `NOT_RUN`, no quality result exists, and
no candidate becomes executable until the identity and admission requirements
in `portfolio-manifest.md` and the independent review are satisfied.
