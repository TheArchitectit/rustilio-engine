"""Exercise the installed official Python SDK. All traffic stays on loopback."""
import sys
from importlib.metadata import version

import httpx2
from openai import APIError, InternalServerError, NotFoundError, OpenAI

MODEL = "qwen3.6-35b-a3b"
assert version("openai") == "3.74.1"
assert version("httpx2") == "2.14.0"


def request(client, text, budget, **kwargs):
    return client.chat.completions.create(
        model=kwargs.pop("model", MODEL),
        messages=[{"role": "user", "content": text}],
        max_completion_tokens=budget,
        **kwargs,
    )


def json_chat(client, text, expected, prompt):
    result = request(client, text, 1)
    assert result.model == MODEL and result.object == "chat.completion"
    assert result.id.startswith("chatcmpl-") and result.created > 0
    choice, = result.choices
    assert choice.message.role == "assistant" and choice.message.content == expected
    assert choice.finish_reason == "length"
    usage(result.usage, prompt, 1)
    print(f"Python JSON {expected!r}, {prompt}+1 tokens", flush=True)


def usage(result, prompt, answer):
    assert (result.prompt_tokens, result.completion_tokens, result.total_tokens) == (prompt, answer, prompt + answer)


def streamed(client, text, expected, prompt, split):
    extra = {"stream_options": {"include_usage": True}} if split else {}
    budget = len(expected)
    with request(client, text, budget, stream=True, **extra) as response:
        chunks = list(response)
    role, *rest = chunks
    clock = (role.id, role.created, role.model, role.object)
    assert role.id.startswith("chatcmpl-") and role.created > 0
    assert role.model == MODEL and role.object == "chat.completion.chunk"
    assert all((c.id, c.created, c.model, c.object) == clock for c in rest)
    choice, = role.choices
    assert choice.delta.role == "assistant" and not choice.delta.content and choice.finish_reason is None
    if split:
        footer = rest.pop()
        assert footer.choices == []
    finish = rest.pop()
    if not split:
        footer = finish
    else:
        assert finish.usage is None
    last, = finish.choices
    assert last.finish_reason == "length" and not last.delta.content
    assert all(len(c.choices) == 1 and c.choices[0].finish_reason is None for c in rest)
    assert [c.choices[0].delta.content for c in rest] == expected
    usage(footer.usage, prompt, budget)
    print(f"Python SSE {expected!r}, {prompt}+{budget} tokens, split_usage={split}", flush=True)


def fails(client):
    try:
        request(client, "ok", 1, model="not-loaded")
    except NotFoundError as error:
        assert error.status_code == 404 and error.code == "model_not_found"
    else:
        raise AssertionError("404 was reported as success")
    got = []
    with request(client, "late fault", 2, stream=True) as response:
        try:
            for chunk in response:
                got.append(chunk)
        except APIError as error:
            assert error.body["code"] == "inference_failed"
        else:
            raise AssertionError("midstream model failure was reported as success")
    assert len(got) == 2 and got[1].choices[0].delta.content == "Hello"
    assert all(c.choices[0].finish_reason is None and c.usage is None for c in got)
    try:
        request(client, "early fault", 2, stream=True)
    except InternalServerError as error:
        assert error.status_code == 503 and error.code == "inference_failed"
    else:
        raise AssertionError("prefill failure was reported as success")
    print("Python raises on 404, interrupted SSE and pre-stream 503", flush=True)


def main(port, mode):
    assert 1 <= port <= 65535
    with OpenAI(base_url=f"http://127.0.0.1:{port}/v1", api_key="loopback-test-only",
                max_retries=0, timeout=15 if mode == "fixture" else 180,
                http_client=httpx2.Client(trust_env=False, follow_redirects=False)) as client:
        if mode == "real-json":
            json_chat(client, "Hi", "Hello", 13)
        elif mode == "real-sse":
            streamed(client, "Hi", ["Hello"], 13, True)
        else:
            assert mode == "fixture"
            json_chat(client, "ok", "Hello", 2)
            streamed(client, "ok", ["Hello", "!"], 2, True)
            streamed(client, "ok", ["Hello", "!"], 2, False)
            fails(client)
            json_chat(client, "ok", "Hello", 2)


if __name__ == "__main__":
    main(int(sys.argv[1]), sys.argv[2])
