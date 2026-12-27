## Claim before you work
Before changing anything for a slice:
  bash scripts/claim-set.sh <SET-ID> --agent <session-id> --operator <github-login>
Any nonzero exit means stop: do not work on that slice.
See what is taken: python3 scripts/claims-status.py
Other commands (works on every branch):
  git show origin/main:scripts/slice_ledger.py | python3 - next
  git show origin/main:scripts/slice_ledger.py | python3 - heartbeat <ID> --agent <session-id>
  git show origin/main:scripts/slice_ledger.py | python3 - submit <ID> --agent <session-id> --evidence <paths>
  git show origin/main:scripts/slice_ledger.py | python3 - release <ID> --agent <session-id> --reason "<why>"
A different session accepts: ... accept <ID> --agent <reviewer-id> --note <reviewer-note-path>
Send a heartbeat at least daily on long work. Add "Slice: SL-nnnn" to commit messages.
Agent ids must not contain host or infrastructure names; the ledger is public.
