# Direct-inference live lane

Status: skeleton, increment 2 (policy core, no artifact). Every row is opt-in
and its cell is `HOLD`. No live row is `ACTIVE`, and nothing in this document is
evidence that a live row ran.

The default check path is CPU-only and model-free: `cargo test --locked` and
the three integer fixtures must pass with no GPU, no CUDA library and no
downloaded model. That path proves the engine, not a model. The live lane is
the separate class of tests that can only pass on a real cell — a held GGUF
artifact, or a CUDA device — and it is where a model adapter is validated:
its layer runs on the device and is compared against an independent oracle
that reads the raw GGUF. A CPU control row proves the reference path once;
it is not run in the loop and it never stands in for a device result.

**CPU-reference rows are controls, not validation.** A row whose cell is
`cpu-reference-q35` (`LQ-001` to `LQ-008`, `LQ-011` to `LQ-015`, `LQ-017`,
`LQ-019` to `LQ-021`) runs the adapter's layer on the CPU reference backend
against the independent oracle on the same pinned artifact. That is the
test-phase instrument, run once at the end of a change to confirm the decode,
routing and arithmetic did not drift. It validates no model and no device
path. A `cpu-reference-q35` result never cross-credits a `cuda-device-q35` row
(D-REV-3): the device row is where the adapter is proven, and only a device
row can move on a device result. `LQ-017` is a timing row on that control and
supports no speed claim. Every row stays `HOLD` until its own activation
threshold is met.

## Contract

A test belongs to the live lane when it:

1. reads `RUSTILIO_Q35_MODEL` or `RUSTILIO_Q35_BACKEND`, directly or through a
   function in the same file; or
2. constructs the production CUDA backend with `Cuda::new(`.

The dispatch-free preflight seam `Cuda::new_with_trace(` is **not** a live
trigger. It runs before any device context, asserts refusal on a host without a
device, and is exercised by the always-run driver-lane tests
(`tests/preflight_ordering.rs`, `tests/preflight*.rs`).

A live test has three obligations:

- it carries `#[ignore = "live-lane LQ-nnn: <why>"]`, where `LQ-nnn` is the id
  of its row;
- it has exactly one row in [`tests/live-lane.json`](../../tests/live-lane.json)
  whose `file` and `test` name that test;
- increment 3 rewires it to reach a pinned artifact only through
  [`tests/support/live_lane.rs`](../../tests/support/live_lane.rs), never by
  reading the environment itself. Until that wiring lands, the enforced part is
  the marker/row join and the fail-closed `plan`/`acquire` core.

The always-run enforcement is
[`tests/live_lane_policy.rs`](../../tests/live_lane_policy.rs). It fails when:

- a live test has no `#[ignore]` marker, no manifest row, more than one row, or
  a marker that names a different row than the manifest;
- a manifest row is not opt-in, names no blocker, references an undeclared pin
  or cell, or names a test that is no longer live (a stale row);
- a manifest pin is not a positive byte count plus a 64-hex SHA-256, or a cell
  has an unknown backend, a `cuda` cell omits its feature, or a cell status is
  outside `HOLD`/`NOT_RUN`;
- `.github/workflows/**`, `scripts/check-local.sh` or
  `scripts/run-aiggp-gates.sh` contains `--ignored`, `--include-ignored`,
  `RUSTILIO_Q35_MODEL` or `RUSTILIO_Q35_BACKEND`.

A workflow or gate that needs a live row must add it as an explicit opt-in
script outside this list; it must never widen the default path.

## Manifest

`tests/live-lane.json` is the one source of truth. Schema
`rustilio-live-lane/v1`:

| Field | Meaning |
| --- | --- |
| `pins[]` | `id`, `env` (a `RUSTILIO_*` variable), `bytes`, `sha256` of the artifact a local copy must be. |
| `cells[]` | `id`, `backend` (`cpu` or `cuda`), `feature` (required for `cuda`), `status` (`HOLD` or `NOT_RUN`), `blocker`. |
| `rows[]` | `id` (`LQ-nnn`), `file`, `test`, `pin` (an artifact id, or `null` for a device-only row), `cell`, `opt_in` (must be `true`), `blocker`, `budget.max_tokens` and `budget.max_seconds` (both positive). |

A row is a reservation, not a grant: the blocker must name what keeps it out of
the default suite and who owns the next step.

## Support API

`tests/support/live_lane.rs` is the only path from a live test to an artifact.

- `manifest()` parses the embedded manifest. A duplicate id, a dangling
  reference, an unknown backend, a non-opt-in row or a non-positive budget is
  a parse `Refusal`, not a runtime surprise.
- `plan(&manifest, row_id, &sources)` is the fail-closed core. It returns a
  `Grant` only when the row exists, is opt-in, names a declared cell, the
  cell's feature is compiled in, and — when the row carries a `pin` — the
  environment names a file whose size and SHA-256 are the pinned identity. A
  device-only row (`"pin": null`) needs a device, not a model.
- `acquire(row_id)` runs `plan` against the host and prints **exactly one**
  machine-readable `LIVE` row per attempt, then returns the result.

The refusal codes, in the order the checks run:

| Code | Refused because |
| --- | --- |
| `unknown-row` | no manifest row has that id |
| `not-opt-in` | the row is not opt-in |
| `unknown-pin` | the row names an undeclared pin |
| `unknown-cell` | the row names an undeclared cell |
| `backend-without-feature` | the cell needs a Cargo feature this build does not have |
| `missing-env` | the pin's variable is unset or empty |
| `artifact-unreadable` | the named file cannot be read |
| `artifact-mismatch` | the file's size or SHA-256 is not the pin |
| `manifest-invalid` | the manifest does not parse or breaks the schema |

`LIVE` rows are single lines with `key=value` fields:

```text
LIVE row=LQ-001 status=GRANTED pin=qwen35-q6k cell=cpu-reference-q35 backend=cpu artifact_bytes=1606323584 artifact_sha256=<64 hex> budget_tokens=1024 budget_seconds=1800
LIVE row=LQ-009 status=GRANTED pin=none cell=cuda-device-q35 backend=cuda artifact_bytes=none artifact_sha256=none budget_tokens=1024 budget_seconds=900
LIVE row=LQ-001 status=REFUSED reason=missing-env
```

A refusal is returned to the caller, never swallowed: a live test that cannot
be granted fails; it does not skip silently.

## Activation threshold

A row moves from `HOLD` to `ACTIVE` only when **all** of the following hold, and
the change of state lands with the evidence that proves it:

1. The row's `cell` is the cell the run actually used; no other cell
   cross-credits it (D-REV-3).
2. The artifact is staged locally and its size and SHA-256 match the pin. The
   manifest is not edited to match an unpinned file.
3. The run is executed bare metal on the approved machine through a tracked
   procedure. A container, VM or passthrough guest is not a run target.
4. Device rows also carry a current same-cell driver PASS and the independent
   stock controls that own that cell (D-REV-4). A device row never moves on a
   model-only result.
5. The evidence record names the exact commands, row id, observed `LIVE` line,
   the artifact identity when the row carries one, and the SHA the result was
   produced at. It is labelled `PASS`, `FAIL` or `NOT_RUN`; `NOT_RUN` names its
   blocker and owner.
6. A row is never `ACTIVE` merely because it is opt-in here. Opt-in means "may
   be run by an approved invocation", not "is qualified".

Until those hold, every row stays `HOLD`. Increment 3 (the artifact harness)
adds the live invocation; until it lands, the existing ignored tests remain
reachable only by an explicit `--ignored` invocation outside the default gates,
and this document makes no speed, fit, quality or support claim.

## Boundaries

- The live lane is not a product backend, serving mode or CPU fallback.
- This increment owns policy and budget only. It does not stage, download or
  verify an artifact offline, and it does not select a device.
- Read [`CLAUDE.md`](../../CLAUDE.md) before any run: hardware and the
  alternate driver are on `HOLD`; a device or driver window is separately
  authorised.
- The lane landed through partition PT-0029; its independent review is
  [`LIVE-LANE-REVIEW-2026-12-30.md`](LIVE-LANE-REVIEW-2026-12-30.md), and nothing in this tree is evidence of a live run.
