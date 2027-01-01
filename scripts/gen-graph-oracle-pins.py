#!/usr/bin/env python3
"""Write the pinned inputs of the P1.2b CPU oracle comparison.

Usage: gen-graph-oracle-pins.py [--check [--digests LOG] | --fill LOG]
                               [--hold CASE[,CASE...]]

Reads only files already in the tree, and the log of an oracle run when one
is named, and writes tests/fixtures/graph_oracle/q35_pins.bin. The output
holds token ids, digests and counts and nothing else.

  --check            write nothing; exit 1 if the file in the tree differs
                     from the bytes this script produces, digest slots aside:
                     a slot may be empty (all zero) or hold a digest
  --check --digests LOG
                     the same, and every digest slot must equal the digest
                     the oracle run in LOG printed for its position
  --fill LOG         write the pin file with the digest slots filled from the
                     digest block the oracle run in LOG printed; a slot the
                     run did not cover stays empty
  --hold CASE[,CASE...]
                     keep every digest slot of the named cases empty, whatever
                     the log holds for them; with --check such a slot must be
                     empty in the file in the tree. A case is held when its
                     oracle stream is recorded as not matching the pin, so
                     that no logit of that stream is recorded as the oracle's

The cases are the `rendered_ids` of rows S-1 to S-6 of the frozen corpus
C-CAL-1 and the prompt ids of T-20 and LC-4096 from the recorded CPU
reference runs. Their expected streams, stop tokens and stop reasons are the
recorded reference values. Nothing here generates a token or a logit: a digest
is only ever copied from what the oracle printed.

The pin format is documented in src/oracle/contract.rs (`Pins::load`). A
per-position logit digest is the SHA-256 of the oracle's logits at that
position. It is empty, all zero, until the oracle has run for that position
and its stream is recorded as matching, or always for a held case.

The digest block of an oracle run log is the part between the lines
`ORACLE_DIGEST_BEGIN` and `ORACLE_DIGEST_END`; each line of it reads
`case=<id> position=<n> sha256=<64 hex digits> argmax=<token> pin=<word>`.
"""
import hashlib
import json
import re
import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
EVIDENCE = ROOT / "openspec" / "changes" / "product-evidence"
CORPUS = EVIDENCE / "corpora" / "c-cal-1"
RAW = EVIDENCE / "evidence" / "wc03" / "raw"
RUN_RECORD = EVIDENCE / "evidence" / "wc03" / "reference-run.json"
OUT = ROOT / "tests" / "fixtures" / "graph_oracle" / "q35_pins.bin"

MAGIC = b"Q35PIN2\0"
TOLERANCE = (1e-3, 1e-3)             # WC-03 pair, declared in p12b/00-declarations.md
# The identity the digests below were produced on, recorded beside them
# (F-PT-0016-02). --fill refuses a log whose fingerprint differs, so a pin is
# never silently regenerated on another host. The declaration is edited on
# purpose, with its evidence, when the digests are refilled somewhere else.
ANCHOR_TOOLCHAIN = ("rustc 1.101.0 (4fe83d837 2026-12-22) x86_64-unknown-linux-gnu "
                    "release, system libm, oracle x86_64-linux release")
ANCHOR_LIBM = "f4e6371535538fc2de571542e7c426ec61d5a216e9dde0b5fb502c45cc7db2fb"
S6_IDS = ["S-1", "S-2", "S-3", "S-4", "S-5", "S-6"]
REFERENCE_IDS = S6_IDS + ["T-20"]
LC_RUNS = ["LC-4096-r0", "LC-4096-r1", "LC-4096-r2"]
LC_ID = "LC-4096"
KNOWN_IDS = REFERENCE_IDS + [LC_ID]
# `pin=<word>` is the run's own comparison of its digest with the slot; it is
# read and not used.
DIGEST_LINE = re.compile(r"case=(\S+) position=(\d+) sha256=([0-9a-f]{64}) argmax=(\d+)"
                         r" pin=(empty|match|DIFFERS)")
# The anchor line of an oracle run log: the libm fingerprint the run computed
# and the toolchain string it printed beside it.
ANCHOR_LINE = re.compile(r"ANCHOR libm=([0-9a-f]{64})(?: toolchain=(.*))?")


class PinError(Exception):
    """A source file does not hold what the pin needs."""


def need(condition, message):
    if not condition:
        raise PinError(message)


def read_text(path):
    """The text of an oracle run log, as UTF-8 with undecodable bytes replaced."""
    with Path(path).open("rb") as handle:
        return handle.read().decode("utf-8", errors="replace")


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


def parse_digests(log):
    """The digests of an oracle run log: case id -> {position: hex digest}."""
    digests = {}
    inside = False
    seen_block = False
    for line in log.splitlines():
        line = line.strip()
        if line == "ORACLE_DIGEST_BEGIN":
            inside = True
            seen_block = True
            continue
        if line == "ORACLE_DIGEST_END":
            inside = False
            continue
        if not inside:
            continue
        found = DIGEST_LINE.fullmatch(line)
        need(found is not None, "a digest line is not of the expected form")
        case_id, position, digest = found.group(1), int(found.group(2)), found.group(3)
        need(case_id in KNOWN_IDS, f"the log names the case {case_id}, which is not pinned")
        slots = digests.setdefault(case_id, {})
        need(position not in slots or slots[position] == digest,
             f"{case_id}: the log holds two different digests for position {position}")
        slots[position] = digest
    need(seen_block, "the log holds no digest block")
    return digests


def held_cases(argv):
    """The arguments without `--hold`, and the ids named after it."""
    if "--hold" not in argv:
        return argv, frozenset()
    at = argv.index("--hold")
    need(at + 1 < len(argv), "--hold is followed by no case id")
    names = argv[at + 1].split(",")
    need(all(name in KNOWN_IDS for name in names),
         f"--hold names a case that is not pinned: {argv[at + 1]}")
    return argv[:at] + argv[at + 2:], frozenset(names)


def parse_anchor(log):
    """The libm fingerprint an oracle run log printed, or None if it printed none."""
    for line in log.splitlines():
        found = ANCHOR_LINE.fullmatch(line.strip())
        if found:
            return found.group(1)
    return None


def build(digests=None, hold=frozenset()):
    """The pin file bytes, with `digests` (see `parse_digests`) in the slots.

    A case in `hold` keeps every slot empty.
    """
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
    toolchain = ANCHOR_TOOLCHAIN.encode("utf-8")
    blob += struct.pack("<I", len(toolchain)) + toolchain
    blob += bytes.fromhex(ANCHOR_LIBM)
    blob += struct.pack("<I", len(corpus_cases))
    for case in corpus_cases:
        name = case["id"].encode("ascii")
        blob += struct.pack("<I", len(name)) + name
        blob += struct.pack("<I", len(case["prompt"])) + b"".join(struct.pack("<I", i) for i in case["prompt"])
        blob += struct.pack("<I", len(case["expected"])) + b"".join(struct.pack("<I", i) for i in case["expected"])
        blob += struct.pack("<I", case["stop_token"])
        reason = case["stop_reason"].encode("utf-8")
        blob += struct.pack("<I", len(reason)) + reason
        compared = 1 + len(case["expected"])
        # One SHA-256 per compared position: all zero, empty, until the
        # oracle has run for that position.
        slots = [bytes(32)] * compared
        filled = (digests or {}).get(case["id"])
        if filled and case["id"] not in hold:
            need(sorted(filled) == list(range(compared)),
                 f"{case['id']}: the log covers {len(filled)} of {compared} compared positions")
            slots = [bytes.fromhex(filled[position]) for position in range(compared)]
        blob += struct.pack("<I", compared) + b"".join(slots)
    return bytes(blob), corpus_cases, eos, len(blob)


def digest_slots(blob, cases):
    """Where the pin file keeps its digest slots: [(offset, length)]."""
    count = struct.Struct("<I")
    at = 8 + 32 + 8 + 32 + 4 + 8 + 8
    at += 4 + count.unpack_from(blob, at)[0]              # the anchor toolchain
    at += 32                                             # the libm fingerprint
    at += 4                                              # the case count
    slots = []
    for case in cases:
        at += 4 + count.unpack_from(blob, at)[0]             # the case id
        at += 4 + 4 * count.unpack_from(blob, at)[0]         # the prompt ids
        at += 4 + 4 * count.unpack_from(blob, at)[0]         # the expected ids
        at += 4                                             # the stop token
        at += 4 + count.unpack_from(blob, at)[0]            # the stop reason
        compared = count.unpack_from(blob, at)[0]
        at += 4
        slots.append((at, 32 * compared))
        at += 32 * compared
    need(at == len(blob), "the digest slots do not end at the end of the pin file")
    return slots


def without_digests(blob, cases):
    """The pin file with every digest slot set to zero."""
    cleared = bytearray(blob)
    for offset, length in digest_slots(blob, cases):
        cleared[offset:offset + length] = bytes(length)
    return bytes(cleared)


def filled_slots(blob, cases):
    """How many digest slots hold a digest, and which cases are complete."""
    counts = {}
    for case, (offset, length) in zip(cases, digest_slots(blob, cases)):
        slots = [blob[at:at + 32] for at in range(offset, offset + length, 32)]
        counts[case["id"]] = sum(1 for slot in slots if slot != bytes(32))
    return counts


def main(argv):
    argv, hold = held_cases(argv)
    fill = len(argv) >= 1 and argv[0] == "--fill"
    log_at = 1 if fill else 2
    if not (argv == []
            or (fill and len(argv) == 2)
            or argv == ["--check"]
            or (len(argv) == 3 and argv[:2] == ["--check", "--digests"])):
        print(__doc__, file=sys.stderr)
        return 2
    log = read_text(argv[log_at]) if len(argv) > log_at else None
    digests = parse_digests(log) if log is not None else None
    if log is not None:
        found = parse_anchor(log)
        need(found is not None,
             "the log prints no ANCHOR libm= line, so the identity that produced its "
             "digests is not recorded and the pin is not refilled")
        need(found == ANCHOR_LIBM,
             "the log was produced on libm fingerprint " + found + ", which is not the "
             "declared " + ANCHOR_LIBM + "; edit the declaration with its evidence "
             "instead of refilling")


    empty, cases, _eos, size = build()
    if argv[:1] == ["--fill"]:
        blob = build(digests, hold)[0]
    else:
        blob = empty
    digest = hashlib.sha256(blob).hexdigest()
    if argv[:1] == ["--check"]:
        current = OUT.read_bytes() if OUT.exists() else b""
        if argv[:2] == ["--check"]:
            # Without a log only the slots' form is checked: each is empty
            # or a full digest, which a cleared file can still show.
            if len(current) != len(blob) or without_digests(current, cases) != blob:
                print(f"DIFFERS: {OUT.name} in the tree is not what this script produces "
                      f"(expected sha256 {digest})")
                return 1
            counts = filled_slots(current, cases)
            held = [case_id for case_id in sorted(hold) if counts[case_id]]
            if held:
                print("DIFFERS: digest slots are filled for a held case: " + ", ".join(held))
                return 1
            print(f"OK: {OUT.name} matches apart from digest slots "
                  f"(sha256 {digest}, {size} bytes); digest slots filled: " +
                  ", ".join(f"{case_id} {count}" for case_id, count in counts.items()))
            return 0
        if current != build(digests, hold)[0]:
            print("DIFFERS: " + OUT.name + " in the tree differs from what this script "
                  "produces with the digests of the log")
            return 1
        print(f"OK: {OUT.name} matches the log digests (sha256 {digest}, {size} bytes)")
        return 0
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_bytes(blob)
    print(f"wrote {OUT.relative_to(ROOT).as_posix()}")
    print(f"sha256 {digest}")
    print(f"size {size}")
    print(f"cases {len(cases)}")
    for case in cases:
        count = len(digests.get(case["id"], {})) if digests else 0
        held = " held empty" if case["id"] in hold else ""
        print(f"{case['id']} prompt {len(case['prompt'])} expected {len(case['expected'])} "
              f"stop {case['stop_token']} reason {case['stop_reason']} digest slots filled {count}{held}")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main(sys.argv[1:]))
    except (PinError, KeyError, TypeError, ValueError, OSError) as failure:
        print(f"REFUSED: {failure}", file=sys.stderr)
        sys.exit(2)
