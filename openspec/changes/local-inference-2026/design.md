# Design — local inference 2026

## Decision

Build the platform around the owned portfolio, not around a prototype pin or a
loader. Keep one Rust request runtime, one shared operator and backend
contract, adapters that own layout, template and graph state, and a placement
layer that decides where weights, state and compute go within a run. Declare
quality, resource and performance contracts before code, then earn each release
gate by measurement on a complete owned artifact.

This package is planning only. It defines the architecture, the work order, the
ratification gates and the evidence rules. It implements nothing, runs nothing,
and approves nothing.

The planning baseline is `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5`. `258b785db9ba3a2cedd95996c3157655021e5675` adds review documentation only;
branch tips and historical snapshots are labelled history, never a baseline or
a merge candidate. P0.1 records the per-file disposition for every overlap.

## Product boundary

- **In scope:** model execution, token selection, model-local scheduling,
  sessions and state, adapters, shared operators, backend contracts, all
  placement of weights/state/compute across GPU, RAM and SSD within a run, and
  the engine's own local serving and API surfaces (parity INF-04, INF-05,
  INF-07, API-01/02).
- **Out of scope:** cross-model routing and model cascades (rad-gateway), agent
  orchestration (RADICAL), and any product surface that belongs to a different
  project.
- **Not a loader project:** an asset is chosen for the graph, state budget and
  failure mode it forces, never because a parser accepts it. Existing local
  models drive the design; no asset is downloaded or assumed complete.
- **GPU-only product inference (2026-12-27 policy).** Product inference runs
  only on a qualified GPU backend over open GGUF. The CPU is a test phase only:
  fixtures, prototypes and the independent same-artifact oracle. There is no
  CPU product backend, no CPU serving path and no CPU fallback; RAM and SSD
  staging (tiering across GPU memory, RAM and SSD) remains allowed. D-REV-4's
  independent stock and same-cell nvdriver controls, the single-GPU bare-metal
  safety envelope and the self-authorized hardware/driver track (H1) are
  unchanged.

## Phase architecture

| Phase | Capabilities | What the phase forces | Exit evidence |
| --- | --- | --- | --- |
| P0 product evidence | `baseline-ledger`, `gate-integrity` | One pinned baseline, historical snapshots kept separate, portfolio manifest, workload contracts, tri-state gates, safety envelope | Ledger and gate registry reviewed; no unlabelled claim |
| P1 product core | `artifact-lifecycle`, `graph-state` | Checked whole artifact, stable identity, shard joins, tensor-level types, adapter contract, immutable model vs request state, CPU oracle, two graph contracts | Full-file identity and two graph contracts on one runtime |
| P2 product loopback | `text-contract`, `request-lifecycle` | Templates, stops, reasoning, tools, malformed input, SSE/JSON differential, overlap, cancellation, isolation, queue bounds | Golden traces and bounded lifecycle behaviour |
| P3 product measurement | `resource-accounting`, `matched-benchmark` | Resource algebra, counters, long-context steps, declared methodology, cold/warm, TTFT, percentiles, comparable cells | Measured budget and paired results with raw samples |
| P4 product efficiency | `packed-operators`, `residency-policy` | Packed layouts, kernel conformance, heterogeneous quants, GPU/RAM/SSD policy, read-ahead, spill, fail-before-allocation | Packed operator parity and an exercised tier plan |
| P5 product accelerator | `device-qualification`, `accelerated-inference` | P5.1a attempts the stock fixture on a qualified device with no support assumed; P5.1b matches a real Qwen3.8 2B Q6_K calibration path to its CPU reference; P5.2 adds general backend coverage, transfer measurement, multi-device split plan and the same-cell daily primary qualification | P5.1a stock fixture matches CPU on a qualified device; P5.1b calibration path matches its CPU reference; P5.2 same-cell primary qualification (mandatory before P6.1) |
| P6 product release | `release-readiness`, `expansion-qualification` | P6.1 is a GPU-only, one-model daily release that requires measured P5 including the same-cell P5.2 primary; P6.2a makes a distinct second graph mandatory for any platform claim through a separate release-envelope rerun on the GPU product path against the independent CPU oracle; P6.2b keeps every other expansion separate; sustained gates, packaging, controls | Ratified release evidence bundle |

## Owned workload portfolio

All facts below are inspected from file headers and metadata in the local
portfolio review; no weight body was read and no model ran. Header coverage is
a candidate state, not proof of completeness, fit, sidecar pairing or usable
context. Quantisation is a declared file type plus filename, not a tensor-level
verification. See
[`local-models.md`](../../../docs/review-2026/local-models.md).

| Role | Candidate | Header facts | Work it earns | Not proven |
| --- | --- | --- | --- | --- |
| Daily primary | Qwen4-35B-A3B | 38.58 GB single GGUF, three hardlink aliases of one inode, no mandatory extra trunk; 41 blocks; ctx 1,048,576; 256 experts / 8 active; emb 2048; SSM inner 4096; 30 SSM blocks; embedded nextn layer 1; 14.08 GB per-layer token lookup; 21.34 GB expert span | Hybrid recurrent + attention + sparse FFN in one session; per-block visit schedule; separate placement for the 2.925 GiB remaining packed spans, the 14.08 GB lookup and the expert banks. Measure hot rows and banks rather than assuming streaming | Usable context, tensor-level quant layout, real EOS, fit |
| Second-graph candidate | Muse 1.5 30B | 52 blocks; ctx 1,048,576; 32 Q / 2 KV; sliding window 2048; four single-file variants 16.94 / 15.22 / 11.51 / 8.71 GB | Dense-ish long context with windowed attention; quant ladder; projector co-residency | Full attention assumption, usable window, quality |
| Second-graph candidate (alternative) | Inkling-2-Mini | GGUF 16.53 GB plus native pack 19.37 GB; 24 blocks; ctx 1,048,576; 128 experts / 8 active; vocab 201,024; sliding window 1024; loop/repeat entries | Opaque native container, loop + SWA graph, repeat-entry controllers as state, separate vision pack | Coda/text generation, native pack install, pairing |
| MoE isolation | Ling-3.0-tiny | 8.41 GB Q8_0; 24 blocks; ctx 131,072; 128 experts / 8 active; 24 KV heads; SSM roles present | Routing and expert placement at one-tier footprint; separates MoE defects from capacity defects | Hybrid roles, usable context |
| Calibration | Compact Qwen3 candidates | 0.64 / 1.36 / 2.50 GB; 28 blocks / 32k, 28 blocks / 40k, 36 blocks / 262k | Fast dense token/logit/EOS feedback | Not Qwen3.8 2B; no hybrid SSM |
| Calibration | Qwen3.8 2B | 1.61 GB Q6_K; 25 blocks; ctx 262,144; SSM inner 2048; 8 Q / 2 KV; nextn 1 | Compact hybrid isolator | Nothing beyond a small hybrid decoder |
| Beyond memory | Qwen3.8-Flash-Next class | Two 3-shard sets 94.5 and 93.9 GB; 1,224 tensors per set; 48 blocks; ctx 262,144; 512 experts / 10 active; emb 2560; SSM inner 6144; mixed file types 28 and 23; per-layer token lookup 38.40 / 32.00 GB; routed-expert span 50.65 / 56.47 GB | Extreme sparsity, mixed-type shard sets, multi-tier residency, admission pressure; the 32.0 / 38.4 GB per-layer token lookup is placed separately from the routed experts | Fit, shard join, usable context, quality |
| Beyond memory | DeepSeek-V4.1-Flash class | One 3-shard set 116.84 GB, 1,042 tensors; 40 blocks; ctx 1,048,576; 384 experts / 6 active; indexer head 32; dspark 128 / 3; engram gate/kv present (334 MB) but no `engram_embd` tables | Largest working set; indexer as graph state; engram gate/kv only, so engram semantics cannot be exercised without `engram_embd`; sub-2-bit layout | Fit, engram semantics (`engram_embd` absent), usable context |
| Unclassified fragments | DeepSeek second set | 5-shard set, shards 4+5 only, 2 of 5, 161.28 GB apparent; each present shard is one `engram_embd` table that may be an external companion to the 3-shard set | Nothing until a proven manifest ties it; not a base | Pairing unproven; not counted |

Portfolio notes:

- The 38.58 GB Qwen4 base is a header-complete candidate that requires no extra
  trunk; whole-file completeness is unproven until an authorized ingest in P1.1.
  A derived 23.58 GB dense-trunk pack is an optional research carrier, not a base
  and not a second model. The 14.08 GB `per_layer_token_embd` table is part of
  the declared base. The 16.04 GiB non-expert total **includes** this table;
  excluding it leaves 2.925 GiB of other packed spans. Budget row gathers
  separately from routed banks, shared weights, session state and scratch.
- The compact Qwen3 candidates (0.64 / 1.36 / 2.50 GB) and the 1.61 GB Q6_K
  Qwen3.8 2B are different assets with different graph work; a result on one
  does not transfer to the other.
- The DeepSeek 116.84 GB set has engram gate/kv tensors but no `engram_embd`
  tables. Block admission until a manifest proves the tables optional or binds
  them to the base. The 2-of-5 set contains two possible external tables; even
  a proven companion is not a standalone base.
- Sidecars attach only when a manifest binds identities and the adapter checks
  compatibility, never by family name or directory proximity. Drafter acceptance is measured; output quality is never
  inferred from acceptance.
- The Qwen3.6-35B UD-Q4_K_XL pin used by the prototype is historical only and is
  not in the local store; it is not required by this plan. The owned Qwen3.6 27B
  hybrid SSM set at 18.50 GB is a different asset and is not a substitute for the
  prototype pin.
- Muse's four variants form a quant ladder. Deduplicate only aliases of the
  same device/inode. Verify distinct copies independently and charge all live replicas.

## Critical path and order

The execution order is dependency order, not phase number:

1. **P0** — evidence substrate (P0.1 and P0.2). Nothing else can be claimed
   first, and P1.1 needs all of P0.
2. **P1.1 with P3 design only** in parallel — artifact lifecycle after all P0,
   alongside the P3.1a benchmark methodology and the P3.2a resource contract.
   Design runs with P1.1; P3 execution and measurement do not. P3.1a and P3.2a
   are design only and depend on P0, not on P1.1. No P3 measurement is taken
   before a real graph exists, and every cell repeats per available path.
3. **P1.2 + P4.1 in parallel** — graph state and packed operators. P1.2 needs
   P1.1 and the P3.2a contract; it does not wait for measured P3.2b. P4.1 needs
   P1.1, the P3.1a methodology and the P3.2a contract, and is not dependent on
   P1.2. P1.2 proves two graph contracts on the shared runtime; it is not a
   product release of a second graph. P6.1 stays a one-model milestone, and the
   qualified second graph for a platform claim remains P6.2a.
4. **P3.1b and P3.2b measurements** — P3.1b executes the fixed method after
   P1.2 produces a real graph; P3.2b measures counters and the step function
   after P1.2 and P4.1.
5. **P4.2** — residency policy; needs P1.2, P4.1 and the P3.2a contract.
6. **P2** — text and request lifecycle; needs P1.2 plus the admission/context
   contract from P3.2a.
7. **P5.1a** — stock fixture device qualification. Independent of P1–P4 after
   all P0 and D-LI-05, but only on a named GPU host with the safety
   prerequisites in place. A missing or nonpassing stock fixture always stops;
   it is never substituted.
8. **P5.1b** — real Qwen3.8 2B Q6_K calibration parity on the device. Needs
   P5.1a PASS, P1.1 verified identity, a P1.2 CPU reference for that calibration
   graph, the P3.2a admission contract, and a minimal packed device operator path
   (P4.1 plus the calibration backend brought up in P5.1b, not P5.2).
9. **P5.2** — accelerated inference; adds general backend coverage, transfer
   measurement, the multi-device split plan and the primary model on device;
   needs P5.1b PASS, P4 and P1.2. The same-cell P5.2 qualification of the
   primary is mandatory before P6.1.
10. **P6.1** — release readiness; a GPU-only one-model daily milestone that needs
    P0–P4 results including actual measurements and measured P5 including the
    same-cell P5.2 primary qualification. D-LI-06 is resolved for the GPU
    requirement: every release claim includes the GPU envelope, so an unmeasured
    or failed P5 leaves P6.1 NOT_RUN and never a CPU-only release.
11. **P6.2** — expansion qualification. P6.2a qualifies one distinct second graph
    in a separate release-envelope rerun on the GPU product path against the
    independent CPU oracle, consuming no P5.2 device-path second-graph evidence
    as credit (O-REV-1); it is mandatory for any platform claim. P6.2b qualifies
    the other expansions separately. P6.2 never feeds the P6.1 core release
    gate, and P6.1 does not require a second graph.

P3 measurements repeat for each path as it becomes available: CPU reference
first, then packed, tiered, and device paths. A cell measured on one path never
transfers to another.

The alternate kernel driver (nvdriver, hypothesis H1) is a separate self-authorized track
and is self-authorized. It is not on this critical path and is not required for any
release claim. No driver implementation, install, load or negative test is part
of this plan; a negative driver test is never run on a device.

## Workload contracts declared before results

Every workload class gets a written contract before its first run:

- **Quality:** an independent same-artifact reference on a fixed corpus, with
  100% exact deterministic token streams, stops and EOS; any mismatch is FAIL.
  No tolerance applies to a token stream, stop or EOS. Task/tool quality and
  finite logits on matched teacher-forced positions are scored separately under
  tolerances predeclared before the run, and no threshold, corpus or tolerance
  changes after the result. A real EOS stop and recorded stop reason are
  required. A cap-only stop is not quality evidence. Acceptance measures draft
  efficiency, never output quality.
- **Performance:** the cell names model, quant, backend, settings, hardware,
  context and sample count; targets are recorded before the run; prefill, TTFT,
  actual decode and percentiles come from raw samples. Published reference
  numbers are not reproduced facts.
- **Reference provenance:** Strata v0.2.38 is the product parity target; Basalt
  informs model execution and drafting; the llama.cpp Vulkan backend and
  Ollama's GPU work inform device and offload design. None implies a dependency,
  and none carries support to RUSTILIO hardware.
- **Tri-state gates:** PASS, FAIL or NOT_RUN. NOT_RUN carries an owner, reason
  and expiry and is never green. A green run at an earlier revision is stale.
  BLOCKED is a workflow status only and maps to NOT_RUN; a gate result is never
  BLOCKED, and a missing owner, reason or expiry is gate debt, not a pass.
- **Safety:** LLMs stay off; no device window without the pre-GPU checklist
  (watchdog, power control, restart alerts); no driver install, load or reset
  outside a disposable authorized guest; never run a negative driver test on a
  device. No download and no model load are authorized by this package.

## Resource accounting outline

The resource contract (P3.2a) defines one algebra used by the planner, the
benchmark and the release gate; P3.2b measures counters and the step function
against it:

| Quantity | Unit | Rule |
| --- | --- | --- |
| Model resident weights | bytes per tier | Count every simultaneous physical copy per pool, shared pages once if proven; deduplicate only the backing-file inventory by device/inode |
| Active working set | bytes per token step | Weights plus KV, recurrent, repeat-entry and scratch actually touched |
| Request state | bytes per session | KV, recurrent state, controller banks, sampler and template state |
| Model state | bytes once | Immutable parameters, embedding, output head, projector |
| Logical versus physical | bytes, counted separately | Dequantised or expanded view versus bytes read or held |
| I/O | bytes, operations, latency | Read-ahead, page faults, bank hits and misses per tier |
| Long-context step function | bytes at named positions | State growth at the declared context floor, mid, and ceiling |

Rules: fail before allocation when the declared plan exceeds the envelope;
never silently reduce precision, context or tier to fit; every overflow,
spill and fallback is visible in output and counters; a budget is measured at
the named tile or block count, never extrapolated from a sparse carrier.

## Benchmark methodology outline

P3.1a fixes the method before any result is taken, and it runs in parallel with
the P3.2a contract after all P0; neither gates the other. P4.1 and P4.2 consume
both, P3.1b executes the method only after P1.2 produces a real graph, and
P3.2b measures after P1.2 and P4.1. The execution-order table in
[`sprint-plan.md`](sprint-plan.md) is the schedule authority: it places P3.1a
and P3.2a in parallel after all P0, and this outline follows it.

- Declare the comparable cells and thresholds before the first run; a
  post-result target is not a target.
- Separate cold and warm page states, cached and uncached prompts, and record
  which one a number came from.
- Report prefill throughput, TTFT to the first token, actual decode tokens per
  second from emitted tokens (not a requested maximum), and p50/p95/p99 over a
  stated sample count.
- Pair every comparison at identical model, quant, backend, settings, context
  and hardware. One-sided numbers are labelled non-comparative.
- Carry quality through every benchmark cell; any deterministic token shift
  from the independent same-artifact reference is a quality failure, not a win.
  Logit and task/tool tolerances never cover a token stream, stop or EOS.
- Repeat per path (CPU, packed, tiered, device) and per context step; do not
  interpolate a missing cell.

## Proposed daily-driver acceptance (hypotheses to ratify)

These are planning hypotheses, not measurements or commitments. None was run.
No owner decision is assumed: a hypothesis is not sign-off, and no D-LI value is
ratified until the owner records it. The owner ratifies, replaces or rejects them
in P0 (D-LI-01 and D-LI-02) before a gate may cite them.

Hypothesised envelope: one 16 GiB discrete GPU, 64 GiB host RAM and local NVMe,
with the model's declared context tier. If the ratified envelope differs, the
thresholds are re-derived, not stretched.

| ID | Metric | Proposed threshold | Cell |
| --- | --- | --- | --- |
| H-DD-01 | Daily fit | 8,192-token prefill plus 512-token decode; GPU peak ≤ 15.0 GiB; host RSS ≤ 52 GiB; measured plan within +/-5% of declared | Qwen4-35B-A3B, 8k |
| H-DD-02 | Prefill | ≥ 150 tok/s median at 8k; ≥ 60 tok/s at 32k | Qwen4-35B-A3B |
| H-DD-03 | TTFT | p95 ≤ 60 s at 8k; ≤ 540 s at 32k | Qwen4-35B-A3B |
| H-DD-04 | Early decode feasibility (not a daily-driver target) | ≥ 12 tok/s median; p10 ≥ 9 tok/s over ≥ 20 samples; an early feasibility hypothesis only | Qwen4-35B-A3B feasibility cell |
| H-DD-05 | Deterministic parity | 100% exact deterministic token streams, stops and EOS on a fixed corpus against an independent same-artifact reference; any mismatch is FAIL. Task/tool quality and finite logits on matched teacher-forced positions are scored separately under tolerances predeclared before the run; no post hoc change | Qwen4-35B-A3B vs independent same-artifact reference |
| H-DD-06 | EOS and stop | Every EOS fixture (prompts designed to terminate naturally) reaches real model EOS with `finish_reason: stop`; EOS fixtures are scored separately from token-cap fixtures, and a cap-only stop is never accepted as EOS | Qwen4-35B-A3B |
| H-DD-07 | Tools and errors | 20 of 20 structured tool calls parse with exact argument fidelity; malformed input produces a declared error, zero crash or hang | Qwen4-35B-A3B |
| H-DD-08 | Sustained | 60 min, 200 sequential requests, zero failed requests, RSS growth ≤ 2%, no undeclared fd or thread growth | Qwen4-35B-A3B |
| H-DD-09 | Cancellation and isolation | p95 cancel-to-stop ≤ 1 s; no cross-session state or output leak in an interleaved pair | Qwen4-35B-A3B |
| H-DD-10 | Tiering (P6.2b expansion, not a P6.1 cell) | A beyond-memory 4k cell completes under a declared plan; read-ahead on/off paired samples exist; no silent precision change; an over-budget request fails before allocation | Flash-Next or DeepSeek |
| H-DD-11 | Second-graph candidate (P6.2a, mandatory for a platform claim, not a P6.1 cell) | 100% exact deterministic token streams, stops and EOS at 4k on a fixed corpus against an independent same-artifact reference; any mismatch is FAIL. Task/tool quality and finite logits on matched teacher-forced positions are scored separately under tolerances predeclared before the run; real EOS, 30 min sustaining, zero cross-session leak | Muse 1.5 30B or Inkling-2-Mini |
| H-DD-12 | Packaging and controls | Fresh install from a versioned artifact; start, status, stop and restart without manual file edits; no weights shipped | Release package |

H-DD-01..03, H-DD-05..09 and H-DD-12 are the P6.1 daily-driver hypotheses. H-DD-04 is an
early feasibility hypothesis only and never a daily-driver target. H-DD-10 is a
P6.2b expansion hypothesis, and H-DD-11 is the P6.2a second-graph hypothesis;
neither H-DD-10 nor H-DD-11 feeds the P6.1 gate.

Daily-driver decode is not H-DD-04. It requires a matched owned Qwen4 reference
on the same host, settings and quantisation: median decode at least the baseline
median at both 8k and 32k, p10 at least 90% of the baseline p10, and no TTFT
regression. A ratified absolute floor and representative deep-context and tool
runs are predeclared with the reference. A missing matched reference is a
workflow BLOCKED: the gate record is NOT_RUN with a named blocker, owner and
expiry, never PASS. The 12 tok/s H-DD-04 number is only an early feasibility
hypothesis.

Any miss of a ratified threshold or of a deterministic parity requirement is a
recorded FAIL immediately. There is no retry-to-pass: a changed threshold,
corpus, tolerance or configuration is a separate experiment with the old and new
values recorded, and the earlier FAIL stays on record. No owner decision is
assumed by any row.

## Unknowns

| ID | Unknown | Resolves in |
| --- | --- | --- |
| U-01 | Usable context per family (declared context is not usable context) | P1.2, P3.2b |
| U-02 | Tensor-level quant and layout versus file-type label | P1.1 |
| U-03 | Sidecar pairing for drafters and projectors (header evidence only) | P1.1, P6.2a, P6.2b |
| U-04 | Real hardware envelope, thermals and power stability | P0 safety, P5.1a, P5.1b |
| U-05 | Deterministic parity evidence and separate task/tool and logit tolerances for quantised and tiered paths | P0 contract, P1.2 |
| U-06 | Read-ahead granularity and bank-hit model | P3.2a, P4.2 |
| U-07 | Admission and context-tier unit | P3.2a |
| U-08 | Whether multi-device splitting earns its complexity | P5.2, P6.2 |
| U-09 | Native container semantics and index fidelity | P1.1, P6.2 |
| U-10 | Packaging, versioning and redistribution terms | P6.1 |

## Pivot criteria

- If whole-artifact identity or ingest is not authorized, keep header-coverage
  labels and stop at the sparse-evidence boundary; do not promote a candidate to
  a daily target. P1.1 records the blocker.
- A single miss of a ratified threshold or of deterministic parity is FAIL
  immediately, with the result preserved. There is no "after two attempts"
  pivot and no automatic model or envelope change. Only a new, explicit owner
  decision and a new baseline may change the primary model or the hardware
  envelope; the earlier FAIL stays on record and no threshold, corpus or
  tolerance is edited to fit.
- If P3 cannot produce a matched cell, the result is labelled non-comparative
  and no PERF parity is claimed.
- If P4 cannot demonstrate read-ahead with paired samples, read-ahead is removed
  from the release claim; tiering remains only if measured.
- If P5.1a's stock fixture is missing or nonpassing, stop; never substitute a
  fixture and never claim a device path. If P5.1b calibration parity fails
  against the P1.2 CPU reference, or the same-cell P5.2 primary qualification is
  missing or fails, no GPU claim is made and P6.1 stays NOT_RUN. A GPU failure
  never authorizes a CPU fallback or CPU/tiered release: the CPU is a test-phase
  oracle only, with no CPU product backend, serving path or fallback.
- If an expansion gate fails, it is recorded against that expansion only. It
  neither blocks nor promotes the core release.

## Non-claims

No implementation, measurement, hardware run, model load, download, support
cell or sign-off is produced here. The portfolio facts are header-level
candidates. The thresholds are hypotheses. No D-LI decision is assumed except
the GPU-requirement resolution of D-LI-06 (product inference is GPU-only and
measured P5 including the same-cell P5.2 primary is required before P6.1); the
remaining D-LI decisions stay undecided. The parity inventory remains open. The
alternate driver is a separate self-authorized track. The proposed registry entry authorizes nothing.
