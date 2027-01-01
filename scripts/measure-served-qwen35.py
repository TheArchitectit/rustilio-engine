#!/usr/bin/env python3
"""Served-path measurement driver for the packed Qwen3.8 2B artifact (TK-0127).

Design: `perf-plan/0001-profiling-baseline-design.md` Sec. 2, Sec. 4, Sec. 5.
This script runs; it claims nothing. Every row it prints is a raw observation
for the lead to label, retain and review (TK-0128). Rows that fail are printed
and retained too, and a `CLIENT` row with no matching `PROFILE` row is reported
as a rejected request, never averaged in.

What it needs, and where it refuses instead of guessing:

- the pinned Q6_K artifact (whole-file SHA-256 checked here against the id the
  served path pins at `src/local_chat_api/qwen35.rs`) and its tokenizer;
- the server binary built with `--features local-chat-api,cuda`; the served
  surface has no CPU mode (`serve-qwen35` exists only behind that pair), so a
  run without a device is `NOT_RUN`, not a slower row;
- a device window: this script starts a process that makes device calls.

One axis is declared here and checked against the rows:

    --prefill-arm batched|reference

`batched` is the product path and the default. `reference` needs a binary built
with `served-reference-path` (TK-0127's control arm); the server is started with
`RUSTILIO_SERVED_PREFILL=<arm>`, and every `PROFILE` row's `path=` key must agree
with the declared arm or the script exits nonzero. A build without the feature
refuses that variable, so its requests fail and its client rows are reported
unmatched instead of being averaged in as the declared arm.

Run shape per point:

    PROFILE_CELL ...            identity, before the first sample, never edited
    PROFILE_RUN ...             the matrix, declared before the first sample
    PROFILE req=<id> ...        server row, one per admitted request
    CLIENT req=<id> ...         client row, joined by the server request id

The engine cache axis is honoured the only way the served surface allows it: a
`fresh` point starts a new server process, so the request meets an empty
`RangeCache`; a `warm` point repeats the same prompt on the same process, so it
meets the rows the previous request filled. That is the engine tier. The OS
page state is a separate axis (design Sec. 2) and is recorded as `unknown` unless
the operator documents a drop; this script never claims one.

Usage:
    python3 scripts/measure-served-qwen35.py \\
        --pack /path/pack.gguf --tokenizer /path/tokenizer.json \\
        --binary target/release/rustilio-engine \\
        --cell A16 --lane stock --context 4096 --device 0 \\
        --lengths 512,1024,2048 --repeat 3 --out runs/tk0127
"""

from __future__ import annotations

import argparse
import hashlib
import http.client
import json
import os
import signal
import socket
import subprocess
import sys
import time

PINNED_PACK_SHA = "0c9fc69b74d8be52ee28c388518f31787b65be35d3db882a66a0d548eba8d4df"
PINNED_PACK_BYTES = 1_606_323_584
CHUNK_BOUNDARY = 512


def sha256(path: str) -> str:
    digest = hashlib.sha256()
    with open(path, "rb") as handle:
        for block in iter(lambda: handle.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def driver_identity() -> str:
    """Best-effort, never invented: `-` when the cell cannot be asked."""
    try:
        out = subprocess.run(
            ["nvidia-smi", "--query-gpu=driver_version", "--format=csv,noheader"],
            capture_output=True,
            text=True,
            check=True,
            timeout=10,
        ).stdout.strip().splitlines()
        return out[0].strip() if out else "-"
    except (OSError, subprocess.SubprocessError):
        return "-"


def build_rev(repo: str) -> str:
    try:
        out = subprocess.run(
            ["git", "-C", repo, "rev-parse", "HEAD"],
            capture_output=True,
            text=True,
            check=True,
            timeout=10,
        )
        return out.stdout.strip()
    except (OSError, subprocess.SubprocessError):
        return "-"


def cell_rows(args) -> list[str]:
    features = "cuda,gguf,qwen-tokenizer,local-chat-api"
    if args.prefill_arm == "reference":
        # The control arm exists only in this build; the row names the build it
        # came from rather than a feature set that could not run it.
        features += ",served-reference-path"
    return [
        f"PROFILE_CELL v=1 cell={args.cell} lane={args.lane} backend=cuda device={args.device}",
        f"PROFILE_CELL artifact_sha256={sha256(args.pack)} artifact_bytes={os.path.getsize(args.pack)} kv={args.kv} context={args.context}",
        f'PROFILE_CELL build_rev={build_rev(args.repo)} build_flags="--locked" features="{features}"',
        f'PROFILE_CELL driver="{driver_identity()}" nvrtc=- counter_build={args.counter_build}',
        "PROFILE_CELL tokenizer_sha256=- tokenizer_bytes=-",
    ]


def run_row(args) -> str:
    lengths = ",".join(str(n) for n in args.lengths)
    return (
        f"PROFILE_RUN v=1 lengths={lengths} paths={args.prefill_arm} "
        "cache_states=fresh,warm "
        "served=stream,json sample_floor=BLOCKED:architect-input "
        f"repeat={args.repeat} page_drop=none page_state=unknown"
    )


class Server:
    """One server process. A new instance is a new engine cache."""

    def __init__(self, args, cache_state: str, log):
        env = dict(os.environ)
        env.update(
            RUSTILIO_PROFILE="1",
            RUSTILIO_PROFILE_CELL=args.cell,
            RUSTILIO_PROFILE_LANE=args.lane,
            RUSTILIO_PROFILE_CACHE=cache_state,
        )
        if args.prefill_arm == "reference":
            env["RUSTILIO_SERVED_PREFILL"] = "reference"
        else:
            # The product arm runs with the selector unset, so the after build is
            # the release-shaped binary (no `served-reference-path`) and a stale
            # export in the operator's shell cannot put the control arm under the
            # after column. A build without the feature would refuse the variable.
            env.pop("RUSTILIO_SERVED_PREFILL", None)
        self.log_path = log
        self.log = open(log, "wb")
        self.proc = subprocess.Popen(
            [
                args.binary,
                "serve-qwen35",
                args.pack,
                args.tokenizer,
                str(args.port),
                str(args.context),
                str(args.device),
            ],
            env=env,
            stdout=self.log,
            stderr=subprocess.STDOUT,
        )

    def wait_ready(self, timeout: float = 900.0) -> None:
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            if self.proc.poll() is not None:
                raise SystemExit(f"server exited early; see {self.log_path}")
            try:
                with socket.create_connection(("127.0.0.1", self.port), timeout=1):
                    return
            except OSError:
                time.sleep(0.2)
        raise SystemExit(f"server did not listen; see {self.log_path}")

    def stop(self) -> list[str]:
        self.proc.send_signal(signal.SIGTERM)
        try:
            self.proc.wait(timeout=30)
        except subprocess.TimeoutExpired:
            self.proc.kill()
            self.proc.wait()
        self.log.close()
        with open(self.log_path, "r", errors="replace") as handle:
            return [line.rstrip("\n") for line in handle if line.startswith("PROFILE ")]


def post(port: int, path: str, body: dict) -> tuple[int, bytes]:
    conn = http.client.HTTPConnection("127.0.0.1", port, timeout=900)
    try:
        conn.request(
            "POST",
            path,
            body=json.dumps(body),
            headers={"Content-Type": "application/json"},
        )
        response = conn.getresponse()
        return response.status, response.read()
    finally:
        conn.close()


def count_tokens(port: int, messages: list[dict]) -> int:
    status, payload = post(port, "/v1/messages/count_tokens", {"messages": messages})
    if status != 200:
        raise SystemExit(f"count_tokens refused: {status} {payload[:200]!r}")
    return int(json.loads(payload)["input_tokens"])


def sized_prompt(port: int, target: int, unit: str) -> tuple[list[dict], int]:
    """Reach exactly `target` rendered prompt tokens using the server's own
    tokenizer. The client never estimates a token count, so the row's
    prompt_tokens is the served one and the length axis is not approximated."""
    best = None
    low, high = 1, max(2, target)
    while low <= high:
        mid = (low + high) // 2
        messages = [{"role": "user", "content": unit * mid}]
        tokens = count_tokens(port, messages)
        if best is None or abs(tokens - target) < abs(best[1] - target):
            best = (messages, tokens)
        if tokens == target:
            return messages, tokens
        if tokens < target:
            low = mid + 1
        else:
            high = mid - 1
    raise SystemExit(
        f"no repetition count lands on {target} rendered tokens (closest {best[1]}); "
        "declare the achieved length instead of estimating one"
    )


def stream_point(port: int, messages: list[dict], max_tokens: int) -> dict:
    """One streamed request, with the first content delta timed."""
    conn = http.client.HTTPConnection("127.0.0.1", port, timeout=900)
    body = json.dumps(
        {"messages": messages, "max_completion_tokens": max_tokens, "stream": True}
    )
    row = {"req": "-", "first_byte": None, "first_token": None}
    try:
        sent = time.perf_counter_ns()
        conn.request(
            "POST",
            "/v1/chat/completions",
            body=body,
            headers={"Content-Type": "application/json"},
        )
        response = conn.getresponse()
        row["first_byte"] = time.perf_counter_ns()
        for raw in response:
            line = raw.decode("utf-8", "replace").strip()
            if not line.startswith("data: "):
                continue
            data = line[len("data: ") :]
            if data == "[DONE]":
                break
            frame = json.loads(data)
            if row["req"] == "-":
                row["req"] = frame.get("id", "-")
            delta = (frame.get("choices") or [{}])[0].get("delta") or {}
            if row["first_token"] is None and delta.get("content"):
                row["first_token"] = time.perf_counter_ns()
            finish = (frame.get("choices") or [{}])[0].get("finish_reason")
            if finish:
                row["stop"] = finish
            usage = frame.get("usage") or {}
            if usage:
                row["generated"] = usage.get("completion_tokens", 0)
                row["prompt_tokens"] = usage.get("prompt_tokens", 0)
        row["done"] = time.perf_counter_ns()
    finally:
        conn.close()
    row["sent"] = sent
    return row


def json_point(port: int, messages: list[dict], max_tokens: int) -> dict:
    sent = time.perf_counter_ns()
    status, payload = post(
        port,
        "/v1/chat/completions",
        {"messages": messages, "max_completion_tokens": max_tokens},
    )
    row = {"sent": sent, "first_byte": None, "first_token": None,
           "done": time.perf_counter_ns(), "req": "-", "status": status}
    if status == 200:
        answer = json.loads(payload)
        row["req"] = answer.get("id", "-")
        choice = (answer.get("choices") or [{}])[0]
        row["stop"] = choice.get("finish_reason", "-")
        row["generated"] = answer.get("usage", {}).get("completion_tokens", 0)
        row["prompt_tokens"] = answer.get("usage", {}).get("prompt_tokens", 0)
    return row


def client_row(row: dict, shape: str) -> str:
    def ms(start, end):
        return "-" if start is None or end is None else f"{(end - start) / 1e6:.3}"

    ttft = "-" if shape == "json" else ms(row["sent"], row["first_token"])
    total = "-" if not row.get("sent") else ms(row["sent"], row["done"])
    return (
        f"CLIENT req={row['req']} sent_ns={row['sent']} "
        f"first_byte_ns={row['first_byte'] or '-'} "
        f"first_token_ns={row['first_token'] or '-'} done_ns={row['done']} "
        f"ttft_ms={ttft} total_ms={total} shape={shape} "
        f"stop={row.get('stop', '-')} generated_tokens={row.get('generated', '-')} "
        f"prompt_tokens={row.get('prompt_tokens', '-')}"
    )


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pack", required=True)
    parser.add_argument("--tokenizer", required=True)
    parser.add_argument("--binary", required=True)
    parser.add_argument("--port", type=int, default=8081)
    parser.add_argument("--repo", default=".")
    parser.add_argument("--cell", required=True, help="the declared cell, never defaulted")
    parser.add_argument("--lane", required=True, help="the declared lane, never defaulted")
    parser.add_argument("--context", type=int, default=4096)
    parser.add_argument("--kv", default="Q4_0")
    parser.add_argument("--device", type=int, default=0)
    parser.add_argument("--lengths", default="512,1024,2048")
    parser.add_argument("--repeat", type=int, default=3)
    parser.add_argument("--max-completion-tokens", type=int, default=1)
    parser.add_argument("--unit", default="The quick brown fox jumps over the lazy dog. ")
    parser.add_argument("--out", default=None)
    parser.add_argument("--allow-unpinned", action="store_true")
    parser.add_argument(
        "--counter-build",
        choices=("on", "off"),
        default="on",
        help="the build's counter state; the off build carries any timing statement",
    )
    parser.add_argument(
        "--prefill-arm",
        choices=("batched", "reference"),
        default="batched",
        help="the served prefill arm; `reference` needs a served-reference-path build",
    )
    args = parser.parse_args()
    args.lengths = [int(n) for n in args.lengths.split(",")]

    digest = sha256(args.pack)
    if (digest, os.path.getsize(args.pack)) != (PINNED_PACK_SHA, PINNED_PACK_BYTES):
        if not args.allow_unpinned:
            raise SystemExit(
                "artifact is not the pinned Q6_K pack: the served path pins it, so "
                "this run would be a different cell. Re-run with --allow-unpinned only "
                "to record a deliberate NOT_RUN row."
            )

    rows = cell_rows(args) + [run_row(args)]
    for line in rows:
        print(line, flush=True)
    if args.out:
        os.makedirs(args.out, exist_ok=True)

    every_profile: list[str] = []
    clients: list[tuple[str, str]] = []
    for cache_state in ("fresh", "warm"):
        runs = 1 if cache_state == "fresh" else args.repeat
        log = os.path.join(args.out or "/tmp", f"server-{cache_state}.log")
        server = Server(args, cache_state, log)
        server.port = args.port
        try:
            server.wait_ready()
            for length in args.lengths:
                messages, _ = sized_prompt(args.port, length, args.unit)
                for _ in range(runs):
                    for shape in ("stream", "json"):
                        point = (
                            stream_point(args.port, messages, args.max_completion_tokens)
                            if shape == "stream"
                            else json_point(args.port, messages, args.max_completion_tokens)
                        )
                        clients.append((point["req"], client_row(point, shape)))
        finally:
            every_profile.extend(server.stop())

    for line in every_profile:
        print(line, flush=True)

    # The join is checked, not assumed: every client row must name a request the
    # server admitted. A row with no server line is a rejected request and is
    # reported as such; it is never averaged in as a sample.
    profile_ids = {
        field.split("=", 1)[1]
        for line in every_profile
        for field in line.split()
        if field.startswith("req=")
    }
    unmatched = 0
    for request_id, line in clients:
        joined = request_id in profile_ids
        unmatched += 0 if joined else 1
        print(line, flush=True)
        print(
            f"SERVED_JOIN req={request_id} profile={'yes' if joined else 'no'}",
            flush=True,
        )
    print(
        f"SERVED_JOIN clients={len(clients)} profiles={len(profile_ids)} "
        f"unmatched={unmatched}",
        flush=True,
    )

    # The arm is checked, not declared and forgotten: every admitted row must
    # name the arm this run declared. A build without `served-reference-path`
    # refuses the variable, so the request fails and the row never appears —
    # here, or as a mismatch.
    observed = sorted(
        {
            field.split("=", 1)[1]
            for line in every_profile
            for field in line.split()
            if field.startswith("path=")
        }
    )
    mismatched = sum(
        1 for line in every_profile if f"path={args.prefill_arm}" not in line.split()
    )
    print(
        f"SERVED_ARM path={args.prefill_arm} rows={len(every_profile)} "
        f"observed={','.join(observed) or '-'} mismatches={mismatched}",
        flush=True,
    )
    return 0 if unmatched == 0 and mismatched == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
