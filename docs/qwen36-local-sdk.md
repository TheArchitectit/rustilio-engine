# Standard clients for local Qwen3.6 text chat

For a separate Anthropic client contract and gate, see [local Anthropic Messages](qwen36-local-anthropic.md). This page is about OpenAI SDK behavior only.

The [loopback JSON](qwen36-local-api.md) and [live SSE](qwen36-local-stream.md) routes use the same tiny, explicitly bounded subset of Chat Completions. The SDK gate uses released, unmodified OpenAI clients and their normal `chat.completions.create` path. It does not contact the OpenAI service or require an OpenAI key. It uses a literal placeholder key with a `127.0.0.1` base URL; this is not authentication, and the endpoint must stay on loopback.

| Client | JSON and SSE fixture checks | Packed-model gate |
|---|---|---|
| [OpenAI Python 3.74.1](https://pypi.org/pypi/openai/3.74.1/json), Python 3.10.12, `httpx2` 2.14.0 | JSON and both SSE usage layouts; 404, pre-stream 503, failure after partial text; normal request afterward | No-thinking `Hi` with budget 1 reads `Hello` in JSON and in its actual SDK stream iterator, both with 13 + 1 usage and `length` finish. |
| [OpenAI JavaScript 7.80.0](https://registry.npmjs.org/openai/7.80.0), Node.js 22.24.0 with native fetch | Same fixture checks through its actual SDK methods and async iterator | No packed-model JS case in this gate. |

No runtime change was necessary for the supported requests in this matrix. A short CPU completion is enough here: exact token logits, independent output, and client-visible delivery before the next real decode are separate [Drop 16 checks](qwen36-local-stream.md). The fixtures are the source for the HTTP and midstream failure claims. Model EOS, remote connectivity, API authentication, Models/Responses/Anthropic endpoints, tools, reasoning chunks, unqualified SDK versions, and running the pinned upstream service itself are not covered. The positive explicit token budget (1–32) and single requested model remain deliberate restrictions, not OpenAI or Strata defaults. The reference for chunk, usage and error handling is [Strata v0.2.38's server source](https://raw.githubusercontent.com/Niko1221/Strata/91eb3c22e7e3986030e2304a5d6c77d7672c3494/terminal/serve/server.py).

## Run the gate

Run this from the repository, keeping dependencies out of the source checkout. This Python setup pins the tested dependency versions and checks the official OpenAI wheel hash; npm's integrity is checked by the JS test against the generated lock. Node.js must be at least 22 for the pinned package. Installation fetches only the public SDK packages and their dependencies.

```bash
sdk_dir=$(mktemp -d)
python3 -m venv "$sdk_dir/python"
py="$sdk_dir/python/bin/python"
"$py" -m pip download --index-url https://pypi.org/simple --no-deps --only-binary=:all: --dest "$sdk_dir" openai==3.74.1
printf '%s  %s\n' '9ec74ea45877387c6eb84c18eeedf2b7ca1327cd164d1a3abe1cb0d36cd28c6a' "$sdk_dir/openai-3.74.1-py3-none-any.whl" | sha256sum --check
"$py" -m pip install --index-url https://pypi.org/simple --only-binary=:all: -r tests/sdk/requirements-openai.txt "$sdk_dir/openai-3.74.1-py3-none-any.whl"
mkdir "$sdk_dir/node"
(cd "$sdk_dir/node" && npm install --registry https://registry.npmjs.org --ignore-scripts --no-audit --no-fund --save-exact openai@7.80.0)
export RUSTILIO_OPENAI_PYTHON="$py"
export RUSTILIO_OPENAI_NODE_ROOT="$sdk_dir/node"
```

- Only official-client fixtures: `cargo test --locked --features local-chat-api --test local_chat_api official_sdks_read_the_suite_and_raise_on_failures -- --exact --ignored --nocapture`.
- Add real-model cases: `bash scripts/check-qwen36-local-sdks.sh /path/to/evidence` after preparing and auditing the four exact range stores using the [JSON model gate](qwen36-local-api.md). No SDK or model artifacts are included in the bundle.

The harness clears the child's environment and uses only ephemeral local listeners. A request outside the bounded route or model does not silently trigger fallback to an external service.
