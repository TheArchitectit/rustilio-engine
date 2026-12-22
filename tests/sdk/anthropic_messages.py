"""Run the official Anthropic Python client on an ephemeral local server."""
import sys
from importlib.metadata import version

import httpx2
from anthropic import Anthropic, APIError, InternalServerError, NotFoundError

MODEL = "qwen3.6-35b-a3b"
assert version("anthropic") == "2.25.0"
assert version("httpx2") == "2.14.0"


def input_for(text):
    parts = [{"type": "text", "text": text[:1]}, {"type": "text", "text": text[1:]}]
    return {"model": MODEL, "messages": [{"role": "user", "content": parts}], "thinking": {"type": "disabled"}}


def answer(result, text, prompt, output):
    assert result.id.startswith("msg_") and result.role == "assistant"
    assert result.model == MODEL and result.type == "message"
    assert result.stop_reason == "max_tokens" and result.stop_sequence is None
    assert [(block.type, block.text) for block in result.content] == [("text", text)]
    usage = result.usage
    assert (usage.input_tokens, usage.output_tokens) == (prompt, output)
    assert (usage.cache_creation_input_tokens, usage.cache_read_input_tokens) == (0, 0)


def counted(client, prompt_text, n):
    result = client.messages.count_tokens(**input_for(prompt_text))
    assert result.input_tokens == n
    print(f"Anthropic SDK count_tokens: {n} actual input tokens", flush=True)


def generated(client, prompt_text, prompt):
    result = client.messages.create(max_tokens=1, **input_for(prompt_text))
    answer(result, "Hello", prompt, 1)
    print(f"Anthropic SDK JSON 'Hello', {prompt}+1 tokens, max_tokens", flush=True)


def streamed(client, prompt_text, prompt, text_pieces):
    with client.messages.stream(max_tokens=len(text_pieces), **input_for(prompt_text)) as stream:
        events = list(stream)
        final = stream.get_final_message()
    names = [event.type for event in events if event.type in {
        "message_start", "content_block_start", "content_block_delta", "content_block_stop", "message_delta", "message_stop"
    }]
    assert names == ["message_start", "content_block_start", *(["content_block_delta"] * len(text_pieces)), "content_block_stop", "message_delta", "message_stop"], names
    actual = [event.delta.text for event in events if event.type == "content_block_delta"]
    assert actual == text_pieces, actual
    answer(final, "".join(text_pieces), prompt, len(text_pieces))
    print(f"Anthropic SDK SSE {actual!r}, {prompt}+{len(text_pieces)} tokens, message_stop", flush=True)


def failed(client):
    wrong = {**input_for("ok"), "model": "not-loaded"}
    try:
        client.messages.create(max_tokens=1, **wrong)
    except NotFoundError as error:
        assert error.status_code == 404 and error.request_id.startswith("req_")
    else:
        raise AssertionError("unknown model was reported as success")
    try:
        with client.messages.stream(max_tokens=1, **input_for("early fault")) as stream:
            list(stream)
    except InternalServerError as error:
        assert error.status_code == 503 and error.request_id.startswith("req_")
    else:
        raise AssertionError("prefill failure was reported as success")
    got = []
    try:
        with client.messages.stream(max_tokens=2, **input_for("late fault")) as stream:
            for event in stream:
                got.append(event)
    except APIError as error:
        assert "could not complete" in str(error)
    else:
        raise AssertionError("midstream model failure was reported as success")
    assert [e.delta.text for e in got if e.type == "content_block_delta"] == ["Hello"]
    assert not any(e.type in {"message_delta", "message_stop"} for e in got)
    print("Anthropic SDK reports 404 and 503 with request IDs and raises after partial SSE", flush=True)


def main(port, mode):
    assert 1 <= port <= 65535
    base = f"http://127.0.0.1:{port}"

    def check_origin(request):
        assert str(request.url).startswith(f"{base}/v1/")

    with Anthropic(
        base_url=base, api_key="loopback-test-only", max_retries=0,
        timeout=15 if mode == "fixture" else 180,
        http_client=httpx2.Client(trust_env=False, follow_redirects=False, event_hooks={"request": [check_origin]}),
    ) as client:
        if mode == "real-json":
            counted(client, "Hi", 13)
            generated(client, "Hi", 13)
        elif mode == "real-sse":
            counted(client, "Hi", 13)
            streamed(client, "Hi", 13, ["Hello"])
        else:
            assert mode == "fixture"
            counted(client, "ok", 2)
            generated(client, "ok", 2)
            streamed(client, "ok", 2, ["Hello", "!"])
            failed(client)
            generated(client, "ok", 2)


if __name__ == "__main__":
    main(int(sys.argv[1]), sys.argv[2])
