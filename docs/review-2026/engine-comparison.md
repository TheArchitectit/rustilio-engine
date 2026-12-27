# 2026 engine comparison — portfolio-driven design input

**Review set:** review-2026 · **Review date:** 2026-12-25 UTC · **Baseline tree:** `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5`
("Wire the AIGGP gate overlay and register the size policy"); `258b785db9ba3a2cedd95996c3157655021e5675` adds review snapshots only;
current lead head `6a8ef2c7143326d79bc1732b2d65b370d5ff9371` adds seven audits over `258b785db9ba3a2cedd95996c3157655021e5675`.

**Purpose.** Compare the 2026 inference-engine landscape against the models actually owned locally, so
the engine's architecture is driven by measured workload classes rather than by whichever prototype is
green. This is a design note: no peer or local model was executed for it, no performance verdict is
issued, and nothing here is a release gate or an owner decision.

## 0. Evidence rules

- **[source says]** — a peer fact taken from the primary source linked in Sec.1. The lead independently
  confirmed all nine release tags and dates against the public GitHub API on 2026-12-25 UTC; feature
  documentation is live and may be rolling.
- **[portfolio]** — from the local ownership inventory in `docs/review-2026/local-models.md`:
  metadata- and header-measured on 2026-12-25. No weight body was read, hashed, or executed.
- **[baseline]** — from the repository's pinned docs at `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5`.
- **[unknown]** — not established by a reachable source. Unknown is never "absent."

Rules applied throughout: no peer was run; no tokens/s figure is adopted; no cross-hardware ranking is
made; maintainer benchmarks are not results; prototype artifacts are seam proofs, not support; no
release gate cites an unowned checkpoint.

## 1. Pinned versions and primary sources

Release pins and dates were independently confirmed via the public GitHub API on 2026-12-25 UTC.
b13708 is a prerelease; the other eight tags are not.

| Engine | Pinned 2026 version | Recorded release date | Release source | Functional source(s) |
| --- | --- | --- | --- | --- |
| llama.cpp | b13708 (rolling prerelease, no semver) | 2026-12-25T00:45:32Z | [tag b13708](https://github.com/ggml-org/llama.cpp/releases/tag/b13708) | [server README](https://github.com/ggml-org/llama.cpp/blob/master/tools/server/README.md), [quantize README](https://github.com/ggml-org/llama.cpp/blob/master/tools/quantize/README.md), [build docs](https://github.com/ggml-org/llama.cpp/blob/master/docs/build.md) |
| Ollama | v0.40.26 | 2026-12-24 | [tag v0.40.26](https://github.com/ollama/ollama/releases/tag/v0.40.26) | [API](https://github.com/ollama/ollama/blob/main/docs/api.md), [OpenAI compatibility](https://docs.ollama.com/api/openai-compatibility), [GPU](https://docs.ollama.com/gpu) |
| MLX LM | v0.32.2 | 2026-10-16 | [tag v0.32.2](https://github.com/ml-explore/mlx-lm/releases/tag/v0.32.2) | [README](https://github.com/ml-explore/mlx-lm/blob/main/README.md), [SERVER.md](https://github.com/ml-explore/mlx-lm/blob/main/mlx_lm/SERVER.md) |
| vLLM | v0.35.0 | 2026-12-08 (API `published_at`) | [API tag](https://api.github.com/repos/vllm-project/vllm/releases/tags/v0.35.0) | [PagedAttention design](https://docs.vllm.ai/en/latest/design/paged_attention.html), [quantization](https://docs.vllm.ai/en/latest/features/quantization/index.html), [quantized KV](https://docs.vllm.ai/en/latest/features/quantization/quantized_kvcache.html), [engine args](https://docs.vllm.ai/en/latest/configuration/engine_args.html) |
| SGLang | v1.0.1 | 2026-12-22 (API `published_at`) | [API tag](https://api.github.com/repos/sgl-project/sglang/releases/tags/v1.0.1) | [server arguments](https://docs.sglang.io/docs/advanced_features/server_arguments), [quantization](https://docs.sglang.io/docs/advanced_features/quantization), [session/radix cache](https://docs.sglang.io/docs/advanced_features/session_radix_cache), [arXiv:2312.07104](https://arxiv.org/abs/2312.07104) |
| TensorRT-LLM | v1.3.0 | 2026-11-20 (API `published_at`) | [tag v1.3.0](https://github.com/NVIDIA/TensorRT-LLM/releases/tag/v1.3.0) | [quantization](https://nvidia.github.io/TensorRT-LLM/features/quantization.html) (updated 2026-12-20), [KV cache](https://nvidia.github.io/TensorRT-LLM/features/kvcache.html), [paged attention / IFB scheduler](https://nvidia.github.io/TensorRT-LLM/features/paged-attention-ifb-scheduler.html), [supported models](https://nvidia.github.io/TensorRT-LLM/models/supported-models.html), [trtllm-serve](https://nvidia.github.io/TensorRT-LLM/commands/trtllm-serve.html) (stale, 2025-08-01) |
| mistral.rs | v0.9.5 | 2026-10-19 (API `published_at`) | [tag v0.9.5](https://github.com/EricLBuehler/mistral.rs/releases/tag/v0.9.5) | [README](https://github.com/EricLBuehler/mistral.rs), [docs site](https://ericlbuehler.github.io/mistral.rs/) |
| ExLlamaV3 (secondary) | v1.7.5 | 2026-12-19 (API `published_at`) | [tag v1.7.5](https://github.com/turboderp-org/exllamav3/releases/tag/v1.7.5) | [README](https://github.com/turboderp-org/exllamav3) |
| Strata (parity target, not a peer) | v0.2.38 | 2026-12-22 08:24:13 UTC; tag peels to `91eb3c22` | [tag v0.2.38](https://github.com/Niko1221/Strata/releases/tag/v0.2.38) | [tagged README](https://raw.githubusercontent.com/Niko1221/Strata/91eb3c22e7e3986030e2304a5d6c77d7672c3494/README.md), [release grid](https://raw.githubusercontent.com/Niko1221/Strata/91eb3c22e7e3986030e2304a5d6c77d7672c3494/docs/RELEASE_GRID.md) |

The local Strata inventory is `docs/parity/strata-v0.2.38.md`; it is the acceptance reference, and its
own performance tables are publisher-reported, not reproduced.

## 2. What each engine settles — and what it does not

**llama.cpp (b13708).** [source says] The functional docs enumerate CPU/BLAS, CUDA, HIP/ROCm, Vulkan,
SYCL, Metal, CANN, MUSA, OpenCL, WebGPU, OpenVINO and other backends; GGUF K-quants, I-quants,
Q4_0/Q8_0 and TQ1_0/PTQ1_0 with imatrix; KV cache types f32/f16/bf16/f8_e4m3/q8_0/q4_0/q4_1/iq4_nl/
q5_0/q5_1; slots and continuous batching; prompt cache; and an OpenAI-shaped server. **Boundary:** the
rolling build line has no semver, and master docs are mutable and unpinned. **Use:** the compatibility
yardstick for GGUF layout, quant breadth and KV-type policy — not an architecture template.

**Ollama (v0.40.26).** [source says] A consumer distribution layer that wraps a llama.cpp-class runtime
and MLX; its release notes cite upstream runtime updates and MLX performance. GPU backends are
CUDA/ROCm/Metal/Vulkan; the native API and an OpenAI-compatible subset have documented gaps (no
`logprobs`, `tool_choice`, `logit_bias`, `user`, or `n`; vision URLs not accepted; context size not
settable through the OpenAI API); `keep_alive` and `/api/ps` expose load lifetime and
`size`/`size_vram`. **Boundary:** scheduler and layer-offload math are undocumented [unknown], and the
Ollama version does not pin the wrapped engine build. **Use:** lifecycle/API compatibility reference,
and a warning that "Ollama supports X" is not "llama.cpp does X."

**MLX LM (v0.32.2).** [source says] Apple-silicon, HF-format models; `-q` quantization; `--kv-bits`,
`--kv-group-size`, `--quantized-kv-start`; `--prefill-step-size` trades peak memory for speed; prompt
cache; `kv-bits` disables batching; `mlx_lm.server` is explicitly not production-grade. **Boundary:**
unified memory removes the GPU/RAM tier boundary this engine's thesis assumes, and no metrics endpoint
is documented [unknown]. **Use:** a counterexample for the tiering narrative and a check that the
planner does not hard-code discrete VRAM.

**vLLM (v0.35.0).** [source says] PagedAttention block tables; continuous batching via
`--max-num-seqs`/`--max-num-batched-tokens`; chunked prefill; KV dtypes fp8/e4m3/e5m2/nvfp4; prefix
caching; OpenAI `/v1` and `/v1/responses`, `/health_generate`, Prometheus metrics; a Rust frontend.
**Boundary:** `/en/latest/` docs are mutable, the target is datacenter GPU, and the PagedAttention
design page is historical rather than current-kernel evidence. **Use:** the ceiling for KV paging and
request scheduling; borrow capacity-policy ideas, not the server.

**SGLang (v1.0.1).** [source says] RadixAttention prefix reuse; a unified KV/state pool; HiCache and
Mooncake cache tiers; KV bf16/fp8_e4m3/fp8_e5m2/mxfp8/int8/nvfp4; selectable schedule policies;
chunked prefill; a Rust router; OpenAI endpoints. **Boundary:** the Mintlify docs are undated and the
site moved from `docs.sglang.ai` to `docs.sglang.io`; paper numbers are aggregate, not isolated.
**Use:** prefix-reuse and cache-tier design reference — HiCache is conceptually close to the
read-ahead/cache problem — while remaining a serving-class system.

**TensorRT-LLM (v1.3.0).** [source says] Since v1.3.0 the release notes state "PyTorch is the only
backend": the TensorRT execution backend was removed, TorchSampler requires FlashInfer, dependencies
move to CUDA 13.4.1 / PyTorch 2.14.0, Rubin SM107 is previewed, and an Anthropic Messages endpoint is
added. KV is paged in power-of-two blocks with GPU → host → disk → remote tiers, radix block reuse,
FP8/NVFP4 KV, a decode-first in-flight scheduler, and chunked context. **Boundary:** the project name
no longer implies a TensorRT engine path; the `trtllm-serve` page (2025-08-01) predates the backend
removal and still mentions both backends; several supported models require SM100+/multi-GPU, so
consumer-16 GB feasibility is unknown. **Use:** the most complete residency-tier design reached —
read it for the planner's state machine, not as a deployable target.

**mistral.rs (v0.9.5).** [source says] A Rust engine with 45+ architectures, including Inkling 2 Mini
and Muse Glimmer 30B; GGUF 2–8 bit, GPTQ/AWQ/FP8/HQQ/BNB, ISQ/UQFF; PagedAttention on CUDA and Metal;
prefix caching; continuous batching; OpenAI and Anthropic Messages endpoints, Prometheus metrics, and
`/ui`; CPU/CUDA/Metal. **Boundary:** the architecture list and maintainer benchmarks are not validation
of the owned packs; the published benchmarks are on GB10/B200/H100 and are excluded here; CPU
offload/tiering policy is not documented [unknown]. **Use:** the closest Rust peer for operator/backend
decomposition and a code-reading comparison — not timing evidence.

**ExLlamaV3 (v1.7.5, secondary).** [source says] Python/PyTorch; EXL3 with configurable bits per
weight; 2–8-bit KV; tensor and expert parallelism; CPU offload; dynamic batching; speculative decoding;
TabbyAPI as the OpenAI-compatible server; consumer Turing+ (CUDA ≥12.4) and RDNA+ (ROCm ≥10.0), with
CDNA unsupported. **Boundary:** not a GGUF path, so conversion changes the artifact bytes; consumer but
NVIDIA/AMD GPU only. **Use:** secondary evidence that variable-bpw and sub-8-bit KV are viable on
consumer hardware, and a format counterexample to the same-artifact rule.

**Strata v0.2.38 (pinned parity target, not a peer).** [source says/local] The release inventory defines
17 acceptance workstreams (INF/DEV/API/APP/CTL/PERF); PERF-01 requires paired measurement at identical
model/quant/driver/settings/hardware with raw results. Its publisher speed tables are reference leads,
not reproduced facts. **Use:** the behavioral acceptance bar and the benchmark protocol in Sec.4 (D9). Its
family/pack list is inventory, not support.

## 3. The portfolio the design must serve

These are owned candidates, not verified executable sets. Sizes are apparent bytes (10^9) from the inventory;
architecture facts are bounded-header measurements. The inventory's own limitations apply: declared
context is not usable context, and active-set bytes are inferred, not measured
(`docs/review-2026/local-models.md` Sec.4).

| Workload class | Owned candidate | Apparent size | Header facts | Design pressure |
| --- | --- | ---: | --- | --- |
| Qwen4 35B-A3B daily driver | Q4_K_M is a file-level label only (tensors are mixed); one file (dense-trunk pack is derived, not a base) | 38.58 GB (38,576,714,016 B) | 41 blocks, 256 experts / 8 active, 30 SSM blocks, ssm inner 4096, embedded nextn, 1,048,576 declared context; `_exps` 21,344,813,056 B across all layers incl nextn; `per_layer_token_embd` 14,080,315,392 B; root `token_embd`+other 3,140,578,816 B (~2.925 GiB); data offset 11,006,752 B | Hybrid recurrent + attention MoE; dense spine vs expert banks as separate placement units; the daily workload. |
| Flash-Next class | Two 3-shard mixed-type sets (conversion carriers are not bases) | 94.53 / 93.94 GB | 48 blocks, 512 experts / 10 active, ssm inner 6144, 262,144 declared context; each final shard is one 38.40 / 32.00 GB lookup table | GPU+RAM split; a 10/512 active set; the intermediate tiering stress. |
| Muse Glimmer 1.5 30B | IQ2_XS base; dflash drafter and Q8_0 projector are candidate sidecars | 8.71 + 2.96 + 2.06 GB | 52 blocks, sliding-window attention (window 2048), 32 Q / 2 KV, 1,048,576 declared context | Long-context windowed KV; target+draft+projector co-residency only where a manifest proves the pairing and fit is measured, never assumed. |
| Inkling-2-Mini | GGUF base and native STRATA SQv2-20 pack — different artifacts, not twins | 16.53 / 19.37 GB | 24 blocks, 128 experts / 8 active, sliding-window attention (window 1024) with loop/repeat controllers, 1,048,576 declared context | Native container and loop+SWA graph state; the only owned non-GGUF pack. |
| DeepSeek-V4.1-Flash class | Three IQ1_S-labelled shard headers (1042 tensors); component manifest required | 116.84 GB (116,838,698,912 B) | 40 blocks, 384 experts / 6 active, YaRN ×16, engram vocab 16,000,000, `engram_gate`+kv present, `engram_embd` absent | >RAM SSD streaming; the most extreme active/resident ratio and sub-2-bit layout. |
| Qwen3.6 27B | Q4_K_M set (header mixed Q4_K/Q6_K) | 18.50 GB | 65 blocks, hybrid SSM+attention with dense FFN, ssm inner 6144, 24 Q / 4 KV, 262,144 declared context | Hybrid state/quality baseline; not a dense isolator and not a required first device target. |

**Calibration only.** Qwen3.8 2B is the proposed stock-device calibration gate, not the daily target. The compact `qwen3`
decoders (dense) and Qwen3.8 2B (hybrid, 25 blocks) are distinct calibration graphs: a
result on one does not transfer to the other, and neither is a daily release target. They
supply early token/logit/EOS feedback before any tiering work.

**Excluded from workload selection and from every gate.** The Qwen3.6-35B-A3B prototype object
(22.85 GB) is not resident in the owned store; it stays a bounded CPU oracle. SmolLM2 is a bring-up
oracle with no owned weights. Qwen3.6 operator proofs and bounded slices are legacy proof of the
adapter seam, not owned full-generation workloads. Absent or partial members cannot anchor a gate: the
DeepSeek 2-of-5 partial's two present shards are `engram_embd` tables, rejected as a base and
admissible as an external companion only if a manifest proves the pairing; the DeepSeek vision tower is
1/48 shards; drafter-only families cannot anchor a gate. See
`docs/review-2026/local-models.md` Sec.3 for the complete/partial/absent classification.

**Prototype status is not support.** Per `docs/review-2026/platform-charter.md` Sec.3, no artifact in the
tree demonstrates that the platform supports a family or a device; it demonstrates that a contract holds
on a bounded input.

## 4. Architecture decisions for the new engine

These are proposed design decisions for owner review, derived from the portfolio and checked against
what the peer engines document. They do not close any gap and do not create a release gate.

**D1 — The planner consumes adapter-declared state, not one universal KV formula.**
The portfolio contains at least four state shapes: windowed dense attention (Muse), hybrid recurrent +
attention (Qwen4 35B `ssm inner 4096`, Qwen3.6 27B `ssm inner 6144`), loop + sliding window (Inkling,
window 1024), and indexer/engram (DeepSeek, engram vocabulary 16M). A single KV formula is wrong for at
least one owned family. The peer engines expose KV dtype/block knobs but still assume a transformer paged-KV shape
[source says]; none reached publishes a model-agnostic recurrent-state contract. **Decision:** the
planner's inputs are `R` (resident), `A` (active per-token working set), `K(ctx, dtype)`, `S`
(recurrent/repeat state), `D` (draft), and `P` (projector); the adapter owns each formula and the
planner validates fit and monotonicity. **Guardrail:** no family branch in the planner
(`platform-charter.md` C2).

**D2 — Placement and read-ahead are multi-granularity.**
The owned units differ by family: expert banks (DeepSeek 6/384, Flash-Next 10/512, Qwen4 8/256), dense
and hybrid blocks (Muse trunk, Qwen3.6 dense FFN), KV pages (long context), session state (Inkling
loop/SWA), and whole sidecars (draft/projector/tokenizer). Peer designs are coarser: llama.cpp offers layer-level `-ngl`
offload; TensorRT-LLM pages KV and reuses blocks but assumes weights are GPU-resident; ExLlamaV3 adds
expert parallel and sysmem K/V offload for sparse-MLA models [source says]. None reached emits a
per-run plan with active-versus-resident accounting. **Decision:** the placement unit is a typed
adapter object `{expert, block, KV page, session state, sidecar}`; the read-ahead predictor is chosen
per workload; the plan is emitted as data so it can be tested. **Guardrail:** one predictor cannot
cover all four granularities.

**D3 — Draft and projector are optional, separately budgeted branches.**
The owned sidecar load is material: Muse carries eight drafters (~19.1 GB total) plus a projector;
Qwen4 carries MTP heads plus projectors; Inkling carries DSpark, dflash2 and a vision pack; DeepSeek
carries a DSpark draft and a vision tower that is only 1/48 shards [portfolio]. Peer
engines describe speculative decoding as an optional mode [source says], but none reached documents
target-output invariance under a wrong drafter [unknown], so it must be tested rather than inferred.
**Decision:** acceptance is measured, never asserted; target tokens must match the no-draft baseline
within a declared tolerance; an absent or partial sidecar fails closed; the projector budget is
separate from text KV.

**D4 — Admission is an explicit predicate with named stress rows.**
The 8.7, 18.5, 38.58, 94.53 and 116.84 GB candidates expose different capacity pressures.
File size alone does not establish fit. The peer evidence is instructive but not directly reusable: TensorRT-LLM has the
richest KV residency tiers (host/disk/remote), while llama.cpp uses mmap/offload, Ollama does
VRAM-guided scheduling, ExLlamaV3 offers CPU offload, and MLX removes the tier split entirely
[source says]. **Decision:** check each physical memory pool separately. Count live weights, state,
workspace, staging, sidecars, concurrent sessions and reserves at peak overlap, accounting for shared
memory once. Check storage capacity, transfer bandwidth and deadlines separately. A plan that cannot
fit refuses up front, and no OOM-driven silent downgrade is allowed. **Guardrail:** DeepSeek is the
stress row; no claim that it runs until the admission plan and read-ahead are measured.

**D5 — Artifact identity and completeness are admission conditions.**
The store already contains duplicates (a dense-quant asset present as two inodes), aliases (hardlinked
shards; hardlinked engram tables), and partial sets (a 2-of-5 DeepSeek shard set; a 1/48 vision tower)
[portfolio]. Peer docs reached describe model stores, memory reporting, and checkpoint loaders, but do
not document a whole-file completeness gate for sharded packs [unknown]. **Decision:** every asset is a
tuple `(dev, ino, len, mtime/ctime, whole-file SHA-256, completeness state)` at open and on reopen;
a hole, missing shard, or partial tower fails before the first token. This is the proposed fix for the
same-inode gap named in `docs/review-2026/gaps.md` GAP-002.

**D6 — Serving stays out of the engine core.**
The portfolio requires intra-run co-scheduling (target + draft + projector, and per-device roles under
split execution), not request concurrency. vLLM, SGLang and TensorRT-LLM own continuous batching,
paged KV and prefix/radix reuse at datacenter scale; Ollama's `keep_alive`/VRAM scheduler is a server
policy [source says]. **Decision:** the engine remains serial per run; a gateway/queue owns admission
across requests; KV/prefix ideas may inform capacity policy but no HTTP, slot, or queue layer enters
the core. **Guardrail:** `platform-charter.md` C1.

**D7 — The quant/layout contract is the owned layout set, not one GGUF subset.**
Owned layouts include k-quants (Q4_K_M, Q4_K, Q5_K, Q6_K, Q3_K_M), i-quants (IQ4_XS, IQ2_XS, IQ1_S),
legacy q4_0 drafters, native STRATA SQv2-20, dflash2 safetensors, and BF16/F16/Q8_0 projectors
[portfolio]. Peer coverage is broad but different: llama.cpp has the widest GGUF matrix and imatrix;
mistral.rs supports GGUF 2–8 bit plus ISQ/UQFF; ExLlamaV3 uses EXL3; TensorRT-LLM uses
FP8/FP4/INT4 through ModelOpt; vLLM/SGLang use HF quant formats [source says]. No peer covers the
native STRATA or dflash2 containers, so those belong behind the adapter interface. **Decision:** the
operator coverage list is the owned layout set; the current six-GGUF-type reader is a proof boundary,
not the contract. **Guardrail:** dequant or offload must not change tokens or logits beyond a declared
tolerance.

**D8 — Qualify a real owned model separately from fixture parity.**
The baseline's GPU path is NVRTC compilation and one fixture parity pass; no model runs on device
[baseline]. The portfolio's placement thesis still requires a device proof. mistral.rs shows a Rust
engine can ship paged attention on CUDA and Metal [source says], but consumer-16 GB feasibility for
TensorRT-LLM or mistral.rs is not established [unknown]. **Proposal:** after separate safety approval,
start with a compact calibration model, then compare the selected workload against CPU tokens/logits.
Muse IQ2_XS (8.7 GB) is a dense candidate, not a prerequisite. Qwen3.6 27B is a hybrid
(SSM+attention, dense FFN), not a dense isolator, and is not a required first device target. No release
gate cites the absent Qwen3.6-35B prototype object, and no gate runs on an unowned checkpoint.
**Guardrail:** prototype = oracle, not support.

**D9 — Comparison follows the Strata PERF-01 protocol, not vendor charts.**
Paired arms must share the artifact SHA-256, quant, tokenizer, chat template, sampling, output length,
batch/concurrency, hardware, driver and OS. Record cold and warm runs separately; report TTFT, prefill
and decode separately; report p50/p95 over raw repetitions plus peak RSS/VRAM and KV/state bytes. An
incompatible setting is N/A, not zero. No maintainer benchmark and no cross-hardware number is a
ranking. This is the only sanctioned basis for a performance claim (`docs/parity/strata-v0.2.38.md`
PERF-01; `docs/review-2026/gaps.md` GAP-006).

### 4.1 Inference-specific lessons

- **Per-layer row gathers are a distinct placement class from expert banks.** Qwen4's
  `per_layer_token_embd` is one tall, narrow table — 128 elements and **88 B per row**, 14,080,315,392 B
  total. `k` distinct rows imply a payload of `88 × k` bytes before paging and caching. The 21.34 GB
  expert span covers many layers; dividing it by 256 does not give one expert's size in one layer.
  Flash-Next rows are 100–120 B and its final shard is one 38.40 or 32.00 GB lookup table.
  Budget the two classes separately. For cold and warm tests, record distinct rows, expert routes,
  logical and physical bytes and the ratio of physical to useful bytes when the latter is nonzero.
- **Declared context and base size do not predict per-request state.** KV, recurrent/loop state and
  active-set bytes are measured per family on a bounded ladder, never inferred from pack size.

## 5. Matched benchmark rows (targets, not results)

"Same artifact" means the exact owned file with its hash unchanged. An engine's quant range or
architecture list is not proof that it loads the owned artifact; each row needs a load and parity check
before any timing. Today the baseline has full CPU generation only for a SmolLM2 safetensors
checkpoint, plus bounded GGUF index/operator slices; it cannot consume an owned GGUF end-to-end, so
RUSTILIO cannot yet occupy a row (`docs/review-2026/gaps.md` GAP-001/GAP-003).

| # | Owned workload | Design question | Same-artifact engines (from docs reached) | Match state |
| --- | --- | --- | --- | --- |
| B1 | Qwen4 35B-A3B daily (file-level Q4_K_M label, mixed tensors; 38.58 GB one file) | Hybrid recurrence + attention, 8/256 routing, 1M declared context at the RAM/GPU boundary | llama.cpp (GGUF), Ollama (wrapped GGUF runtime), mistral.rs (GGUF) | Peer-only GGUF row. Load/parity of this exact artifact is unverified for every peer. RUSTILIO blocked until an owned GGUF full-generation path exists. vLLM/SGLang/TensorRT-LLM document their own checkpoint formats (any GGUF support is not established here); MLX is Apple/HF; ExLlamaV3 is EXL3 — none is a verified same-artifact path. |
| B2 | Flash-Next class (mixed-type 3-shard set, 94.53 GB) | 10/512 active set and GPU+RAM split at 262k declared context | llama.cpp, Ollama, mistral.rs | Peer-only; no peer is verified to load this exact mixed-type pack, and the set is not one quant label. No consumer-class match with the datacenter engines. |
| B3 | Muse Glimmer 1.5 30B (IQ2_XS 8.71 GB; drafter 2.96 GB and projector 2.06 GB are candidate sidecars, pairing and fit unproven) | Long-context windowed KV and draft invariance; projector placement is conditional on a manifest proving the pairing and on measured fit, never assumed | llama.cpp, Ollama, mistral.rs (IQ2_XS support [unknown]) | Peer-only; this exact sidecar set is unverified for every peer, and pairing or co-residency is not assumed. Draft invariance and projector-offload parity are RUSTILIO-side measurements first; acceptance is not quality. |
| B4 | Inkling-2-Mini (GGUF 16.53 GB and native SQv2-20 19.37 GB) | Loop+SWA graph state and a native container | GGUF pack: llama.cpp, Ollama, mistral.rs. Native pack: no peer | Native row is RUSTILIO-only; the GGUF row is peer-only. The GGUF pack and the native pack are different artifacts, not identical twins, so the native container has no same-artifact peer and no equivalence is assumed. |
| B5 | DeepSeek-V4.1-Flash class (IQ1_S, 116.84 GB / 116,838,698,912 B) | >RAM SSD streaming, 6/384 routing, sub-2-bit dequant policy | llama.cpp (IQ1_S quant set), Ollama (architecture/quant support [unknown]), mistral.rs no (2–8 bit), ExLlamaV3 no (EXL3) | Tiering stress row; no peer is verified to load this exact set. This is an admission/read-ahead row, not a speed row. |
| B6 | Qwen3.6 27B (Q4_K_M, 18.50 GB) | Hybrid SSM+attention with dense FFN; state correctness | llama.cpp, Ollama, mistral.rs; ExLlamaV3 only after conversion (different bytes) | Peer GGUF row. Hybrid, not a dense isolator; not a required first device target. |

Row dependencies: B1 and B2 exercise active-versus-resident accounting; B3 isolates KV and sidecar
policy from footprint; B4 proves container/graph diversity; B5 is the reason the platform exists; B6
is the hybrid-state correctness row. None of these
rows is a release gate, and none may cite an unowned checkpoint.

## 6. Conflicts reconciled and access limitations

### 6.1 Conflicts

| Conflict | Competing statements | Resolution used here |
| --- | --- | --- |
| TensorRT-LLM backend | v1.3.0 notes say "PyTorch is the only backend" and remove the TensorRT backend; the `trtllm-serve` page (2025-08-01) still says it supports PyTorch and TensorRT backends | Release notes win for the backend claim; the stale page is used only for endpoint names and is marked stale. |
| TensorRT-LLM name vs mechanics | The project is named for TensorRT but no longer runs a TensorRT execution backend in v1.3.0 | Treat it as a PyTorch serving stack; do not infer a TensorRT engine path from the name. |
| llama.cpp versioning | Rolling builds and no semver; docs often say "latest" | Pin build b13708; never cite "latest" as a version. |
| Ollama's identity | Ollama wraps a llama.cpp-class runtime and MLX, yet is often compared as an independent engine | Classify it as a distribution/runtime layer; its behavior and version do not pin the wrapped engine build. |
| vLLM PagedAttention | The design page is dated 2026-11-09 but the kernels have moved to Triton/FlashAttention backends | Use the page as design rationale only; do not cite it as current-kernel evidence. |
| SGLang docs | `docs.sglang.ai` redirects to `docs.sglang.io`; the functional pages are undated | Cite the `.io` pages and mark them undated. |
| Strata capability table | `CAPABILITIES.md` at the pinned tag was generated with v0.2.36 and lists only two families | Use the v0.2.38 README/feed for the pin; treat the older table as visibly stale. |
| OpenAI compatibility | llama.cpp exposes a broad OpenAI-shaped server; Ollama documents an OpenAI-compatible subset with gaps | Do not assume API parity across engines; each engine's own compatibility page governs. |
| Peer architecture claims vs owned packs | mistral.rs lists Inkling 2 Mini and Muse Glimmer 30B; Ollama and MLX LM mention Muse in release notes | These are peer claims, not validation of the owned artifacts; a load/parity check is still required. |

### 6.2 Access and evidence limitations

1. **Rolling and unpinned docs.** Release tags and dates were confirmed via the public GitHub API by
   the lead on 2026-12-25 UTC. Functional docs — llama.cpp master, Ollama `main`/docs site, vLLM
   `/en/latest`, SGLang's undated Mintlify pages, TensorRT-LLM `main` — are live and may have drifted;
   one TensorRT-LLM page is stale relative to v1.3.0. MLX LM v0.32.2 is 2026-10-16 and the llama.cpp
   b13708 tag is a prerelease.
2. **No peer was executed.** No tokens/s figure is adopted. Maintainer benchmarks (including
   mistral.rs GB10/B200/H100 numbers and SGLang's aggregate paper claims) are excluded from ranking.
3. **Format split blocks same-artifact rows.** GGUF, HF/safetensors, MLX and EXL3 artifacts are not
   interchangeable without conversion, which changes the bytes. Cross-class rows are therefore marked
   "not matched," not "slower."
4. **Consumer feasibility is unknown, not absent.** TensorRT-LLM and mistral.rs publish datacenter
   numbers; no first-party single-consumer-GPU result for the target envelope was reached.
5. **Undocumented internals.** Ollama's scheduler/offload semantics and MLX's batching limits are
   documented only partially; `mlx_lm.server` is explicitly not production-grade.
6. **Baseline boundary.** RUSTILIO's GPU evidence is compile/assembly plus one fixture parity pass; its
   real-model generation is SmolLM2 CPU and bounded GGUF slices. It cannot yet occupy a matched row.
7. **Portfolio boundary.** All portfolio sizes are apparent metadata; no weight body was read or
   hashed, quant labels are filename plus header scalar, declared context is not usable context, and
   active-set bytes are inferred.
8. **Strata boundary.** Publisher speed tables are not reproduced; PERF-01 is open. The family/pack
   list is inventory, not support.

## 7. Sources and local references

Release pins and dates are in Sec.1, with the release-tag, server/quantization/build, and per-engine
functional documentation linked there; they are not repeated here.

Local project references (relative, read at `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5` or as review-set working documents):

- `docs/review-2026/local-models.md` — owned portfolio, completeness states, workload classes.
- `docs/review-2026/platform-charter.md` — product identity, prototype rule, architecture boundaries.
- `docs/review-2026/gaps.md` — gap register, P0–P6 map, GAP-001/002/003/006.
- `docs/parity/strata-v0.2.38.md` — pinned Strata acceptance inventory and PERF-01 protocol.
- `README.md`, `docs/architecture.md` — baseline scope, CPU/CUDA evidence, roadmap non-claims.
