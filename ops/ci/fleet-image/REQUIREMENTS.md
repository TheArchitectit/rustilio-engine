# Fleet runner image requirements

This is the contract for `localhost/devgate-runner-rustilio:<tag>`, the base CPU
runner every RUSTILIO engine job runs in. The engine is 100% Rust; this image
must carry every tool the Rust gates and the AIGGP gate suite invoke, at a
reviewable pin, with a fail-closed build assertion for each. The image itself is
[`Containerfile`](Containerfile) in this directory.

The GPU acceptance lane does not add requirements here: it layers the NVIDIA
userspace and NVRTC over the exact base tag (`ops/ci/nvdriver-lane/Containerfile`);
an unset or floating base refuses the build. This image carries no NVIDIA
library, kernel header, DKMS, `mokutil` or module content, and asserts that on
build.

## Image tag contract

The tag names the two build inputs that change image content:

```
localhost/devgate-runner-rustilio:<RUST_VERSION>-aiggp<first 8 of AIGGP_COMMIT>
```

The Rust release moves per run by design, so a fixed tag would lie about the
toolchain; a floating `:local` or `:latest` names nothing a runner can be held
to. The tag names both, and the image labels the rest of its identity
(`org.opencontainers.image.version`, `.revision`, `.base.name`,
`devgate.cargo.commit`, `devgate.aiggp.commit`, `devgate.toolchain`), so
`podman inspect` on a deployed container answers what it carries without
trusting the tag alone. The lane image uses the same tag tail
(`localhost/devgate-runner-nvdriver:<same tag>`).

## Pin discipline

A pin is a value **the tracked tree names**. Where nothing in the tree names a
value it is not invented: it is an `UNSET-OPERATOR` row below, supplied by the
infrastructure operator, and the Containerfile leaves it as an `ARG` with a
comment saying so. A pin with no named source is a bug in this file, not a value
to guess.

The Rust toolchain is the exception that proves the rule: it is not a permanent
pin at all. `scripts/rebuild.py` resolves the official live stable release at
run start and passes numeric `RUST_VERSION`, full 40-hex `RUST_COMMIT` and
Cargo's distinct full 40-hex `CARGO_COMMIT` as build args. The Containerfile
has no defaults, so a build without them fails closed. Every non-Rust pin below
is unchanged.

## Contract table

| Tool | Pin and source | Why it is here | Fail-closed assertion (Containerfile) |
| --- | --- | --- | --- |
| Base distro | Debian 13 (`ARG BASE_IMAGE=debian:13-slim`); digest is UNSET-OPERATOR | Root filesystem and apt source for the toolchain below | `test -r /etc/debian_version`; `/etc/debian_version` matches `13*` |
| Rust toolchain | **Per-run official stable** — numeric `RUST_VERSION`, full rustc `RUST_COMMIT` and Cargo's distinct full `CARGO_COMMIT`, resolved from the official live `channel-rust-stable.toml` by `scripts/rebuild.py` and passed as build args; no defaults and no permanent Rust version in the tree | Every `cargo` gate and the release build, at the exact toolchain the run resolved | Version and both 40-hex commits are rejected if malformed; `rustc -Vv` matches rustc's release/commit, `cargo -Vv` matches the toolchain release and Cargo's own commit, and rustfmt/Clippy report rustc's commit; `RUSTUP_TOOLCHAIN` is exact |
| rustfmt | component of the per-run stable toolchain above | `cargo fmt --all -- --check` | `rustup component list --installed` has `rustfmt-*`; `rustfmt --version` reports the run commit |
| clippy | component of the per-run stable toolchain above | `cargo clippy ... -D warnings` | `rustup component list --installed` has `clippy-*`; `cargo clippy --version` reports the run commit |
| rust-src | component of the per-run stable toolchain above | `--all-features` build surface and no_std build paths in `cuda/` | `rustup component list --installed` has `rust-src` |
| Rust target | `x86_64-unknown-linux-gnu` | Default host target; the lane is Linux x86-64 | `rustc --print target-list` contains the target |
| build-essential (`cc`, `make`, `ld`) | distro package (Debian) | Linking every crate; `cudarc`/`libloading` link C objects even without CUDA libs | `test -x "$(command -v cc)"` |
| pkg-config | distro package | System-library discovery for build scripts | `test -x "$(command -v pkg-config)"` |
| ca-certificates | distro package | TLS trust for `cargo` registry fetch, rustup, npm, curl | `test -f /etc/ssl/certs/ca-certificates.crt` |
| git | distro package | `cargo` git sources, the AIGGP clone context, the nvdriver check script's fetch | `test -x "$(command -v git)"` |
| curl | distro package | rustup bootstrap, Node/gitleaks download at build time | `test -x "$(command -v curl)"` |
| python3 + venv | distro `python3`, `python3-venv`; version UNSET-OPERATOR | The CPU oracle scripts run in a venv (`docs/qwen36-gguf.md:24-26`, `docs/smollm2.md:22-25`); the AIGGP suite calls python tools | `command -v python3`; `python3 -c 'import venv'` |
| Node (LTS) | **20.20.2** — `docs/research/alternate-driver-support/04-ci-runner-infra.md:126` | Runs the openspec CLI and the AIGGP `*.mjs` scanners | `node --version` equals `v20.20.2` |
| gitleaks | **8.30.1** — `docs/research/alternate-driver-support/04-ci-runner-infra.md:126`; `05-spec-guardrails-aiggp.md` (secret-validation, `gitleaks 8.30.1`) | The `secret-validation` gate scans the pushed range | release tarball SHA-256 `551f6fc83ea457d62a0d98237cbad105af8d557003051f41f3e7ca7b3f2470eb`; `gitleaks version` equals `8.30.1` |
| openspec CLI | **1.14.3** — `05-spec-guardrails-aiggp.md:933` (`@fission-ai/openspec@1.14.3`); `04-ci-runner-infra.md:126` | `openspec validate <change> --strict` / `openspec validate --all --strict` (`CONTRIBUTING.md:52,146`) | `openspec --version` contains `1.14.3` |
| typescript | **5.9.3** (5.x pin; 7.x dropped the root compiler API) — the `semantic-scan` tool's named remedy | The AIGGP `semantic-scan.mjs` loads the compiler API from `/opt/devgate/node_modules` (Node resolution from the framework checkout) | `require('/opt/devgate/node_modules/typescript').createSourceFile` is a function and `ScriptTarget` exists |
| libicu | Debian 13 `libicu-dev` — the .NET runner listener FailFasts without an ICU package (observed 2026-12-27 when the actions-runner base stopped shipping one) | The actions-runner listener and its regex/culture handling | `ldconfig -p` lists `libicu`; a listener smoke start at build time shows no ICU FailFast |
| AIGGP framework | commit **3990af58bf649cff9b334025f81f38b182135d25** — `CONTRIBUTING.md:192` | DevGate gate tooling (`guardrails-scan.mjs`, `regression_check.py`, `silent-success-scan.sh`) | `/opt/devgate` exists and is non-empty; `COPY aiggp/` from the context; when the context clone carries `.git`, `git -C /opt/devgate rev-parse HEAD` equals `AIGGP_COMMIT` |
| runner user / PATH | `runner` (uid/gid 1001), `CARGO_HOME`/`RUSTUP_HOME` under `/home/runner`, `.cargo/bin` first in `PATH` | Jobs run unprivileged; `cargo` must resolve for `runner` | `cargo`/`rustc` resolve on `PATH`; `settings.toml` and `cargo/bin` exist |
| WORKDIR | `/work`, owned by `runner` | Matches the runner work-dir convention | `install -d` then `WORKDIR /work` |
| No kernel content | — | A device-free CPU image must not carry headers/DKMS/mokutil/modules | `! command -v dkms`; `! command -v mokutil`; `/lib/modules/*` empty |

## Rust gates

These run from `scripts/check-local.sh` and CI on this image. They are the Wave-4
list, verbatim:

```
cargo fmt --all -- --check
cargo test --locked
cargo test --locked --all-features
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo build --locked --release --all-features
```

## AIGGP gate-suite toolchain

The suite runs on the same image. It needs the tools above plus the framework at
`/opt/devgate`:

- `node` 20.20.2 runs `guardrails-scan.mjs` and the other `*.mjs` scanners.
- `python3` (with `venv`) runs `regression_check.py` and the tree checkers.
- `bash` (from the base distro) runs `silent-success-scan.sh` and the shell gates.
- `openspec` 1.14.3 is the CLI the project invokes as `openspec`.
- `gitleaks` 8.30.1 backs secret validation.
- `typescript` 5.9.3 backs the `semantic-scan` compiler API and lives in
  `/opt/devgate/node_modules` (where the scanner's Node resolution finds it).
- The framework at `/opt/devgate` (commit above) is the DevGate tooling itself.

A missing tool makes its gate `NOT_RUN` with a named blocker, not a pass or
waiver (`CONTRIBUTING.md`). Building this image is how the operator removes the
blocker.

## Rust requirements

The architect asked specifically that the fleet image carry the engine's full
Rust requirements. In full:

- **Toolchain: the exact per-run official stable release.** No permanent Rust
  version is pinned here. `scripts/rebuild.py` fetches the official live
  `channel-rust-stable.toml` (and its `.sha256`), probes the actual toolchain
  (`rustc -Vv`, `cargo -Vv`, `rustfmt`, Clippy) and exports numeric
  `RUST_VERSION`, rustc's full `RUST_COMMIT` and Cargo's own full
  `CARGO_COMMIT` (from `pkg.cargo.version`, not `pkg.cargo.git_commit_hash`).
  The operator passes all three with `--build-arg RUST_VERSION --build-arg
  RUST_COMMIT --build-arg CARGO_COMMIT`. The Containerfile validates them
  before interpolation, installs that exact toolchain through rustup, asserts
  `rustc -Vv` and `cargo -Vv` against their respective identities, and sets
  `RUSTUP_TOOLCHAIN` to the exact installed toolchain so a stale
  `rust-toolchain.toml` cannot select another one. Recorded runs that named an
  earlier version are history, not pins.
- **Components**: `rustfmt`, `clippy`, `rust-src`. `rustfmt` and `clippy` back
  the two lint-format gates; `rust-src` backs the all-features and no_std build
  surface under `cuda/`.
- **Target** `x86_64-unknown-linux-gnu`, the committed `Cargo.lock` platform.
- **`--locked` discipline**: every gate and the release build pass `--locked`, so
  `Cargo.lock` is authoritative and the image never floats a dependency. The
  crate pins in `Cargo.toml` (for example `cudarc = "=0.19.10"`,
  `candle-core = "=0.11.1"`) are exact.
- **All-features build surface**: `cargo build --locked --release --all-features`
  compiles every feature in `Cargo.toml`, including `cuda`
  (`cudarc` + `libloading`). The `cuda` feature compiles through `cudarc`'s
  dynamic loading: the crate builds without any CUDA library present, so this
  image needs no CUDA toolkit. **Runtime** device code — linking `libcuda`,
  NVRTC, `nvidia-smi` — is out of scope here and lives only in the GPU layer
  (`ops/ci/nvdriver-lane/Containerfile`, which stages NVRTC 12.8 and the stock
  580 userspace over this tag). This image therefore proves the engine *builds*
  with CUDA and the CPU test-phase reference passes; product inference is
  GPU-only, so this does not create a CPU product backend, serving path or
  fallback, and it does not prove a device loads or GPU parity holds.

## UNSET-OPERATOR values (not invented here)

| Value | Status | Owner action |
| --- | --- | --- |
| Base image digest (`BASE_IMAGE`) | UNSET-OPERATOR | Pass a digest-pinned image (`debian@sha256:...`); this file pins the release (`13`) only |
| `python3` version | UNSET-OPERATOR | Follows the base distro; pin the distro digest to pin it |
| rustup-init version | UNSET-OPERATOR | Bootstrapped from `sh.rustup.rs`; the toolchain it installs is the per-run `RUST_VERSION` and is asserted against `RUST_COMMIT` |
| `RUST_VERSION` / `RUST_COMMIT` / `CARGO_COMMIT` | Per-run build args | Exported by `scripts/rebuild.py` from the official live stable manifest and tool probes; rustc and Cargo commits are distinct fields, never permanent pins and no defaults in the Containerfile |
| AIGGP clone commit integrity | Operator check; asserted at build when `.git` is present | `git -C /opt/devgate rev-parse HEAD` must equal `AIGGP_COMMIT`. The Containerfile asserts it whenever the copied clone carries `.git`; a context stripped of `.git` leaves the provenance to the operator, and the build says so rather than inventing a pass |

## Notes on scope

- The framework is copied from a build-context directory and kept out of the
  engine repository. It is never a submodule and never vendored
  (`PREVENT-SUB-001`; `CONTRIBUTING.md:192-193`).
- This definition is reviewable text. It claims no built image, no provisioned
  runner and no green gate; it is the requirement set the operator builds
  against. No image build has been run at this head: the build stays `NOT_RUN`
  until the rebuilt wrapper supplies both live identities and the operator
  builds.
- 21 fail-closed contract rows are retained. The Rust toolchain, `rustfmt`,
  `clippy` and `rust-src` rows are the per-run release above; every non-Rust
  pin (Node, gitleaks and its SHA-256, openspec, typescript, the AIGGP commit,
  the Rust target, Debian 13) is unchanged.
