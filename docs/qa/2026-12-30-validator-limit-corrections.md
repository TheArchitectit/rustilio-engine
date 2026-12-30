# Requirement statements brought inside the pinned validator limit (2026-12-30)

**Evidence class: measured.** Every number below is the output of the command
named beside it, at the revisions named. No host, username, personal path,
serial, private IP or hardware topology appears in this record.

## The pinned validator and the red it reported

The fleet image ships `openspec 1.14.3`, whose rule refuses requirement text
over 500 characters; the local tool was `1.13.0` and lacked the rule, so the
local gate passed what the fleet rejected. The local tool is pinned to the
fleet's exact version (`npm install -g @fission-ai/openspec@1.14.3`; measured
`openspec --version` prints `1.14.3`) so one rule applies everywhere.

Before the corrections, at `27f354827527ca142745040ea62ea8688a3e2c60`
[measured, `openspec validate --all --strict`]:

```text
Totals: 62 passed, 2 failed (64 items)
```

The two failures were `change/product-loopback` (`request-lifecycle/spec.md`,
ADDED "Host exposure is explicit, authenticated and bounded": requirement text
is very long (>500 characters)) and `change/qwen36-local-chat-api` (the same
class). The CLI's own remedy names the correction: move examples and edge cases
into scenarios, or split the statement into separate requirements that each
state one behaviour.

## The corrections

Both statements keep one id and move their scope lists and dated corrections
into existing scenarios — the repository's own validator-conformance precedent
(`openspec/changes/validator-conformance-corrections/addendum-split-needed.md`),
which splits by moving text under the same id rather than minting ids. No
requirement id changed and no requirement was re-owned.

After the corrections [measured, `openspec validate --all --strict` at the
branch head carrying them]:

```text
Totals: 64 passed, 0 failed (64 items)
```

## What this clears and what it does not

This clears the two `openspec-validate` rows that the AIGGP battery reported red
(`totals: 23 OK, 8 FAIL, 1 NOT_RUN` at `44bfaf49a58f1ab274dd047b77382a3555dede98`,
the standing six plus the `secret-scan` false positive and these two rows). It
makes no device result, model support, speed or fit claim. The remaining red
rows keep their named owners and their sequenced fixes.
