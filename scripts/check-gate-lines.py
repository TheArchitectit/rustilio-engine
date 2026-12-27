#!/usr/bin/env python3
# spec: gate-wire-01, gate-wire-02, gate-wire-03
"""Prove the gate matchers against the lines the code actually prints.

P0.2b (task 1.2.2): a gate must match the literal the engine prints, not an
intended spelling, and a doctored line must fail. This checker is offline and
device-free: it reads ``src/main.rs``, extracts the CUDA parity ``println!``
format string and its ``ATOL``/``RTOL`` constants, compiles that same format
string with the local ``rustc`` (no CUDA feature, no device, no model), and
compares the emitted line with the documented acceptance literal.

Each case below pairs real lines (must be accepted) with doctored lines (must
be rejected) and runs the same matcher shape the repository uses:

  * ``cuda-parity``     literal ``grep -Fq`` (qualification acceptance)
  * ``cuda-liveness``   ``grep -qE '^CUDA parity PASS '`` (lane presence only)
  * ``gate-report``     the suite's uniform report regex (strict + zero rule)
  * ``nvdriver``        the full-line identity grammar from CLAUDE.md
  * ``openspec-count``  the suite's ``(N items)`` counter parse
  * ``rust-stable``     the rebuild wrapper's ``PASS rust stable`` line

The lane presence check is reported as liveness-only on purpose: its prefix
pattern accepts a doctored line, so it may never be used as an acceptance
gate. Exit: 0 every real line accepted and every doctored line rejected;
1 a matcher defect; 2 NOT_RUN (rustc or grep missing, source shape unknown).
"""
from __future__ import annotations

import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MAIN = ROOT / "src" / "main.rs"
POLICY = ROOT / "openspec" / "changes" / "product-evidence" / "gate-registry.md"

EXPECTED_PARITY = "CUDA parity PASS (atol=0.00001, rtol=0.00001)"
EM = "\u2014"
SHA = "0123456789abcdef0123456789abcdef01234567"
OTHER = "89abcdef0123456789abcdef0123456789abcdef"
BRANCH = "main"


class NotRun(Exception):
    pass


def rust_parity_line() -> str:
    """Compile the extracted format string with the local rustc and run it."""
    if shutil.which("rustc") is None:
        raise NotRun("rustc is not on PATH; the printed line cannot be reproduced")
    text = MAIN.read_text(encoding="utf-8")
    fmt = re.search(r'println!\("(CUDA parity PASS[^"]*)"\)', text)
    atol = re.search(r"const ATOL: f32 = ([0-9.eE+-]+);", text)
    rtol = re.search(r"const RTOL: f32 = ([0-9.eE+-]+);", text)
    if not (fmt and atol and rtol):
        raise NotRun("src/main.rs no longer exposes the parity println! and constants")
    source = (
        "fn main() {\n"
        f"    const ATOL: f32 = {atol.group(1)};\n"
        f"    const RTOL: f32 = {rtol.group(1)};\n"
        f'    println!("{fmt.group(1)}");\n'
        "}\n"
    )
    with tempfile.TemporaryDirectory() as tmp:
        src = Path(tmp) / "parity_display.rs"
        exe = Path(tmp) / "parity_display"
        src.write_text(source, encoding="utf-8")
        built = subprocess.run(["rustc", "-o", str(exe), str(src)],
                               capture_output=True, text=True)
        if built.returncode != 0:
            raise NotRun("rustc refused the extracted parity program: "
                         + built.stderr.strip().splitlines()[-1])
        run = subprocess.run([str(exe)], capture_output=True, text=True)
        if run.returncode != 0:
            raise NotRun("the parity display program exited nonzero")
        return run.stdout.rstrip("\n")


def grep_f(literal: str, lines: list[str]) -> bool:
    """The qualification matcher: fixed-string, whole-line presence."""
    if shutil.which("grep") is None:
        raise NotRun("grep is not on PATH; the literal matcher cannot be exercised")
    with tempfile.NamedTemporaryFile("w", suffix=".log", delete=False) as handle:
        handle.write("\n".join(lines) + "\n")
        path = handle.name
    try:
        done = subprocess.run(["grep", "-Fq", literal, path])
        return done.returncode == 0
    finally:
        Path(path).unlink(missing_ok=True)


def grep_e(pattern: str, lines: list[str]) -> bool:
    with tempfile.NamedTemporaryFile("w", suffix=".log", delete=False) as handle:
        handle.write("\n".join(lines) + "\n")
        path = handle.name
    try:
        done = subprocess.run(["grep", "-Eq", pattern, path])
        return done.returncode == 0
    finally:
        Path(path).unlink(missing_ok=True)


REPORT = re.compile(
    r"^gate-report: (?P<name>\S+) (?P<result>OK|FAIL|NOT_RUN) " + EM +
    r" (?P<checked>\d+) checked; (?P<details>.+)$"
)
REPORT_DOCTORED = (
    f"gate-report: rust-warnings SKIP {EM} 0 checked; silencio",
    f"gate-report: rust-warnings OK 0 checked; no dash and no count",
    f"gate-report: rust-warnings OK {EM} checked; count removed",
)
NVD = re.compile(
    r"^PASS nvdriver (?P<branch>\S+) (?P<sha>[0-9a-f]{40})"
    r"(?: up to date| advanced from [0-9a-f]{40})?$"
)
NVD_DOCTORED = (
    "PASS nvdriver main abc123 up to date",
    f"PASS nvdriver main {SHA[:12]} advanced from {OTHER[:12]}",
    f"PASS nvdriver main {SHA} now current",
)
OPENSPEC = re.compile(r"\((\d+) items\)")
OPENSPEC_DOCTORED = (
    "Totals: 63 passed, 0 failed",
    "Totals: 63 passed, 0 failed (- items)",
)
RUST_STABLE = re.compile(r"^PASS rust stable (?P<version>\d+\.\d+\.\d+) (?P<sha>[0-9a-f]{40})$")
RUST_STABLE_DOCTORED = (
    "PASS rust stable 1.101 abcdef",
    f"PASS rust stable stable {SHA}",
)


def report_cases(real: list[str]) -> bool:
    """Strict suite regex plus the zero-checked rule from the wiring test."""
    for line in real:
        match = REPORT.match(line)
        if not match:
            return False
        if match.group("result") == "OK" and int(match.group("checked")) == 0:
            return False
    return True


def main() -> int:
    failures = 0
    print("gate-lines: source src/main.rs; policy openspec/changes/product-evidence/gate-registry.md")
    try:
        real_parity = rust_parity_line()
    except NotRun as exc:
        print(f"gate-lines: NOT_RUN {exc}")
        return 2

    cases = []

    bound = real_parity == EXPECTED_PARITY
    cases.append(("cuda-parity-literal-source-binding", bound, 1,
                  "printed line equals the documented literal"))
    doctored = (
        "CUDA parity PASS (atol=1e-5, rtol=1e-5)",
        "CUDA parity PASS (atol=1e-05, rtol=1e-05)",
        "CUDA parity PASS (atol=0.000010, rtol=0.000010)",
        "CUDA parity PASS (atol=0.00001, rtol=0.0001)",
        "CUDA parity PASS (atol=0.00001)",
    )
    accepts_real = grep_f(EXPECTED_PARITY, [real_parity])
    rejects = [not grep_f(EXPECTED_PARITY, [line]) for line in doctored]
    cases.append(("cuda-parity-doctored", accepts_real and all(rejects),
                  len(doctored), "real accepted; every doctored line rejected"))

    prefix_accepts_real = grep_e("^CUDA parity PASS ", [real_parity])
    prefix_accepts_doctored = grep_e("^CUDA parity PASS ", [doctored[0]])
    liveness = (prefix_accepts_real and prefix_accepts_doctored)

    real_report = (f"gate-report: rust-warnings OK {EM} 12 checked; clean "
                   "(subject sha256:abc, standard sha256:def)")
    report_ok = report_cases([real_report])
    report_bad = [not report_cases([line]) for line in REPORT_DOCTORED]
    cases.append(("gate-report-protocol", report_ok and all(report_bad),
                  len(REPORT_DOCTORED), "real accepted; doctored rejected"))

    real_nvd = [
        f"PASS nvdriver {BRANCH} {SHA}",
        f"PASS nvdriver {BRANCH} {SHA} up to date",
        f"PASS nvdriver {BRANCH} {SHA} advanced from {OTHER}",
    ]
    nvd_ok = all(NVD.match(line) for line in real_nvd)
    nvd_bad = [not NVD.match(line) for line in NVD_DOCTORED]
    cases.append(("nvdriver-identity", nvd_ok and all(nvd_bad),
                  len(NVD_DOCTORED), "real accepted; doctored rejected"))

    real_count = "Totals: 63 passed, 0 failed (63 items)"
    count_ok = OPENSPEC.search(real_count) is not None
    count_bad = [not OPENSPEC.search(line) for line in OPENSPEC_DOCTORED]
    cases.append(("openspec-count", count_ok and all(count_bad),
                  len(OPENSPEC_DOCTORED), "real accepted; doctored rejected"))

    real_stable = f"PASS rust stable 1.101.0 {SHA}"
    stable_ok = RUST_STABLE.match(real_stable) is not None
    stable_bad = [not RUST_STABLE.match(line) for line in RUST_STABLE_DOCTORED]
    cases.append(("rust-stable-identity", stable_ok and all(stable_bad),
                  len(RUST_STABLE_DOCTORED), "real accepted; doctored rejected"))

    for name, ok, count, note in cases:
        print(f"gate-line: {name} {'PASS' if ok else 'FAIL'} cases={count} - {note}")
        if not ok:
            failures += 1

    print(f"gate-line: cuda-liveness-prefix INFO accepts_real={prefix_accepts_real} "
          f"accepts_doctored={prefix_accepts_doctored} - presence matcher only; "
          "it is never an acceptance gate")
    if not liveness:
        failures += 1

    if POLICY.is_file():
        doc = POLICY.read_text(encoding="utf-8")
        doc_ok = EXPECTED_PARITY in doc
    else:
        doc_ok = False
    print(f"gate-line: policy-literal {'PASS' if doc_ok else 'FAIL'} - "
          "the registry states the exact acceptance literal")
    if not doc_ok:
        failures += 1

    if failures:
        print(f"gate-lines: FAIL {failures} matcher case(s)")
        return 1
    print(f"gate-lines: PASS {len(cases) + 1} matcher cases")
    return 0


if __name__ == "__main__":
    sys.exit(main())
