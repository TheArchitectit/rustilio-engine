#!/usr/bin/env python3
"""gate-rust-warnings.py — a compiler-diagnostics gate for the AIGGP suite.

Counts every rustc, clippy and rustdoc warning or error across the feature
profiles CI does not otherwise enforce, and fails above a threshold so a
burn-down can ratchet to zero. It reports through the uniform contract
(gate-report-01..03): one `gate-report: rust-warnings <result> — <N> checked;`
line, NOT_RUN with a named reason when it cannot evaluate, and never green
over zero evaluated inputs.

Profiles scanned (each with --all-targets where it applies):
  default     cargo check/clippy --all-targets            (default features)
  all-features cargo check/clippy --all-targets --all-features
  release     cargo check/clippy --all-targets --all-features --release
  doc         cargo doc --no-deps --all-features           (rustdoc lints)

clippy is used in place of check when it is installed: it is a superset
(rustc lints plus clippy lints). Findings are deduplicated across profiles by
lint code, message and primary span, so one warning in three profiles is one
finding.

Exit codes: 0 OK | 1 FAIL | 2 usage | 3 NOT_RUN.
"""
import argparse
import hashlib
import json
import os
import shutil
import subprocess
import sys

DEFAULT_PROFILES = "default,all-features,release,doc"
PROFILE_ARGS = {
    "default": ["check", "--all-targets"],
    "all-features": ["check", "--all-targets", "--all-features"],
    "release": ["check", "--all-targets", "--all-features", "--release"],
    "doc": ["doc", "--no-deps", "--all-features"],
}


def not_run(reason, reporter, repo, standard):
    """Report NOT_RUN with a named reason and exit 3 (gate-report-01/03)."""
    print("NOT_RUN: %s" % reason)
    emit_report(reporter, "NOT_RUN", 0, reason, repo, standard)
    return 3


def emit_report(reporter, result, checked, details, repo, standard):
    """Print the uniform report line, through the framework reporter if found."""
    if reporter and os.path.isfile(reporter):
        cmd = [sys.executable, reporter, "--name", "rust-warnings",
               "--result", result, "--subject-tree", "--root", repo,
               "--checked", str(checked), "--details", details]
        if standard:
            cmd += ["--standard", standard]
        p = subprocess.run(cmd, capture_output=True, text=True)
        line = next((l for l in p.stdout.splitlines()
                     if l.startswith("gate-report: ")), None)
        if line:
            print(line)
            return
    print("gate-report: rust-warnings %s — %d checked; %s "
          "(subject sha256:none-declared, standard sha256:none-declared)"
          % (result, checked, details))


def scan_profile(cargo, repo, profile, locked, clippy):
    """Run one profile. Returns (diagnostics, local_artifacts, rc, stderr_tail).

    A diagnostic is (level, code, message, file, line). Only diagnostics from
    this repository's own code are findings; dependency noise is ignored.
    """
    args = PROFILE_ARGS[profile][:]
    if clippy and args[0] == "check":
        args[0] = "clippy"  # superset: rustc lints plus clippy lints
    cmd = [cargo] + args
    if locked:
        cmd.append("--locked")
    cmd += ["--message-format=json"]
    p = subprocess.run(cmd, cwd=repo, capture_output=True, text=True)
    diags, artifacts = [], 0
    for line in p.stdout.splitlines():
        try:
            ev = json.loads(line)
        except ValueError:
            continue
        if ev.get("reason") == "compiler-artifact":
            src = (ev.get("target") or {}).get("src_path") or ""
            if src.startswith(repo):
                artifacts += 1
        elif ev.get("reason") == "compiler-message":
            msg = ev.get("message") or {}
            level = msg.get("level")
            if level not in ("warning", "error"):
                continue
            src = (ev.get("target") or {}).get("src_path") or ""
            code = msg.get("code") or level
            if isinstance(code, dict):
                code = code.get("code") or level
            span = next((s for s in (msg.get("spans") or [])
                         if s.get("is_primary")), {})
            file = span.get("file_name") or src
            # Findings are this repository's own diagnostics: cargo-level
            # messages (no target) and messages whose span is in-tree.
            # Dependency noise lives under the registry and is ignored.
            if src and not src.startswith(repo):
                continue
            if not src and file.startswith(".."):
                continue
            text = (msg.get("message") or "").splitlines()[0][:200]
            diags.append((level, code, text, file, span.get("line_start") or 0))
    return diags, artifacts, p.returncode, p.stderr.strip().splitlines()[-3:]


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--repo", default=".")
    ap.add_argument("--reporter", default="")
    ap.add_argument("--max-warnings", type=int, default=0)
    ap.add_argument("--profiles", default=DEFAULT_PROFILES)
    a = ap.parse_args(argv)

    repo = os.path.abspath(a.repo)
    if not os.path.isfile(os.path.join(repo, "Cargo.toml")):
        return not_run("no Cargo.toml at %s (not a Rust repository)" % repo,
                       a.reporter, repo, __file__)
    cargo = shutil.which("cargo")
    if not cargo:
        return not_run("cargo not on PATH (the pinned Rust toolchain is absent)",
                       a.reporter, repo, __file__)
    standard = os.path.abspath(__file__)
    locked = os.path.isfile(os.path.join(repo, "Cargo.lock"))
    clippy = shutil.which("cargo-clippy") is not None

    profiles = [p.strip() for p in a.profiles.split(",") if p.strip()]
    unknown = [p for p in profiles if p not in PROFILE_ARGS]
    if unknown:
        print("usage: unknown profile(s): %s (known: %s)"
              % (", ".join(unknown), ", ".join(PROFILE_ARGS)))
        return 2

    seen, artifacts, build_errors = {}, 0, []
    for profile in profiles:
        diags, arts, rc, err_tail = scan_profile(cargo, repo, profile,
                                                 locked, clippy)
        artifacts += arts
        if rc != 0 and not any(d[0] == "error" for d in diags):
            build_errors.append("%s (exit %d): %s" % (profile, rc, " | ".join(err_tail)))
        for d in diags:
            seen.setdefault((d[1], d[2], d[3], d[4]), d)
        print("profile %-13s %d build unit(s), %d diagnostic(s), exit %d"
              % (profile, arts, len(diags), rc))

    if artifacts == 0 and not build_errors:
        return not_run("cargo evaluated zero build units across profiles %s"
                       % ", ".join(profiles), a.reporter, repo, __file__)

    warnings = sorted(d for d in seen.values() if d[0] == "warning")
    errors = sorted(d for d in seen.values() if d[0] == "error")
    by_code = {}
    for level, code, text, file, line in warnings + errors:
        by_code[code] = by_code.get(code, 0) + 1
    for level, code, text, file, line in (warnings + errors)[:40]:
        print("%-7s %-32s %s:%s %s" % (level, code, file, line, text))
    if warnings and len(warnings) > 40:
        print("... %d more finding(s)" % (len(warnings) + len(errors) - 40))
    for b in build_errors:
        print("build-error %s" % b)

    findings = len(warnings) + len(errors) + len(build_errors)
    breakdown = "; ".join("%s: %d" % kv for kv in sorted(by_code.items()))
    details = ("%d build unit(s), %d profile(s) (%s); %d finding(s)%s%s"
               % (artifacts, len(profiles), ", ".join(profiles), findings,
                  "; lints: " + breakdown if breakdown else "",
                  "; %d build error(s)" % len(build_errors) if build_errors else ""))
    if errors or build_errors:
        emit_report(a.reporter, "FAIL", artifacts, details, repo, standard)
        return 1
    if len(warnings) > a.max_warnings:
        emit_report(a.reporter, "FAIL", artifacts, details, repo, standard)
        return 1
    emit_report(a.reporter, "OK", artifacts, details, repo, standard)
    return 0


if __name__ == "__main__":
    sys.exit(main())
