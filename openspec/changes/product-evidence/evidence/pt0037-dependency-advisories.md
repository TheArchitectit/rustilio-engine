# PT-0037 evidence: advisory upgrades and the `paste` replacement

Recorded 2026-12-31 (CPU path only; no device work). This record supports
requirement `product-evidence-20` and supersedes the open advisory states in
the PT-0036 record for the packages named here. That earlier record remains
historical at its own revision.

## Pins

| Package | Before | After | Advisories fixed |
| --- | --- | --- | --- |
| serde_json | 1.0.150 | 1.0.157 | RUSTSEC-2026-0649, RUSTSEC-2026-0650, RUSTSEC-2026-0659 |
| tiny_http | 0.12.0 | 0.12.2 | RUSTSEC-2026-0729, RUSTSEC-2026-0730 |

`deny.toml` still has `ignore = []`. No advisory is suppressed.

## The unmaintained crate is replaced, not hidden

`paste` 1.0.15 is unmaintained (RUSTSEC-2024-0436). It reached the tree on
two paths:

- `rustilio-engine` -> `candle-core` -> `gemm` 0.19.0 -> the `gemm-c32`,
  `gemm-c64`, `gemm-common`, `gemm-f16`, `gemm-f32`, `gemm-f64` and `pulp`
  crates;
- `rustilio-engine` -> `tokenizers` 0.23.2.

The `gemm` family, `pulp` and `tokenizers` are vendored under `vendor/` with
one manifest change each: the dependency key stays `paste`, and its package
is the maintained `pastey` 0.2.4 (`package = "pastey"`). The Rust sources are
unchanged, so no call site changes. `vendor/README.md` records the crates.io
archive hash of every original package; the only file that differs from each
archive is `Cargo.toml`.

The result is measured, not inferred:

| Command | Result |
| --- | --- |
| `cargo tree --all-features -i paste` | no package named `paste` in the graph |
| `cargo tree --all-features -i pastey` | reaches `gemm`, `pulp` and `tokenizers` |
| `cargo deny --all-features check` | advisories ok, bans ok, licenses ok, sources ok |
| `cargo test --locked --all-features` | 609 passed, 0 failed |
| `openspec validate --all --strict` | 64 passed, 0 failed |

The lockfile carries `pastey` and no `paste` package. No git dependency was
added; `deny.toml` still allows only the crates.io registry.

## What this record does not show

No device, speed, fit or quality claim is made. The replacement removes an
unmaintained build-time macro crate; it does not change model output, and the
all-features test suite is the check that the patched dependency graph still
builds and runs.