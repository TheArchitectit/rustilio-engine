# Traceability — local inference 2026

**State:** planning only. This file maps workstreams to child capabilities and
gates. It adds no `<!-- id: -->` requirement marker and no `// spec:` source
marker: the implementation does not exist, so a marker would claim a binding
that is not there. Requirement identities are the capability names and the
parity row IDs from
[`strata-v0.2.38.md`](../../../docs/parity/strata-v0.2.38.md).

Evidence classes used below: **measured** (a recorded run, quoted), **inspected**
(static read), **inferred** (cross-document reasoning) and **unverified**
(claimed, not reproducible here). NOT_RUN is a gate disposition, never an
evidence class. The parity baseline state is quoted from the pinned inventory,
not re-executed in this package.

## Source basis

| Source | Role in this change | Evidence |
| --- | --- | --- |
| [`README.md`](../../../README.md) | Product identity, current prototype extent, CUDA non-claims | inspected at `188dfde` |
| [`docs/architecture.md`](../../../docs/architecture.md) | Runtime/adapter/backend boundary and roadmap | inspected at `188dfde` |
| [`docs/parity/strata-v0.2.38.md`](../../../docs/parity/strata-v0.2.38.md) | Product parity target and row states | inspected at `188dfde` |
| [`docs/review-2026/local-models.md`](../../../docs/review-2026/local-models.md) | Owned portfolio header facts | inspected; file headers read, not executed |
| [`docs/review-2026/platform-charter.md`](../../../docs/review-2026/platform-charter.md) | Scope lens and workload-class gates | inspected proposal |
| [`docs/review-2026/gaps.md`](../../../docs/review-2026/gaps.md) | Ranked blockers and snapshot notes | inspected |
| [`openspec/SPRINTS.md`](../../SPRINTS.md) | Dispatch rules; proposed registry entry added | inspected |
| [`openspec/changes/alternate-driver-support/`](../alternate-driver-support/) | Independent driver self-authorized; not a dependency | inspected |

## Product parity rows

Every row is a workstream, not a checked box. "Baseline state" is the pinned
inventory's own label; "planned gate" is the first child gate that can move it,
not a claim that it moves.

| Row | Product behavior | Baseline state | Owning capability | Planned gate |
| --- | --- | --- | --- | --- |
| INF-01 | Prepared local model, prefill/decode, EOS, stop reason, deterministic outputs | Foundation only | `graph-state`, `matched-benchmark`, `release-readiness` | P1.2 deterministic reference match; P3.1b measured; P6.1 one-model daily driver |
| INF-02 | Family tokenizers, chat/reasoning and structured tool dialects | Foundation only | `text-contract` | P2.1 golden traces and malformed matrix |
| INF-03 | Native and external packs, custom models, conversions, provider/quant selection | Foundation only | `artifact-lifecycle` | P1.1 whole-file identity, shard join, tensor types |
| INF-04 | Long context, rolling/prefix/disk reuse, quantized KV, cancellation-safe isolation | Foundation only | `resource-accounting`, `residency-policy`, `request-lifecycle` | P3.2b step function; P4.2 tier plan; P2.2 cancellation |
| INF-05 | Dense/MoE, hybrid paths, placement across GPU, RAM and SSD | Foundation only | `graph-state`, `residency-policy` | P1.2 hybrid graph; P4.2 exercised placement |
| INF-06 | Lossless speculative drafting and structured/pattern fast paths | Open | `expansion-qualification` | P6.2 verifier-only differential and draft invariance |
| INF-07 | Parallel serving, scheduling, fit/reject limits, multi-GPU roles | Open | `request-lifecycle`, `resource-accounting`, `accelerated-inference` | P2.2 bounds; P3.2a admission; P5.2 split plan |
| DEV-01 | NVIDIA CUDA generations, Linux/Windows, DGX Spark/ARM64 | Hardware open | `device-qualification`, `accelerated-inference` | P5.1a stock fixture identity (no support claim); P5.1b calibration parity; P5.2 envelope, split plan and the same-cell primary qualification mandatory before P6.1 |
| DEV-02 | AMD HIP on listed systems | Open | `expansion-qualification` | P6.2 separate device gate; no device plan here |
| DEV-03 | Intel Arc SYCL and Apple Silicon Metal | Open | `expansion-qualification` | P6.2 separate device gate; no device plan here |
| API-01 | OpenAI Chat Completions/Responses, Anthropic Messages, count-token; stream/non-stream, usage/errors | Local answer-only slice | `text-contract` | P2.1 SSE/JSON differential and declared route limits |
| API-02 | Local access defaults, controlled remote bind/auth, discovery and connectors | First local slice | `text-contract`, `request-lifecycle` | P2.1 local-only default; P2.2 auth/remote boundary; remote in P6.2 |
| APP-01 | Desktop/web chat, attachments, model/quant/vision selection, state and logs | Open | `expansion-qualification` | P6.2 product-surface gate |
| APP-02 | Agent/MCP lifecycle, approved tool calls, approvals/cancellation, workspace | Open | `text-contract`, `expansion-qualification` | P2.1 tool contract; P6.2 surface lifecycle |
| APP-03 | Vision input and distinct optional image workflows | Open | `expansion-qualification` | P6.2 vision embedding parity and projector budget |
| CTL-01 | Terminal/TUI launch, presets, monitoring, stop/status/restart, connection help | Open | `release-readiness`, `expansion-qualification` | P6.1 operator controls; P6.2 TUI |
| CTL-02 | Hardware/fit probes, GPU selection, autotune/cache, operational metrics | Open | `release-readiness`, `expansion-qualification` | P6.1 fit/status controls; P6.2 autotune |
| CTL-03 | Verified packages, independent versions, resumable acquisition, single-pass update | Open | `release-readiness`, `expansion-qualification` | P6.1 package/version; P6.2 updater |
| PERF-01 | Measured prefill/decode, long-context memory, draft acceptance, concurrency, sustained runs | Open | `matched-benchmark`, `resource-accounting`, `release-readiness` | P3.1b paired cells; P3.2b budget; P6.1 sustained |

## Family rows

All family rows below are open in RUSTILIO. Header or inventory presence is not
fit, completeness, pairing or usable context.

| Family | Owning capability | Planned gate | Note |
| --- | --- | --- | --- |
| Qwen3.8-Flash-Next | `residency-policy`, `expansion-qualification` | P4.2 beyond-memory; P6.2b | Mixed-type 3-shard sets; place the 32.0 / 38.4 GB per-layer token lookup separately from the routed experts |
| Qwen3.6-35B-A3B / Ornith-1.5-35B-A3B | `expansion-qualification` | P6.2b | Prototype UD-Q4_K_XL pin is historical and absent; the owned 27B hybrid is a different asset and does not substitute |
| Qwen4-35B-A3B | `graph-state`, `resource-accounting`, `release-readiness` | P1.2; P3.2a; P6.1 | Primary daily target; 38.58 GB base needs no extra trunk; hybrid SSM + attention, 256/8, embedded nextn; place the 14.08 GB per-layer token lookup and expert bank separately |
| Meta Muse-Glimmer 1.5 30B | `graph-state`, `release-readiness` | P1.2; P6.2a | Second-graph candidate; windowed attention, quant ladder; P6.2a is mandatory for a platform claim |
| NemoChonk-Nano-95B-A7B | `residency-policy`, `expansion-qualification` | P4.2; P6.2b | Large-pack tier test; no sidecar pairing assumed |
| Tencent Hy4-Flash | `residency-policy`, `expansion-qualification` | P4.2; P6.2b | Resource planning; absence is not support |
| Ling-3.2-Air | `expansion-qualification` | P6.2b | The owned Ling-3.0-tiny is a different, smaller asset used for MoE isolation |
| Inkling-2-Mini | `graph-state`, `expansion-qualification` | P1.2; P6.2a | Second-graph candidate (alternative); native plus GGUF twin; loop/SWA; P6.2a is mandatory for a platform claim |
| Compact Qwen3 candidates | `expansion-qualification` | P6.2b | 0.64 / 1.36 / 2.50 GB dense decoders; calibration only, not Qwen3.8 2B |
| Qwen3.8 2B | `device-qualification`, `expansion-qualification` | P5.1b calibration parity; P6.2b | 1.61 GB Q6_K compact hybrid isolator used as the P5.1b real calibration graph; a different asset from the compact Qwen3 candidates |
| DeepSeek-V4.1-Flash | `residency-policy`, `expansion-qualification` | P4.2 beyond-memory; P6.2b | 116.84 GB set has engram gate/kv but no `engram_embd`; the 2-of-5 fragment may be an external table companion pending a proven manifest and is not a base |

## Future non-core surfaces

These are parity scope, not external projects, and not engine primitives. Each
is gated separately under `expansion-qualification` (P6.2) and never feeds the
core release gate.

| Surface | Parity rows | Gate | Non-claim |
| --- | --- | --- | --- |
| Native container install and generation | INF-03, family Inkling | P6.2 native track | A header index is not a native generation path |
| Vision input and embedding parity | APP-03, INF-05 | P6.2 vision track | A projector file is not embedding parity; partial towers must refuse |
| Speculative verifier-only differential | INF-06 | P6.2 speculative track | Draft acceptance is not output quality; output must be invariant |
| Product surfaces and connectors | APP-01, APP-02, API-02 | P6.2 surface track | No approval, replay or remote-access claim from a local fixture |
| Terminal/TUI, probes, autotune, updater | CTL-01, CTL-02, CTL-03 | P6.2 control track | No package or update claim before P6.1 packaging |
| Multi-device split execution | INF-07, DEV-01 | P5.2 then P6.2 device track | A split plan is not a split measurement |
| AMD / Intel / Apple backends | DEV-02, DEV-03 | P6.2 backend track | No device plan or support is created here |
| Alternate kernel driver research | DEV-01 note | Independent self-authorized | Not required, not a dependency, no driver implementation |

## Release-evidence requirements

The `release-evidence` capability applies to every P6 disposition:

| Requirement | Applies to |
| --- | --- |
| Release evidence names the tested cell | P6.1 and every P6.2a/P6.2b expansion |
| Evidence classes are explicit and never conflated | All claims in the bundle |
| Deterministic parity and no retry-to-pass | P1.2, P6.1 and every P6.2a/P6.2b cell |
| Daily-driver acceptance is measured on an owned complete artifact | P6.1 one-model milestone; a matched owned reference is required and its absence is NOT_RUN (workflow BLOCKED) with a named blocker, owner and expiry; P6.1 also requires measured P5 including the same-cell P5.2 primary on the GPU product path (D-LI-06 resolved) |
| Expansion qualifications are independently gated | P6.2a second graph is mandatory for a platform claim; each P6.2b expansion is separate |
| Release evidence contains no private or secret material | Every bundle handed to review |

## Gate accounting

- No row above is marked complete. Baseline state is quoted; planned gates are
  future work.
- P6.1 is a GPU-only one-model milestone and requires measured P5 including the
  same-cell P5.2 primary qualification; product inference is GPU-only on open
  GGUF, and the CPU is a test-phase oracle only with no CPU product backend,
  serving or fallback (D-LI-06 resolved for the GPU requirement). A platform
  claim additionally requires P6.2a's second graph, re-run in its own release
  envelope on the GPU product path against the independent CPU oracle with no
  P5.2 second-graph credit (O-REV-1); no P6.2b expansion can substitute for it.
- Any miss is FAIL immediately. No retry-to-pass; a changed experiment is
  recorded separately with the earlier result retained. No D-LI decision is
  assumed except D-LI-06's GPU-requirement resolution.
- Every gate result is PASS, FAIL or NOT_RUN. BLOCKED is workflow status only
  and maps to NOT_RUN with a named blocker, owner and expiry; no owner, reason
  or expiry is invented.
- Every NOT_RUN must name an owner, reason and expiry in the gate registry from
  P0.2. A row with no owner is gate debt, not a pass.
- A capability may cite only the cells it measured. A PASS on one path does not
  transfer to another path, family or device.
- The alternate driver row is deliberately outside the release mapping. It can
  never be used as acceptance evidence for a GPU claim.
