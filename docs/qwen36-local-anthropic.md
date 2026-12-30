# Local Anthropic Messages for Qwen3.6 text

The same prepared Qwen3.6 CPU runtime serves the existing OpenAI routes and a bounded **answer-only** Anthropic Messages contract on IPv4 loopback. This is a local client surface, not Anthropic service access or full Claude Code compatibility. Do not give this endpoint real Anthropic credentials or expose it to a network. The test client supplies a disposable placeholder only because its SDK requires one.

## Supported wire contract

| Route | Behavior |
|---|---|
| `POST /v1/messages` | JSON answer by default. `stream:true` opens live Anthropic SSE on HTTP/1.1. |
| `POST /v1/messages/count_tokens` | Returns `{ "input_tokens": N }` using exactly the rendered Qwen prompt, without opening a generation session. A count does not promise that the prompt fits the configured generation context. |

The pinned Strata routing forms `/v1/v1/messages`, `/v1/v1/messages/count_tokens`, optional trailing slash, and `?beta=true` as a routing alias also work. They do not enable beta features. `anthropic-version` may be absent, `2023-06-01` or `2026-10-21`; both versions get the same limited text subset. The last value is the default of the pinned Anthropic Python SDK. Other versions, duplicate version headers and any `anthropic-beta` header are rejected. Request JSON is limited to a bounded Content-Length of 64 KiB. Wrong host, browser Origin or unsupported routes remain outside the existing loopback boundary.

Use model `qwen3.6-35b-a3b`, alternating `user`/`assistant` history starting and ending with a user, and optional top-level `system`. Content is a string or an ordered array of `{"type":"text","text":"..."}` blocks. Adjacent blocks concatenate literally, without new separators; protocol markers are rejected by the shared bound template. Messages requires a positive `max_tokens` that fits the remaining served context (context-bounded, not a fixed ceiling) and accepts absent/zero `temperature`; a prompt leaving no room is a `400 context_length_exceeded` naming the served context. For either route, thinking may be omitted or explicitly `{"type":"disabled"}`. Omitted thinking is disabled in RUSTILIO; in pinned Strata this is comparable to `anthropic_thinking: on_request`, not its default model-thinking mode. Count has no generation controls. Unknown options or content types, real prompt caching, stop sequences, images, tools, reasoning, and Claude Code's wider request contract are not supported.

### Responses and failure

JSON has `type: message`, `role: assistant`, `msg_` identity, a text block for actual text, `stop_sequence: null` and real token usage. Both accepted model EOS IDs map to Anthropic `end_turn`; token and context exhaustion both map to `max_tokens`, with the two local causes still distinguishable through the JSON stop header. No cache ran, so cache creation and cache read are both zero and `input_tokens` is the actual prompt count rather than Strata's cached-token partition.

SSE flushes `message_start`, one text block start and its text deltas, the block stop, `message_delta` with usage and finish reason, and `message_stop`. An empty success has message events but no text block. No OpenAI `[DONE]` token is sent. Accepted text uses the shared observer before the next decode. The first event is held until actual text or an empty finish, so an inference failure before any SSE gets a non-success HTTP JSON error with matching `request-id` header and body. After partial SSE the stream reports an Anthropic `error` event and closes, without success usage or `message_stop`. A write failure abandons the stream and prevents future generation when observed; a CPU decode already in progress is not preempted.

## Evidence and rerun

- Pinned Strata v0.2.38 sources: [routing and Messages lifecycle](https://raw.githubusercontent.com/Niko1221/Strata/91eb3c22e7e3986030e2304a5d6c77d7672c3494/terminal/serve/server.py), [request conversion](https://raw.githubusercontent.com/Niko1221/Strata/91eb3c22e7e3986030e2304a5d6c77d7672c3494/terminal/serve/frontend.py), [JSON collection](https://raw.githubusercontent.com/Niko1221/Strata/91eb3c22e7e3986030e2304a5d6c77d7672c3494/terminal/serve/server_parts/anthropic_api.py) and [HTTP error types](https://raw.githubusercontent.com/Niko1221/Strata/91eb3c22e7e3986030e2304a5d6c77d7672c3494/terminal/serve/server_parts/http_api.py). Upstream was inspected, not run.
- The real-model gate uses [the existing four exact ranges and independent one-token answer oracle](qwen36-local-api.md), not fixture output. A pinned Anthropic Python client sends two text blocks, `H` and `i`, counts 13 packed-template prompt IDs without an inference cursor, and reads `Hello` via JSON or its named event iterator. Both real calls spend one model output token and end at `max_tokens`; the stream gets `message_stop`. The model output ID is `9419`, the previously independently checked real answer-only argmax over 248,320 scores. There is no real EOS proof here.
- Controlled local sockets separately check exact flattened text and system/history, request-ID errors, empty EOS, both limits, error after partial output and observed TCP reset with server reuse. The client gates the next controlled decode on receiving `Hello`. Only the fixture qualifies two output deltas through the Anthropic SDK. The official SDK rejected our initial version rule; accepting its standard header fixed the demonstrated 400 without accepting arbitrary beta or version flags.

Install the [official Anthropic Python package 2.25.0](https://pypi.org/pypi/anthropic/2.25.0/json) and exact SDK test dependencies in an isolated environment. No account is used.

```bash
sdk_dir=$(mktemp -d)
python3 -m venv "$sdk_dir/python"
py="$sdk_dir/python/bin/python"
"$py" -m pip download --index-url https://pypi.org/simple --no-deps --only-binary=:all: --dest "$sdk_dir" anthropic==2.25.0
printf '%s  %s\n' '59470fb899e8312fccb0b63314d97787f8b5ac2b2298cf4c8c21afd29a010f2e' "$sdk_dir/anthropic-2.25.0-py3-none-any.whl" | sha256sum --check
"$py" -m pip install --index-url https://pypi.org/simple --only-binary=:all: -r tests/sdk/requirements-anthropic.txt "$sdk_dir/anthropic-2.25.0-py3-none-any.whl"
export RUSTILIO_ANTHROPIC_PYTHON="$py"
bash scripts/check-qwen36-local-anthropic.sh /path/to/evidence
```

The official SDK gate uses Python 3.10.12, `httpx2` 2.14.0, ephemeral loopback endpoints, disabled proxies and redirects, and no inherited API key. The test does not set up or run Claude Code. No SDK, weight or evidence bytes ship in the cumulative bundle. Whole-pack CLI startup, broader client and product parity, GPU, performance, concurrent service operation and remote safety remain unproved.
