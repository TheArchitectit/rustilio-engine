# External audit adjudication — 2026-12-26

An external review document of 2026-12-25/26 (Part 1 audit by drwhofan2k18-pixel,
Parts 2–3 the contributor `wizzense` issue #3 / PR #4) was adjudicated against
the tree at `4a0b1b56b0403ec96582bc88dd96582afcee4ea9`. This record states what
the lead verified, what the document overstates or understates, and where each
actionable finding goes. Nothing here rewrites the audit; it is the tree's
response.

## Verified at `4a0b1b5` (measured here)

- **AUD-04** — `python3 -B scripts/check-product-plan.py` exits 1 with
  `REQ_FEW_SCENARIOS product-evidence/specs/gate-integrity/spec.md :: …
  1 scenario(s); need >=2`. A red live gate at HEAD; only the package-scoped
  invocation appears in the local suite, so the tree-wide run had no caller.
- **AUD-05** — the `PREVENT-DRV-004` pattern in
  `.guardrails/prevention-rules/pattern-rules.json` does not compile under
  Python (`global flags not at the start of the expression at position 35`).
  The production consumer is `.devgate/scripts/guardrails-scan.mjs:344`,
  whose per-line `try`/`catch { /* ignore bad regex */ }` makes the rule
  *silently inert*; `.devgate/scripts/rules_check.py` reports "pattern rules
  validate" because it checks schema shape only. The finding is correct and
  its impact is understated: nothing in any gate compiles an overlay pattern.
- **AUD-03** — `open_verified_pack` records `(len, mtime, ctime, ctime_nsec)`
  and reopens by path; `(dev, ino)` is never captured although the doc
  comment promises the inode cannot change. Correct.
- **AUD-07 / AUD-12** — no `#[cfg(target_os = "linux")]` in
  `src/cuda_soname.rs` or `src/nvrtc_compat/{mod,discovery}.rs`; RTLD_NEXT as
  `-1isize` is glibc-specific. Correct.
- **AUD-08** — `src/strata_native_index/first_local_visit.rs` is 6,168 lines.
  Correct. Tracked split debt; not a wave-3 action.
- **AUD-10** — `Cargo.toml` has no `rust-version`; `libloading = "0.9"` is the
  one unpinned direct dependency. Correct.
- **Issue #3's reproduction** — the clippy sites are still live at HEAD
  (`src/cuda_soname.rs:77` unannotated transmute, nested `if let` at `:104`);
  `src/gguf.rs` still lacks `Q5_0`; the fmt diffs and the same-tick ctime
  flake are consistent with the report. Nothing in the reproduction was
  contradicted.

## Corrections to the document

- **AUD-06 is inspected, not verified here.** gitleaks is not installed on
  this host, so the 6-hit scan could not be re-run. The cited lines exist
  (`scripts/qwen36-{chat,head}-oracle.py`, `scripts/smollm2-oracle.py` carry
  64-hex SHA-256 model-file pins). The finding stands as plausible; the
  allowlist lands so gate #3 can go green on the day gitleaks is installed.
- **AUD-03 is not remediated by PR #4.** `(dev, ino)` pinning closes a path
  swap, but an in-place rewrite plus mtime restore *inside one coarse
  filesystem tick* still passes the `(len, mtime, ctime)` tuple; PR #4's 20 ms
  sleep makes the *test* deterministic, not the check. The honest fix is the
  document's own alternative: keep the verified fd and read by pread. Deferred
  to the PR decision below.
- **The suggested AUD-05 remediation (`(?i:…)`) does not run in the scanner.**
  JavaScript RegExp has no inline modifiers at all (Node 20 cannot parse
  `(?i:…)`); Python rejects a mid-pattern `(?i)`. The portable form uses no
  flags: `\b[Aa][Kk][Ii][Aa][0-9A-Z]{16}\b`. Recorded here because the
  document's proposed fix would still leave the rule dead in CI.
- **2026-12-26, dated correction (all-OpenSpec review).** The AUD-06 bullet
  above treats the landed `.gitleaks.toml` allowlist as sufficient. Its scope
  is wrong: the allowlist matches `regexes` **or** `paths` because it sets no
  `condition = "AND"`, so a 64-hex secret matches on the regex alone and is
  allowlisted everywhere, not only in the three oracle scripts. See the
  all-OpenSpec record's global issue 4 and resume-queue item 1
  ([all-openspecs-review-2026-12-26.md](all-openspecs-review-2026-12-26.md));
  gitleaks is still not installed, so the fix is recorded as NOT_RUN until it
  can be verified.
- **2026-12-26, dated correction (PR #4 landing).** The "Issue #3's
  reproduction" line above ("still live at HEAD") is stale: the clippy sites
  died with the AUD-12 rewrite (`9423c4b`), `src/gguf.rs` gained `Q5_0` with
  the byte-exact row-geometry test in PR #4, and the "merging needs the
  architect's authorization" line below is superseded by the owner's
  2026-12-26 merge-for-credit ruling. PR #4 is merged at `19e8f13` (second
  parent `ea5d23dbb8a6df9e5ef4e4ad59b1d541fe1c494f`, kept as the credited
  ancestor); the follow-up re-lay restores the Stamp + VerifiedPack chain and
  the AUD-12 file over the superseded hunks and keeps the valid rustfmt
  reshapes. The design.md claims of issue #3 are adjudicated in
  `openspec/changes/external-pr4-integration/addendum-pr4-design-claims.md`.

## PR #4

Open, mergeable, one commit (`ea5d23dbb8a6df9e5ef4e4ad59b1d541fe1c494f`),
8 files +74/−33, external author. The diff was read in full and is consistent
with its description: the two clippy fixes, fmt diffs, `(dev, ino)`, GGUF
`Q5_0` with a real 88-byte row-geometry test, and the `design.md` line-21
correction. It is a genuine improvement and not the full AUD-03 remediation.
Merging or commenting is an outward-facing action that needs the architect's
authorization; it is unchanged and untouched by this wave.

## Where the actionable findings go

`openspec/changes/external-audit-wave3-corrections/`: the overlay-present
scenario (AUD-04), the portable rule pattern plus a prevention test that
compiles every enabled overlay pattern (AUD-05), and the narrowly scoped
`.gitleaks.toml` allowlist (AUD-06). Deferred with owners: AUD-03 (PR decision
and fd retention), AUD-07/AUD-12 (Linux cfg gating, next driver wave),
AUD-08 (split debt, already registered), AUD-10 (MSRV and pins with GAP-DRV-06).
