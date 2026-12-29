# Local Qwen3.6 answer-only chat API

For the later live SSE subset, see [Qwen3.6 live local text stream](qwen36-local-stream.md). This page records the original JSON proof.

This page describes the original non-streaming mode of `POST /v1/chat/completions`. It uses the same prepared Qwen3.6 CPU decoder and shared generation loop as the [text chat library](qwen36-chat.md), with the pinned template's thinking-disabled suffix. It is not a drop-in implementation of all OpenAI client features or the pinned Strata service. The [tagged request dispatch](https://raw.githubusercontent.com/Niko1221/Strata/91eb3c22e7e3986030e2304a5d6c77d7672c3494/terminal/serve/server.py) and [non-streaming response collector](https://raw.githubusercontent.com/Niko1221/Strata/91eb3c22e7e3986030e2304a5d6c77d7672c3494/terminal/serve/server_parts/openai_api.py) ground the route and response envelope. No upstream service was run for this proof.

## Run against a complete local model

```sh
cargo run --release --locked --features local-chat-api -- serve-qwen36 /path/to/model.gguf /path/to/tokenizer.json 8080 128
```

The server binds only `127.0.0.1`, uses a single serial inference handler, and accepts local non-browser clients with the matching loopback Host and no Origin. It has no authentication, remote mode or deployment configuration. Use it on a trusted local machine; do not proxy it to an external network. Port `0` asks the OS for a free port and requires reading the announced address. The CPU context policy is 1 to 1024 positions; the default is 128. The CLI validates the exact complete pinned 22,853,663,008-byte GGUF SHA-256 and tokenizer before binding. This takes time; supplying the selected proof ranges as a CLI file cannot pass its whole-file digest. **Unexercised:** the whole-file startup command above has not been run end to end against a complete model file, so it is a documented surface, not acceptance evidence; every recorded check uses the range-backed harness. The only test that drives `serve-qwen36` is the startup-refusal check in `tests/local_chat_api.rs` (a short or invalid packed file must fail before readiness); successful whole-file startup against a complete digest-verified model file remains an open GAP, not acceptance evidence. This matches the [local-chat-api spec](../openspec/changes/qwen36-local-chat-api/specs/local-chat-api/spec.md) requirement "Acceptance is the range-backed harness".

```sh
curl --noproxy '*' http://127.0.0.1:8080/v1/chat/completions \
  -H 'Content-Type: application/json' \
  -d '{"model":"qwen3.6-35b-a3b","messages":[{"role":"user","content":"Hi"}],"max_completion_tokens":1,"stream":false}'
```

Use `qwen3.6-35b-a3b`, plain string messages, and an integer budget from 1 to 96 in `max_completion_tokens` or `max_tokens`. Send one spelling, or both with the same value: a pair whose values disagree is rejected with a `400 invalid_token_budget` error before inference, so neither spelling silently overrides the other (`src/local_chat_api.rs:27` for the ceiling, `:555-558` for the range check and `:569-576` for the pair check). Unlike Strata's larger service, this slice intentionally requires a positive bound rather than using the entire remaining context by default. `n` can be absent or 1, `temperature` absent or 0, and for JSON mode, `stream` absent or false. The only supported template option is `enable_thinking:false`; the adapter already uses it when the option is omitted. The message rules remain those of the [typed template](qwen36-chat.md), without a public history reasoning field. Unknown or unsupported fields are rejected, including tools, multimodal content, sampling, response schema, stop strings and stream options on non-streaming requests. The endpoint accepts bounded Content-Length requests up to 64 KiB, not chunked request bodies.

A success JSON has `id`, `object: "chat.completion"`, `created`, `model`, one assistant choice, and basic usage counts. `finish_reason` is `stop` for EOS and `length` for a token or context limit. `X-Rustilio-Stop-Reason` distinguishes `eos`, `token_limit` and `context_limit`. Usage counts encoded prompt IDs and emitted completion token IDs; non-emitted EOS is not counted. There are no reasoning or caching counters. Invalid or unsupported requests get a non-success JSON `error` envelope; an unknown model is 404, a prompt leaving no room is 400, an unhandled model output control marker is 502, and other inference failure is 503. Raw port, header and validation policy do not constitute production security or load certification. Unmarked model text is not semantically classified as final answer text by this adapter.

## Reproduce the checked response

Use the same exact packed range sources as [chat continuation](qwen36-chat-continuation.md), plus a checked answer-only overlay, then run `bash scripts/check-qwen36-local-api.sh /path/to/evidence-dir`. Python renders the exact no-thinking Jinja and runs the full CPU reference on the resulting 13 IDs. The HTTP proof uses a real ephemeral loopback server and client with the real prepared Qwen CPU path, backed by the guarded selected provider bytes rather than a fully installed file. It checks assistant text `Hello`, `finish_reason: "length"`, and usage `13 + 1 = 14` for the one-token allowance. The runtime stop fixtures separately exercise EOS and context; this real HTTP response does not reach real Qwen EOS. It is a single model token, not a fully evaluated assistant response.

This original JSON proof does not cover network deployment, browser/desktop UI, streaming, cancellation of an in-flight decode, MCP, tools, auth, full model installation, the whole-file `serve-qwen36` CLI startup, an independently executed upstream service, or GPU and performance acceptance.
