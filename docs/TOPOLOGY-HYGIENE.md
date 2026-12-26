# Topology hygiene gate

A secret scanner catches credentials. It says nothing about a runner name, a
host label, an overlay network address or an internal DNS name, and those map
your environment just as well. `scripts/topology_hygiene.py` fails when
committed content matches a deny-list your organization writes.

## Write your deny-list

```json
{
  "version": 1,
  "rules": [
    {"id": "runner", "type": "literal", "values": ["runner-01", "runner-02"]},
    {"id": "host", "type": "regex", "values": ["build-node-[0-9]+"],
     "examples": ["build-node-7"]},
    {"id": "private-net", "type": "cidr", "values": ["192.0.2.0/24"]},
    {"id": "internal-dns", "type": "dns_suffix", "values": ["example.internal"]}
  ]
}
```

| Type | Matches |
|---|---|
| `literal` | The text, any case, not inside a longer letter or digit run. |
| `regex` | A Python regular expression, any case. `examples` are required. |
| `cidr` | Any IPv4 or IPv6 address inside the range. Writing the range itself (`192.0.2.0/24`) is not a finding. |
| `dns_suffix` | Any name under the suffix; a dotted suffix also matches on its own. |

Rules are checked when loaded. A regex that does not compile, matches the empty
string, or does not match its own examples stops the gate. So does an empty
list. Rule ids appear in CI logs, so keep them generic.

## Where the list lives

The list is itself a map of your network.

- **Public repository:** keep it outside the tree. Point `--denylist` or
  `TOPOLOGY_DENYLIST` at it, and set `TOPOLOGY_EXTERNAL_ONLY=1` so an in-tree
  list is refused. The CI templates take it from a CI secret.
- **Private repository:** you may commit `.guardrails/topology-denylist.json`.
  That one file is excluded from the scan. Remove it, and its history, before
  the repository is ever made public.

Keep the master copy in one private place and push it to each repository.

## Run it

```bash
python3 scripts/topology_hygiene.py --check-config       # list is valid
python3 scripts/topology_hygiene.py --tree               # tracked files
python3 scripts/topology_hygiene.py --staged             # before a commit
python3 scripts/topology_hygiene.py --range BASE..HEAD   # what a push adds
python3 scripts/topology_hygiene.py --all                # every commit and tag
python3 scripts/topology_hygiene.py --self-test          # the gate can fail
```

| Exit | Meaning |
|---|---|
| 0 | Clean. The only pass. |
| 1 | Findings. |
| 2 | Unusable: no list, bad list, shallow clone, not a repository. |
| 3 | Nothing was scanned. |

Output names the rule, path, line and commit. The matched value is never
printed.

## Roll it into a repository

1. Run `--all` first. It shows what is already in history.
2. Clean the current tree, or the gate is red from the first push. Deciding
   whether to rewrite history is a separate step, and it has to happen before a
   repository with old matches goes public.
3. Copy `scripts/topology_hygiene.py`, `tests/test_topology_hygiene.py` and
   `.github/workflows/topology-hygiene.yml`.
4. Store the list as the Actions secret, from outside the repository:

   ```bash
   gh secret set TOPOLOGY_DENYLIST < /path/outside/the/repo/denylist.json
   ```

5. If the job should run on your own runner, set the label as a repository
   variable, so no runner name sits in the tree:

   ```bash
   gh variable set TOPOLOGY_RUNNER --body your-runner-label
   ```

   Keep the workflow on `push` and manual triggers. A public repository with a
   self-hosted runner must also require approval for all outside contributors'
   workflows, because a fork can add its own trigger.
6. Stop matches before they are committed with two git hooks:

   ```bash
   export TOPOLOGY_DENYLIST=/path/outside/the/repo/denylist.json
   python3 scripts/topology_hygiene.py --staged               # pre-commit
   python3 scripts/topology_hygiene.py --message-file "$1"    # commit-msg
   ```

## What it cannot do

- CI runs after a push. Only the local hooks stop a match from leaving a
  machine, and a hook can be skipped.
- `--all` covers refs present in the clone. Hosted pull request refs, forks,
  CI logs, issue text and server caches are outside it.
- It matches what the list names. A new host needs a new entry.
- Compressed or encoded content is not decoded.

## Exceptions

`.guardrails/topology-allowlist.json` names a rule, an exact path and a reason.
All three are required. Unused entries are reported.

```json
{"entries": [{"rule": "private-net", "path": "docs/networking.md",
              "reason": "textbook example address"}]}
```
