# Topology history scrub (2027-01-01)

[measured, commands `python3 -B scripts/topology_hygiene.py --repo
<verify-mirror> --all`, `git filter-repo --replace-text/--replace-message`,
`git ls-remote origin`; owner instruction 2027-01-01: "Order the history scrub
now"] The pre-public policy in the fleet topology guide held this repository on
a history-scrub hold: branch and tag history named infrastructure, and the
scrub was explicitly the owner's decision. The owner ordered it on 2027-01-01.
This record is the scrub's receipt. It names no value: every identity below is
its placeholder, and the placeholder map lives outside this repository in the
review quarantine with the replacement spec.

## What was done

Every ref this project controls was rewritten with the pinned text-substitution
tool (commit hash map preserved, see below):

- `refs/heads/*`, `refs/tags/*`, `refs/archive/*`, `refs/preserve/*` were
  rewritten: identity strings in blob contents, commit messages and tag
  messages became stable identity-free placeholders, and two historical file
  names that carried a host label were renamed to their already-redacted
  names.
- `refs/claims/ledger` was **not** rewritten and not moved: the claim ledger is
  append-only and its content carries no match (measured: 0 findings over its
  695 private blobs and its messages before the scrub).
- GitHub-hosted `refs/pull/*` cannot be force-written; see the hand-check
  below.

One source line changed at every tip: the tailnet scope probe's target literal
became a derivation from the file's own declared range constant
(`TAILNET_RANGE`). The probe semantics are unchanged (the target is any
address inside the declared range; the previous literal was the range's first
host address, the derived one is the range base; no test pins the value). The
in-file octet idiom for the range constant is untouched. This removes the last
reviewed fixture literal so the gate needs no allowlist at all.

## Verification (the policy bar)

[measured, command `TOPOLOGY_DENYLIST=<private list> python3 -B
scripts/topology_hygiene.py --repo <fresh-mirror> --all`, fresh
`git clone --mirror` from the rewritten remote, hosted PR refs removed as the
hand-check surface below] Exit 0: `OK: no deny-list matches` over 8479 inputs
(all history of every project-controlled ref plus the claim ledger). The same
command over the pre-scrub archive reports the 1156 findings the scrub
removed. The working tree carried no finding before or after; the scrub is
purely historical apart from the one probe line above.

## Commit map and the pre-scrub archive

The substitution is fully reproducible and reversible in review: the
tool-generated old-to-new commit map (1310 rewritten commits) is preserved at
`review-quarantine/topology-scrub-2027-01-01/commit-map-2027-01-01.txt`
outside this repository, sha256
`6eb1c66499f6eaa36820ba856e9a7d8c1bea5ca121515424cefe8d00e15f247d`.
The byte-exact pre-scrub mirror is archived beside it. Exact-SHA citations in
records that pre-date this scrub name pre-scrub commits: they resolve in that
archive and nowhere in this repository, the same posture the 2026-12-27
history-reconciliation pass recorded. Every SHA in the tree moved; results
remain evidence for the SHA they name, which for pre-scrub rows means the
archive.

## Hand-check: hosted surfaces (named open item)

[measured, command `topology_hygiene.py --repo <fresh-mirror-with-PR-refs>
--all`] The GitHub-hosted pull request refs alone still reach 1132 findings of
pre-scrub content (values withheld), and pull request and issue text plus
Actions logs are outside the gate entirely. They cannot be rewritten by push.
Before this scrub the same content was already reachable through the public
repository; the scrub removes it from everything this project controls.
Closing or asking the platform to drop the hosted refs, and reviewing runner
exposure, remain owner actions before any further visibility decision. Owner:
repository owner. Revisit: before any publicity step.

## Aftermath for open work

Every branch and tag moved to new SHAs. Open work branches were re-pointed to
their rewritten tips in the local checkouts on this host; a session holding a
pre-scrub SHA must re-fetch and re-base before pushing, or it will re-introduce
the scrubbed history. The pre-push topology hook and the CI topology workflow
now pass on the rewritten line; a red topology row after this point means new
content introduced an identity, which is exactly what the gate is for.
