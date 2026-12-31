# PT-0037 independent review: dependency advisories

Reviewer session: `ses_d34cf0e01ffe03hSlC3Sfg6E1a` (independent; did not write the
implementation). The accepted commit is the submitted tip recorded in the
claim ledger.

## Scope reviewed

- `serde_json` is pinned at 1.0.157 and `tiny_http` at 0.12.2, with the
  lockfile, fixing RUSTSEC-2026-0649, RUSTSEC-2026-0650, RUSTSEC-2026-0659,
  RUSTSEC-2026-0729 and RUSTSEC-2026-0730.
- `deny.toml` still has `ignore = []`.
- The unmaintained `paste` 1.0.15 is replaced, not suppressed. The `gemm`
  0.19.0 family, `pulp` 0.22.3 and `tokenizers` 0.23.2 are vendored with one
  manifest change each: the `paste` dependency key names the maintained
  `pastey` 0.2.4 package. Rust sources and call sites are unchanged.
- `vendor/README.md` records every original crates.io archive hash; only
  `Cargo.toml` differs in each vendored crate.
- The requirement, task and slice acceptance text now describe replacement
  by a maintained drop-in when one exists, rather than requiring an
  unmaintained crate to remain.

## Verification at the submitted tip

- `cargo tree --all-features -i paste`: no such package.
- `cargo deny --all-features check`: advisories ok, bans ok, licenses ok,
  sources ok.
- `cargo test --locked --all-features`: 609 passed, 0 failed.
- `openspec validate --all --strict`: 64 passed, 0 failed;
  `check-openspec-sync`: OK; checksums verify.
- Diff hygiene: no host, account, personal path, serial, private address or
  secret. No device, speed, fit or quality claim.

REVIEW PASS — fit to land at the submitted tip.