# Qwen3.6 live local text stream

This is the first **live** answer-only SSE slice of the loopback-only [local API](qwen36-local-api.md). It uses the same prepared Qwen3.6 file-backed CPU model, chat template, request-scoped EOS IDs, and greedy generation loop as the non-streaming path. It is not a deployment or a product-parity claim.

## Client contract

Send the same bounded JSON request to `POST /v1/chat/completions` with HTTP/1.1 and `"stream": true`. Optionally set `"stream_options": {"include_usage": true}`. The server returns `text/event-stream` on an admitted stream, with flushed HTTP chunks and `data: ...` events:

1. The `assistant` role with empty content immediately before first answer text. Even an empty successful answer opens with the role.
2. Text deltas with stable `id`, `created`, `model`, `object: chat.completion.chunk` and `finish_reason: null`.
3. A success finish with an empty delta: `stop` for either accepted EOS, `length` for either token or context exhaustion. The internal return value preserves the exact reason. As with the pinned Strata SSE layout, the exact RUSTILIO stop header from the JSON path is not present on the stream.
4. Usage on the finish chunk by default, or in a following empty-choice event when requested. `[DONE]` and the HTTP chunk terminator end the response.

Malformed requests, unsupported fields, invalid prompts, lack of available context and failures before the first SSE frame are non-success HTTP JSON. After streaming starts, failed inference gets a structured error frame then `[DONE]`, never a successful finish frame. A socket write error abandons the stream and stops the generation at the first observed write failure, without synthesizing a finish. This does not interrupt a CPU inference already running or guarantee that a peer received data accepted by the kernel. Only the started stream uses raw HTTP chunk framing: the pinned HTTP parser still owns request admission, and the stream accepts HTTP/1.1 only. The standard buffering response adapter is not used for SSE.

This is not a text splitter over a completed generation: the generation observer calls and flushes the text writer before issuing the next decode. The pinned ByteLevel text decoder re-decodes at most the accepted request token cap. It withholds a trailing undecided UTF-8 scalar and partial reserved-marker prefixes, and it will not emit a full marker or a terminal marker fragment as answer text. That check is not semantic detection of unmarked reasoning.

## Evidence

- Pinned reference: [Strata v0.2.38 `openai_chunks` and HTTP SSE sender](https://raw.githubusercontent.com/Niko1221/Strata/91eb3c22e7e3986030e2304a5d6c77d7672c3494/terminal/serve/server.py), including its role chunk, finish, optional usage footer and error-object + `[DONE]` pattern. We did not run the upstream service. This subset does not send optional timing, cache/reasoning usage details, progress, keep-alive comments, tool or reason deltas, or logprobs.
- Real CPU TCP test with the pinned Q4_K_M Qwen3.6, no-thinking `Hi`, 13 prompt IDs, `max_completion_tokens: 2`. The client receives `Hello` while the active Qwen observer is still holding the next decode. Only after the client releases that gate does the continuation deliver `!`. The terminal JSON has `finish_reason: length`, a separate 13 + 2 = 15 usage event, and then `[DONE]` and the HTTP terminator. This is `TokenLimit`, not observed EOS.
- Independent NumPy vocabulary comparisons at both positions: 248,320 scores each (496,640 total), maximum absolute differences `8.82148743e-5` and `3.81469727e-5`. The exact leading IDs are `[9419,12675,18103,760,109266]` and `[0,11,6115,13,248046]`. The real greedy output IDs are `[9419,0]`, decoded to `Hello!`. The independent second result reproduced bit-for-bit in a fresh strict evaluation (`d90417c26d3da114402a7f172c0f0068a4500c462c6851e9acdf0d963b68c348`). Its overlay adds 157 verified spans, 100,190,336 bytes, to the four prior stores. No model or evidence bytes are in the source bundle.
- Controlled loopback clients cover EOS (including empty answer), both limits, split/default usage, failure before prefill and after partial output, and an actual Linux TCP reset after the first frame. On reset one decode was already in flight before the failed write, no further decode ran, no success was reported, and the next request succeeded. A deterministic text guard test covers split marker and undecided UTF-8 handling.

Run `bash scripts/check-local.sh` for normal checks and `PYTHON=/path/to/oracle/bin/python bash scripts/check-qwen36-local-stream.sh /path/to/evidence` for exact range, real TCP and full-vocabulary gates. Start from the [existing answer-only evidence](qwen36-local-api.md). The streaming gate extends it using pinned public ranges and validates the overlay against `scripts/qwen36-answer-stream-ranges.tsv`. Keep all stores on the same device and avoid duplicate sparse carriers.

See [standard clients](qwen36-local-sdk.md) for the later official SDK gate. The whole pack's CLI startup on the exact original artifact, real Qwen EOS, executed Strata service compatibility and broader SDK support, connection overload behavior, remote authentication, cancellation during CPU compute, tools, streaming structured output, other endpoint families, production readiness, GPU and throughput parity remain open.
