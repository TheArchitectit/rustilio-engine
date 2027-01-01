#!/usr/bin/env python3
# spec: product-accelerator-16
"""Refresh and validate the canonical nvdriver checkout against live upstream.

nvdriver is young, so this tool never freezes a commit. Every run discovers the
canonical repository's symbolic HEAD; refresh (the default) fast-forwards the
dedicated checkout when it is strictly behind.

Refresh:
  - query https://github.com/nvdriver/nvdriver.git HEAD (symbolic ref + tip);
  - require the checkout to be the clean, attached, full, canonical checkout
    rooted exactly at --source, on the live default branch, with no local work,
    sparse checkout, in-progress operation, partial clone, or git configuration
    that could redirect the transfer or run code;
  - fetch the full default branch into an isolated temporary bare repo that
    holds objects/info/alternates back to the checkout, then transfer objects
    into the checkout with a refspec that updates no local branch;
  - fast-forward only (git merge --ff-only); never reset local work;
  - re-check the checkout and the live upstream afterwards. An upstream that
    changed mid-run fails closed.

Options:
  --source PATH  checkout to use (default: $NVDRIVER_SOURCE, then ~/nvdriver)
  --verify-only  query the live identity and change nothing; local HEAD must
                 equal the live tip
  --expect SHA   require this exact 40-hex run-start identity live and local
                 (implies --verify-only), e.g. at the end of a long run

Exit: 0 PASS, 1 FAIL (mismatch, dirty, divergent, invalid), 2 NOT_RUN (network
unavailable, git missing, timeout). There is no skip or bypass switch. A
network failure on the final post-sync query is NOT_RUN even though the
fast-forward already completed; no local work is ever overwritten.
"""
import argparse
import atexit
import os
import re
import shutil
import subprocess
import sys
import tempfile
from contextlib import contextmanager
from pathlib import Path

CANONICAL_URL = "https://github.com/nvdriver/nvdriver.git"
SHA_RE = re.compile(r"[0-9a-f]{40}")
BRANCH_RE = re.compile(r"[A-Za-z0-9][A-Za-z0-9._/-]*")
TIMEOUT = 30
PASS, FAIL, NOT_RUN = 0, 1, 2

# Local configuration a clean canonical checkout must not carry: these keys can
# rewrite the URL we pass, add request headers/credentials, include another
# config file, select a transport, or run a program during checkout.
DANGEROUS_CONFIG_PREFIXES = (
    "url.", "filter.", "credential.", "http.", "include.", "includeif.",
    "protocol.",
)
DANGEROUS_CONFIG_KEYS = {
    "core.askpass", "core.fsmonitor", "core.gitproxy", "core.sshcommand",
    "core.worktree", "extensions.partialclone", "extensions.worktreeconfig",
    "merge.autostash", "gpg.program", "merge.verifysignatures",
}
DANGEROUS_CONFIG_SUFFIXES = (".mergeoptions",)
IN_PROGRESS = (
    "MERGE_HEAD", "CHERRY_PICK_HEAD", "REVERT_HEAD", "BISECT_LOG",
    "rebase-merge", "rebase-apply", "sequencer",
)

# Applied to every git invocation. Command-line -c outranks every config file,
# so these survive hostile or merely unusual local configuration.
GIT_CONFIG = [
    "core.hooksPath=" + os.devnull,
    "core.fsmonitor=false",
    "core.attributesFile=" + os.devnull,
    "core.autocrlf=false",
    "core.safecrlf=false",
    "core.askPass=/bin/false",
    "core.sshCommand=/bin/false",
    "credential.helper=",
    "credential.interactive=false",
    "gc.auto=0",
    "gc.autoDetach=false",
    "maintenance.auto=false",
    "submodule.recurse=false",
    "fetch.recurseSubmodules=false",
    "merge.ff=only",
    "protocol.allow=never",
    "protocol.https.allow=always",
    "http.followRedirects=false",
    "http.proxy=",
    "fetch.fsckObjects=true",
    "transfer.fsckObjects=true",
    "advice.detachedHead=false",
]


class Stop(Exception):
    def __init__(self, code, message):
        super().__init__(message)
        self.code, self.message = code, message


_ISOLATED_HOME = None


def _isolated_home():
    """An empty HOME so no credential helper or .netrc in the user's home is read."""
    global _ISOLATED_HOME
    if _ISOLATED_HOME is None:
        _ISOLATED_HOME = tempfile.mkdtemp(prefix="nvdriver-home-")
        atexit.register(shutil.rmtree, _ISOLATED_HOME, True)
    return _ISOLATED_HOME


def _env(ceiling):
    """A minimal Git environment: isolated HOME, minimal vars, no inherited GIT_*."""
    env = {
        "HOME": _isolated_home(),
        "PATH": os.environ.get("PATH", "/usr/local/bin:/usr/bin:/bin"),
        "LC_ALL": "C",
        "LANG": "C",
        "GIT_TERMINAL_PROMPT": "0",
        "GIT_CONFIG_NOSYSTEM": "1",
        "GIT_CONFIG_GLOBAL": os.devnull,
        "GIT_CONFIG_SYSTEM": os.devnull,
        "GIT_ATTR_NOSYSTEM": "1",
        "GIT_ASKPASS": "/bin/false",
        "SSH_ASKPASS": "/bin/false",
        "GIT_OPTIONAL_LOCKS": "0",
        "GIT_NO_LAZY_FETCH": "1",
        "GIT_NO_REPLACE_OBJECTS": "1",
    }
    if ceiling is not None:
        env["GIT_CEILING_DIRECTORIES"] = os.path.realpath(str(ceiling))
    return env


def _git(args, cwd, timeout=TIMEOUT, allow_file=False, ceiling=None):
    cfg = list(GIT_CONFIG)
    if allow_file:
        cfg.append("protocol.file.allow=always")
    argv = ["git"]
    for item in cfg:
        argv += ["-c", item]
    argv += args
    try:
        return subprocess.run(argv, cwd=str(cwd), env=_env(ceiling),
                              stdin=subprocess.DEVNULL, capture_output=True,
                              text=True, errors="replace", timeout=timeout)
    except FileNotFoundError:
        raise Stop(NOT_RUN, "git is not installed or not on PATH") from None
    except subprocess.TimeoutExpired:
        raise Stop(NOT_RUN, f"git timed out after {timeout}s") from None


def _out(args, cwd, allow_file=False, ceiling=None):
    cp = _git(args, cwd, allow_file=allow_file, ceiling=ceiling)
    if cp.returncode:
        # Git diagnostics can contain config keys, credential-bearing URLs and
        # local paths. Keep the failure useful without relaying any of them.
        raise Stop(FAIL, f"git {args[0]} failed; checkout left unchanged")
    return cp.stdout


def parse_remote(output):
    """Return (short default branch, tip SHA) from `ls-remote --symref URL HEAD`."""
    branch = tip = None
    for line in output.splitlines():
        head, sep, ref = line.partition("\t")
        if not sep or ref.strip() != "HEAD":
            continue
        if head.startswith("ref: "):
            branch = head[5:].strip()
        elif SHA_RE.fullmatch(head):
            tip = head
    if branch is None or tip is None:
        raise Stop(FAIL, "live upstream HEAD has no symbolic branch and 40-hex tip")
    # A hostile or broken upstream controls these bytes; never echo them.
    if not branch.startswith("refs/heads/"):
        raise Stop(FAIL, "upstream HEAD is symbolic to a non-branch ref, not a branch")
    name = branch[len("refs/heads/"):]
    if not BRANCH_RE.fullmatch(name) or name.startswith("-"):
        raise Stop(FAIL, "upstream default branch name is not a plain short name")
    return name, tip


def remote_head(timeout=TIMEOUT):
    """Query the canonical URL literally, from a scratch directory outside any repo."""
    with tempfile.TemporaryDirectory(prefix="nvdriver-remote-") as scratch:
        cp = _git(["ls-remote", "--symref", CANONICAL_URL, "HEAD"],
                  scratch, timeout=timeout, ceiling=scratch)
    if cp.returncode:
        raise Stop(NOT_RUN, f"live upstream query to {CANONICAL_URL} failed")
    return parse_remote(cp.stdout)


def _local_config(source):
    """Read effective local entries, preserving case in remote subsections."""
    cp = _git(["config", "--includes", "--local", "--list", "-z"], source)
    if cp.returncode:
        raise Stop(FAIL, "cannot read local git config")
    entries = []
    for record in cp.stdout.split("\0"):
        if record:
            key, _, value = record.partition("\n")
            entries.append((key.strip(), value))
    return entries


def _check_config(entries):
    for original_key, value in entries:
        key = original_key.lower()
        if (key.startswith(DANGEROUS_CONFIG_PREFIXES)
                or key in DANGEROUS_CONFIG_KEYS
                or key.endswith(DANGEROUS_CONFIG_SUFFIXES)):
            # Even a key can contain credentials (url.<base>.insteadOf) or a
            # private path, so identify only the general unsafe category.
            raise Stop(FAIL, "unsafe local git config can redirect, execute or alter "
                             "the fast-forward; a canonical checkout must not set it")
        if key == "remote.origin.promisor" and value.strip().lower() == "true":
            raise Stop(FAIL, "partial-clone checkout is not supported")


def _check_origin(entries):
    # Git preserves the case of a remote subsection name, so the required name
    # is exactly lowercase "origin": remote.Origin is a different remote and
    # must never be folded into origin. Any setting, not just .url, proves a
    # remote exists. Never echo a name: it could be a local path, and a URL may
    # embed credentials.
    remotes = set()
    for key, _ in entries:
        if not key.startswith("remote."):
            continue
        name, sep, _setting = key[len("remote."):].rpartition(".")
        if sep and name:
            remotes.add(name)
    if remotes != {"origin"}:
        raise Stop(FAIL, "a canonical checkout must have exactly one remote named origin")
    urls = {value for key, value in entries if key == "remote.origin.url"}
    if urls != {CANONICAL_URL}:
        raise Stop(FAIL, "origin must have exactly the canonical URL")


def preflight(source, branch=None, expect_head=None):
    """Validate the dedicated checkout without changing it; return (HEAD, branch)."""
    src = Path(source)
    if not src.is_dir():
        raise Stop(FAIL, "source checkout is not a directory")
    top = _out(["rev-parse", "--show-toplevel"], src).strip()
    if os.path.realpath(top) != os.path.realpath(src):
        raise Stop(FAIL, "source is not the root of its checkout")
    gitdir = _out(["rev-parse", "--absolute-git-dir"], src).strip()
    if os.path.realpath(gitdir) != os.path.join(os.path.realpath(src), ".git"):
        raise Stop(FAIL, "source is not a dedicated checkout")
    if _out(["rev-parse", "--is-shallow-repository"], src).strip() != "false":
        raise Stop(FAIL, "source is a shallow checkout; a canonical checkout must be full")
    sym = _git(["symbolic-ref", "-q", "HEAD"], src)
    if sym.returncode == 1:
        raise Stop(FAIL, "source HEAD is detached; the default branch must be checked out")
    if sym.returncode:
        raise Stop(FAIL, "cannot read checkout HEAD state")
    ref = sym.stdout.strip()
    if not ref.startswith("refs/heads/"):
        raise Stop(FAIL, "source HEAD does not point at a branch")
    local_branch = ref[len("refs/heads/"):]
    if branch is not None and local_branch != branch:
        raise Stop(FAIL, f"source has a branch checked out that is not the live default {branch!r}")
    entries = _local_config(src)
    _check_config(entries)
    _check_origin(entries)
    sparse = _git(["config", "--local", "--bool", "--get", "core.sparseCheckout"], src)
    if sparse.returncode == 0 and sparse.stdout.strip() == "true":
        raise Stop(FAIL, "source uses a sparse checkout; a canonical checkout must be complete")
    if sparse.returncode not in (0, 1):
        raise Stop(FAIL, "cannot read sparse-checkout state")
    for name in IN_PROGRESS:
        path = _out(["rev-parse", "--path-format=absolute", "--git-path", name], src).strip()
        if os.path.lexists(path):
            raise Stop(FAIL, f"source has an in-progress operation ({name}); finish or remove it first")
    dirty = _out(["status", "--porcelain=v1", "--untracked-files=all",
                  "--ignored=matching", "--ignore-submodules=none"], src).splitlines()
    if dirty:
        # status paths are local filenames; report only the count.
        raise Stop(FAIL, f"source is not clean ({len(dirty)} path(s)); commit or remove them first")
    # status hides these: a lowercase index tag is assume-unchanged, "S" is
    # skip-worktree. Either can carry an edit Git would not report as dirty.
    hidden = [entry for entry in _out(["ls-files", "-v", "-z"], src).split("\0")
              if entry and (entry[0].islower() or entry[0] == "S")]
    if hidden:
        raise Stop(FAIL, f"source marks {len(hidden)} tracked path(s) assume-unchanged or "
                         "skip-worktree; a canonical checkout must track every file")
    head = _out(["rev-parse", "--verify", "HEAD^{commit}"], src).strip()
    if expect_head is not None and head != expect_head:
        # Report only the SHAs; the checkout path is local and must not leak.
        raise Stop(FAIL, f"HEAD moved to {head} (expected {expect_head})")
    return head, local_branch


@contextmanager
def scratch_checkout(source):
    """A temporary bare repo that reads the checkout's objects through alternates."""
    objects = _out(["rev-parse", "--path-format=absolute", "--git-path", "objects"],
                   source).strip()
    with tempfile.TemporaryDirectory(prefix="nvdriver-fetch-") as tmp:
        repo = Path(tmp) / "upstream.git"
        _out(["init", "-q", "--bare", str(repo)], tmp, ceiling=tmp)
        info = repo / "objects" / "info"
        info.mkdir(parents=True, exist_ok=True)
        (info / "alternates").write_text(objects + "\n", encoding="utf-8")
        yield repo


def fetch_upstream(scratch, branch, timeout=TIMEOUT):
    """Fetch the full default branch from the literal canonical URL into scratch."""
    spec = f"refs/heads/{branch}:refs/nvdriver/upstream"
    cp = _git(["fetch", "--no-tags", "--no-prune", "--no-write-fetch-head",
               CANONICAL_URL, spec], scratch, timeout=timeout, ceiling=scratch)
    if cp.returncode:
        raise Stop(NOT_RUN, f"fetch of {branch!r} from {CANONICAL_URL} failed")
    return _out(["rev-parse", "--verify", "refs/nvdriver/upstream^{commit}"],
                scratch, ceiling=scratch).strip()


def transfer_objects(source, scratch, branch):
    """Transfer objects only, then guard the remote-tracking ref update.

    The old tracking OID is resolved and ancestry-checked before the fetch, so a
    rewind is refused before anything moves. The fetch writes objects only (no
    destination refspec: a plain refspec can move a tracking ref non-fast-forward
    even without a leading '+'). The ref is then advanced by an explicit
    update-ref compare-and-swap from that old OID, so a concurrent move or
    replacement fails instead of being overwritten. --no-deref writes the ref path
    itself, so a symbolic tracking ref cannot redirect the write into a branch.
    """
    tracking = f"refs/remotes/origin/{branch}"
    sym = _git(["symbolic-ref", "-q", tracking], source)
    if sym.returncode == 0:
        raise Stop(FAIL, "origin tracking ref is symbolic; refusing to update it")
    if sym.returncode != 1:
        raise Stop(FAIL, "cannot inspect origin tracking ref")
    resolved = _git(["rev-parse", "--verify", "--quiet", tracking + "^{commit}"], source)
    if resolved.returncode not in (0, 1):
        raise Stop(FAIL, "cannot resolve origin tracking ref")
    old = resolved.stdout.strip()
    if old and not SHA_RE.fullmatch(old):
        raise Stop(FAIL, "origin tracking ref is not a commit")
    new = _out(["rev-parse", "--verify", "refs/nvdriver/upstream^{commit}"],
               scratch, ceiling=scratch).strip()
    if old and not is_ancestor(scratch, old, new):
        raise Stop(FAIL, "origin tracking ref would rewind or diverge; "
                         "checkout and tracking left unchanged")
    _out(["fetch", "--no-tags", "--no-prune", "--no-write-fetch-head",
          str(scratch), "refs/nvdriver/upstream"], source, allow_file=True)
    # An empty old OID explicitly means "must not exist". Any concurrent move
    # or replacement fails the compare-and-swap instead of being overwritten.
    cp = _git(["update-ref", "--no-deref", tracking, new, old], source)
    if cp.returncode:
        raise Stop(FAIL, "origin tracking ref changed concurrently or is unsafe; "
                         "checkout left unchanged")


def is_ancestor(source, old, new):
    cp = _git(["merge-base", "--is-ancestor", old, new], source)
    if cp.returncode == 1:
        return False
    if cp.returncode:
        raise Stop(FAIL, "cannot compare checkout and upstream ancestry")
    return True


def fast_forward(source, old, new):
    """Fast-forward only. Refuses anything but a strict ancestor move."""
    _out(["merge", "--ff-only", "--no-edit", "--no-overwrite-ignore",
          "--no-autostash", new], source)
    head = _out(["rev-parse", "--verify", "HEAD^{commit}"], source).strip()
    if head != new:
        raise Stop(FAIL, f"fast-forward left HEAD at {head}, expected {new}")


def default_source():
    override = os.environ.get("NVDRIVER_SOURCE", "").strip()
    return Path(override).expanduser() if override else Path.home() / "nvdriver"


class _Parser(argparse.ArgumentParser):
    def error(self, message):
        raise Stop(FAIL, f"usage: {message}")


def main(argv=None):
    parser = _Parser(description="Refresh and validate the canonical nvdriver checkout.")
    parser.add_argument("--source",
                        help="nvdriver checkout (default: $NVDRIVER_SOURCE or ~/nvdriver)")
    parser.add_argument("--verify-only", action="store_true",
                        help="query live identity, change nothing, fail on drift")
    parser.add_argument("--expect", metavar="SHA",
                        help="require this exact run-start identity (implies --verify-only)")
    try:
        args = parser.parse_args(argv)
        if args.expect is not None and not SHA_RE.fullmatch(args.expect):
            raise Stop(FAIL, "--expect must be 40 lowercase hex characters")
        source = Path(os.path.abspath(
            Path(args.source).expanduser() if args.source else default_source()))
        verify = args.verify_only or args.expect is not None

        branch, tip = remote_head()
        head, _ = preflight(source, branch)

        if verify:
            if args.expect is not None and tip != args.expect:
                raise Stop(FAIL, f"live upstream tip {tip} is not expected {args.expect}")
            if head != tip:
                raise Stop(FAIL, f"local HEAD {head} has drifted from live upstream tip {tip}")
            tail = (f" matches expected {tip}" if args.expect is not None else " verified")
            print(f"PASS nvdriver {branch} {tip}{tail}")
            return PASS

        if head == tip:
            print(f"PASS nvdriver {branch} {tip} up to date")
            return PASS

        with scratch_checkout(source) as scratch:
            fetched = fetch_upstream(scratch, branch)
            if fetched != tip:
                raise Stop(FAIL, f"upstream changed mid-run: queried {tip}, fetched "
                                 f"{fetched}; checkout left untouched")
            # The scratch repo borrows the checkout's objects, so both the local
            # HEAD and the fetched tip resolve even when the checkout is behind.
            if not is_ancestor(scratch, head, tip):
                raise Stop(FAIL, f"local HEAD {head} is not an ancestor of live upstream tip "
                                 f"{tip}; refusing to change the checkout")
            preflight(source, branch, expect_head=head)
            transfer_objects(source, scratch, branch)

        _out(["cat-file", "-e", tip + "^{commit}"], source)
        # Re-check immediately before the fast-forward: the transfer must not have
        # switched the branch or left tracked work behind.
        preflight(source, branch, expect_head=head)
        fast_forward(source, head, tip)
        preflight(source, branch, expect_head=tip)

        after_branch, after_tip = remote_head()
        if (after_branch, after_tip) != (branch, tip):
            raise Stop(FAIL, f"upstream changed mid-run: checkout advanced to {tip}, "
                             f"upstream is now {after_tip} on {after_branch}")
        print(f"PASS nvdriver {branch} {tip} advanced from {head}")
        return PASS
    except Stop as exc:
        label = "FAIL" if exc.code == FAIL else "NOT_RUN"
        print(f"{label}: {exc.message}", file=sys.stderr)
        return exc.code


if __name__ == "__main__":
    sys.exit(main())
