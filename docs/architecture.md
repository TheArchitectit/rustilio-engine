# Architecture: the path a request takes

RUSTILIO keeps one request loop, one backend contract, and a model adapter per
checkpoint. This page follows a request from the command line to a token and
stops exactly where the code stops today. It describes the alpha merge
`461c9ca`; the lineage and scope sit at the end.

Product inference is GPU-only on open GGUF weights, with RAM and SSD as staging
tiers inside a run. The CPU backends and adapters described here belong to the
test phase — fixtures, prototypes and the independent oracle — and are not a
product backend, serving mode or fallback.

## The loop in one pass

[`src/main.rs`](../src/main.rs) parses a command. For the CPU fixtures it builds
a [`Pipeline`](../src/pipeline.rs) of `Linear`, `Relu` and `AddInput` layers and
binds it to a backend. [`Runtime::generate_prepared`](../src/lib.rs) then runs
the shared loop: `prefill` scores the first token, and `decode` scores each
subsequent token from the last one emitted. A stop check can end the request
without another call.

## 1. Validate the request

`generate_with` in [`src/lib.rs`](../src/lib.rs) owns the checks that must not
differ between models: a model must declare a vocabulary, EOS and context; the
prompt must be nonempty and fit the vocabulary and context; extra stop IDs must
be in range; `max_new == 0` and a full prompt return `TokenLimit` and
`ContextLimit` without starting a session. A failed check is an error, never a
truncated run.

## 2. Open a request session

A model exposes one of two traits. `Model` scores a full prefix and derives a
`FullPrefix` session; it exists for small reference models. `PreparedModel`
keeps weights bound to a backend across requests and opens a fresh
`ModelSession` per request. The runtime calls `prefill` once, then `decode`
with each accepted token. EOS is never passed back to `decode`.

Fixture sessions in [`src/fixtures.rs`](../src/fixtures.rs) hold only request
state: a last-token index and, for the contextual model, the parity of earlier
`1` tokens. Nothing from one request survives into the next.

## 3. Score with a backend

[`Backend`](../src/lib.rs) is deliberately small: `matvec`, plus a way to bind
a checked `Pipeline`. Preparation uploads or copies weights once; each request
gets a workspace that owns its mutable buffers.

- `Cpu` supplies the test-phase FP32 reference for the fixture kernels and the independent model oracles; it is never a product fallback.
- `Cuda` in [`src/cuda.rs`](../src/cuda.rs) uploads weights at preparation,
  allocates one output per linear layer at `start`, keeps intermediate
  activations on one stream, and synchronizes before returning host logits.
  Three kernels (`matvec_f32`, `relu_f32`, `add_input_f32`) live in
  [`cuda/matvec.cu`](../cuda/matvec.cu). A CUDA error stops the request; there
  is no CPU fallback.

The kernel-driver probe in [`src/driver.rs`](../src/driver.rs) reports whether
the module under `libcuda.so` is proprietary or nvdriver. It answers a question
about the host; it never selects a backend and never changes the fail-closed
rule.

## 4. Return a token

`greedy_id` checks the whole vocabulary, rejects non-finite logits, and keeps
the lowest ID on a tie. `Generation` holds generated tokens only and a `Stop`
reason. The CLI prints that as `backend=… model=… tokens=[…] stop=…`.

## Model adapters on the same loop

Each adapter owns its tensor layout and tokenizer; none of them clones the
loop.

- **Fixtures** (three integer models) exercise the pipeline, skip-add and
  prefix sensitivity with no tokenizer or attention.
- **SmolLM2** in [`src/smollm2.rs`](../src/smollm2.rs) loads a pinned CPU FP32
  checkpoint through Candle and implements `PreparedModel` directly.
- **Qwen3.6** in [`src/qwen36_generate.rs`](../src/qwen36_generate.rs) reads
  bounded ranges of an indexed GGUF, drives a prepared base decoder per
  request, and reuses the same `Runtime` for raw text and templated chat.
- **Native Inkling** in
  [`src/strata_native_index/text_runtime.rs`](../src/strata_native_index/text_runtime.rs)
  wraps a bounded `.strata` reader in a `ModelSession` and calls the same
  `generate_with`.
- **Local chat** in [`src/local_chat_api.rs`](../src/local_chat_api.rs) sits
  above the Qwen3.6 adapter and binds to IPv4 loopback only.

## What is tested, and what is planned

| Path | State today |
| --- | --- |
| CPU fixtures | Test phase. Deterministic tokens and stops, asserted in `tests/cli.rs`. |
| SmolLM2 135M, CPU | Test-phase bounded bring-up. Raw text matches an independent FP32 oracle. |
| Qwen3.6, CPU, file-backed | Test-phase bounded work. Index, MoE slice, operators, a short greedy continuation, a chat template, loopback JSON/SSE and SDK fixtures on pinned ranges. |
| Inkling native, CPU | Test-phase bounded scalar path. A pinned short prompt decodes `pip install`; metadata and sampled rows are checked against tagged C++. |
| CUDA fixtures | Out-of-envelope history: a fixture-kernel device run recorded 2026-12-24 on a stock NVIDIA driver, from a bare-metal host outside the device envelope; supports no acceptance claim. Fixture kernels only, at `atol=rtol=1e-5`. |
| Vulkan, tiering, read-ahead, offload, multi-device | Planned. No shipped code, no device evidence. |

The Qwen3.6 and SmolLM2 limits do not transfer to the native pack, and the
fixture result does not become a model result. See
[`ALPHA.md`](ALPHA.md) for the current evidence ledger and non-claims.

## Scope and lineage

The goal is efficient GPU inference on open GGUF weights for lower-end consumer
hardware: keep hot data in fast GPU memory, tier the rest across RAM and SSD,
read ahead before a tensor is needed, and move weights or compute when one
device cannot hold the run. Multi-device splitting is a later step. That is the
design goal, not shipped behavior. The CPU path exists for the test phase —
fixtures, prototypes and the independent oracle — and is not a serving target.

The engine owns execution and placement within a run. Request routing, model
cascades and agent orchestration belong to separate projects. Those projects can
call the engine, but their policy does not live here.

Behavior is derived from observing and testing [Strata v0.2.38](parity/strata-v0.2.38.md),
the product parity target. [Basalt v0.11.0](https://github.com/jesdga95/basalt/releases/tag/v0.11.0)
is a secondary reference for execution and drafting. The
[llama.cpp Vulkan backend](https://github.com/ggml-org/llama.cpp/blob/master/docs/build.md#vulkan)
and [Ollama's GPU support](https://docs.ollama.com/gpu) inform device and
offload work. None of these is a dependency, and none implies their hardware or
features carry over.

No Strata files, weights, fixtures or kernels are included. Keep upstream
subject evidence separate from this implementation, respect each checkpoint's
license and dependency terms, and do not select or publish a project license
here.
