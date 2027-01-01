#!/usr/bin/env python3
# spec: drv-lane-08, product-accelerator-17
"""Wrap a whole rebuild in the live nvdriver and live stable Rust identities.

Interface:

    python3 -B scripts/rebuild.py -- COMMAND [ARGS...]

The command is the whole run, including `cargo test --locked`; wrap the whole
sequence (for example `python3 -B scripts/rebuild.py -- bash
scripts/check-local.sh`) rather than individual commands, and the wrapper
executes it once with both identities resolved (never with a stale or offline
fallback):

* `scripts/check-nvdriver.py` refreshes the dedicated, full, clean
  `NVDRIVER_SOURCE` checkout at run start and its `PASS nvdriver <branch>
  <sha>` line is the run-start SHA.
* the official live `channel-rust-stable.toml` is fetched, its `.sha256`
  sidecar verified, and the actual toolchain (`rustc -Vv`, `cargo -Vv`,
  `rustfmt --version`, `cargo clippy --version`) must match that release.
  rustc, rustfmt and Clippy share rustc's build identity; Cargo carries its own
  build identity, taken from the parenthesized commit in `pkg.cargo.version`
  (never `pkg.cargo.git_commit_hash`, which is rustc's commit, and never a
  comparison of Cargo's package semver to rustc's version).

The wrapped command receives `RUST_VERSION` (numeric official stable),
`RUST_COMMIT` (full 40-hex rustc commit), `CARGO_COMMIT` (full 40-hex Cargo
build commit), a unique `CARGO_TARGET_DIR`, `RUSTUP_TOOLCHAIN` (the exact
installed toolchain), and `NVDRIVER_SOURCE`.
Before any process runs the wrapper refuses a substituted compiler and binds
the engine checkout (this repository must be the root, clean including
untracked files, attached branch and HEAD). After it exits both identities and
the engine HEAD/branch/cleanliness are re-queried live and must be unchanged.
The post-run checks run whenever the child actually ran, including when it
exits nonzero; the child's own status is returned only after the identity and
engine checks pass.

Local runs execute `rustup update stable --no-self-update` before probing. In
CI (`--ci`; the environment never selects it) nothing is installed: an explicitly set
`RUSTUP_TOOLCHAIN` must name the active preinstalled toolchain and match the
live stable release exactly. A missing source, a failed live query, drift, or a
mismatch is fail closed. Exit 0 is a verified run with a zero-status child;
otherwise the wrapped command's own exit status is returned, or 1/2 when the
identity was invalid (2 = NOT_RUN, no live identity was available). No source
path is ever printed.
"""
import argparse
import hashlib
import os
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CHECK_NVDRIVER = ROOT / "scripts" / "check-nvdriver.py"
MANIFEST_URL = "https://static.rust-lang.org/dist/channel-rust-stable.toml"
MANIFEST_SHA_URL = MANIFEST_URL + ".sha256"
TIMEOUT = 30

VERSION_RE = re.compile(r"[0-9]+\.[0-9]+\.[0-9]+")
SHA_RE = re.compile(r"[0-9a-f]{40}")
PACKAGE_VERSION_RE = re.compile(r"([0-9]+\.[0-9]+\.[0-9]+) \(([0-9a-f]{7,40}) ")
HASH_PAREN_RE = re.compile(r"\(([0-9a-f]{7,40}) ")

# Environment variables that would substitute a different compiler, doc tool,
# wrapper or driver for the real toolchain the probes just verified.
SUBSTITUTION_VARS = (
    "RUSTC", "RUSTDOC", "RUSTC_WRAPPER", "RUSTC_WORKSPACE_WRAPPER",
    "CARGO", "RUSTFMT", "CLIPPY_DRIVER",
)

PASS, FAIL, NOT_RUN = 0, 1, 2


class Stop(Exception):
    def __init__(self, code, message):
        super().__init__(message)
        self.code, self.message = code, message


def fetch(url, timeout=TIMEOUT):
    """Fetch a live official resource. There is no cache or file fallback."""
    request = urllib.request.Request(url, headers={"User-Agent": "rustilio-rebuild"})
    try:
        with urllib.request.urlopen(request, timeout=timeout) as response:
            return response.read()
    except Exception:
        raise Stop(NOT_RUN, f"live fetch of {url} failed") from None


def _package_identity(value, what):
    """Return the parenthesized build commit of a `pkg.<x>.version` string."""
    if not isinstance(value, str):
        raise Stop(FAIL, f"the live stable manifest has no {what} version")
    match = PACKAGE_VERSION_RE.match(value)
    if not match:
        raise Stop(FAIL, f"the live stable {what} version is not numeric plus a commit")
    return match.group(2)


def stable_identity(url=MANIFEST_URL, fetch_bytes=fetch):
    """Return (numeric rustc version, rustc short commit, cargo short commit)."""
    manifest = fetch_bytes(url)
    sidecar = fetch_bytes(url + ".sha256")
    expected = sidecar.split()[0].decode("ascii", "replace").lower() if sidecar else ""
    digest = hashlib.sha256(manifest).hexdigest()
    if not re.fullmatch(r"[0-9a-f]{64}", expected) or digest != expected:
        raise Stop(FAIL, "the live stable manifest .sha256 does not match its bytes")
    try:
        document = tomllib.loads(manifest.decode("utf-8"))
        rustc_version = document["pkg"]["rustc"]["version"]
        cargo_version = document["pkg"]["cargo"]["version"]
    except (UnicodeDecodeError, tomllib.TOMLDecodeError, KeyError, TypeError):
        raise Stop(FAIL, "the live stable manifest has no rustc and cargo versions") from None
    short = _package_identity(rustc_version, "rustc")
    cargo_short = _package_identity(cargo_version, "cargo")
    version = re.match(r"[0-9]+\.[0-9]+\.[0-9]+", rustc_version).group(0)
    return version, short, cargo_short


def run(argv, env=None, cwd=None):
    """Run a real process, capturing output for identity parsing."""
    try:
        return subprocess.run(argv, capture_output=True, text=True, errors="replace",
                              env=env, cwd=cwd, timeout=TIMEOUT * 10)
    except FileNotFoundError:
        raise Stop(NOT_RUN, f"{argv[0]} is not on PATH") from None
    except subprocess.TimeoutExpired:
        raise Stop(NOT_RUN, f"{argv[0]} timed out") from None


def _checked(argv, env, what):
    completed = run(argv, env=env)
    if completed.returncode != 0:
        raise Stop(NOT_RUN, f"{what} failed; no stale or offline fallback")
    return completed.stdout


def _fields(text):
    fields = {}
    for line in text.splitlines():
        key, separator, value = line.partition(": ")
        if separator:
            fields[key.strip()] = value.strip()
    return fields


def _paren_hash(text, what):
    match = HASH_PAREN_RE.search(text)
    if not match:
        raise Stop(FAIL, f"{what} did not report a commit identity")
    return match.group(1)


def _active_toolchain(env):
    completed = run(["rustup", "show", "active-toolchain"], env=env)
    if completed.returncode != 0:
        return None
    tokens = completed.stdout.split()
    if tokens and re.fullmatch(r"[A-Za-z0-9._-]+", tokens[0]):
        return tokens[0]
    return None


def reject_substitutions(environ=None):
    """Refuse a substituted compiler before any process is run."""
    env = os.environ if environ is None else environ
    present = [name for name in SUBSTITUTION_VARS if env.get(name, "").strip()]
    if present:
        raise Stop(FAIL, "refusing substituted compilers: " + ", ".join(present))


def _git(argv, env=None):
    return run(["git", *argv], env=env, cwd=str(ROOT))


def engine_identity(env=None):
    """Bind the engine checkout: this repo is the root, attached and clean."""
    top = _git(["rev-parse", "--show-toplevel"], env)
    if top.returncode != 0:
        raise Stop(NOT_RUN, "the engine checkout is not a readable git repository")
    if Path(top.stdout.strip()).resolve() != ROOT:
        raise Stop(FAIL, "the engine checkout is not the repository root")
    head = _git(["rev-parse", "HEAD"], env)
    branch = _git(["rev-parse", "--abbrev-ref", "HEAD"], env)
    if head.returncode != 0 or branch.returncode != 0:
        raise Stop(NOT_RUN, "the engine checkout reported no HEAD or branch")
    sha, name = head.stdout.strip(), branch.stdout.strip()
    if not SHA_RE.fullmatch(sha):
        raise Stop(FAIL, "the engine checkout has no full HEAD commit")
    if not name or name == "HEAD":
        raise Stop(FAIL, "the engine checkout is a detached HEAD")
    status = _git(["status", "--porcelain", "--untracked-files=all"], env)
    if status.returncode != 0:
        raise Stop(NOT_RUN, "the engine checkout dirty state could not be read")
    if status.stdout.strip():
        raise Stop(FAIL, "the engine checkout is dirty, including untracked files")
    return {"branch": name, "head": sha}


def recheck_engine(bound, env=None):
    """Require the engine HEAD, branch and cleanliness to be unchanged."""
    now = engine_identity(env)
    if now["head"] != bound["head"]:
        raise Stop(FAIL, "the engine HEAD moved during the run")
    if now["branch"] != bound["branch"]:
        raise Stop(FAIL, "the engine branch changed during the run")
    return now


def _probe(env):
    """Probe the actual toolchain selected by env, without installing anything."""
    rustc = _fields(_checked(["rustc", "-Vv"], env, "rustc identity"))
    cargo = _fields(_checked(["cargo", "-Vv"], env, "cargo identity"))
    rustfmt_hash = _paren_hash(_checked(["rustfmt", "--version"], env, "rustfmt identity"),
                               "rustfmt")
    clippy_hash = _paren_hash(_checked(["cargo", "clippy", "--version"], env,
                                       "clippy identity"), "clippy")
    version = rustc.get("release", "")
    commit = rustc.get("commit-hash", "")
    if not VERSION_RE.fullmatch(version) or not SHA_RE.fullmatch(commit):
        raise Stop(FAIL, "rustc -Vv did not report a numeric release and full commit")
    return {
        "version": version,
        "commit": commit,
        "cargo_version": cargo.get("release", ""),
        "cargo_commit": cargo.get("commit-hash", ""),
        "rustfmt_hash": rustfmt_hash,
        "clippy_hash": clippy_hash,
        "toolchain": _active_toolchain(env),
    }


def probe_local(manifest, environ=None):
    """Update the stable toolchain, then probe it (local hosts only)."""
    env = dict(os.environ if environ is None else environ)
    env["RUSTUP_TOOLCHAIN"] = "stable"
    completed = run(["rustup", "update", "stable", "--no-self-update"], env=env)
    if completed.returncode != 0:
        raise Stop(NOT_RUN, "rustup update stable failed; no stale or offline fallback")
    return _probe(env)


def probe_ci(manifest, environ=None):
    """Probe the preinstalled toolchain; CI installs nothing.

    CI must name the exact toolchain it runs; an unset or mismatched
    `RUSTUP_TOOLCHAIN` is a substitution vector and is refused before probing.
    """
    env = dict(os.environ if environ is None else environ)
    requested = env.get("RUSTUP_TOOLCHAIN", "").strip()
    if not requested:
        raise Stop(FAIL, "CI requires an explicit RUSTUP_TOOLCHAIN matching the active toolchain")
    probe = _probe(env)
    if probe.get("toolchain") != requested:
        raise Stop(FAIL, "RUSTUP_TOOLCHAIN does not match the active toolchain")
    return probe


def validate_identity(manifest, probe):
    """Require the probed toolchain to be exactly the live stable release.

    rustc, rustfmt and Clippy share rustc's build identity. Cargo carries its
    own: its `-Vv` commit is matched to the parenthesized commit of
    `pkg.cargo.version`, never to rustc's commit and never by comparing Cargo's
    package semver to rustc's version.
    """
    version, short, cargo_short = manifest
    checks = (
        (probe.get("version") == version,
         "rustc release does not match the live stable version"),
        (str(probe.get("commit", "")).startswith(short),
         "rustc commit does not match the live stable commit"),
        (probe.get("cargo_version") == version,
         "cargo release does not match the live stable toolchain"),
        (SHA_RE.fullmatch(str(probe.get("cargo_commit", ""))) is not None,
         "cargo -Vv did not report a full 40-hex build commit"),
        (re.fullmatch(r"[A-Za-z0-9._-]+", probe.get("toolchain") or "") is not None,
         "rustup did not report an exact active toolchain"),
        (str(probe.get("cargo_commit", "")).startswith(cargo_short),
         "cargo commit does not match the live stable cargo build identity"),
        (str(probe.get("rustfmt_hash", "")).startswith(short),
         "rustfmt commit does not match the live stable commit"),
        (str(probe.get("clippy_hash", "")).startswith(short),
         "clippy commit does not match the live stable commit"),
    )
    for ok, message in checks:
        if not ok:
            raise Stop(FAIL, message + "; no stale or offline fallback")
    commit = probe["commit"]
    if not SHA_RE.fullmatch(commit):
        raise Stop(FAIL, "the probed rustc commit is not a full 40-hex SHA")
    return commit


def check_nvdriver(source, expect=None):
    """Refresh (or verify) the dedicated clone; return (sha, PASS line)."""
    argv = [sys.executable, "-B", str(CHECK_NVDRIVER), "--source", str(source)]
    if expect is not None:
        argv += ["--verify-only", "--expect", expect]
    completed = run(argv)
    line = next((text for text in completed.stdout.splitlines()
                 if text.startswith("PASS nvdriver ")), "")
    if completed.returncode != 0 or not line:
        code = completed.returncode if completed.returncode in (FAIL, NOT_RUN) else NOT_RUN
        detail = line or (completed.stderr.strip().splitlines() or
                          ["check-nvdriver reported no PASS line"])[-1]
        # The clone location is per-session private; never echo it.
        detail = detail.replace(str(source), "<NVDRIVER_SOURCE>")
        raise Stop(code, f"nvdriver identity check failed: {detail}")
    parts = line.split()
    sha = parts[3] if len(parts) > 3 else ""
    if not SHA_RE.fullmatch(sha):
        raise Stop(FAIL, "the nvdriver PASS line has no full 40-hex identity")
    return sha, line


class _Parser(argparse.ArgumentParser):
    def error(self, message):
        raise Stop(FAIL, f"usage: {message}")


def main(argv=None):
    parser = _Parser(description="Wrap a rebuild in the live nvdriver and Rust identities.")
    parser.add_argument("--ci", action="store_true",
                        help="require the preinstalled exact toolchain; install nothing (explicit: the CI environment variable alone does not select it)")
    parser.add_argument("--source", help="dedicated nvdriver clone (default: $NVDRIVER_SOURCE)")
    parser.add_argument("--keep-target", action="store_true",
                        help="keep the unique CARGO_TARGET_DIR after the run")
    parser.add_argument("command", nargs=argparse.REMAINDER,
                        help="-- COMMAND [ARGS...]")
    try:
        args = parser.parse_args(argv)
        command = list(args.command)
        if command and command[0] == "--":
            command = command[1:]
        if not command:
            raise Stop(FAIL, "usage: rebuild.py [options] -- COMMAND [ARGS...]")

        reject_substitutions()

        source = args.source or os.environ.get("NVDRIVER_SOURCE", "")
        if not source.strip():
            raise Stop(NOT_RUN, "NVDRIVER_SOURCE must name the explicit per-session clone")
        source = str(Path(source).expanduser().resolve())
        ci = args.ci

        manifest = stable_identity()
        run_sha, start_line = check_nvdriver(source)
        print(start_line, flush=True)

        engine = engine_identity()

        probe = probe_ci(manifest) if ci else probe_local(manifest)
        commit = validate_identity(manifest, probe)
        print(f"PASS rust stable {manifest[0]} {commit}", flush=True)

        target = tempfile.mkdtemp(prefix="rustilio-rebuild-target-")
        child = dict(os.environ)
        child.update(RUST_VERSION=manifest[0], RUST_COMMIT=commit,
                     CARGO_COMMIT=probe["cargo_commit"], CARGO_TARGET_DIR=target,
                     NVDRIVER_SOURCE=source)
        child["RUSTUP_TOOLCHAIN"] = probe["toolchain"]
        try:
            try:
                completed = subprocess.run(command, env=child, cwd=str(ROOT))
                status = completed.returncode
            except FileNotFoundError:
                raise Stop(NOT_RUN, f"{command[0]} is not on PATH") from None

            # The child ran: verify both identities and the engine, whether it
            # succeeded or not. The child's status is returned only if these pass.
            _, end_line = check_nvdriver(source, expect=run_sha)
            print(end_line, flush=True)
            manifest_after = stable_identity()
            if manifest_after != manifest:
                raise Stop(FAIL, "the live stable Rust release moved during the run")
            # Re-probe the same exact toolchain the run used, without installing.
            environ = dict(os.environ)
            if not ci:
                environ["RUSTUP_TOOLCHAIN"] = probe["toolchain"]
            after = probe_ci(manifest_after, environ=environ)
            after_commit = validate_identity(manifest_after, after)
            if after_commit != commit:
                raise Stop(FAIL, "the installed Rust identity moved during the run")
            recheck_engine(engine)
            print(f"PASS rebuild verified nvdriver {run_sha} rust {manifest[0]} {commit}",
                  flush=True)
            return status
        finally:
            if not args.keep_target:
                shutil.rmtree(target, ignore_errors=True)
    except Stop as exc:
        label = "FAIL" if exc.code == FAIL else "NOT_RUN"
        print(f"{label}: {exc.message}", file=sys.stderr)
        return exc.code


if __name__ == "__main__":
    sys.exit(main())
