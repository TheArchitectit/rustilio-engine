# Findings ledger — sanitized redirect

**Owner decision, 2026-12-26:** the detailed working failure registry is held
in the gitignored `infra-info/failure-registry.md` drop. It is preserved
byte-for-byte and remains append-only. This tracked file is only a pointer; it
does not replace the working record or close any finding.

Operational failure details, process findings, historical row identifiers and
status addenda stay in the local drop. Do not copy them into tracked files,
URLs, review comments or publication material. Future additions are appended
to the private record, never made by rewriting an earlier row.

The package's public design, specifications, task states and gate tables still
state their own evidence bounds. Historical references to `findings-ledger.md`
now resolve here deliberately; lookup of the detailed row uses the local drop.

This relocation changes current and future work only. Existing commits and
tags are unchanged, and no visibility or publication change is implied.
