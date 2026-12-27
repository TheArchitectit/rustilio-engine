#!/usr/bin/env python3
"""slice_ledger.py: one shared claims ledger for numbered slices (slice-ledger/v1).

The lock is git itself. Every write builds a commit on the fetched tip of the
`slice-ledger` branch and does a plain push. If someone else pushed first the
push is rejected as non-fast-forward; we refetch, re-validate and retry. This
file never force-pushes and never touches your working tree or index.

Exit codes: 0 ok | 1 refused or gate FAIL | 2 usage | 3 gate NOT_RUN
            10 already held | 11 dependency or blocker unmet
            12 remote unreachable or push refused (fail closed) | 13 lost race
"""
import argparse, datetime, json, os, random, signal, subprocess, sys, tempfile, time, uuid

VERSION = "slice-ledger/v1"
BRANCH = "slice-ledger"
REGISTRY = "openspec/slices/registry.jsonl"
STALE_HOURS = 48          # PROPOSED default, not final
RETRIES = 5
FMT = "%Y-%m-%dT%H:%M:%SZ"


class Refused(Exception):
    def __init__(self, code, msg):
        super().__init__(msg)
        self.code = code


def now():
    fake = os.environ.get("SLICE_LEDGER_TEST_NOW")  # tests only; `check` rejects future events
    if fake:
        return datetime.datetime.strptime(fake, FMT)
    return datetime.datetime.now(datetime.timezone.utc).replace(tzinfo=None, microsecond=0)


def git(*args, data=None, env=None, ok=True):
    p = subprocess.run(["git"] + list(args), input=data, capture_output=True, text=True,
                       env=dict(os.environ, **(env or {})))
    if ok and p.returncode:
        raise Refused(12, "git %s failed: %s" % (args[0], p.stderr.strip()[:300]))
    return p


class Ledger:
    def __init__(self, a):
        self.remote, self.default = a.remote, a.default_branch
        self.registry_ref = a.registry_ref or "%s/%s" % (a.remote, a.default_branch)
        self.tracking = "refs/remotes/%s/%s" % (a.remote, BRANCH)
        self.path = a.registry

    # ---------- reading ----------
    def fetch(self):
        git("fetch", "--quiet", self.remote,
            "+refs/heads/*:refs/remotes/%s/*" % self.remote)

    def tip(self):
        out = git("ls-remote", "--heads", self.remote, BRANCH).stdout.split()
        if not out:
            return None
        git("fetch", "--quiet", self.remote, "+refs/heads/%s:%s" % (BRANCH, self.tracking))
        return git("rev-parse", self.tracking).stdout.strip()

    def registry(self):
        p = git("show", "%s:%s" % (self.registry_ref, self.path), ok=False)
        if p.returncode:
            return None
        reg = {}
        for line in p.stdout.splitlines():
            if line.strip():
                r = json.loads(line)
                if r["id"] in reg:
                    raise Refused(1, "duplicate slice id %s in registry" % r["id"])
                reg[r["id"]] = r
        return reg

    def events(self, tip, sid):
        p = git("show", "%s:events/%s.jsonl" % (tip, sid), ok=False)
        return [json.loads(l) for l in p.stdout.splitlines() if l.strip()] if not p.returncode else []

    def states(self, tip, reg):
        out = {}
        for sid, r in reg.items():
            st = baseline(r)
            for e in self.events(tip, sid):
                apply_event(st, e)
            out[sid] = st
        return out

    # ---------- writing ----------
    def write(self, tip, reg, sid, event, message):
        states = self.states(tip, reg) if tip else {k: baseline(v) for k, v in reg.items()}
        files = {}
        if sid:
            apply_event(states[sid], event)
            old = git("show", "%s:events/%s.jsonl" % (tip, sid), ok=False)
            files["events/%s.jsonl" % sid] = (old.stdout if not old.returncode else "") + \
                json.dumps(event, sort_keys=True) + "\n"
        files["BOARD.md"] = board(reg, states)
        with tempfile.TemporaryDirectory() as tmp:
            env = {"GIT_INDEX_FILE": os.path.join(tmp, "index")}
            if tip:
                git("read-tree", tip, env=env)
            for path, text in files.items():
                blob = git("hash-object", "-w", "--stdin", data=text).stdout.strip()
                git("update-index", "--add", "--cacheinfo", "100644,%s,%s" % (blob, path), env=env)
            tree = git("write-tree", env=env).stdout.strip()
        parent = ["-p", tip] if tip else []
        return git("commit-tree", tree, *parent, "-m", message).stdout.strip()

    def transact(self, sid, build):
        """build(state, states, reg) -> event. Re-run from scratch after every rejected push."""
        self.fetch()
        moved = False
        for _ in range(RETRIES):
            reg = self.registry()
            if reg is None:
                raise Refused(3, "no registry at %s:%s" % (self.registry_ref, self.path))
            tip = self.tip()
            if tip is None:
                raise Refused(12, "ledger branch missing on %s; run init once" % self.remote)
            key = resolve(reg, sid)
            states = self.states(tip, reg)
            event = build(states[key], states, reg, key)
            commit = self.write(tip, reg, key, event, "%s %s by %s" % (event["type"], key, event["agent"]))
            p = git("push", "--quiet", self.remote, "%s:refs/heads/%s" % (commit, BRANCH), ok=False)
            if not p.returncode:
                return key, event
            moved = moved or self.tip() != tip
            time.sleep(random.uniform(0.2, 1.5))
        if moved:
            raise Refused(13, "ledger kept moving, %d pushes rejected; nothing was claimed" % RETRIES)
        raise Refused(12, "push refused: " + p.stderr.strip()[:300])


def baseline(r):
    b = r.get("baseline") or {}
    return {"state": b.get("state", "proposed"), "holder": None, "claim": None, "job": None,
            "since": None, "last": None, "commit": b.get("commit"), "prior": None,
            "evidence": b.get("evidence", []), "note": b.get("note")}


def age_hours(stamp, at):
    return (at - datetime.datetime.strptime(stamp, FMT)).total_seconds() / 3600.0


def apply_event(st, e):
    """The whole state machine. Raises on any illegal transition."""
    t, s = e["type"], st["state"]
    mine = e.get("claim") == st["claim"]

    def need(cond, why):
        if not cond:
            raise Refused(1, "%s %s: %s" % (e["slice"], t, why))

    if t == "claim":
        if s != "proposed":
            raise Refused(10, "%s is %s, held by %s (job %s)" % (e["slice"], s, st["holder"], st["job"]))
        st.update(state="claimed", holder=e["agent"], claim=e["claim"], job=e.get("job"), since=e["ts"])
    elif t == "heartbeat":
        need(s in ("claimed", "blocked") and mine, "not your live claim")
    elif t == "submit":
        need(s == "claimed" and mine, "not your live claim")
        need(e.get("commit") and e.get("evidence"), "needs commit and evidence")
        st.update(state="in_review", commit=e["commit"], evidence=e["evidence"])
    elif t == "accept":
        need(s == "in_review", "not in review")
        need(e["agent"] != st["holder"], "reviewer must differ from holder")
        need(e.get("note"), "needs reviewer note")
        st.update(state="accepted", note=e["note"], commit=e["commit"])
    elif t == "reject":
        need(s == "in_review", "not in review")
        need(e["agent"] != st["holder"] and e.get("reason"), "needs another reviewer and a reason")
        st.update(state="claimed")
    elif t == "block":
        need(s in ("claimed", "in_review") and mine, "not your live claim")
        need(e.get("reason"), "needs a named blocker, owner and expiry")
        st.update(state="blocked", prior=s)
    elif t == "unblock":
        need(s == "blocked" and mine, "not your blocked claim")
        st.update(state=st["prior"])
    elif t == "release":
        need(s in ("claimed", "blocked"), "nothing to release")
        if not mine:
            need(age_hours(st["last"], datetime.datetime.strptime(e["ts"], FMT)) >= STALE_HOURS,
                 "not yours and not stale")
        need(e.get("reason"), "needs a reason")
        st.update(state="proposed", holder=None, claim=None, job=None, since=None)
    elif t == "reopen":
        need(s == "accepted" and e.get("reason"), "needs an accepted slice and a reason")
        st.update(state="proposed", holder=None, claim=None, job=None, since=None, commit=None)
    else:
        raise Refused(1, "unknown event %s" % t)
    st["last"] = e["ts"]


def resolve(reg, sid):
    if sid in reg:
        return sid
    for k, r in reg.items():
        if r.get("alias") == sid:
            return k
    raise Refused(2, "no slice %s in registry" % sid)


def unmet(reg, states, key):
    r = reg[key]
    return [d for d in r.get("depends_on", []) if states[d]["state"] != "accepted"] + r.get("blocked_on", [])


def ready(reg, states):
    return [k for k in reg if states[k]["state"] == "proposed" and not unmet(reg, states, k)]


def board(reg, states):
    rows = ["# Slice board (generated by %s; do not edit)" % VERSION, "",
            "| Slice | Alias | State | Holder | Job | Since (UTC) | Waiting on |",
            "| --- | --- | --- | --- | --- | --- | --- |"]
    for k, r in reg.items():
        st = states[k]
        wait = ", ".join(unmet(reg, states, k)) if st["state"] == "proposed" else ""
        rows.append("| %s | %s | %s | %s | %s | %s | %s |" % (
            k, r.get("alias", ""), st["state"], st["holder"] or "", st["job"] or "", st["since"] or "", wait))
    return "\n".join(rows) + "\n"


def line(reg, states, key):
    st, at = states[key], now()
    s = "%s %s %s" % (key, reg[key].get("alias", ""), st["state"])
    if st["holder"]:
        s += " by %s job=%s, last activity %.1fh ago" % (st["holder"], st["job"] or "-", age_hours(st["last"], at))
        if st["state"] in ("claimed", "blocked") and age_hours(st["last"], at) >= STALE_HOURS:
            s += " STALE"
    elif unmet(reg, states, key) and st["state"] == "proposed":
        s += " waiting on " + ", ".join(unmet(reg, states, key))
    return s


# ---------- claim handle kept inside .git, never committed ----------
def handle_path(key):
    d = os.path.join(git("rev-parse", "--absolute-git-dir").stdout.strip(), "slice-claims")
    os.makedirs(d, exist_ok=True)
    return os.path.join(d, key)


def my_claim(a, key):
    if a.claim:
        return a.claim
    try:
        with open(handle_path(key)) as f:
            return f.read().strip()
    except OSError:
        return None


def ev(a, key, type_, **extra):
    e = {"type": type_, "slice": key, "agent": a.agent, "ts": now().strftime(FMT)}
    e.update({k: v for k, v in extra.items() if v})
    return e


def do_claim(led, a):
    cid = uuid.uuid4().hex[:12]

    def build(st, states, reg, key):
        if st["state"] != "proposed":
            raise Refused(10, line(reg, states, key))
        missing = unmet(reg, states, key)
        if missing:
            raise Refused(11, "%s blocked, waiting on %s" % (key, ", ".join(missing)))
        return ev(a, key, "claim", claim=cid, operator=a.operator, job=a.job)

    key, _ = led.transact(a.slice, build)
    with open(handle_path(key), "w") as f:
        f.write(cid)
    return key, cid


def change(led, a, type_, **extra):
    def build(st, states, reg, key):
        fields = dict(extra, claim=my_claim(a, key))
        if type_ in ("accept", "reject", "reopen"):
            fields.pop("claim")
        if type_ in ("submit", "accept"):
            sha = git("rev-parse", "--verify", (fields.get("commit") or "HEAD") + "^{commit}").stdout.strip()
            fields["commit"] = sha
            where = "%s/%s" % (led.remote, reg[key].get("integration", led.default))
            if type_ == "submit" and not git("branch", "-r", "--contains", sha).stdout.strip():
                raise Refused(1, "commit %s is not pushed" % sha[:8])
            if type_ == "accept":
                if git("merge-base", "--is-ancestor", sha, where, ok=False).returncode:
                    raise Refused(1, "commit %s is not on %s yet" % (sha[:8], where))
                for path in [fields.get("note")] + st["evidence"]:
                    if not path or git("cat-file", "-e", "%s:%s" % (sha, path), ok=False).returncode:
                        raise Refused(1, "%s does not exist at %s" % (path, sha[:8]))
        return ev(a, key, type_, **fields)

    return led.transact(a.slice, build)


def handed_in(led, key, cid):
    """True once the job itself has submitted the slice under this claim."""
    led.fetch()
    st = led.states(led.tip(), led.registry())[key]
    return st["claim"] == cid and st["state"] in ("in_review", "accepted")


def do_run(led, a):
    """Claim, run a command under the claim, then release or submit. For cron jobs."""
    cmd = a.cmd[1:] if a.cmd[:1] == ["--"] else a.cmd
    if not cmd:
        raise Refused(2, "run needs: -- command ...")
    try:
        key, cid = do_claim(led, a)
    except Refused as exc:
        print("SLICE %s job=%s NOT STARTED (exit %d): %s" % (a.slice, a.job, exc.code, exc))
        return exc.code
    a.slice, a.claim = key, cid
    log = a.log or os.path.join(tempfile.gettempdir(), "slice-%s-%s.log" % (key, cid))

    def stop(signum, frame):
        raise KeyboardInterrupt

    signal.signal(signal.SIGTERM, stop)
    rc, why, child = 1, "wrapper interrupted", None
    try:
        with open(log, "a") as out:
            child = subprocess.Popen(cmd, stdout=out, stderr=subprocess.STDOUT, preexec_fn=os.setpgrp,
                                     env=dict(os.environ, SLICE_ID=key, SLICE_CLAIM=cid, SLICE_AGENT=a.agent))
            beat, submitted = time.time(), False
            while child.poll() is None:
                time.sleep(1)
                if not submitted and time.time() - beat >= a.heartbeat_minutes * 60:
                    beat = time.time()
                    try:
                        change(led, a, "heartbeat")
                    except Refused as exc:
                        if exc.code == 1:
                            submitted = handed_in(led, key, cid)
                            if not submitted:      # released or taken: stop working
                                raise
                        print("heartbeat not sent: %s" % exc, file=sys.stderr)
        rc, why = child.returncode, "command exit %d" % child.returncode
    except KeyboardInterrupt:
        rc = 143
    except Refused as exc:
        rc, why = exc.code, "claim lost: %s" % exc
    finally:
        if child and child.poll() is None:
            os.killpg(child.pid, signal.SIGKILL)
    try:
        if handed_in(led, key, cid):
            pass
        elif rc == 0 and a.on_success == "submit":
            change(led, a, "submit", commit="HEAD", evidence=a.evidence)
        else:
            change(led, a, "release", reason="job %s: %s" % (a.job, why))
    except Refused as exc:
        print("SLICE %s job=%s: work ended (%s) but ledger update FAILED: %s. Log: %s" % (key, a.job, why, exc, log))
        return rc or exc.code
    print("NO_REPLY" if rc == 0 else "SLICE %s job=%s FAILED: %s. Claim released. Log: %s" % (key, a.job, why, log))
    return rc


def check(led):
    """Gate. Replays the ledger; 0 OK, 1 FAIL, 3 NOT_RUN (only when there is no registry)."""
    def report(result, detail):
        print("gate-report: slice-ledger %s \u2014 %s" % (result, detail))

    try:
        led.fetch()
        reg = led.registry()
        if reg is None:
            report("NOT_RUN", "0 checked; no slice registry")
            return 3
        tip = led.tip()
        if tip is None:
            raise Refused(1, "registry exists but ledger branch is missing")
        if git("rev-parse", "--is-shallow-repository").stdout.strip() == "true":
            raise Refused(1, "shallow clone; check out with full history")
        findings = []
        for k, r in reg.items():
            findings += ["%s depends on unknown %s" % (k, d) for d in r.get("depends_on", []) if d not in reg]
        files = git("ls-tree", "-r", "--name-only", tip, "events").stdout.split()
        findings += ["%s: slice removed from registry" % f for f in files if f[7:-6] not in reg]
        events = []
        for k in reg:
            events += [(e["ts"], k, i, e) for i, e in enumerate(led.events(tip, k))]
        # replay in ledger commit order so dependency state is what it was at claim time
        order = git("log", "--reverse", "--format=%H", tip).stdout.split()
        states = {k: baseline(v) for k, v in reg.items()}
        seen = {}
        for c in order:
            if len(git("rev-list", "--parents", "-n1", c).stdout.split()) > 2:
                findings.append("ledger has a merge commit %s" % c[:8])
            changed = git("diff-tree", "--root", "--no-commit-id", "--name-only", "-r", c, "--", "events").stdout.split()
            for f in changed:
                k = f[7:-6]
                got = led.events(c, k)
                old = seen.get(k, [])
                if got[:len(old)] != old:
                    findings.append("%s: history rewritten in %s" % (k, c[:8]))
                seen[k] = got
                for e in got[len(old):]:
                    if k not in reg:
                        continue
                    if e["type"] == "claim" and unmet(reg, states, k):
                        findings.append("%s claimed with unmet %s" % (k, unmet(reg, states, k)))
                    if age_hours(e["ts"], now()) < -0.25:
                        findings.append("%s: event dated in the future" % k)
                    try:
                        apply_event(states[k], e)
                    except Refused as exc:
                        findings.append(str(exc))
        for k, st in states.items():
            if st["state"] == "accepted":
                where = "%s/%s" % (led.remote, reg[k].get("integration", led.default))
                if not st["commit"] or git("merge-base", "--is-ancestor", st["commit"], where, ok=False).returncode:
                    findings.append("%s: accepted commit not on %s" % (k, where))
                elif not st["note"] or git("cat-file", "-e", "%s:%s" % (st["commit"], st["note"]), ok=False).returncode:
                    findings.append("%s: reviewer note missing at accepted commit" % k)
        for f in findings:
            print("[slice-ledger] " + f, file=sys.stderr)
        report("FAIL" if findings else "OK", "%d checked; %d finding(s); tip %s" % (len(reg) + len(events), len(findings), tip[:12]))
        return 1 if findings else 0
    except (Refused, ValueError, KeyError) as exc:
        report("FAIL", "0 checked; %s" % exc)
        return 1


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--remote", default="origin")
    ap.add_argument("--default-branch", default="main")
    ap.add_argument("--registry-ref", help="read the registry from this ref (CI: HEAD)")
    ap.add_argument("--registry", default=REGISTRY, help="registry path inside the repo")
    sub = ap.add_subparsers(dest="command", required=True)
    for name in ("init", "next", "check"):
        sub.add_parser(name)
    for name in ("status", "board"):
        p = sub.add_parser(name)
        p.add_argument("slice", nargs="?")
        p.add_argument("--json", action="store_true")
    for name in ("claim", "heartbeat", "submit", "accept", "reject", "block", "unblock", "release", "reopen", "run"):
        p = sub.add_parser(name)
        p.add_argument("slice")
        p.add_argument("--agent", default=os.environ.get("SLICE_AGENT"))
        p.add_argument("--claim", default=os.environ.get("SLICE_CLAIM"))
        if name in ("claim", "run"):
            p.add_argument("--operator")
            p.add_argument("--job", required=name == "run")
        if name in ("submit", "accept"):
            p.add_argument("--commit", default="HEAD")
        if name in ("submit", "run"):
            p.add_argument("--evidence", nargs="+", required=name == "submit")
        if name == "accept":
            p.add_argument("--note", required=True)
        if name in ("reject", "block", "release", "reopen"):
            p.add_argument("--reason", required=True)
        if name == "run":
            p.add_argument("--heartbeat-minutes", type=float, default=15)
            p.add_argument("--on-success", choices=("release", "submit"), default="release")
            p.add_argument("--log")
    argv = list(sys.argv[1:] if argv is None else argv)
    tail = []
    if "--" in argv:
        i = argv.index("--")
        argv, tail = argv[:i], argv[i + 1:]
    a = ap.parse_args(argv)
    a.cmd = tail
    led = Ledger(a)
    c = a.command
    try:
        if c == "check":
            return check(led)
        if hasattr(a, "agent") and not a.agent:
            raise Refused(2, "need --agent (or SLICE_AGENT)")
        if c == "init":
            led.fetch()
            reg = led.registry()
            if reg is None:
                raise Refused(3, "commit the registry to the default branch first")
            if led.tip():
                print("ledger already initialised")
                return 0
            commit = led.write(None, reg, None, None, "init slice ledger")
            git("push", "--quiet", led.remote, "%s:refs/heads/%s" % (commit, BRANCH))
            print("ledger initialised")
        elif c in ("status", "board", "next"):
            led.fetch()
            reg, tip = led.registry(), led.tip()
            if reg is None or tip is None:
                raise Refused(3 if reg is None else 12, "no registry" if reg is None else "no ledger")
            states = led.states(tip, reg)
            if c == "next":
                print("\n".join(line(reg, states, k) for k in ready(reg, states)) or "nothing is claimable")
            elif a.json:
                keys = [resolve(reg, a.slice)] if a.slice else list(reg)
                print(json.dumps({k: dict(states[k], alias=reg[k].get("alias")) for k in keys}, indent=2))
            elif a.slice:
                print(line(reg, states, resolve(reg, a.slice)))
            elif c == "board":
                print(board(reg, states), end="")
            else:
                print("\n".join(line(reg, states, k) for k in reg if states[k]["holder"] and states[k]["state"] != "accepted") or "no live claims")
        elif c == "claim":
            key, cid = do_claim(led, a)
            print("claimed %s (claim %s)" % (key, cid))
        elif c == "run":
            return do_run(led, a)
        else:
            extra = {n: getattr(a, n, None) for n in ("commit", "evidence", "note", "reason")}
            key, _ = change(led, a, c, **{k: v for k, v in extra.items() if v})
            print("%s %s ok" % (c, key))
        return 0
    except Refused as exc:
        print("refused: %s" % exc, file=sys.stderr)
        return exc.code


if __name__ == "__main__":
    sys.exit(main())
