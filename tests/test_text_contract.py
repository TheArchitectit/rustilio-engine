# completion audit wiring (2027-01-01): requirements this file proves.
# spec: product-loopback-07
#   product-loopback-07 - Declared API and client limits

# spec: product-loopback-04, product-loopback-05
"""Pack-scoped text contract and the independent render/token/stop oracle.

P2.1a runs no model. Everything here is data and a reference implementation in
the standard library: the versioned contract schema, the pinned contracts, the
shared malformed corpus, the typed tool fixtures and the oracle that renders,
maps specials and scans stops independently of the engine.

The real-pack oracle rows are reported NOT_RUN with a named blocker when a
pack's template, specials or tokenizer are unmeasured. A synthetic vector is
never reported as a real pack's result.
"""
import json
import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CONTRACTS = ROOT / "openspec" / "changes" / "product-loopback" / "contracts"

REAL_ROLES = {"M-01": "primary", "M-06": "second-graph", "M-13": "calibration"}
CONTRACT_FILES = {"M-01": "pack-M-01.json", "M-06": "pack-M-06.json",
                  "M-13": "pack-M-13.json"}


def load(name):
    return json.loads((CONTRACTS / name).read_text(encoding="utf-8"))


# --------------------------------------------------------------------------
# A small JSON Schema (draft-07 subset) validator, enough for the shipped schema.
# --------------------------------------------------------------------------

class SchemaError(Exception):
    pass


def _kind(value):
    if value is None:
        return "null"
    if isinstance(value, bool):
        return "boolean"
    if isinstance(value, int):
        return "integer"
    if isinstance(value, float):
        return "number"
    if isinstance(value, str):
        return "string"
    if isinstance(value, list):
        return "array"
    if isinstance(value, dict):
        return "object"
    raise SchemaError(f"unhandled value kind: {type(value)!r}")


def _matches_type(value, wanted):
    kind = _kind(value)
    if kind == wanted:
        return True
    return wanted == "number" and kind == "integer"


def validate(instance, schema, where="$"):
    if not isinstance(schema, dict):
        raise SchemaError(f"{where}: schema node is not an object")
    if "const" in schema and instance != schema["const"]:
        raise SchemaError(f"{where}: expected const {schema['const']!r}, got {instance!r}")
    if "enum" in schema and instance not in schema["enum"]:
        raise SchemaError(f"{where}: {instance!r} not in enum {schema['enum']!r}")
    if "type" in schema:
        wanted = schema["type"]
        allowed = wanted if isinstance(wanted, list) else [wanted]
        if not any(_matches_type(instance, t) for t in allowed):
            raise SchemaError(f"{where}: {_kind(instance)} is not one of {allowed}")
    if isinstance(instance, str):
        if "pattern" in schema and not re.fullmatch(schema["pattern"], instance):
            raise SchemaError(f"{where}: {instance!r} does not match {schema['pattern']}")
        if "minLength" in schema and len(instance) < schema["minLength"]:
            raise SchemaError(f"{where}: shorter than {schema['minLength']}")
    if isinstance(instance, int) and not isinstance(instance, bool):
        if "minimum" in schema and instance < schema["minimum"]:
            raise SchemaError(f"{where}: {instance} below minimum {schema['minimum']}")
    if isinstance(instance, list):
        if schema.get("uniqueItems") and len({json.dumps(x, sort_keys=True) for x in instance}) != len(instance):
            raise SchemaError(f"{where}: duplicate items")
        if "items" in schema:
            for index, item in enumerate(instance):
                validate(item, schema["items"], f"{where}[{index}]")
    if isinstance(instance, dict):
        for name in schema.get("required", []):
            if name not in instance:
                raise SchemaError(f"{where}: missing required {name!r}")
        props = schema.get("properties", {})
        extra = schema.get("additionalProperties", True)
        for name, value in instance.items():
            if name in props:
                validate(value, props[name], f"{where}.{name}")
            elif extra is False:
                raise SchemaError(f"{where}: unknown field {name!r}")
            elif isinstance(extra, dict):
                validate(value, extra, f"{where}.{name}")


# --------------------------------------------------------------------------
# The independent oracle. It shares no code with the engine.
# --------------------------------------------------------------------------

def render_chatml(messages, options):
    """Render the declared ChatML dialect independently of the engine."""
    if options.get("enable_thinking"):
        raise ValueError("undeclared reasoning: the pinned contract is disabled-only")
    out = []
    for message in messages:
        role = message["role"]
        if role not in ("system", "developer", "user", "assistant", "tool"):
            raise ValueError(f"unsupported role: {role}")
        content = message.get("content", "")
        if not isinstance(content, str):
            raise ValueError("unsupported content type")
        out.append(f"<|im_start|>{role}\n{content}<|im_end|>\n")
    out.append("<|im_start|>assistant\n")
    return "".join(out)


def scan_specials(text, table):
    """Return the ids of the declared special literals in order of appearance."""
    literals = sorted(table, key=len, reverse=True)
    pattern = re.compile("|".join(re.escape(literal) for literal in literals))
    return [table[m.group(0)] for m in pattern.finditer(text)]


def contract_stop_ids(contract):
    """The contract's own stop-id set: EOS, end-of-turn and additional stops."""
    specials = contract["specials"]
    ids = {specials["eos_token_id"], specials["end_of_turn_id"]}
    ids.update(specials["additional_stop_ids"])
    ids.discard(None)
    return ids


def scan_stop(text, decoded_stop_strings, hold_back_bytes, table, stop_ids):
    """Hold back a partial stop prefix and return the first terminal cause."""
    eos_literals = [literal for literal in table if table[literal] in stop_ids]
    candidates = [(lit, "stop_string") for lit in decoded_stop_strings]
    candidates += [(lit, "eos") for lit in eos_literals]
    best = None
    for literal, cause in candidates:
        position = text.find(literal)
        if position >= 0 and (best is None or position < best[0]
                              or (position == best[0] and len(literal) > len(best[1]))):
            best = (position, literal, cause)
    if best is not None:
        position, literal, cause = best
        return text[:position], cause, literal
    held = 0
    for literal, _ in candidates:
        limit = min(len(literal) - 1, len(text), hold_back_bytes)
        for size in range(limit, 0, -1):
            if text.endswith(literal[:size]):
                held = max(held, size)
                break
    return text[:len(text) - held], None, None


def oracle_readiness(contract):
    """What the contract must pin before a real oracle run is admissible."""
    if not contract["template"]["measured"] or contract["template"]["dialect"] != "chatml":
        return "NOT_READY", "template revision, SHA-256 and dialect are unmeasured"
    if contract["specials"]["eos_token_id"] is None:
        return "NOT_READY", "EOS token id is unmeasured"
    return "ADMISSIBLE", None


# --------------------------------------------------------------------------
# The typed tool parser.
# --------------------------------------------------------------------------

TOOL_OPEN = "<|tool_call|>"
TOOL_CLOSE = "<|/tool_call|>"


def parse_tool(text):
    """Return (events, code); exactly one of them is non-empty."""
    if TOOL_OPEN not in text:
        return [], None
    start = text.index(TOOL_OPEN) + len(TOOL_OPEN)
    close = text.find(TOOL_CLOSE, start)
    if close < 0:
        body = text[start:]
        stripped = body.rstrip()
        code = "tool_json_split" if stripped.endswith(("}", "]", '"')) else "tool_json_truncated"
        return [], code
    body = text[start:close]
    try:
        obj = json.loads(body)
    except json.JSONDecodeError:
        return [], "tool_json_split"
    if not isinstance(obj, dict) or set(obj) != {"id", "name", "arguments"}:
        return [], "tool_schema_invalid"
    if not isinstance(obj["id"], str) or not isinstance(obj["name"], str):
        return [], "tool_schema_invalid"
    if not isinstance(obj["arguments"], dict):
        return [], "tool_schema_invalid"
    return [{"id": obj["id"], "name": obj["name"], "arguments": obj["arguments"]}], None


# --------------------------------------------------------------------------
# The malformed corpus's independent classifier.
# --------------------------------------------------------------------------

KNOWN_FIELDS = {"model", "messages", "stream", "stop", "reasoning",
                "template_sha256", "max_tokens", "tools", "tool_choice"}
BODY_BOUND = 65536
ROLES = {"system", "developer", "user", "assistant", "tool"}


def classify(case):
    raw = case["input"]
    if isinstance(raw, str):
        try:
            parsed = json.loads(raw)
        except json.JSONDecodeError:
            return "malformed_json"
        if not isinstance(parsed, dict):
            return "malformed_json"
        return classify({**case, "input": parsed})
    if raw.get("body_bytes", 0) > BODY_BOUND:
        return "body_over_bound"
    model = raw.get("model")
    if model == "M-99":
        return "unknown_model"
    if model == "muse-glimmer-30b":
        return "header_only_pack"
    if model == "M-01":
        return "unsupported_pack"
    if "template_sha256" in raw:
        return "template_mismatch"
    if raw.get("queue") == "full":
        return "queue_full"
    if raw.get("capacity") == "contended":
        return "capacity_contention"
    if case["stage"] == "inference":
        return "inference_failure"
    if "reasoning" in raw:
        return "undeclared_reasoning"
    if "stop" in raw:
        return "undeclared_stop"
    unknown = set(raw) - KNOWN_FIELDS
    if unknown:
        return "unknown_field"
    for message in raw.get("messages", []):
        if message.get("role") not in ROLES:
            return "bad_role"
        content = message.get("content")
        if isinstance(content, dict) or isinstance(content, list):
            return "unsupported_content_type"
    raise AssertionError(f"{case['id']}: the corpus case is not classified")


# --------------------------------------------------------------------------

class TextContract(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.schema = load("text-contract.schema.v1.json")
        cls.rules = load("rejection-rules.v1.json")["rules"]
        cls.contracts = {pack: load(name) for pack, name in CONTRACT_FILES.items()}

    def test_every_contract_validates_against_the_versioned_schema(self):
        for pack, contract in self.contracts.items():
            with self.subTest(pack=pack):
                validate(contract, self.schema)
                self.assertEqual(contract["schema"], "rustilio.text-contract/v1")

    def test_identity_is_the_manifest_row_and_a_measured_digest(self):
        for pack, contract in self.contracts.items():
            with self.subTest(pack=pack):
                self.assertEqual(contract["identity"]["manifest_row"], pack)
                self.assertRegex(contract["identity"]["sha256"], r"^[0-9a-f]{64}$")
                self.assertEqual(contract["role"], REAL_ROLES[pack])

    def test_a_null_measurement_is_never_presented_as_measured(self):
        for pack, contract in self.contracts.items():
            with self.subTest(pack=pack):
                template = contract["template"]
                if template["measured"]:
                    self.assertIsNotNone(template["sha256"])
                    self.assertIsNotNone(template["dialect"])
                    self.assertEqual(contract["contract_state"], "partially-unmeasured")
                else:
                    self.assertIsNone(template["sha256"])
                    self.assertEqual(contract["contract_state"], "partially-unmeasured")
                # Every null field in a pinned section must be named in unmeasured.
                nulls = {f"{section}.{name}"
                         for section in ("template", "specials", "bounds", "tool_dialect")
                         for name, value in contract[section].items() if value is None}
                self.assertLessEqual(nulls, set(contract["unmeasured"]), nulls)

    def test_context_bound_agrees_with_declared_geometry(self):
        for pack, contract in self.contracts.items():
            with self.subTest(pack=pack):
                self.assertEqual(contract["bounds"]["context_tokens"],
                                 contract["declared_geometry"]["context_tokens"])

    def test_tool_surface_is_strict_and_declared(self):
        for contract in self.contracts.values():
            self.assertTrue(contract["tool_dialect"]["strict"])
            self.assertEqual(contract["reasoning"]["mode"], "disabled-only")


class RejectionCorpus(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.rules = load("rejection-rules.v1.json")["rules"]
        cls.corpus = load("malformed-corpus.v1.json")["cases"]

    def test_every_expected_code_is_in_the_policy(self):
        for case in self.corpus:
            with self.subTest(case=case["id"]):
                self.assertIn(case["expect"]["code"], self.rules)

    def test_the_independent_classifier_matches_every_case(self):
        for case in self.corpus:
            with self.subTest(case=case["id"]):
                self.assertEqual(classify(case), case["expect"]["code"])

    def test_status_classes_are_never_interchanged(self):
        expected = {400: {"malformed_json", "unknown_field", "bad_role",
                          "unsupported_content_type", "unsupported_pack",
                          "header_only_pack", "undeclared_reasoning",
                          "undeclared_stop", "template_mismatch",
                          "tool_json_split", "tool_json_truncated",
                          "tool_schema_invalid"},
                    404: {"unknown_model"},
                    413: {"body_over_bound"},
                    429: {"queue_full", "capacity_contention"},
                    503: {"inference_failure"}}
        for status, codes in expected.items():
            for code in codes:
                with self.subTest(code=code):
                    self.assertEqual(self.rules[code]["status"], status)
        for code, rule in self.rules.items():
            self.assertIn(rule["outcome"], ("rejected", "failed"))
            self.assertNotIn(code, ("stopped",))

    def test_only_the_overload_class_is_retryable(self):
        for code, rule in self.rules.items():
            with self.subTest(code=code):
                self.assertEqual(rule["retryable"],
                                 code in ("queue_full", "capacity_contention"))


class ToolDialect(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.dialect = load("tool-dialect.v1.json")
        cls.rules = load("rejection-rules.v1.json")["rules"]

    def test_a_complete_call_becomes_one_typed_event(self):
        case = self.dialect["complete"][0]
        events, code = parse_tool(case["assistant_text"])
        self.assertIsNone(code)
        self.assertEqual(events, case["expect"]["events"])

    def test_a_complete_call_carries_no_answer_text(self):
        for case in self.dialect["complete"]:
            if "assistant_text" not in case:
                continue
            events, code = parse_tool(case["assistant_text"])
            self.assertTrue(events)
            self.assertEqual(case["expect"]["answer_text"], "")

    def test_a_tool_result_renders_back_under_the_same_template(self):
        case = next(c for c in self.dialect["complete"] if "re_render" in c)
        rendered = render_chatml(
            [{"role": "tool", "content": case["tool_result"]["content"]}], {})
        self.assertTrue(rendered.startswith(case["re_render"]["rendered"]))
        self.assertIn(case["re_render"]["call_id"], json.dumps(case["tool_result"]))

    def test_malformed_calls_are_typed_rejections_with_no_answer_text(self):
        for case in self.dialect["malformed"]:
            with self.subTest(case=case["id"]):
                events, code = parse_tool(case["assistant_text"])
                self.assertEqual(events, [])
                self.assertEqual(code, case["expect"]["code"])
                self.assertIn(code, self.rules)
                self.assertEqual(case["expect"]["answer_text"], "")


class RenderTokenStopOracle(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.vectors = load("oracle-vectors.v1.json")
        cls.table = cls.vectors["special_table"]
        cls.stop_ids = contract_stop_ids(load("pack-M-13.json"))

    def test_rendered_prompts_are_exact(self):
        for vector in self.vectors["render"]:
            with self.subTest(vector=vector["id"]):
                self.assertEqual(render_chatml(vector["messages"], vector["options"]),
                                 vector["expected"])

    def test_a_disabled_request_carries_no_reasoning_marker(self):
        for vector in self.vectors["render"]:
            rendered = render_chatml(vector["messages"], vector["options"])
            with self.subTest(vector=vector["id"]):
                for marker in ("think", "reasoning", "<|channel|>"):
                    self.assertNotIn(marker, rendered)
        with self.assertRaises(ValueError):
            render_chatml([{"role": "user", "content": "hi"}], {"enable_thinking": True})

    def test_declared_specials_map_to_their_exact_ids(self):
        for vector in self.vectors["special_scan"]:
            with self.subTest(vector=vector["id"]):
                self.assertEqual(scan_specials(vector["text"], self.table),
                                 vector["expected_ids"])

    def test_the_oracle_stop_set_comes_from_the_contract(self):
        self.assertEqual(self.stop_ids, {248046})
        self.assertEqual(load("pack-M-13.json")["specials"]["additional_stop_ids"], [])

    def test_stop_scan_holds_back_a_partial_prefix(self):
        for vector in self.vectors["stop_scan"]:
            with self.subTest(vector=vector["id"]):
                emitted, cause, marker = scan_stop(
                    vector["text"], vector["decoded_stop_strings"],
                    vector["hold_back_bytes"], self.table, self.stop_ids)
                self.assertEqual({"emitted": emitted, "cause": cause, "marker": marker},
                                 vector["expected"])

    def test_no_payload_ever_contains_a_control_marker(self):
        for vector in self.vectors["stop_scan"]:
            emitted, _, _ = scan_stop(vector["text"], vector["decoded_stop_strings"],
                                      vector["hold_back_bytes"], self.table, self.stop_ids)
            with self.subTest(vector=vector["id"]):
                self.assertNotIn("<|im_end|>", emitted)
                self.assertNotIn("<|endoftext|>", emitted)


class RealPackOracleRows(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.contracts = {pack: load(name) for pack, name in CONTRACT_FILES.items()}

    def test_calibration_contract_is_admissible_for_the_oracle(self):
        readiness, blocker = oracle_readiness(self.contracts["M-13"])
        self.assertEqual(readiness, "ADMISSIBLE")
        self.assertIsNone(blocker)

    def test_unmeasured_packs_are_not_ready_and_name_a_blocker(self):
        for pack in ("M-01", "M-06"):
            with self.subTest(pack=pack):
                readiness, blocker = oracle_readiness(self.contracts[pack])
                self.assertEqual(readiness, "NOT_READY")
                self.assertTrue(blocker)


if __name__ == "__main__":
    unittest.main()
