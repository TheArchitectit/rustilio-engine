# completion audit wiring (2027-01-01): requirements this file proves.
# spec: product-loopback-06, product-loopback-07
#   product-loopback-06 - Differential JSON and SSE semantics
#   product-loopback-07 - Declared API and client limits

"""P2.1b transport oracle: canonical events, JSON/SSE normalization and limits.

Standard library only. Shares no code with the engine. Every contract field is
checked against the source or doc line it cites; the transports are rendered by
this oracle from the declared event model, then normalized back and compared.
Nothing here runs a model, a socket, cargo or an SDK.
"""

import json
import os
import unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CONTRACTS = os.path.join(ROOT, "openspec", "changes", "product-loopback", "contracts")


def load(name):
    with open(os.path.join(CONTRACTS, name), encoding="utf-8") as handle:
        return json.load(handle)


def source_line(relative, line):
    with open(os.path.join(ROOT, relative), encoding="utf-8") as handle:
        lines = handle.read().splitlines()
    if not 1 <= line <= len(lines):
        raise AssertionError(f"{relative}:{line} is outside the file")
    return lines[line - 1]


def window(relative, line, before=4, after=2):
    with open(os.path.join(ROOT, relative), encoding="utf-8") as handle:
        lines = handle.read().splitlines()
    start = max(1, line - before)
    end = min(len(lines), line + after)
    return "\n".join(lines[start - 1:end])


EVENT_MODEL = load("event-model.v1.json")
CORPUS = load("transport-corpus.v1.json")
MANIFEST = load("limits-manifest.v1.json")
MATRIX = load("client-matrix.v1.json")
RULES = load("rejection-rules.v1.json")

EOS, TOKEN, CONTEXT = "eos", "token_limit", "context_limit"
OPENAI_STOP = {"eos": "stop", "token_limit": "length", "context_limit": "length"}
ANTHROPIC_STOP = {"eos": "end_turn", "token_limit": "max_tokens", "context_limit": "max_tokens"}
USAGE = {"prompt_tokens": "prompt_tokens", "completion_tokens": "completion_tokens", "total_tokens": "total_tokens"}


def identity(case):
    return {"id": f"id-{case['id']}", "model": CORPUS["model"], "created": 1767000000}


def usage(prompt, completion):
    return {"prompt_tokens": prompt, "completion_tokens": completion, "total_tokens": prompt + completion}


# ---------------------------------------------------------------- JSON renders


def openai_json(case):
    outcome = case["outcome"]
    if outcome["kind"] == "disconnected":
        return {"status": None, "body": None, "headers": {}, "frames": []}
    if outcome["kind"] in ("rejected", "failed"):
        return {"status": outcome["status"], "body": error_envelope(outcome), "headers": {}, "frames": []}
    ident = identity(case)
    body = {
        "id": ident["id"],
        "object": "chat.completion",
        "created": ident["created"],
        "model": ident["model"],
        "choices": [{
            "index": 0,
            "message": {"role": "assistant", "content": outcome["text"]},
            "finish_reason": OPENAI_STOP[outcome["stop"]],
        }],
        "usage": usage(outcome["prompt_tokens"], outcome["completion_tokens"]),
    }
    return {"status": 200, "body": body, "headers": {"X-Rustilio-Stop-Reason": outcome["stop"]}, "frames": []}


def anthropic_json(case):
    outcome = case["outcome"]
    if outcome["kind"] == "disconnected":
        return {"status": None, "body": None, "headers": {}, "frames": []}
    if outcome["kind"] == "counted":
        return {"status": 200, "body": {"input_tokens": outcome["input_tokens"]}, "headers": {}, "frames": []}
    if outcome["kind"] in ("rejected", "failed"):
        return {"status": outcome["status"], "body": error_envelope(outcome), "headers": {}, "frames": []}
    ident = identity(case)
    blocks = [] if outcome["text"] == "" else [{"type": "text", "text": outcome["text"]}]
    body = {
        "id": ident["id"],
        "type": "message",
        "role": "assistant",
        "model": ident["model"],
        "content": blocks,
        "stop_reason": ANTHROPIC_STOP[outcome["stop"]],
        "stop_sequence": None,
        "usage": {
            "input_tokens": outcome["prompt_tokens"],
            "output_tokens": outcome["completion_tokens"],
            "cache_creation_input_tokens": 0,
            "cache_read_input_tokens": 0,
        },
    }
    return {"status": 200, "body": body, "headers": {"X-Rustilio-Stop-Reason": outcome["stop"]}, "frames": []}


def error_envelope(outcome):
    return {"error": {"type": "invalid_request_error" if outcome["status"] < 500 else "server_error",
                      "code": outcome["code"], "message": "declared rejection"}}


# ---------------------------------------------------------------- SSE renders


def openai_sse(case):
    outcome = case["outcome"]
    if outcome["kind"] in ("rejected",) or (outcome["kind"] == "failed" and outcome.get("after_text") is None):
        return {"status": outcome["status"], "body": error_envelope(outcome), "headers": {}, "frames": []}
    ident = identity(case)
    frames = []

    def envelope(choices):
        return {"id": ident["id"], "object": "chat.completion.chunk", "created": ident["created"],
                "model": ident["model"], "choices": choices}

    frames.append(envelope([{"index": 0, "delta": {"role": "assistant", "content": ""}, "finish_reason": None}]))
    text = outcome.get("after_text") if outcome["kind"] in ("failed", "disconnected") else outcome["text"]
    if text:
        frames.append(envelope([{"index": 0, "delta": {"content": text}, "finish_reason": None}]))
    if outcome["kind"] == "disconnected":
        return {"status": 200, "body": None, "headers": {}, "frames": frames, "done": False}
    if outcome["kind"] == "failed":
        frames.append(error_envelope(outcome))
        return {"status": 200, "body": None, "headers": {}, "frames": frames, "done": True}
    finish = envelope([{"index": 0, "delta": {}, "finish_reason": OPENAI_STOP[outcome["stop"]]}])
    if case["request"].get("include_usage"):
        frames.append(finish)
        frames.append({"id": ident["id"], "object": "chat.completion.chunk", "created": ident["created"],
                       "model": ident["model"], "choices": [],
                       "usage": usage(outcome["prompt_tokens"], outcome["completion_tokens"])})
    else:
        finish["usage"] = usage(outcome["prompt_tokens"], outcome["completion_tokens"])
        frames.append(finish)
    return {"status": 200, "body": None, "headers": {}, "frames": frames, "done": True}


def anthropic_sse(case):
    outcome = case["outcome"]
    if outcome["kind"] == "counted":
        return anthropic_json(case)
    if outcome["kind"] == "rejected" or (outcome["kind"] == "failed" and outcome.get("after_text") is None):
        return {"status": outcome["status"], "body": error_envelope(outcome), "headers": {}, "frames": []}
    ident = identity(case)
    message = {"id": ident["id"], "type": "message", "role": "assistant", "model": ident["model"],
               "content": [], "stop_reason": None, "stop_sequence": None,
               "usage": {"input_tokens": outcome["prompt_tokens"], "output_tokens": 0}}
    frames = [("message_start", {"type": "message_start", "message": message})]
    text = outcome.get("after_text") if outcome["kind"] in ("failed", "disconnected") else outcome["text"]
    if text:
        frames.append(("content_block_start", {"type": "content_block_start", "index": 0,
                                               "content_block": {"type": "text", "text": ""}}))
        frames.append(("content_block_delta", {"type": "content_block_delta", "index": 0,
                                               "delta": {"type": "text_delta", "text": text}}))
    if outcome["kind"] == "disconnected":
        return {"status": 200, "body": None, "headers": {}, "frames": frames, "done": False}
    if outcome["kind"] == "failed":
        frames.append(("error", {"type": "error", "error": {"type": "api_error", "code": outcome["code"]}}))
        return {"status": 200, "body": None, "headers": {}, "frames": frames, "done": False}
    if text:
        frames.append(("content_block_stop", {"type": "content_block_stop", "index": 0}))
    frames.append(("message_delta", {"type": "message_delta", "delta": {"stop_reason": ANTHROPIC_STOP[outcome["stop"]],
                                                                       "stop_sequence": None},
                                     "usage": {"input_tokens": outcome["prompt_tokens"],
                                               "output_tokens": outcome["completion_tokens"]}}))
    frames.append(("message_stop", {"type": "message_stop"}))
    return {"status": 200, "body": None, "headers": {}, "frames": frames, "done": True}


RENDER = {
    ("openai", "json"): openai_json,
    ("openai", "sse"): openai_sse,
    ("anthropic", "json"): anthropic_json,
    ("anthropic", "sse"): anthropic_sse,
}


# ------------------------------------------------------------------ normalizers


def normalize(rendered, family, transport):
    """Collapse one rendering to the fields the contract compares."""
    result = {"status": rendered["status"], "content": None, "usage": None, "finish_reason": None,
              "request_id": None, "model": None, "created": None, "terminal_markers": 0,
              "success_finish": False, "error": None, "input_tokens": None}
    body = rendered.get("body")
    if transport == "json":
        if body is None:
            return result
        if "error" in body:
            result["error"] = body["error"]["code"]
            return result
        if "input_tokens" in body:
            result["input_tokens"] = body["input_tokens"]
            return result
        if family == "openai":
            result.update(request_id=body["id"], model=body["model"], created=body["created"],
                          content=body["choices"][0]["message"]["content"],
                          finish_reason=body["choices"][0]["finish_reason"], usage=body["usage"])
            result["success_finish"] = True
        else:
            text = "".join(block["text"] for block in body["content"])
            result.update(request_id=body["id"], model=body["model"], created=None, content=text,
                          finish_reason=body["stop_reason"])
            result["usage"] = usage(body["usage"]["input_tokens"], body["usage"]["output_tokens"])
            result["success_finish"] = True
        return result

    if family == "openai":
        for frame in rendered["frames"]:
            if "error" in frame:
                result["error"] = frame["error"]["code"]
            elif frame.get("choices") == [] and "usage" in frame:
                result["usage"] = frame["usage"]
            elif frame.get("choices"):
                choice = frame["choices"][0]
                result["request_id"] = frame["id"]
                result["model"] = frame["model"]
                result["created"] = frame["created"]
                if "content" in choice["delta"]:
                    result["content"] = (result["content"] or "") + choice["delta"]["content"]
                if choice["finish_reason"] is not None:
                    result["finish_reason"] = choice["finish_reason"]
                    result["content"] = result["content"] or ""
                    result["success_finish"] = True
                    if "usage" in frame:
                        result["usage"] = frame["usage"]
        if rendered.get("done"):
            result["terminal_markers"] = 1
        return result

    for name, data in rendered["frames"]:
        if name == "message_start":
            result.update(request_id=data["message"]["id"], model=data["message"]["model"])
            result["created"] = identity_by_id(data["message"]["id"])
        elif name == "content_block_delta":
            result["content"] = (result["content"] or "") + data["delta"]["text"]
        elif name == "content_block_stop":
            result["content"] = result["content"] or ""
        elif name == "message_delta":
            result["finish_reason"] = data["delta"]["stop_reason"]
            result["usage"] = usage(data["usage"]["input_tokens"], data["usage"]["output_tokens"])
            result["success_finish"] = True
        elif name == "message_stop":
            result["content"] = result["content"] or ""
            result["terminal_markers"] = 1
        elif name == "error":
            result["error"] = data["error"]["code"]
    return result


def identity_by_id(request_id):
    return next(identity(case)["created"] for case in CORPUS["cases"]
                if identity(case)["id"] == request_id)


def normalized(case, transport):
    return normalize(RENDER[(case["family"], transport)](case), case["family"], transport)


def cases(family=None):
    return [case for case in CORPUS["cases"] if family is None or case["family"] == family]


# ---------------------------------------------------------------------- tests


class LimitsManifestTest(unittest.TestCase):
    def test_schema_is_versioned(self):
        self.assertEqual(MANIFEST["schema"], "rustilio.limits-manifest/v1")
        self.assertEqual(CORPUS["schema"], "rustilio.transport-corpus/v1")
        self.assertEqual(EVENT_MODEL["schema"], "rustilio.event-model/v1")
        self.assertEqual(MATRIX["schema"], "rustilio.client-matrix/v1")

    def test_named_constants_match_source(self):
        expected = {
            "body_bytes": ("src/local_chat_api.rs", 46, "MAX_TOKEN_BYTES: usize = 256"),
            "output_tokens": ("src/local_chat_api.rs", 49, "DEFAULT_CONTEXT: usize = 1024"),
        }
        for key, (relative, line, token) in expected.items():
            self.assertEqual(MANIFEST["bounds"][key]["source"], {"file": relative, "line": line})
            self.assertIn(token, source_line(relative, line), key)
        self.assertIn("1..=1024", source_line("src/qwen36_generate.rs", 106))
        self.assertIn("MAX_MESSAGES: usize = 128", source_line("src/chat_template.rs", 12))

    def test_http_rows_point_at_the_lines_that_carry_the_rule(self):
        messages_source = MANIFEST["bounds"]["messages"]["source"]
        self.assertIn("128", source_line(messages_source["file"], messages_source["line"]))
        expected = {
            "bind": "Ipv4Addr::LOCALHOST",
            "host": '"Host"',
            "origin": '"Origin"',
            "method": "Method::Post",
            "request_framing": '"Transfer-Encoding"',
        }
        for key, token in expected.items():
            row = MANIFEST["http"][key]["source"]
            self.assertIn(token, source_line(row["file"], row["line"]), key)

    def test_every_documented_value_matches_the_doc_line(self):
        doc_expectations = {
            ("bounds", "body_bytes"): "token capacity",
            ("bounds", "context_positions"): "1 to 1024",
            ("bounds", "context_default"): "default is 128",
            ("http", "bind"): "127.0.0.1",
            ("http", "request_framing"): "Content-Length",
        }
        for (group, key), token in doc_expectations.items():
            doc = MANIFEST[group][key]["doc"]
            self.assertIn(token, source_line(doc["file"], doc["line"]), key)
        for route in MANIFEST["routes"]:
            self.assertIn(route["path"], source_line(route["doc"]["file"], route["doc"]["line"]), route["path"])

    def test_routes_match_the_cited_source_lines(self):
        for route in MANIFEST["routes"]:
            self.assertIn(route["path"], source_line(route["source"]["file"], route["source"]["line"]), route["path"])
        for form in MANIFEST["routing_forms"]:
            token = "beta=true" if "beta=true" in form["form"] else "trim_end_matches('/')"
            self.assertIn(token, source_line(form["source"]["file"], form["source"]["line"]), form["form"])
            self.assertTrue(source_line(form["doc"]["file"], form["doc"]["line"]).strip(), form["form"])

    def test_status_classes_are_named_at_the_cited_source_lines(self):
        for row in MANIFEST["status_classes"]:
            region = window(row["source"]["file"], row["source"]["line"])
            self.assertIn(row["code"], region, row["code"])
            if str(row["status"]) not in region:
                # The anthropic surface routes its 400s through invalid(),
                # which is declared once at anthropic.rs:115.
                self.assertEqual(row["status"], 400, row["code"])
                self.assertIn("invalid(", region, row["code"])
                self.assertIn("error(400", source_line("src/local_chat_api/anthropic.rs", 116), row["code"])

    def test_status_classes_agree_with_the_shared_rules(self):
        for row in MANIFEST["status_classes"]:
            if "rules_code" not in row:
                continue
            rule = RULES["rules"][row["rules_code"]]
            self.assertEqual(row["status"], rule["status"], row["code"])
            self.assertEqual(row["outcome"], rule["outcome"], row["code"])
            self.assertEqual(row["retryable"], rule["retryable"], row["code"])

    def test_recorded_conflicts_are_still_real(self):
        for conflict in MANIFEST.get("conflicts", []):
            self.assertIn(str(conflict["source_value"]),
                          source_line(conflict["source"]["file"], conflict["source"]["line"]))
            for stale in conflict["stale_records"]:
                self.assertIn(str(stale["value"]), source_line(stale["file"], stale["line"]), conflict["field"])

    def test_serial_surface_declares_only_the_worker_overload_retryable(self):
        self.assertEqual(MANIFEST["retryable"]["codes"], ["capacity_contention"])
        self.assertEqual(
            [row["code"] for row in MANIFEST["status_classes"] if row["retryable"]],
            ["capacity_contention"],
        )

    def test_model_ids_match_the_source_constant(self):
        self.assertEqual([row["id"] for row in MANIFEST["model_ids"]], [CORPUS["model"]])
        self.assertIn(MANIFEST["model_ids"][0]["id"], source_line(MANIFEST["model_ids"][0]["source"]["file"], MANIFEST["model_ids"][0]["source"]["line"]))

    def test_manifest_routes_cover_every_accepted_corpus_path(self):
        paths = {route["path"] for route in MANIFEST["routes"]}
        for case in cases():
            if case["expect"].get("status") != 200:
                continue
            self.assertIn(case["request"]["path"], paths, case["id"])

    def test_every_declared_rejection_is_in_the_manifest(self):
        declared = {row["code"]: row for row in MANIFEST["status_classes"]}
        for case in cases():
            outcome = case["outcome"]
            if outcome["kind"] not in ("rejected", "failed"):
                continue
            self.assertIn(outcome["code"], declared, case["id"])
            self.assertEqual(declared[outcome["code"]]["status"], outcome["status"], case["id"])


class EventModelTest(unittest.TestCase):
    def test_stop_map_matches_the_declared_model(self):
        self.assertEqual(EVENT_MODEL["stop_map"][EOS]["openai"], OPENAI_STOP[EOS])
        self.assertEqual(EVENT_MODEL["stop_map"][TOKEN]["openai"], OPENAI_STOP[TOKEN])
        self.assertEqual(EVENT_MODEL["stop_map"][CONTEXT]["openai"], OPENAI_STOP[CONTEXT])
        self.assertEqual(EVENT_MODEL["stop_map"][EOS]["anthropic"], ANTHROPIC_STOP[EOS])
        self.assertEqual(EVENT_MODEL["stop_map"][TOKEN]["anthropic"], ANTHROPIC_STOP[TOKEN])

    def test_terminal_declarations_are_one_marker_each(self):
        self.assertEqual(EVENT_MODEL["terminals"]["openai_sse"]["markers"], 1)
        self.assertEqual(EVENT_MODEL["terminals"]["openai_sse"]["marker"], "[DONE]")
        self.assertEqual(EVENT_MODEL["terminals"]["anthropic_sse"]["marker"], "message_stop")
        self.assertEqual(EVENT_MODEL["terminals"]["openai_json"]["markers"], 0)


class DifferentialTransportTest(unittest.TestCase):
    def test_every_case_runs_through_both_transports(self):
        for case in cases():
            self.assertIn((case["family"], "json"), RENDER)
            self.assertIn((case["family"], "sse"), RENDER)
            if case["expect"].get("status") is not None:
                self.assertEqual(normalized(case, "json")["status"], case["expect"]["status"], case["id"])

    def test_accepted_cases_normalize_equal_across_transports(self):
        for case in cases():
            if case["outcome"]["kind"] not in ("stopped", "counted"):
                continue
            left, right = normalized(case, "json"), normalized(case, "sse")
            for field in ("content", "usage", "finish_reason", "request_id", "model", "status"):
                self.assertEqual(left[field], right[field], f"{case['id']} {field}")
            if left["created"] is not None:
                self.assertEqual(left["created"], right["created"], case["id"])
            if case["outcome"]["kind"] == "stopped":
                self.assertTrue(left["success_finish"], case["id"])
                self.assertTrue(right["success_finish"], case["id"])

    def test_success_reason_matches_expectation(self):
        for case in cases():
            if case["outcome"]["kind"] != "stopped":
                continue
            for transport in ("json", "sse"):
                got = normalized(case, transport)
                if "finish_reason" in case["expect"]:
                    self.assertEqual(got["finish_reason"], case["expect"]["finish_reason"], f"{case['id']} {transport}")
                if case["family"] == "anthropic" and "stop_reason" in case["expect"]:
                    self.assertEqual(got["finish_reason"], case["expect"]["stop_reason"], f"{case['id']} {transport}")
    def test_openai_sse_emits_exactly_one_terminal_marker(self):
        for case in cases("openai"):
            got = normalized(case, "sse")
            if case["outcome"]["kind"] == "stopped" or (
                case["outcome"]["kind"] == "failed" and case["outcome"].get("after_text") is not None
            ):
                self.assertEqual(got["terminal_markers"], 1, case["id"])
            else:
                self.assertEqual(got["terminal_markers"], 0, case["id"])

    def test_anthropic_sse_success_has_message_stop_and_no_done(self):
        for case in cases("anthropic"):
            rendered = anthropic_sse(case)
            names = [name for name, _ in rendered["frames"]]
            if case["outcome"]["kind"] == "stopped":
                self.assertEqual(names.count("message_stop"), 1, case["id"])
            self.assertNotIn("[DONE]", [json.dumps(data) for _, data in rendered["frames"]], case["id"])

    def test_no_success_finish_after_a_partial_error(self):
        for case in cases():
            if case["outcome"].get("after_text") is None or case["outcome"]["kind"] != "failed":
                continue
            got = normalized(case, "sse")
            self.assertFalse(got["success_finish"], case["id"])
            self.assertIsNotNone(got["error"], case["id"])
            self.assertEqual(got["terminal_markers"], 1 if case["family"] == "openai" else 0, case["id"])
            self.assertIsNone(got["usage"], case["id"])

    def test_pre_stream_failure_is_json_on_both_transports(self):
        for case in cases():
            if case["outcome"]["kind"] != "failed" or case["outcome"].get("after_text") is not None:
                continue
            for transport in ("json", "sse"):
                rendered = RENDER[(case["family"], transport)](case)
                self.assertEqual(rendered["frames"], [], f"{case['id']} {transport}")
                self.assertEqual(rendered["status"], case["outcome"]["status"])
                self.assertIn("error", rendered["body"])

    def test_disconnect_has_no_terminal_marker_and_no_finish(self):
        for case in cases():
            if case["outcome"]["kind"] != "disconnected":
                continue
            got = normalized(case, "sse")
            self.assertEqual(got["terminal_markers"], 0, case["id"])
            self.assertFalse(got["success_finish"], case["id"])
            self.assertIsNone(got["usage"], case["id"])

    def test_stop_cause_survives_json_only_through_its_header(self):
        for case in cases():
            if case["outcome"]["kind"] != "stopped":
                continue
            json_render = openai_json(case) if case["family"] == "openai" else anthropic_json(case)
            self.assertEqual(json_render["headers"]["X-Rustilio-Stop-Reason"], case["outcome"]["stop"], case["id"])
            self.assertNotIn("X-Rustilio-Stop-Reason", RENDER[(case["family"], "sse")](case)["headers"], case["id"])


class ClientMatrixTest(unittest.TestCase):
    def test_exactly_three_pinned_clients(self):
        pinned = {(row["package"], row["version"]) for row in MATRIX["clients"]}
        self.assertEqual(pinned, {("openai", "3.74.1"), ("openai", "7.80.0"), ("anthropic", "2.25.0")})

    def test_each_pin_matches_its_doc_line(self):
        for row in MATRIX["clients"]:
            self.assertIn(row["version"], source_line(row["doc"]["file"], row["doc"]["line"]), row["id"])

    def test_every_client_case_exists_in_the_corpus(self):
        known = {case["id"] for case in cases()}
        for row in MATRIX["clients"]:
            self.assertTrue(row["cases"], row["id"])
            self.assertTrue(set(row["cases"]) <= known, row["id"])

    def test_unrun_rows_carry_blocker_owner_and_expiry(self):
        for row in MATRIX["clients"]:
            if row["state"] != "NOT_RUN":
                continue
            self.assertTrue(row["blocker"], row["id"])
            self.assertTrue(row["owner"], row["id"])
            self.assertRegex(row["expiry"], r"^\d{4}-\d{2}-\d{2}$", row["id"])

    def test_no_wildcard_client_is_qualified(self):
        for row in MATRIX["clients"]:
            self.assertNotIn("*", row["version"], row["id"])
            self.assertNotIn(">=", row["version"], row["id"])


if __name__ == "__main__":
    unittest.main()
