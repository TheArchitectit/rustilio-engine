# Design

## The validator failure is closed by the scenario, not a relaxation

`REQ_FEW_SCENARIOS` requires two scenarios per requirement. The requirement
"The definition of done counts tracked gate inputs only" already states both
behaviours in its prose; only the absent case had a scenario. Adding the
present case is truthful tightening, and the validator gets stricter evidence
rather than a waiver.

## The pattern must compile in Python and JavaScript

The overlay pattern rules are consumed twice: the Node scanner compiles them
with `new RegExp`, and in-tree checks compile them with `re.compile`. Python
rejects a mid-pattern `(?i)`; JavaScript rejects inline flags anywhere. A rule
that compiles in one engine can therefore be dead in the other. The chosen
form uses no flags in either engine:

```text
-----BEGIN [A-Z ]*PRIVATE KEY-----|\b[Aa][Kk][Ii][Aa][0-9A-Z]{16}\b
```

The explicit character classes carry the case-insensitivity the author meant
and parse everywhere.

## The compile test binds the class, not one rule

`tests/test_prevention.py` gains a module-level scan that loads
`.guardrails/prevention-rules/pattern-rules.json`, and for every enabled rule
compiles `pattern` and `forbidden_context`. The test asserts zero errors and
names `rule_id` and the exception on failure. It is red before the pattern
fix and green after, which is the discrimination evidence; every future rule
inherits it because the scan enumerates the file rather than naming rules.

## The gitleaks allowlist is path-scoped and value-classed

Six findings, all `generic-api-key` on 64-character lowercase hex model-digest
literals inside the oracle scripts. The allowlist entry requires *both* the
oracle-script paths and the 64-lowercase-hex secret class, so a credential of
any other shape on those paths still fires, and a digest of that shape in any
other file still fires. Entries are per-path regexes for the three oracle
scripts that hold the pins; nothing is directory-wide. The audit's fourth
cited path, `bench-smollm2-cpu.sh`, never existed in this repository's
history (post-commit audit of `b0ea8a6`), so no entry is written for it.

gitleaks is not installed here, so the config is `NOT_RUN` against the tool
until gate #3's blocker clears; a TOML parse plus the rule-pattern review is
the in-wave evidence.

## No delta, no ticks

This package changes no requirement, so it carries no `specs/` delta. Every
task stays unchecked; the post-commit audit owns the ticks.
