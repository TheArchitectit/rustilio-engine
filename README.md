<p align="center">
  <img src="docs/assets/banner.svg" alt="RUSTILIO: a local LLM inference engine written in Rust, built to run models a different way" width="100%">
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-BSD--3--Clause-2b2d30" alt="License: BSD-3-Clause"></a>
  <img src="https://img.shields.io/badge/written%20in-Rust-b4531f" alt="Written in Rust">
  <a href="https://github.com/TheArchitectit/rustilio-engine/tags"><img src="https://img.shields.io/badge/status-alpha-6d6f73" alt="Status: alpha"></a>
  <a href="https://github.com/sponsors/TheArchitectit"><img src="https://img.shields.io/badge/sponsor-GitHub%20Sponsors-b4531f" alt="Sponsor on GitHub"></a>
</p>

<p align="center">
  <a href="#why-this-matters">Why</a> ·
  <a href="#what-we-have-achieved-so-far">Achieved</a> ·
  <a href="#what-is-next">Next</a> ·
  <a href="#about-me">About me</a> ·
  <a href="#where-it-is-today">Status</a> ·
  <a href="#model-goals">Models</a> ·
  <a href="#quickstart">Quickstart</a> ·
  <a href="#roadmap">Roadmap</a> ·
  <a href="#build-with-us-humans-and-agents">Build with us</a> ·
  <a href="#sponsor">Sponsor</a>
</p>

# RUSTILIO Engine

**Our own inference engine, built to run models larger than your graphics card on hardware you already have.**

*Rust Unified Serving and Tensor Inference Layer with Interchangeable Operators.*

A big model does not have to live entirely on the GPU. RUSTILIO's aim is to treat GPU memory, system RAM and SSD as one hierarchy, and to decide what belongs where. Inference runs on the GPU with open GGUF weights. RAM and SSD hold what is waiting its turn.

The project is young and moving fast: first commit on December 22, 2026, and by December 29 it had more than 900 commits on `main`, 56 alpha tags and **chat served through CUDA** on one small model.

## Why this matters

The best open models keep getting bigger. The graphics card in your PC does not. Take our target, Qwen4-35B-A3B: a single 38.58 GB file that does not fit in 16 GiB. Keeping attention on the GPU and streaming the experts helps, but the file also holds a 14.08 GB per-layer embedding table read in 88-byte rows, while memory moves in 4 KiB pages. The spine, the expert banks and the narrow row reads each need their own budget.

A planner that gets those budgets right is what we are building toward, so people can run open GGUF models on hardware they already own, with their prompts staying on their own machine. The point is not to outrun another engine or to copy one. It is to run things differently, and to start with the part that has to be right first: how the engine reads and keeps model data, and whether what comes out is correct.

- **Our own code and design.** A Rust engine with its own cache layer, pack verification, file I/O, text streaming, command line and local chat API.
- **Checked against references.** Model paths are compared with independent implementations, and a failed comparison stays on the record.
- **Built in the open with coding agents.** Writer and reviewer sessions are separate, work is specified before it is built, and gates that cannot run say so.

## What we have achieved so far

<p align="center">
  <img src="docs/assets/journey.svg" alt="Where RUSTILIO stands. Done: a Rust engine, chat served through CUDA on one small model, a first RAM cache tier. Now: making the GPU path match the independent GGUF oracle, which does not pass yet. Next: GPU, RAM and SSD placement and a measured Qwen4 release." width="100%">
</p>

From the first commit on December 22 to December 29, 2026:

- **A working engine in Rust.** Cache layer, model pack verification, file I/O, text streaming, a command line and a local chat API.
- **Chat on the GPU.** Qwen3.8 2B Q6_K answers through `/v1/chat/completions` with its weights on the card.
- **Big speed gains.** On one laptop test cell (not a qualification), a 32-token answer to a tiny prompt went from 45.8 s to 3.4 s, and a 2048-word prompt from 243 s to 116.3 s ([record](docs/qa/2026-12-29-packed-kernel-window.md)).
- **CUDA kernels checked on a small card.** Test fixtures match the CPU reference, including on a 4 GiB RTX 3050 Ti laptop GPU.
- **Reference checks that hold.** SmolLM2 135M matches an independent reference token by token, and selected Inkling-2-Mini cases match Strata.
- **A process that says no.** The claim ledger shows 43 of 49 roadmap slices and 42 of 50 partitions accepted (measured 2027-01-01). Work is reviewed by someone who did not write it, and [rejections stay on the record](#a-real-slice-review-catches-what-tests-missed).

**Not there yet:** the Qwen3.8 GPU path does not pass model-level correctness. The details are in [the status table](#where-it-is-today).

## What is next

| Order | Goal | What done looks like |
| --- | --- | --- |
| **1. Get it right** | Make Qwen3.8 on the GPU match the independent GGUF oracle | Every compared position inside the declared tolerance, then qualification |
| **2. Finish what is claimed** | Calibration parity, loopback budgets and control routes, batched prefill, a served MiniCPM5 graph | Each accepted by independent review |
| **3. Use the whole machine** | GPU, RAM and SSD placement in the serving path | A planner that budgets all three and refuses a load that will not fit |
| **4. Run the big one** | Qwen4-35B-A3B | A measured release on hardware people own |
| **5. Widen** | More models, then vision and multi-GPU | Each added on the same runtime and gates |

## About me

I'm TheArchitectit, an architect with more than 20 years in IT infrastructure: virtualization, cloud, storage, backup and disaster recovery, networking and DevOps. These days a lot of my time goes into AI: the tools agents use, the guardrails around them and the engines underneath.

Some of that is public:

- **llama.cpp:** a merged [CUDA fix](https://github.com/ggml-org/llama.cpp/pull/28389) for an argsort bug that could corrupt results and crash a GPU run.
- **Agent and gateway tools:** merged pull requests in [claw-code](https://github.com/ultraworkers/claw-code/pulls?q=is%3Apr+is%3Amerged+author%3ATheArchitectit) (8), [Plexus](https://github.com/mcowger/plexus/pulls?q=is%3Apr+is%3Amerged+author%3ATheArchitectit) (12), [SmallCode](https://github.com/Doorman11991/smallcode/pulls?q=is%3Apr+is%3Amerged+author%3ATheArchitectit) (2) and [OpenClaw](https://github.com/openclaw/openclaw/pull/76431) (1).
- **My own projects:** the [AIGGP Agentic Framework](https://github.com/TheArchitectit/AIGGP-Agentic-Framework), quality gates for AI-assisted development, and [pi-mega-compact](https://github.com/TheArchitectit/pi-mega-compact), context compression for coding agents.
- **Writing and talking:** the [vBrainstorm](https://vbrainstorm.com) blog and the ArchitectIT: AI Architect podcast. I'm a Nutanix Technology Champion and NCP-AI certified.

I'm an architect, not a career programmer. I look at the whole system first, and I build with coding agents that have to prove their work. RUSTILIO is where that comes together. I want bigger models to run on the hardware people already own, and I want to see how far AI-assisted development can go when nothing gets to grade its own homework.

## Where it is today

RUSTILIO is **alpha**. It is an engine under construction, not yet a general model runner, and it makes no product speed or fit claims: the timing rows below are one laptop test cell, not a qualification.

*As of January 1, 2027, `v0.1.0-alpha.86`.* The claim ledger shows 43 of 49 roadmap slices and 42 of 50 partitions accepted. The gate-debt window this release closes paid the recorded gate debt down to a measured AIGGP suite of 27 OK, 3 FAIL, 2 NOT_RUN (the red rows are named below and in the gate-debt records), landed the ordered topology history scrub with its three recorded successor-map reconciliations, and closed the gap surface at 32 implemented bindings under an independent audit seal. In review: a MiniCPM5 served row with its approved-cell device evidence (PT-0050), daily-use acceptance (PT-0019), the second-graph release envelope (PT-0020), independent expansion tracks (PT-0021) and the engine-parity class judgment (PT-0049). Device rows now run on the approved GPU hosts under the availability policy ([`GPU-HOSTS.md`](docs/GPU-HOSTS.md)); the earlier shared-workstation numbers feed no qualification.

| Capability | Where it stands |
| --- | --- |
| **CUDA chat serving** | Qwen3.8 2B Q6_K served through `/v1/chat/completions` on a single-GPU test cell, weights device-resident, Q6_K x Q8_K matrix-vector products on the card with a split-K schedule. Wall clock is now measured ([record](docs/qa/2026-12-29-packed-kernel-window.md)): a 32-token answer on a tiny prompt takes 3.4 s (was 45.8 s) and a 2048-word prompt 116.3 s (was 243 s). The context setting goes up to 32,768 tokens; the longest measured prompt is 2048 words. Quantization, output parity and qualification on the product cell are still ahead. |
| **Model-level correctness** | **Not passing yet.** In the last recorded comparison, the Qwen3.8 graph runtime failed all 36 compared positions against the independent CPU oracle. That is a test-phase control; the device run against the oracle is the validation, and it is NOT_RUN. The top token matched at every position, but logit differences (worst per case 0.59 to 0.77) were outside the declared tolerance ([record](openspec/changes/product-core/evidence/p12b/00-summary.md)). The suspected cause, activation quantization, is not yet measured. |
| **CUDA kernels** | Test fixtures match the CPU reference, including on a 4 GiB RTX 3050 Ti laptop GPU ([record](docs/qa/2026-12-27-ga107m-early-cell.md)). The Q6_K x Q8_K kernel runs in the serving path with a coalesced packed layout, and Q4_0 attention is decoded inside the dot. One deeper rewrite of attention lost more parallelism than it saved and was reverted on the measurement. |
| **Local chat APIs** | OpenAI-style and Anthropic-style loopback endpoints for pinned Qwen3.6 ranges, exercised with official SDKs on the CPU test path ([SDK gate](docs/qwen36-local-sdk.md), [Messages](docs/qwen36-local-anthropic.md)). The server also lists its bound model at `GET /v1/models`, records one outcome per request and handles one request at a time. An authenticated non-loopback mode exists in the library, but no command turns it on yet. |
| **Text generation** | One-shot and streamed generation from a file-backed model pack on the CPU test path. |
| **Model checks** | SmolLM2 135M matched token by token against an independent FP32 reference. Selected Inkling-2-Mini cases match [Strata v0.2.38](https://github.com/Niko1221/Strata/releases/tag/v0.2.38). One MiniCPM5-15B-A2.5B layer's routed-expert transform matches the independent oracle on the CPU reference backend, and its full 28-block graph now emits a pinned 8-token greedy stream there, ungated against an independent graph ([record](openspec/changes/minicpm5-packed-moe/evidence/pt0024-cpu-graph-measured-2027-01-01.md)); the same six cases have since run on one device cell, both weight paths inside their declared classes, on a display-active shared workstation that feeds no qualification ([record](openspec/changes/minicpm5-packed-moe/evidence/pt0050-device-kind.md)). |
| **GPU / RAM / SSD placement** | First tier exists: a bounded RAM read cache in front of the file-backed Qwen3.8 weights, with the placement plan printed before the backend is allocated, cumulative hit/miss/bytes-read counters after each request and a declared (not yet enforced) reject threshold. Tiering, row-gather, occupancy and spill code has accepted slices, but the serving path uses only the RAM cache; there is no SSD tier in it. |

2026-12-30: the batched-prefill parity contract (`product-accelerator-18`) ran on
the pinned Q6_K artifact. Reference and batched logits are exactly equal at
zero tolerance at every tile/tail matrix length on the device cell (measured),
and the 28 and 700 prompt-token parity rows and the guards row report `max_abs`
0.000e0 on the CPU oracle (those tests select the CPU oracle backend);
same-path prefill equality is asserted at zero
tolerance on the device cell, and the split-reduction determinism control is
exactly equal on both GPU cells (the research-control cell is a separate gate
that neither discharges nor cross-credits the other). Evidence:
[record](openspec/changes/product-accelerator/evidence/pt0026-batched-prefill.md).
No speed claim: the profiling baseline and the served before/after measurement
are still NOT_RUN.

2026-12-30 (correction to the `v0.1.0-alpha.57` release note): its closing
clause "the 28- and 700-token parity rows stay NOT_RUN" names the wrong rows.
The parity rows at those lengths are measured — the CPU-oracle rows above,
`max_abs` 0.000e0. The clause meant the device-cell rows at 28 and 700 prompt
tokens: NOT_RUN when the note was cut, recorded since from the W-6 patched tree
([record](openspec/changes/product-accelerator/evidence/pt0026-batched-prefill.md),
selector patch unlanded, the W-6 claim self-authorized). What remains NOT_RUN is what
the line above states: the profiling baseline and the served before/after
measurement. The note text is frozen at its tag — `scripts/check-release.py`
requires the HEAD note block to match the tagged one, and history is never
rewritten; this dated line is the correction, demanded by the independent
post-landing audit of the release commit (2026-12-30).

2027-01-01 (correction to the `v0.1.0-alpha.86` release note): its Verify line
reads "68 unproven requirements" for the proof-gate backlog. That number
matches nothing measured at the tagged commit: the gate reports 54 unproven
proof failures and the rebuilt ledger records 67 unproven requirements
(independent post-landing audit, `openspec_proof_gate.py --check` and `--build`
at `56950a30`). The number was carried from an earlier window measurement. The
same audit found the released proof ledger stale (five hash-drift rows over the
two prevention test files, the rebuild not having travelled with their last
edit); this commit lands the rebuilt ledger, and drift is zero again at this
head. The note text is frozen at its tag; this dated line is the correction.

2026-12-31: the served path now reports each request's own RAM/SSD cache
delta. A miss fills the declared window and the tail is counted as
`read_ahead_bytes`; a read wider than the window is served uncached instead of
widening the fill, so no request pulls a table in whole. The cumulative
`residency:` row keeps its keys and gains `read_ahead_bytes` last; the new
`residency-request:` row carries the request's hits, misses, SSD hits,
promotions, demotions, discards and artifact bytes. Unit evidence only: the
CPU-only suite measures the bounds, and no device, model or P5 claim is made.
Evidence:
[record](openspec/changes/product-efficiency/evidence/pt0048-cache-attribution.md).

2026-12-31: the managed user service (PT-0039) was installed on the laptop
test cell and exercised across KV cache types and context settings. `Q4_0`
was fastest for decode; sustained decode was about 26 tokens/s and prefill
35–45 tokens/s, with no warm difference between 2K and 32K context. A larger
prefill chunk was measured and reverted. Evidence:
[record](openspec/changes/product-release/evidence/pt0039-managed-service.md).
No product speed or fit claim, and no competitor engine was built or run.

2026-12-31: the engine is split into base, GGUF, CUDA and fixtures crates
with re-exports at the existing paths. The default workspace suite passes 360
tests and the all-features suite passes 609, the same all-features total as
before the split, with no test file changed. Evidence:
[record](openspec/changes/product-core/evidence/pt0040-crate-split.md). No
device qualification or product speed claim is made.

2026-12-31: the served Q6_K path gained VRAM-resolved kernel tuning and
explicit `decode_kernel`, `prefill_kernel` and `q6k_chunks` settings. On the
3.61 GiB laptop cell, `auto` selects the split decode path; removing the
output and partial-buffer zeroing memsets raised warm decode from 27.19 to
28.00 tokens/s (about 3.0%) in an interleaved control with 615 all-features tests passing. The fused
kernel reduced launches and allocations but was slower on this cell and stays
available only by explicit choice. Evidence:
[record](openspec/changes/product-accelerator/evidence/pt0043-laptop-performance.md).
No qualification or competitor claim is made.

2026-12-31: the CUDA listener gained a loopback-only web settings surface at
`/settings`. It lists every effective setting and its provenance, validates
with the settings-file rules and writes `chat.json` atomically; a save names
the restart required to apply it. The laptop check saved a `Q8_0` document,
restarted the service and observed the new effective values, then restored
the prior file. Evidence:
[record](openspec/changes/product-release/evidence/pt0044-settings-surface.md).
No remote-management or device qualification claim is made.

2026-12-31: the RAM cache gained a file-backed SSD tier. Evicted ranges are
demoted with a byte ceiling and promoted on re-read, preparation reads now
count in the same tier, and the served path reports per-tier counters. On the
laptop, an 8 MiB RAM budget with a 64 KiB window served 145 reads (736,272
bytes) from SSD after two prompts, and the tier-on and tier-off hidden rows
were exactly equal. Evidence:
[record](openspec/changes/product-efficiency/evidence/pt0045-tiered-residency.md).
No real-NVMe latency or device qualification claim is made.

2026-12-31: partition claims are now 24-hour leases with an audited lead
override instead of a 48-hour hold. The abandoned `claude-lead` claim on
PT-0016 was released under the override with its reason recorded; the override
does not authorize device, model or driver work. Evidence:
[record](openspec/changes/product-evidence/evidence/pt0041-claim-lease.md).

2026-12-31: claim eligibility no longer waits on other partitions.
`depends_on` stays as route metadata, while explicit `blocked_on` holds and
unknown-dependency validation remain. PT-0016 through PT-0021 are now offered
together instead of queuing behind one another. Evidence:
[record](openspec/changes/product-evidence/evidence/pt0042-dependency-free.md).
No device, model or driver work is authorized by a claim.

2026-12-31: the loader places weights per tensor instead of all-or-nothing. The
device set is declared before the backend exists, filled widest first to the
`RUSTILIO_DEVICE_WEIGHTS_BYTES` budget, and every tensor outside it streams
through the RAM/SSD source; the printed plan restates the admitted device bytes
and the set beside it. A streamed tensor runs the same kernel a retained copy
runs, so the tier never selects the arithmetic: on a synthetic packed layer the
streamed rows are bit-identical to the all-device rows for every tensor,
including the recurrent `ssm_alpha`/`ssm_beta` pair, and the streamed matrix is
attributed to the tier counters. A backend that keeps packed Q6_K but cannot
stream it under that kernel refuses the tensor by name instead of changing its
rows, and one that retains nothing places every tensor on the host tier.
Evidence:
[record](openspec/changes/product-efficiency/evidence/pt0046-placement.md).
No device-budget or device-memory measurement is claimed.

2026-12-31: the Qwen3.6 and MiniCPM5 adapters now read artifact bytes through
the same tiered cache as Qwen3.8: preparation and every session source are one
`CachedReader` over one `RangeCache`, and both loopback answer paths report the
RAM-tier delta as `file_bytes`, `cache_hits` and `cache_misses`. The new
synthetic-source suite proves a first pass misses and counts every byte, a
second pass is served from RAM, and an attached SSD tier serves promotions
(all-features suite 644 passing). Each request prints two cache rows: its own
delta as `residency-request: scope=request`, and the unchanged process
`residency: scope=cumulative` totals beside it, so a request figure is never
labeled cumulative. Both rows report the request id as unknown because a
backend does not see it. Evidence:
[record](openspec/changes/product-efficiency/evidence/pt0047-qwen36-cache.md).
The non-CUDA SSD configuration and the real-pack rows are NOT_RUN with named
owners; no device or qualification claim is made.

2026-12-31: the acceptance GPU battery now runs as a tracked procedure. On one
designated GPU of the dev host, bare metal and supervised, the three integer
fixtures match the CPU oracle through the CLI and through `check-cuda`, the two
device-gated packed Q6_K tests pass, and the residency rows keep their format in
the CUDA build. LQ-016, LQ-018 and every served device request stay NOT_RUN: no
pinned open GGUF artifact is staged and a model-workload run is a different
class. Evidence:
[record](openspec/changes/product-evidence/evidence/gpu-battery-2026-12-31.md).
No qualification, model-parity, performance or support claim is made.

2026-12-31: the battery re-ran at the merged procedure tip, after
`origin/main` landed the release-arrival gate. Every executed row repeats the
result above — the three integer fixtures and `check-cuda` still match the CPU
oracle, the two packed Q6_K device tests still pass, and `rows.request-id-join`
stays NOT_RUN because the join branch is not in that tip's ancestry. The device
cell, the single-device selection and the redaction are unchanged. Evidence: the
third column of the same
[record](openspec/changes/product-evidence/evidence/gpu-battery-2026-12-31.md).
This adds no new claim.

2026-12-31: the model-workload run class executed for the first time on both
GPU hosts. On the two-cell machine the fixture battery passes on one named cell
(`sm_61`) and the model rows stay `NOT_RUN` — that host's store holds no artifact
of the engine's model — while on the approved one-GPU machine (`sm_89`) the
fixture battery passes, the pinned Qwen3.8 2B Q6_K artifact matches its declared
identity (1,606,323,584 bytes, whole-file digest), the device prefill
repeatability row passes, and the device calibration parity row FAILS: the oracle
digest on that host is not the pinned one and the device differs from the
reference by 7.7e-1 at position 0 against a 1e-3 tolerance, with both argmaxes
equal. The served device request answered two real requests with the residency
pair joined to the admitted id. No service on either host was stopped,
throttled or reconfigured; free memory was 15,902 MiB before the class ran.
Evidence:
[record](openspec/changes/product-evidence/evidence/gpu-model-workload-2026-12-31.md).
No qualification, performance, fit or support claim is made, and the FAIL is not
softened.

2026-12-31: the battery ran a third time at the pin-bump merge tip
`5db8740`, after `origin/main` moved the AIGGP gate-tooling pin and cut
`v0.1.0-alpha.81`. Every row repeats for the fourth consecutive revision: the
fixtures and `check-cuda` match the CPU oracle, both packed Q6_K device tests
pass, and the NOT_RUN rows keep their blockers. The nvdriver bracket at that run
closed on one commit at both ends. Evidence: the fourth column of the same
[record](openspec/changes/product-evidence/evidence/gpu-battery-2026-12-31.md).

2026-12-31: the guardrail tooling pin moved to AIGGP `main` at `6616fd9045cf7603915d11befe3c22e72a1ee14b` (framework 1.11.2 plus the collaborative-slices and runner changes) and the gate battery was re-measured at main `cd8ac6948aebc2d19f3f584b4cf98a6cab258d7a`: `23 OK, 7 FAIL, 2 NOT_RUN`, the same seven red rows as before the bump — no row turned green and none turned red. The one content change is `spec-index`, which now also enforces change-package provenance and reports 61 packages with no pinned `Authored-at`/citation section ([record](docs/qa/2026-12-31-aiggp-pin-bump.md)).

2027-01-01: MiniCPM5-15B-A2.5B was bound and run from the pinned 9.1 GB
publisher pack on the CPU reference path. The independent reader reproduced the
recorded layer-1 selection, weights and output digest, and the engine's
real-range transform matched it at 8.23e-7 absolute on a largest value of 7.23e-1
in 1.5 s; the full 28-block graph then ran the pinned prompt
`[0, 13, 902, 4242]` twice with an identical 8-token greedy stream and finite
130,560-wide logits. The stream is ungated against an independent graph and the
device legs are NOT_RUN. Evidence:
[record](openspec/changes/minicpm5-packed-moe/evidence/pt0024-cpu-graph-measured-2027-01-01.md)
and the two records beside it. No speed, fit or quality claim.

2027-01-01: the CUDA backend now declares its own kind. `impl Backend for Cuda`
inherited the trait default `Host`, so every row that says where a projection ran
called device work host work while the MiniCPM5 device test printed the row from
a double that answered `Device` by construction. With the kind declared, the
first real device numbers for MiniCPM5 were measured on one visible card of a
display-active shared workstation, six cases across both weight paths: the
decoded path's worst routed output is 2.32e-6 against 1e-3 atol with identical
expert selection at every case, and the packed path's worst peak fraction is
2.30e-2 against the declared 3.4e-2 class. Both operator rows read
`projection=device`. The workstation is not the sanctioned cell: the row feeds no
P5 qualification and makes no speed, fit or memory claim. Evidence:
[record](openspec/changes/minicpm5-packed-moe/evidence/pt0050-device-kind.md).

The CPU path is for testing only: fixtures, prototypes and an independent reference. It is never a product mode or a fallback.

## Model goals

<p align="center">
  <a href="docs/MODEL-GOALS.md"><img src="docs/assets/model-ladder.svg" alt="Model ladder: Qwen3.8 2B is on the bench, serving chat through CUDA; parity has not passed. Qwen4-35B-A3B is the target and does not run yet. A second graph comes later, and none is selected." width="100%"></a>
</p>

**[Model goals and current status](docs/MODEL-GOALS.md):** why Qwen4 is the target, what stands between here and there, and the tiny MoE candidates on file.

## How a request flows

<p align="center">
  <img src="docs/assets/architecture.svg" alt="Request flow: chat template and tokenizer, runtime loop, model adapter and backend contract, CUDA on the GPU plus host CPU operators. Tiered GPU, RAM and SSD placement is planned." width="100%">
</p>

One request loop and one backend contract are shared by every model adapter. If you ask for CUDA and it fails, the request stops. It never quietly drops to CPU. The [architecture notes](docs/architecture.md) follow a request through the code.

## Quickstart

Linux x86-64. Start with a smoke test: three tiny fixtures, no GPU and no model download. Builds go through a wrapper that checks for the current stable Rust (via `rustup`) and a clean clone of the [nvdriver](https://github.com/nvdriver/nvdriver) source. It only reads that source; nothing is installed or loaded. Details are in [Before every rebuild](CONTRIBUTING.md#before-every-rebuild).

```sh
git clone https://github.com/TheArchitectit/rustilio-engine.git
git clone https://github.com/nvdriver/nvdriver.git nvdriver-src
export NVDRIVER_SOURCE="$PWD/nvdriver-src"
cd rustilio-engine

python3 -B scripts/rebuild.py -- cargo test --locked

python3 -B scripts/rebuild.py -- cargo run --locked -- run cpu bigram
python3 -B scripts/rebuild.py -- cargo run --locked -- run cpu residual
python3 -B scripts/rebuild.py -- cargo run --locked -- run cpu contextual
```

Expected output from the three runs (integers, not text):

```text
backend=cpu model=bigram tokens=[1, 2] stop=Eos
backend=cpu model=residual tokens=[2, 1] stop=Eos
backend=cpu model=contextual tokens=[1] stop=Eos
```

### On an NVIDIA GPU

With the CUDA toolkit installed:

```sh
python3 -B scripts/rebuild.py -- cargo run --locked --features cuda -- check-cuda
python3 -B scripts/rebuild.py -- cargo run --locked --features cuda -- run cuda bigram
python3 -B scripts/rebuild.py -- cargo run --locked --features cuda,gguf,local-chat-api -- \
  serve-qwen35 /path/to/Qwen3.8-2B-Q6_K.gguf /path/to/tokenizer.json 8080 128
```

`serve-qwen35` accepts one pinned model file and tokenizer, with a context of up to 32,768 tokens (the default if you leave it off; the example passes 128, and longer prompts run slower). Context, output ceiling and K/V type can also come from `~/.config/rustilio/chat.json` or `RUSTILIO_CHAT_*` variables, which take priority over the argument. You supply the files; no weights ship with this repository. The [Arch and CachyOS guide](docs/INSTALL-ARCH.md) lists their checksums and a sample request. The server binds `127.0.0.1` only and has no authentication, so do not proxy it.

More paths: [SmolLM2](docs/smollm2.md), [Qwen3.6 GGUF](docs/qwen36-gguf.md) and the [native `.strata` reference](docs/inkling2-native-index.md).

## Roadmap

| Phase | What it delivers | Stage |
| --- | --- | --- |
| **P1 · Verified model core** | Whole-model identity, checked adapters, immutable weights with per-request state | Slices accepted; the model-level comparison above still fails |
| **P2 · Local serving** | Templates, stops, reasoning and tools, overlapping sessions, cancellation, and authenticated access beyond loopback | P2.1 and P2.2 accepted; loopback chat works, one request at a time. Authenticated access beyond loopback is not wired into the command line |
| **P3 · Measurement and admission** | Quality and speed benchmarks, explicit GPU/RAM/SSD budgets, rejecting over-budget loads before allocating | Slices accepted; measurements so far come from one laptop cell |
| **P4 · Packed and tiered execution** | Quantized operators, then GPU/RAM/SSD residency and read-ahead | Slices accepted; packed operators serve a real pack on one device with a RAM read cache. SSD residency is not in the serving path |
| **P5 · Qualified GPU inference** | Output parity and measured qualification on a real model | Qualification cell approved; calibration parity claimed; parity and qualification ahead |
| **P6 · Daily use** | A measured Qwen4 release, then more models, vision and multi-GPU | Release ahead; early pieces accepted (MiniCPM5 routed experts on CPU, model listing) |

Live claim state is on the generated boards in the claim ledger, the ref `refs/claims/ledger` (fetch it explicitly; a clone does not). The full dependency-ordered plan is in the [local inference sprint plan](openspec/changes/local-inference-2026/sprint-plan.md). Possible later models are listed as [candidates](docs/MODEL-CANDIDATES.md), with no support claim.

## Build with us: humans and agents

RUSTILIO is built so that a person or a coding agent can pick up one bounded piece of work, prove it, and have someone else check it. The roadmap is divided into **slices**, and larger slices into smaller **partitions**. The partition is the piece you pick up.

<p align="center">
  <img src="docs/assets/slice-loop.svg" alt="How a slice reaches main: specify, claim, build and gate, independent review, land, audit. A review can reject work with reasons, and it goes back to be fixed and resubmitted." width="100%">
</p>

### The pieces

| Piece | What it is |
| --- | --- |
| **Spec** | An [OpenSpec](https://github.com/Fission-AI/OpenSpec) package under [`openspec/changes/`](openspec/changes/): proposal, design, tasks and requirements, each requirement written as SHALL with WHEN / THEN scenarios. |
| **Slice** (`SL-`) | One step of the roadmap with its dependencies and acceptance rows ([scope](openspec/slices/slice-scope.md)). There are 25. |
| **Partition** (`PT-`) | The only claimable unit: a bounded piece of a slice with its own requirements and task IDs (`TK-`). There are 26. A slice is never claimed; its state is derived from its partitions. |
| **Claim ledger** | The git ref `refs/claims/ledger`: an append-only event log of every partition claim, submission, rejection and acceptance. It is a ref, not a branch. `BOARD.md` and `PARTITIONS.md` are generated on it. |
| **Gates** | Automated checks that report `PASS`, `FAIL` or `NOT_RUN`. There is no skip, and no retrying until green. |

### The rules that keep it honest

- **Claim before you edit.** If the claim is refused, stop.
- **Writers do not approve their own work.** A separate reviewer session accepts or rejects it at an exact commit.
- **Rejections stay on the record**, with their reasons.
- **Task boxes are ticked after landing**, by an auditor, against evidence.
- **Accepted means that partition, at that commit.** A slice reads accepted when its recorded baseline says so, when its earlier slice-level events ended in acceptance, or when every one of its partitions is accepted. Acceptance does not mean every repository gate is green.

Session names in the claim ledger are audit labels, not verified identities.

### The life of a partition

| State | Meaning |
| --- | --- |
| `proposed` | Open. It can be claimed once its slice is open, its package is active and its dependencies are accepted. |
| `claimed` | One session holds it and works on a dated `work/` branch. |
| `in_review` | The work is submitted at one exact commit for independent review. |
| `blocked` | The claim is stopped with a recorded reason that names the blocker. |
| `accepted` | A reviewer who did not write the work accepted that exact commit. |

Only one session holds a partition at a time. A rejection sends it back to `claimed` and stays on the record with its reason. A slice is never claimed: when every one of its partitions is accepted, the slice reads accepted.

### Where claims are recorded

<details>
<summary>How the claim ledger works</summary>

Claim state lives on one git ref, `refs/claims/ledger`. A ref is a name that points at a commit. This one is not a branch: `git branch` never lists it, it cannot be checked out by accident, and nothing is merged into it. The repository's code history and its claim history are separate.

- **What it holds:** one event file per partition and two generated boards, `BOARD.md` for slices and `PARTITIONS.md` for partitions. No code.
- **How it grows:** every write appends one commit to the latest tip and is pushed without force. If two writers race, one wins and the other re-reads the ledger and retries.
- **How it is checked:** each write is confirmed by reading the remote ref back, and a replay gate refuses a rewritten history or a hand-edited ref.
- **What GitHub does not enforce:** the old ledger branch had a hosting-service rule against force-push and deletion. Branch rules do not cover this ref, so that protection now comes from the tools and the replay gate. Never force-push or delete the ref.

A clone does not fetch this ref, so read it by name:

```sh
git fetch origin +refs/claims/ledger:refs/claims/ledger
python3 -B scripts/collaboration.py --human status    # holders, sessions, blockers
python3 -B scripts/collaboration.py next              # partitions you may claim
git show refs/claims/ledger:PARTITIONS.md             # the partition board
```

Claim state used to be kept on a branch named `slice-ledger`, and a whole slice could be claimed. That branch was retired at `v0.1.0-alpha.37`: its history was moved unchanged to the claim ref and the branch was deleted. The earlier slice-level events are still read when a slice's state is derived. Its root and tip commits and a full index of its events are kept in [the claim-ledger record](docs/collaboration/claim-ledger-record.md).

</details>

### If you are an agent

Paste this to your agent from a fresh, full clone:

```text
Read CLAUDE.md, docs/HANDOFF.md and openspec/COLLABORATION.md.
Run: python3 -B scripts/collaboration.py status
Run: python3 -B scripts/collaboration.py next
If a partition is offered, claim it before editing, and work only its scope.
If nothing is offered, report what is blocking and stop. Do not invent work.
```

The working loop, once `next` offers a partition:

```sh
collab() { python3 -B scripts/collaboration.py "$@"; }
collab checkout PT-nnnn --agent <session-label>                     # claim it and open a dated work/ branch
# build, test, commit with a "Slice: SL-nnnn" line naming the partition's slice
collab check-in PT-nnnn --agent <session-label> --evidence <path>   # push and submit for review
collab heartbeat PT-nnnn --agent <session-label>                     # daily while the claim is held
```

Submitting does not merge. A reviewer checks the exact commit and can reject it. The claim generates the branch name itself (`work/<UTC date>-pt-nnnn-<claim handle>`), so no name is chosen by hand. A slice id is refused: only a partition can be claimed.
Reviewed work lands with [`scripts/finish-work.sh`](scripts/finish-work.sh), never by force-push, and then the reviewer records the acceptance. A branch that will not land is closed with [`scripts/retire-work.sh`](scripts/retire-work.sh) after its claim is released, and [`scripts/check-work-branches.py`](scripts/check-work-branches.py) is the gate that reports any `work/` branch left open. The [agent handoff](docs/HANDOFF.md) has the full sequence, including delegating tasks to subagents.

`next` can come back empty when the remaining work is waiting on a dependency, a blocked parent slice or an owner decision. The boards show which.

### If you are a human

The same rules apply to you, and you can run the same commands. What stays with people:

- **Direction:** roadmap decisions (the `D-` items in the sprint plan) are the owner's call.
- **Hardware and infrastructure:** device and driver windows, CI image builds, runner enrollment and GitHub Release objects need separate authorization.
- **Judgment:** reading a review, challenging a claim, and testing on hardware the project has not tried.

Claiming writes to the claim ref, so it needs push access. The ref is append-only: it is never force-pushed, rewritten or deleted, and its boards are never edited by hand. Without it, start with an [issue](https://github.com/TheArchitectit/rustilio-engine/issues): name the partition you want, or post a check result.

### A real slice: review catches what tests missed

[SL-0005](openspec/slices/slice-scope.md) (P1.1) built the checked artifact lifecycle: how a model file is identified and admitted before anything runs. All times are UTC, December 28, 2026, from its archived slice-level events in [the claim-ledger record](docs/collaboration/claim-ledger-record.md#event-index).

| Time | What happened |
| --- | --- |
| 00:09 | Writer session claims the slice. |
| 00:29 | Writer submits code and evidence. |
| 00:39 | Auditor session **rejects** it: five medium and five low findings. The most serious: a load could return an error and still leave the artifact registered. |
| 00:56 | Writer fixes the medium findings and resubmits. |
| 01:01 | Auditor accepts. |

The [audit record](docs/review-2026/audit/p11-2026-12-28.md) shows the commands rerun, each finding with file and line, and what was still failing elsewhere in the repository.

### Good first contributions

- Run `python3 -B scripts/rebuild.py -- bash scripts/check-local.sh` and report your toolchain and the exact output, pass or fail.
- Take one bounded evidence check from `scripts/` and record the result.
- Find a sentence in the docs that claims more than its evidence and fix it.

Start with the [contributing guide](CONTRIBUTING.md), the [collaboration guide](openspec/COLLABORATION.md) and the [documentation index](docs/README.md). Python 3.11 or later is needed for the release checks, and the gate suite expects the [AIGGP Agentic Framework](https://github.com/TheArchitectit/AIGGP-Agentic-Framework) checked out at `.devgate/` (see the handoff for the version).

### Under the hood

Changes are written as [OpenSpec](https://github.com/Fission-AI/OpenSpec) packages before they are built. The [Agent Guardrails Template](https://github.com/TheArchitectit/agent-guardrails-template) supplies the working rules for agent-written code, and the [AIGGP Agentic Framework](https://github.com/TheArchitectit/AIGGP-Agentic-Framework) supplies the gates. Enforcement is not complete yet: CI is wired but does not currently pass (at commit `2616070` the topology scan failed, and the gate suite reported 24 OK, 7 FAIL, 1 NOT_RUN), so results are checked locally. A [topology hygiene gate](docs/TOPOLOGY-HYGIENE.md) keeps infrastructure names out of commits.

The old `scripts/nvdriver/` harnesses are inert stubs. Never run the alpha.18 copies, which probe the host and GPU even in a dry run ([why](docs/ALPHA.md#historical-harness-safety)).

## Sponsor

RUSTILIO is independent and open source. The road ahead is the hard and interesting part: GPU parity on a real model, then tiered memory that lets bigger models run on smaller cards. If you want to see that happen, sponsorship supports the continued work.

- [GitHub Sponsors](https://github.com/sponsors/TheArchitectit)
- [Buy Me a Coffee](https://www.buymeacoffee.com/TheArchitectit)

A star or a test report helps too.

## Credits

- [Strata](https://github.com/Niko1221/Strata), by Niko1221 and the Strata contributors ([MIT](https://github.com/Niko1221/Strata/blob/v0.2.38/LICENSE)). RUSTILIO reimplements selected Strata behavior and tests it against tagged v0.2.38. No Strata files, weights, fixtures or kernels are included.
- [Basalt](https://github.com/jesdga95/basalt), a secondary reference for execution and drafting.
- [llama.cpp](https://github.com/ggml-org/llama.cpp) and [Ollama](https://github.com/ollama/ollama) inform the device and offload work. The IQ1 codebook comes from ggml ([MIT](docs/licenses/ggml-MIT.txt)).

RUSTILIO is not affiliated with or endorsed by these projects. More in [scope and lineage](docs/architecture.md#scope-and-lineage).

## What the reference check covers

The reference is built from tagged Strata v0.2.38 (commit `91eb3c22`) scalar CPU code. The claim is a test-phase control only: the native CPU path picks the same output tokens on the pinned SQ10 Inkling-2-Mini cases it has exercised. It is not a device result; every Inkling-2 reference row stays NOT_RUN. (The MiniCPM5 and Qwen3.8 device lanes have measured rows on the approved GPU hosts; those are separate records and make no reference claim.)

It does not cover the full 10.47 GB pack, long context, sampling, other models or any device. Some intermediate values fall outside the reference criterion and are [recorded as measured](docs/inkling2-global-prelude.md). Full Strata feature parity is [open](docs/parity/strata-v0.2.38.md). The quickstart does not rerun these comparisons; they are opt-in and need reference data you fetch yourself ([details](docs/inkling2-native-index.md)).

## Latest alpha: v0.1.0-alpha.86

Changed: Gate debt and history integrity. The ordered topology history scrub lands with its three recorded reconciliations, each through the committed successor map: the slice ledger rows, the failure-registry fix_commit rows and the prevention gate's history base (a displaced row or base resolves to its recorded successor, and anything unmapped still fails unchanged). The five failure-registry rows the scrub orphaned are re-based to their recorded successors - the framework gate's own remedy - so every fix_commit is carried by a ref again and a fresh clone resolves each one. The gap surface closes at 32 implemented bindings under an independent audit seal (the audit refused the first seal on one substantively false binding before its correction was accepted, and two bindings moved from document clauses to enforcing tests after the seal found that a contract edit degraded a reviewed baseline). The proof ledger reaches 227 of 294 requirements proven with hash-drift zero. The GPU-host availability policy records how device rows run and how host names stay out of the tree. Two new enforcing suites pin the gate-value rule (a behavior label is never a gate result) and the device-result acceptance rule (an accepted device result names host class, authorization reference, cell and run-start identity) as code.

Verify: the release check passes at the tagged commit with count=0, limit=5, remaining=5, latest=v0.1.0-alpha.86. The AIGGP gate suite at this window reports 27 OK, 3 FAIL, 2 NOT_RUN as measured: semantic-scan is red outside the fleet image only (no typescript compiler API to load there; the CI run at this tip runs it green), proof-gate (68 unproven requirements) and completion-audit (147 findings: 83 missing named tests, 64 prose-only implementations) are the named product backlog with owners in the gate-debt records, and both NOT_RUN rows carry their reasons (the private topology denylist is not configured outside CI, and spec-state finds no published specs at HEAD); in the fleet image the semantic-scan and topology-hygiene rows run green, so the CI run at the tagged commit reports the two backlog rows as its only reds. The CI gate run at the tagged commit executes the check-path battery and the Qwen3.8 and MiniCPM5 device lanes keep their measured rows on the approved GPU hosts. The pre-tag window reached the cadence limit, which the standing release policy closes by tagging this record.

## Release history

Only the latest release record stays in this README. Older records live in the `README.md` at each immutable alpha tag; browse them on the [tags list](https://github.com/TheArchitectit/rustilio-engine/tags).

## License

[BSD 3-Clause](LICENSE). Copyright (c) 2026, TheArchitectit.
