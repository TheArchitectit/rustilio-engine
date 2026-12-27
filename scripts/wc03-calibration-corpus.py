#!/usr/bin/env python3
"""Materialize C-CAL-1 for WC-03 from the contract text (Appendix A).

Usage: wc03-calibration-corpus.py <out-dir> <pinned-tokenizer.json> <template.jinja>
The template is the artifact's own tokenizer.chat_template; the tokenizer pin is
recorded in freeze.json. See corpora/c-cal-1/README.md. Writes only under <out-dir>.
"""
import hashlib, json, sys
from pathlib import Path
from jinja2.sandbox import ImmutableSandboxedEnvironment
from tokenizers import Tokenizer

ROOT = Path(sys.argv[1])                     # corpus output dir
TOK = Path(sys.argv[2])                      # pinned tokenizer.json (verified)
TPL = Path(sys.argv[3])                      # template extracted from the pinned GGUF
ART_SHA = "0c9fc69b74d8be52ee28c388518f31787b65be35d3db882a66a0d548eba8d4df"
ART_LEN = 1606323584
TOK_SHA = "0997f410c57a1f4e53b09e4be8f4a172d90edd9564368fb0847030937229b9f3"
TOK_LEN = 12809320

EOS_ID = 248046            # tokenizer.ggml.eos_token_id, string <|im_end|>
EOT_SEQ = "<|im_end|>"     # template's declared end-of-turn sequence
TOOL_END_SEQ = "</tool_call>"

S6 = [
    ("S-1", "Name the capital of France. Answer with one word.", ("answer", "Paris"), "eos"),
    ("S-2", "State the boiling point of water at sea level in Celsius. Answer with the number only.", ("answer", "100"), "eos"),
    ("S-3", "How many days are in a leap year? Answer with the number only.", ("answer", "366"), "eos"),
    ("S-4", "List exactly three primary colors, one per line, with no other text.", ("lines", ["red", "blue", "yellow"]), "task"),
    ("S-5", 'Return the number 42 as a JSON object with the single key "answer".', ("json", {"answer": 42}), "task"),
    ("S-6", "Write the word Harbor in lowercase. Answer with the word only.", ("answer", "harbor"), "eos"),
]

# A.2: four tools, five argument cases each (exact values from the contract table).
T20 = [
    ("get_weather", '{"city": "Lisbon", "unit": "c"}', {"city": "Lisbon", "unit": "c"}),
    ("get_weather", '{"city": "Oslo", "unit": "c"}', {"city": "Oslo", "unit": "c"}),
    ("get_weather", '{"city": "Lima", "unit": "f"}', {"city": "Lima", "unit": "f"}),
    ("get_weather", '{"city": "Tokyo", "unit": "c"}', {"city": "Tokyo", "unit": "c"}),
    ("get_weather", '{"city": "Cairo", "unit": "f"}', {"city": "Cairo", "unit": "f"}),
    ("convert_units", '{"value": 10, "from": "km", "to": "mi"}', {"value": 10, "from": "km", "to": "mi"}),
    ("convert_units", '{"value": 5, "from": "mi", "to": "km"}', {"value": 5, "from": "mi", "to": "km"}),
    ("convert_units", '{"value": 42, "from": "km", "to": "km"}', {"value": 42, "from": "km", "to": "km"}),
    ("convert_units", '{"value": 3.5, "from": "mi", "to": "mi"}', {"value": 3.5, "from": "mi", "to": "mi"}),
    ("convert_units", '{"value": 100, "from": "km", "to": "mi"}', {"value": 100, "from": "km", "to": "mi"}),
    ("add_numbers", '{"a": 17, "b": 25}', {"a": 17, "b": 25}),
    ("add_numbers", '{"a": -4, "b": 9}', {"a": -4, "b": 9}),
    ("add_numbers", '{"a": 0, "b": 0}', {"a": 0, "b": 0}),
    ("add_numbers", '{"a": 2.5, "b": 3.5}', {"a": 2.5, "b": 3.5}),
    ("add_numbers", '{"a": 1000000, "b": 1}', {"a": 1000000, "b": 1}),
    ("set_reminder", '{"when": "2027-01-02T09:00Z", "text": "call the archive"}', {"when": "2027-01-02T09:00Z", "text": "call the archive"}),
    ("set_reminder", '{"when": "2027-02-14T18:30Z", "text": "water the plants"}', {"when": "2027-02-14T18:30Z", "text": "water the plants"}),
    ("set_reminder", '{"when": "2027-03-01T00:00Z", "text": "close the month"}', {"when": "2027-03-01T00:00Z", "text": "close the month"}),
    ("set_reminder", '{"when": "2027-04-10T12:15Z", "text": "review the draft"}', {"when": "2027-04-10T12:15Z", "text": "review the draft"}),
    ("set_reminder", '{"when": "2027-05-05T07:45Z", "text": "open the shutters"}', {"when": "2027-05-05T07:45Z", "text": "open the shutters"}),
]

# One malformed counterpart per row: exactly one field removed or mistyped.
MALFORMED = {
    "T-01": ("removed field city", '{"unit": "c"}'),
    "T-02": ("mistyped field unit (not c/f)", '{"city": "Oslo", "unit": "kelvin"}'),
    "T-03": ("removed field unit", '{"city": "Lima"}'),
    "T-04": ("mistyped field city (number, not string)", '{"city": 81, "unit": "c"}'),
    "T-05": ("mistyped field unit (uppercase F)", '{"city": "Cairo", "unit": "F"}'),
    "T-06": ("removed field value", '{"from": "km", "to": "mi"}'),
    "T-07": ("mistyped field from (not km/mi)", '{"value": 5, "from": "miles", "to": "km"}'),
    "T-08": ("removed field to", '{"value": 42, "from": "km"}'),
    "T-09": ("mistyped field value (string, not number)", '{"value": "3.5", "from": "mi", "to": "mi"}'),
    "T-10": ("mistyped field to (null)", '{"value": 100, "from": "km", "to": null}'),
    "T-11": ("removed field a", '{"b": 25}'),
    "T-12": ("mistyped field b (string, not number)", '{"a": -4, "b": "nine"}'),
    "T-13": ("removed field b", '{"a": 0}'),
    "T-14": ("mistyped field a (null)", '{"a": null, "b": 3.5}'),
    "T-15": ("mistyped field b (boolean, not number)", '{"a": 1000000, "b": true}'),
    "T-16": ("removed field when", '{"text": "call the archive"}'),
    "T-17": ("mistyped field when (not ISO-8601 UTC)", '{"when": "2027-13-45T99:00Z", "text": "water the plants"}'),
    "T-18": ("removed field text", '{"when": "2027-03-01T00:00Z"}'),
    "T-19": ("mistyped field when (missing Z)", '{"when": "2027-04-10T12:15", "text": "review the draft"}'),
    "T-20": ("mistyped field text (number, not string)", '{"when": "2027-05-05T07:45Z", "text": 7}'),
}

PREFIX_LINE = "Line {i}: the archive shelf holds folder number {i}.\n"
SUFFIX = "Which folder number is on the last line? Answer with the number only."
TIER = 4096

tok = Tokenizer.from_file(str(TOK))
assert hashlib.sha256(TOK.read_bytes()).hexdigest() == TOK_SHA
src = TPL.read_text(encoding="utf-8")
tpl_sha = hashlib.sha256(src.encode()).hexdigest()

def raise_exception(reason):
    raise ValueError(reason)
env = ImmutableSandboxedEnvironment(trim_blocks=True, lstrip_blocks=True)
env.globals["raise_exception"] = raise_exception
template = env.from_string(src)

def render(user_text):
    msgs = [dict(role="system", content=""), dict(role="user", content=user_text)]
    return template.render(messages=msgs, tools=None, add_generation_prompt=True,
                           enable_thinking=False, preserve_thinking=False)

def ids_of(text):
    return tok.encode(text, add_special_tokens=False).ids

def sha(text):
    return hashlib.sha256(text.encode()).hexdigest()

ROOT.mkdir(parents=True, exist_ok=True)

def dump_jsonl(path, rows):
    path.write_text("".join(json.dumps(r, ensure_ascii=False, sort_keys=True) + "\n" for r in rows), encoding="utf-8")

# --- S-6
s6_rows = []
for rid, prompt, (kind, val), ftype in S6:
    r = render(prompt)
    s6_rows.append({
        "id": rid, "set": "S-6", "fixture_type": ftype, "prompt": prompt,
        "expectation": {"kind": kind, "value": val},
        "rendered": r, "rendered_sha256": sha(r),
        "rendered_ids": ids_of(r), "n_prompt_tokens": len(ids_of(r)),
    })
dump_jsonl(ROOT / "s-6.jsonl", s6_rows)

# --- T-20
t20_rows = []
for n, (tool, argtext, args) in enumerate(T20, 1):
    tid = f"T-{n:02d}"
    prompt = f"Call the tool {tool} with exactly these arguments: {argtext}."
    r = render(prompt)
    mut_name, mut_args = MALFORMED[tid]
    mprompt = f"Call the tool {tool} with exactly these arguments: {mut_args}."
    mr = render(mprompt)
    t20_rows.append({
        "id": tid, "set": "T-20", "tool": tool,
        "arguments_text": argtext, "arguments": args,
        "prompt": prompt, "rendered": r, "rendered_sha256": sha(r),
        "rendered_ids": ids_of(r),
        "expected_call": {"name": tool, "arguments": args},
        "expected_stop_sequence": TOOL_END_SEQ,
        "expected_stop_token": ids_of(TOOL_END_SEQ)[0],
        "malformed": {
            "id": tid + "M", "mutation": mut_name, "arguments_text": mut_args,
            "prompt": mprompt, "rendered": mr, "rendered_sha256": sha(mr),
            "rendered_ids": ids_of(mr),
            "expectation": "declared error shape (NOT declared anywhere in the contract or repo)",
        },
    })
dump_jsonl(ROOT / "t-20.jsonl", t20_rows)

# --- A.3 long context at 4096
prefix_lines = []
i = 0
while True:
    cand = "".join(prefix_lines) + PREFIX_LINE.format(i=i + 1)
    text = cand + SUFFIX
    n = len(ids_of(render(text)))
    if n > TIER:
        break
    prefix_lines.append(PREFIX_LINE.format(i=i + 1))
    i += 1
prefix = "".join(prefix_lines)
assert i == len(prefix_lines)
prompt_text = prefix + SUFFIX
rendered = render(prompt_text)
n_rendered = len(ids_of(rendered))
assert n_rendered <= TIER
# largest i is i; the next line would exceed the tier
over = len(ids_of(render(prefix + PREFIX_LINE.format(i=i + 1) + SUFFIX)))
assert over > TIER, (n_rendered, over)
(ROOT / "long-context-4096.prefix.txt").write_text(prefix, encoding="utf-8")
(ROOT / "long-context-4096.prompt.txt").write_text(prompt_text, encoding="utf-8")
(ROOT / "long-context-4096.rendered.txt").write_text(rendered, encoding="utf-8")
lc = {
    "tier_tokens": TIER, "tier_name": "4,096",
    "prefix_rule": "for i = 1, 2, 3, ... append 'Line i: the archive shelf holds folder number i.' + '\\n'",
    "suffix": SUFFIX, "i_max": i, "expected_answer": str(i),
    "rendered_tokens": n_rendered,
    "next_line_rendered_tokens": over,
    "rendered_sha256": sha(rendered), "prompt_sha256": sha(prompt_text),
    "prefix_sha256": sha(prefix),
}
(ROOT / "long-context-4096.json").write_text(json.dumps(lc, indent=2, sort_keys=True) + "\n", encoding="utf-8")

# --- freeze record (no artifact path, family tokenizer pin, decoding, stops)
freeze = {
    "corpus": "C-CAL-1",
    "contract": "WC-03",
    "artifact": {"whole_file_sha256": ART_SHA, "len": ART_LEN,
                 "architecture": "qwen35", "gguf_vocab_ids": 248320},
    "tokenizer": {
        "source": "Qwen3.8 family tokenizer.json, upstream family repo (owner ruling O-REV-10)",
        "declared_before_transfer": {"len": TOK_LEN, "sha256": TOK_SHA},
        "verified_on_arrival": True, "declared_ids": 248077,
        "note": "248044 base ids + 33 added specials; the GGUF declares 248320 ids, the extra 243 being unused '[PADxxxxx]' slots absent from tokenizer.json. Ids on every corpus text and special probe were verified equal against the GGUF tokenizer via llama.cpp.",
    },
    "template": {"sha256": tpl_sha, "source": "tokenizer.chat_template of the pinned GGUF, applied unchanged",
                 "system_prompt": "", "enable_thinking": False, "preserve_thinking": False,
                 "tools": None},
    "decoding": {"strategy": "greedy", "temperature": 0, "top_p": 1.0, "top_k": 0,
                 "top_k_note": "0 = disabled", "repeat_penalty": 1.0,
                 "max_new_tokens": 512, "seed": 0},
    "stops": [{"id": EOS_ID, "sequence": EOT_SEQ,
               "role": "model EOS and the template's declared end-of-turn sequence (the two declarations coincide)"}],
    "tool_stop": {"id": ids_of(TOOL_END_SEQ)[0], "sequence": TOOL_END_SEQ,
                  "role": "the tool block's declared end token for T-20 rows"},
    "counts": {"s6": len(s6_rows), "t20_wellformed": len(t20_rows), "t20_malformed": len(t20_rows),
               "long_context": 1},
    "long_context": lc,
}
(ROOT / "freeze.json").write_text(json.dumps(freeze, indent=2, sort_keys=True) + "\n", encoding="utf-8")

# --- SHA256SUMS over materialized fixture files (freeze hash input)
names = sorted(["s-6.jsonl", "t-20.jsonl", "long-context-4096.prefix.txt",
                "long-context-4096.prompt.txt", "long-context-4096.rendered.txt",
                "long-context-4096.json", "freeze.json"])
lines = []
for n in names:
    d = hashlib.sha256((ROOT / n).read_bytes()).hexdigest()
    lines.append(f"{d}  {n}\n")
sums = "".join(lines)
(ROOT / "SHA256SUMS").write_text(sums, encoding="utf-8")
freeze_hash = hashlib.sha256(sums.encode()).hexdigest()
print("i_max", i, "rendered tokens", n_rendered, "next-line tokens", over)
print("template sha", tpl_sha)
print("FREEZE_HASH", freeze_hash)
for l in lines: print(l.rstrip())
