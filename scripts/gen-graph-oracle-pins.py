#!/usr/bin/env python3
"""Write the pinned inputs of the P1.2b CPU oracle comparison.

Usage: gen-graph-oracle-pins.py [--check]

Reads only files already in the tree and writes
tests/fixtures/graph_oracle/q35_pins.bin. The output holds token ids,
digests and counts and nothing else; running it twice writes the same bytes.

  --check   write nothing; exit 1 if the file in the tree differs from the
            bytes this script produces

The cases are the `rendered_ids` of rows S-1 to S-6 of the frozen corpus
C-CAL-1 and the prompt ids of T-20 and LC-4096 from the recorded CPU
reference runs. Their expected streams, stop tokens and stop reasons are the
recorded reference values. Nothing here generates a token or a logit.

The pin format is documented in src/oracle/contract.rs (`Pins::load`). The
per-position logit digests are written as zero: they stay empty until the
oracle has run.
"""
import hashlib
import json
import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
EVIDENCE = ROOT / "openspec" / "changes" / "product-evidence"
CORPUS = EVIDENCE / "corpora" / "c-cal-1"
RAW = EVIDENCE / "evidence" / "wc03" / "raw"
RUN_RECORD = EVIDENCE / "evidence" / "wc03" / "reference-run.json"
OUT = ROOT / "tests" / "fixtures" / "graph_oracle" / "q35_pins.bin"

MAGIC = b"Q35PIN1\0"
TOLERANCE = (1e-3, 1e-3)             # WC-03 pair, declared in p12b/00-declarations.md
S6_IDS = ["S-1", "S-2", "S-3", "S-4", "S-5", "S-6"]
REFERENCE_IDS = S6_IDS + ["T-20"]
LC_RUNS = ["LC-4096-r0", "LC-4096-r1", "LC-4096-r2"]
LC_ID = "LC-4096"


class PinError(Exception):
    """A source file does not hold what the pin needs."""


def need(condition, message):
    if not condition:
        raise PinError(message)


def read_json(path):
    with path.open("rb") as handle:
        return json.loads(handle.read().decode("utf-8"))


def ids_of(value, where):
    need(isinstance(value, list) and value, f"{where}: no nonempty id list")
    need(all(isinstance(i, int) and not isinstance(i, bool) and 0 <= i < 2**32 for i in value),
         f"{where}: a value is not a 32 bit token id")
    return [int(i) for i in value]


def corpus_summaries():
    """The verified corpus: its files, its freeze hash and its freeze record."""
    sums = (CORPUS / "SHA256SUMS").read_bytes()
    for line in sums.decode("ascii").splitlines():
        digest, _, name = line.partition("  ")
        data = (CORPUS / name).read_bytes()
        need(hashlib.sha256(data).hexdigest() == digest,
             f"corpus file {name} does not match its digest in SHA256SUMS")
    freeze = read_json(CORPUS / "freeze.json")
    return sums, freeze


def case_from_reference(case_id, prompt_ids):
    """The recorded reference stream of one case.

    The stop token and the stop reason are the recorded reference values. For
    T-20 that is stop token 248046 and stop reason `eos`: the reference run
    stopped on the end-of-sequence token and not on the tool end token 248059
    that the corpus names as the expected stop of a T-20 row. The pin does
    not substitute the corpus expectation for the recorded result.
    """
    record = read_json(RAW / f"{case_id}.json")
    need(record.get("prompt_ids") == prompt_ids,
         f"{case_id}: the recorded prompt ids differ from the corpus row")
    need(record.get("n_prompt") == len(prompt_ids),
         f"{case_id}: the recorded prompt length does not match its ids")
    return {
        "id": case_id,
        "prompt": prompt_ids,
        "expected": ids_of(record.get("generated_ids"), f"{case_id}: generated_ids"),
        "stop_token": record.get("stop_token"),
        "stop_reason": record.get("stop_reason"),
    }


def jsonl_rows(path):
    """The rows of a JSON lines file, by id, in file order."""
    rows = {}
    with path.open("rb") as handle:
        for line in handle:
            if line.strip():
                row = json.loads(line.decode("utf-8"))
                need(row["id"] not in rows, f"{path.name}: row {row['id']} appears twice")
                rows[row["id"]] = row
    return rows


def build():
    sums, freeze = corpus_summaries()
    run = read_json(RUN_RECORD)

    stops = freeze["stops"]
    need(len(stops) == 1, "freeze.json: the stop set is not a single token")
    eos = stops[0]["id"]
    artifact = freeze["artifact"]

    corpus_cases = []
    rows = jsonl_rows(CORPUS / "s-6.jsonl")
    for case_id in S6_IDS:
        row = rows.get(case_id)
        need(row is not None, f"s-6.jsonl: no row {case_id}")
        need(row.get("n_prompt_tokens") == len(row["rendered_ids"]),
             f"{case_id}: the row's token count does not match its ids")
        corpus_cases.append(case_from_reference(case_id, ids_of(row["rendered_ids"], f"{case_id}: rendered_ids")))

    tools = jsonl_rows(CORPUS / "t-20.jsonl")
    tool = tools.get("T-20")
    need(tool is not None, "t-20.jsonl: no row T-20")
    corpus_cases.append(case_from_reference("T-20", ids_of(tool["rendered_ids"], "T-20: rendered_ids")))

    long_record = freeze["long_context"]
    first = read_json(RAW / f"{LC_RUNS[0]}.json")
    prompt_ids = ids_of(first.get("prompt_ids"), f"{LC_RUNS[0]}: prompt_ids")
    need(len(prompt_ids) == long_record["rendered_tokens"],
         "the recorded LC-4096 prompt length does not match the corpus record")
    # LC-4096 has no single record: the reference was run three times (r0, r1,
    # r2). All three must agree on the prompt ids, the generated ids, the stop
    # token and the stop reason; the first run's values are pinned. A
    # disagreement stops the script rather than choosing a run.
    for name in LC_RUNS[1:]:
        other = read_json(RAW / f"{name}.json")
        for field in ("prompt_ids", "generated_ids", "stop_token", "stop_reason"):
            need(other.get(field) == first.get(field),
                 f"the recorded LC-4096 runs {LC_RUNS[0]} and {name} disagree on {field}")
    long_case = {
        "id": LC_ID,
        "prompt": prompt_ids,
        "expected": ids_of(first.get("generated_ids"), f"{LC_RUNS[0]}: generated_ids"),
        "stop_token": first.get("stop_token"),
        "stop_reason": first.get("stop_reason"),
    }
    need(first.get("n_prompt") == len(prompt_ids),
         f"{LC_RUNS[0]}: the recorded prompt length does not match its ids")
    corpus_cases.append(long_case)

    # The run record is outside the corpus freeze; it must still agree with it.
    need(run["corpus_freeze_sha256"] == hashlib.sha256(sums).hexdigest(),
         "reference-run.json records a different corpus freeze hash")
    need(run["artifact_sha256"] == artifact["whole_file_sha256"],
         "reference-run.json records a different artifact digest")
    for group, prefix in (("s6", "S-"), ("t20", "T-")):
        recorded = {entry["id"]: entry for entry in run[group]}
        for case in corpus_cases:
            if case["id"].startswith(prefix):
                entry = recorded.get(case["id"])
                need(entry is not None, f"reference-run.json: no entry {case['id']}")
                need(entry["generated_ids"] == case["expected"]
                     and entry["stop_token"] == case["stop_token"]
                     and entry["stop_reason"] == case["stop_reason"],
                     f"reference-run.json and the raw record disagree on {case['id']}")

    for case in corpus_cases:
        need(isinstance(case["stop_token"], int), f"{case['id']}: no integer stop_token")
        need(isinstance(case["stop_reason"], str) and case["stop_reason"],
             f"{case['id']}: no stop_reason")
        need(not any(i == eos for i in case["expected"]),
             f"{case['id']}: the expected stream holds the end-of-sequence token")

    blob = bytearray()
    blob += MAGIC
    blob += hashlib.sha256(sums).digest()
    blob += struct.pack("<Q", artifact["len"])
    blob += bytes.fromhex(artifact["whole_file_sha256"])
    blob += struct.pack("<Idd", eos, *TOLERANCE)
    blob += struct.pack("<I", len(corpus_cases))
    for case in corpus_cases:
        name = case["id"].encode("ascii")
        blob += struct.pack("<I", len(name)) + name
        blob += struct.pack("<I", len(case["prompt"])) + b"".join(struct.pack("<I", i) for i in case["prompt"])
        blob += struct.pack("<I", len(case["expected"])) + b"".join(struct.pack("<I", i) for i in case["expected"])
        blob += struct.pack("<I", case["stop_token"])
        reason = case["stop_reason"].encode("utf-8")
        blob += struct.pack("<I", len(reason)) + reason
        # One all-zero SHA-256 per compared position: empty until the oracle has run.
        blob += struct.pack("<I", 1 + len(case["expected"])) + bytes(32) * (1 + len(case["expected"]))
    return bytes(blob), corpus_cases, eos, len(blob)


def main(argv):
    if argv not in ([], ["--check"]):
        print(__doc__, file=sys.stderr)
        return 2
    check = argv == ["--check"]
    blob, cases, _eos, size = build()
    digest = hashlib.sha256(blob).hexdigest()
    if check:
        current = OUT.read_bytes() if OUT.exists() else b""
        if current != blob:
            print(f"DIFFERS: {OUT.name} in the tree is not what this script produces "
                  f"(expected sha256 {digest})")
            return 1
        print(f"OK: {OUT.name} matches (sha256 {digest}, {size} bytes)")
        return 0
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_bytes(blob)
    print(f"wrote {OUT.relative_to(ROOT).as_posix()}")
    print(f"sha256 {digest}")
    print(f"size {size}")
    print(f"cases {len(cases)}")
    for case in cases:
        print(f"{case['id']} prompt {len(case['prompt'])} expected {len(case['expected'])} "
              f"stop {case['stop_token']} reason {case['stop_reason']}")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main(sys.argv[1:]))
    except (PinError, KeyError, TypeError, ValueError, OSError) as failure:
        print(f"REFUSED: {failure}", file=sys.stderr)
        sys.exit(2)
