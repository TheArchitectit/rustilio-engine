# Contributing to RUSTILIO

**Work runs autonomously.** See [the autonomous work model](docs/AUTONOMOUS-WORK-MODEL.md):
the AI runs every task end to end and self-authorizes execution — including
device, driver and qualification work with self-managed safeguards — without
pausing for human approval. The human sets direction, not step-by-step
approval. Honesty rules (no false green, exact-SHA evidence, real `NOT_RUN`)
stay in force: they shape how results are reported, never whether work proceeds.

RUSTILIO is an alpha-stage inference engine in Rust, not a chat app or a model
downloader. Product inference is **GPU-only on open GGUF** weights; the CPU path
is the test phase only — fixtures, prototypes and the independent oracle — and
is not a product backend, serving mode or fallback. RAM and SSD stay valid
staging tiers inside a run: the work is to make a model that does not fit on one
device still run by deciding what belongs in GPU memory, what stays in RAM and
what is read from SSD, then proving the decision with counters. The default
check builds and tests on CPU with three integer fixtures; no GPU is needed.

## What the project is trying to do

A large model is too big for one consumer device. Here memory is a hierarchy,
and the engine owns placement within a run: a checked tensor descriptor says
what each piece is and where its bytes live; a placement plan assigns each piece
to GPU memory, RAM or SSD before allocation and reports bytes per tier; a row
gather reads the rows a route needs without promoting a 14 GB table because one
row was requested; a backend contract runs the same graph on the device, with
the CPU oracle as its test-phase reference, and with no silent fallback when a
device was requested.

These are seams, not shipped features; the product target is Strata parity,
where a parity row is a workstream, not a checked box. The lead case: a 38.58 GB
model with a 14.08 GB per-layer embedding table at 88 B per row and 21.34 GB of
expert tensors. A row gather touches a handful of rows, so the table must not be
promoted whole; the expert bank is read by routing, not file order.

Alpha starts at the merge `461c9ca`, whose parents are the native baseline
`f077294` and the research line `1425ee1`. It is not a release, and a passing
case is evidence for that exact input only. Read [`docs/ALPHA.md`](docs/ALPHA.md)
before describing what the engine can do; [`docs/README.md`](docs/README.md)
maps the rest.

## What a useful contribution looks like

The best contribution narrows one uncertainty: a question small enough to answer
("Does an over-budget plan reject before allocating?"), a test that fails for
the right reason, evidence a reviewer can rerun (command, revision, output,
label), and a statement of what is still open.

## Tested before done

Nothing is deliberately untested here. A behavior is claimed, accepted or
released only with named tests that were executed and pass at that exact commit,
on the check path **and on a GPU**. Both legs are mandatory, and the acceptance
record carries both; a partition missing either one is unaccepted, not accepted
with a pending note.

```text
Tests executed:
- tests/test_slice_ledger.py::LedgerTest.test_accept_without_gpu_tests_is_refused
- tests/gguf.rs

GPU tests executed:
- scripts/run-gpu-tests.sh::battery
```

Every `Tests executed:` entry is a test file (`tests/x.py`, `tests/x.rs`) or a
`path::selector` whose selector text appears in that file at the accepted commit.
Every `GPU tests executed:` entry is a row the tracked GPU runner emits at the
accepted commit, or a recorded GPU battery result carrying the full SHA of an
ancestor of the accepted commit (`git merge-base --is-ancestor <recorded>
<accepted>`). A row built from a loop variable must name a leaf the runner lists
in its own `for <var> in …` at that commit, and a family whose list cannot be
parsed is refused. The GPU leg is a
supervised run on a GPU on bare metal under the tracked GPU test procedure; a
tooling change with no GPU surface satisfies it with the standing battery result
at an ancestor of its commit.

The partition gate refuses an acceptance whose records miss a leg or name a
target the commit does not hold, and the claim-ledger check reports an accepted
partition missing a leg as a `[claim-ledger]` finding. The rule binds from the
instant it landed: an acceptance made before it is never reddened, and there is
no skip, waive or bypass switch. The requirements are
[`test-evidence-discipline-04` and `-05`](openspec/changes/test-evidence-discipline/specs/test-evidence/spec.md).

A behavior that was not executed is unclaimable and becomes an open finding with
a named owner and resolution criteria, labeled `[measured]`, `[inspected]`,
`[inferred]` or `[unverified]` with its command and revision. A footnote, a plan,
the phrase deliberately not tested and a pending GPU row are not a result. The
open rows for this repository live with the change that requires them, as in
[`findings.md`](openspec/changes/test-evidence-discipline/findings.md): the
failure registry holds fixed defects, and `collab block` blocks a claim, so an
unclaimed gap is a blocking note beside its requirement.

The rule covers supervised GPU test execution, and a driver install, a module
load, a reset, a reboot, a power cycle, a model download and a qualification run
are in scope as self-authorized work: the AI sets up its own safeguards and executes. A passing
GPU test at a commit supports that test at that commit and nothing wider. CPU
fixtures remain the test phase; no CPU product path or fallback is added so a
test can reach a behavior.


## Naming on a multi-model platform

This platform serves many models. Qwen3.6, Qwen3.8 2B, Inkling-2, SmolLM2 and
MiniCPM5 are bound today and more are coming, so a file, module or feature name
must state its scope:

- **Cross-model code carries no model name.** A module used by more than one
  model, or by the shared runtime (serving, chat template, residency, backends),
  is named for its role — `gguf`, `chat_template`, `residency`, `pipeline`. A
  model name in such a file is a defect, not a label.
- **Single-model code carries its model's name.** A model adapter — block,
  head, memory, generate, tokenizer data — is named for the model it serves:
  `qwen36_head.rs`, `minicpm5.rs`, `inkling2_tokenizer.rs`. Two models never
  share adapter files.
- **One family, one name.** Code shared by several models of one family (a
  family tokenizer artifact, a shared vocabulary) carries the family name and
  lists the models it serves in its module docs: `qwen_tokenizer.rs` serves the
  Qwen3.6 and Qwen3.8 adapters.
- **Model facts live in model files.** Vocabulary sizes, hidden widths, layer
  counts and artifact pins belong to the adapter or family module that owns
  them, never inside cross-model code.
- **A new model gets its own adapter set.** If you are editing another model's
  file to add yours, you are building cross-model code: move it to a
  model-neutral module and parameterize the model-specific parts.

Known debt against this rule (recorded 2026-12-30, amended the same day when the
`qwen_vocab` family module landed): `src/packed_decoder.rs`,
`src/packed_generate.rs` and `src/packed_operators.rs` hold Qwen3.8-2B-only code
under model-neutral names; `src/chat_template.rs` holds two models' template pins
and token ids; and `src/local_chat_api/settings.rs` reaches a model limit through
`packed_operators::MAX_TEXT_POSITIONS`. They move to the owning model or family
module when next touched; a validated fix series (dialect-owned chat identity and
the `qwen38_*` adapter rename) is prepared and lands as its own change. The
family vocabulary debt this list used to carry is paid: `src/qwen_vocab.rs` owns
the vocabulary size, the tokenizer artifact pin and the content/control row map,
and `src/qwen_tokenizer.rs` binds that map and imports nothing from an adapter.

## The method: OpenSpec first

We use [OpenSpec](https://github.com/Fission-AI/OpenSpec) as the spec-first
method. A change is a folder, not a branch name and a hope: under
`openspec/changes/<change-id>/` it holds `proposal.md`, `design.md`, `tasks.md`,
`traceability.md`, optional sprint briefs, and `specs/<capability>/spec.md` with
ADDED/MODIFIED requirements and scenarios.

A requirement is a behavior, not a file: it uses **SHALL** and has at least two
**WHEN/THEN** scenarios. A task is a unit of work with an observable result;
only the independent post-commit audit ticks a task box. `traceability.md` names the exact
`### Requirement:` heading, and a requirement with no task, evidence or open gap
leaves the trace incomplete. A change is **proposed** until the owner puts it in
the active queue in [`openspec/SPRINTS.md`](openspec/SPRINTS.md); do not start a
sprint because the folder exists. `openspec validate <change-id> --strict`
checks structure, not behavior.

## The GPU driver track: current upstream, never a frozen commit

The alternate-driver work (Rust `nvdriver`, the clean-room kernel driver under
the unchanged NVIDIA userspace) is a separate self-authorized track: no install, load or
build of the driver, no device run and no runner execution is approved. What can
be done now is provenance, offline review and planning. That track has one
mandatory gate, stated in [`CLAUDE.md`](CLAUDE.md), and it applies to every
task, review, qualification and handoff — not only to a GPU sprint.

Set up a dedicated, explicit, per-session full clean clone from the canonical
URL only, separate from the engine checkout:

```sh
git clone https://github.com/nvdriver/nvdriver.git "$HOME/nvdriver-<session-id>"
export NVDRIVER_SOURCE="$HOME/nvdriver-<session-id>"
python3 -B scripts/check-nvdriver.py
```

Pick a session id with no host or infrastructure name; the ledger is public.
Export `NVDRIVER_SOURCE` explicitly in every session: another session's clone or
a default path is not a per-session source.

The check discovers the canonical default branch and tip symbolically, refreshes
that dedicated clone by fast-forward only, then validates that it is exactly
rooted at the source, clean, on the current default branch and at the live tip.
It prints `PASS nvdriver <branch> <sha> up to date` or
`PASS nvdriver <branch> <sha> advanced from <previous-sha>`; record that SHA as
the run-start identity and compare it with any earlier claim before relying on
that claim. A moved tip makes the earlier claim stale. The line names the
branch, SHA and status only; put a source path, if you need one, in your local
evidence rather than the quoted line.

At review, qualification and handoff, prove the identity did not move:

```sh
python3 -B scripts/check-nvdriver.py --verify-only --expect <run-start-sha>
```

`--verify-only` fetches live identity without changing the local source;
`--expect` requires the exact run-start SHA and implies verify-only, failing if
upstream or the checkout advanced past it. A reviewer re-runs this line at the
head under review. Do not pin a commit, add a pin file or submodule, vendor the
source, or point the gate at a shared worktree; the only fixed identifier in
code is the canonical URL. Exit 1 is `FAIL` (drift, dirty, diverged, substituted
origin or extra remote); exit 2 is `NOT_RUN` (missing git, network, timeout).
Neither becomes a pass by retrying, resetting or forcing. The gate is
synchronous; a background watcher is not evidence. It never installs, builds or
loads anything and never touches a device.

A source identity is not a module state. The source tree the check inspects,
the built and installed module and the running (loaded) module are three
different objects: a source `PASS` supports no claim about an installed or
running module, and any claim about those names the module's own identity and
its separate approved evidence.

Negative paths, such as a forced driver-kind mismatch, are proven off-device
with injected sources and fakes — never on a device or the lane host. Fixed
nvdriver SHAs quoted in the research and sprint notes (for example `1980a84`)
are historical records of what was read at that time, not pins or requirements.
Replaying a historical command, harness or `PASS` at an old SHA reproduces
history at that SHA; it is never current evidence and does not discharge the
run-start and handoff checks above.

## Commit and push before any check runs

Every check run (tests, gates, a build, a device or model run) happens on a
commit that already exists on a remote branch. The work order is fixed:

1. **Commit and push** the change to its `work/` branch first. Nothing runs a
   check on an uncommitted file.
2. **Record `NOT_RUN`** for each check that has not run yet, in that same
   pushed commit, so the state is written down before any result exists.
3. **Run the checks** on that pushed commit.
4. **Commit and push the measured result**, replacing each `NOT_RUN` row.

The reason is loss: work that exists only in one checkout can be lost with it,
and a result measured on it cannot be reproduced at a named commit.

`scripts/check-pushed.py` enforces the order. It refuses to let a check
sequence start when the checkout has local changes, when a branch is ahead of
its remote, or when the checked-out commit is on no remote branch.

Three things run it:

- `scripts/check-before-run.sh` is the one command to run by hand before any
  check sequence, on a developer machine or a GPU host.
- `scripts/check-local.sh` runs it as its first action, ahead of its own usage
  and release dispatch, the cargo sequence and the suite.
- `.github/workflows/gates.yml` runs it as its first check step, so a CI run
  names the pushed commit it is evidence for.

The rebuild wrapper also refuses a dirty tree, so a local-only change cannot
reach the cargo gates by any of the three paths.

A record that names a result names the commit it was measured at. A `NOT_RUN`
row names its blocker and owner and is replaced only by a measured result.

## Check model work on the device

A model adapter is validated on the GPU, not on the CPU. The CPU suite proves
the engine builds and its unit tests hold; it does not validate a model.

- **Prove a layer on the device against an oracle.** The oracle is a
  stdlib-only reference that reads the raw GGUF, dequantizes each block layout
  and computes the layer from first principles. Run the adapter's layer on the
  device and compare the two. One such run proves the decode, the routing and
  the arithmetic together.
- **Do not build a reference engine.** This project replaces llama.cpp; it is
  never a dependency, a build step or a check.
- **CPU controls are not the loop.** Run a CPU control on a real model file
  once at the end of a change to confirm nothing drifted. Do not add CPU
  reference runs to prove a device path, and do not compare two CPU outputs
  to each other and call a device result proven.
- **Keep the device run the evidence.** A record names the device class, the
  oracle, the largest difference and the relative difference. It makes no
  speed claim from a single run.

## Before every rebuild

This section is the authority for how any rebuild runs; other documents link
here. A rebuild is any cargo build, test, fixture run, release build or image
build. Each one is a whole wrapped run:

```sh
python3 -B scripts/rebuild.py -- COMMAND
```

For example:

```sh
python3 -B scripts/rebuild.py -- cargo test --locked
python3 -B scripts/rebuild.py -- bash scripts/check-local.sh
```

`scripts/check-local.sh` already wraps the cargo sequence itself (release gate,
formatting, both test suites, Clippy, release build and the three fixtures), so
wrap that script, not the cargo lines inside it. Wrapping one command of a
sequence does not cover the rest.

Before the first run, set up one clean checkout and three separate writable
things for the person or session; never share any of them:

1. **Checkout and claim** — one clean clone on `main` per person or session;
   follow the [claim protocol](openspec/COLLABORATION.md#claim-before-you-work)
   before changing anything.
2. **Writable Rustup and Cargo home** — each person or session owns its own
   `RUSTUP_HOME` and `CARGO_HOME`, so `rustup update` never writes into another
   session's toolchain.
3. **nvdriver source** — an explicit per-session full clean clone from the
   canonical URL, separate from the engine checkout, exported as
   `NVDRIVER_SOURCE` as shown above. Never a shared worktree or another
   session's clone.
4. **Target directory** — the wrapper assigns a unique `CARGO_TARGET_DIR` to the
   run, so concurrent sessions never share build output.

At the start of the run, synchronously, the wrapper establishes two live
identities:

- **nvdriver**: `python3 -B scripts/check-nvdriver.py` on the dedicated clone
  refreshes it and validates it against live upstream, printing the `PASS` line
  whose SHA is the run-start identity.
- **Rust stable**: `rustup update stable --no-self-update`, compared with the
  official live stable manifest, then the actual installed identities are read:
  `rustc -Vv`, `cargo -Vv`, `rustfmt --version` and `cargo clippy --version`.

Neither is a permanent pin. `rust-toolchain.toml`, the fleet image and any
historical record describe a past run; a rebuild takes the latest canonical
nvdriver tip and the latest official stable Rust as they are at the run start.
There is no stale, cached or offline fallback: if either live query fails, the
run is `NOT_RUN` with its named blocker, never a pass. The wrapper sets
`RUST_VERSION`, rustc's `RUST_COMMIT` and Cargo's distinct `CARGO_COMMIT` from
the verified tool probes for the image build arguments of that run. It refuses
compiler substitutions and binds a clean, attached engine HEAD before and after
the run.

After the command completes, the wrapper verifies both live identities again —
nvdriver at the recorded run-start SHA and Rust stable at the recorded identity.
If either moved, the run is not evidence for the new tip: refresh, record a new
run-start identity and repeat the affected work. At an nvdriver handoff the
exact line is
`python3 -B scripts/check-nvdriver.py --verify-only --expect <run-start-sha>`.

CI runs the same gates on the exact current toolchain preinstalled in the image,
asserted through `RUST_VERSION`, `RUST_COMMIT` and `CARGO_COMMIT`; CI installs
no toolchain and performs no update. Each job clones its own source through the
configured canonical-upstream URL and passes that checkout to the wrapper. CI
is wired in this tree but is unenrolled and unproven: a green workflow is not
evidence until a real run's report lines are recorded. A source check never
installs or loads the driver.

## A worked change: an 88-byte row across a page boundary

The `product-efficiency` change is a real proposed package, and its row-gather
scenario is a compact example. Nothing in it is implemented. Read the
[`tasks.md`](openspec/changes/product-efficiency/tasks.md),
[`sprint 02`](openspec/changes/product-efficiency/sprints/02-residency-policy.md),
[`design.md`](openspec/changes/product-efficiency/design.md),
[`spec.md`](openspec/changes/product-efficiency/specs/residency-policy/spec.md)
and [`traceability.md`](openspec/changes/product-efficiency/traceability.md).

The spec says:

> The engine SHALL resolve every row gather to a checked
> `(table identity, row id, row byte range)` tuple and fetch each row through a
> bounded page window or an ingest-verified mapped range; a tall per-layer
> table SHALL NOT be promoted whole by default.
>
> #### Scenario: Bounded page fetch versus mapped range
>
> - **WHEN** an 88-byte row straddles two pages in a verified mapping or a
>   bounded page window
> - **THEN** only the 88 checked bytes are returned; the plan accounts for both
>   pages and any read-ahead, and a window too small for the chosen operation
>   must split the read or reject it

Task 4.2a.6 turns that into work: resolve each gathered row to a checked
table/row/byte range, fetch through a bounded page window or an ingest-verified
mapped range, reject out-of-range or padding rows before read, and prove no
whole-table promotion by default. The
[traceability row](openspec/changes/product-efficiency/traceability.md) binds
the requirement to P4.2a, tasks 4.2a.6 and 4.2a.10, the
random-versus-contiguous, bounded-page and out-of-range tests, and the open gap
that no gather has run on an owned table.

Run the new test by its exact name and check the result names it. A filter
that selects zero tests can still exit successfully. Here is an existing CLI
test you can use to try that workflow. For the full check, commit first and use
a clean checkout with full history, tags, Git and Python 3.11+ (see the
[release guide](docs/RELEASING.md)).

```sh
python3 -B scripts/rebuild.py -- cargo test --locked --test cli cpu_cli_runs_all_models -- --exact
python3 -B scripts/rebuild.py -- bash scripts/check-local.sh
openspec validate product-efficiency --strict
python3 -B scripts/check-product-plan.py openspec/changes/product-efficiency
```

A red gate is a result; record it, and do not weaken, skip or retry it into
green. `check-local.sh` runs the release gate, formatting, the default and
all-feature test suites, Clippy with warnings denied, a release all-feature
build and the three CPU fixtures; it is broader than the fixtures but runs no
device command, and it is one wrapped rebuild run.

Do not tick the task yourself: the independent post-commit audit owns every
tick. Add a dated note under `docs/qa/` with the revision, command, output and
label, and reconcile the traceability row. A negative or flat result that was
not tuned away is useful. The writer does not approve their own work: a separate
auditor session re-runs the gates at the handed-off head, reads the artifacts
rather than your reasoning, and returns `PASS`, `PASS WITH FINDINGS` or `FAIL`
with file:line findings. The lead reconciles findings and is the only role that
commits and pushes; one branch per sprint, `work/<change>-sprint-<NN>`, unless
the lead says otherwise. A doc fix or one-line test runs the same gates and asks
for the same review; full rules are in [`openspec/SPRINTS.md`](openspec/SPRINTS.md).

## Set up the repository

The default path is Linux x86-64. The recorded runs used Rust `1.100.1`; that is
not a pin and not an enforced minimum — every rebuild takes the current official
stable identity through the wrapper (see [Before every rebuild](#before-every-rebuild)).
No GPU, CUDA libraries or downloaded model is needed, and `--locked` uses the
committed `Cargo.lock`.

```sh
python3 -B scripts/rebuild.py -- cargo test --locked   # unit and integration tests; no device needed
python3 -B scripts/rebuild.py -- bash scripts/check-local.sh
```

The first line runs the unit and integration tests; the second runs the release
gate, formatting, both test suites, Clippy, the release build and the fixtures
as one wrapped run. Other examples live in their own guides rather than being
repeated here: [`docs/claude-code.md`](docs/claude-code.md) for the review pass,
[`docs/qwen36-gguf.md`](docs/qwen36-gguf.md) and
[`docs/smollm2.md`](docs/smollm2.md) for the bounded test-phase model gates, and
[`docs/inkling2-native-index.md`](docs/inkling2-native-index.md) for the native
reference path. Wrap the commands those guides show the same way.

`openspec validate` checks that a package is well formed. The plan checker
checks the P0-P6 plan's structure, child ids, task and trace coverage and local
links; it only knows packages in its `PLAN` table, so update that table when you
add a child. The worked gate above shows both commands.

Dependencies are fetched on the first build; after that the default path needs
no network and never pulls a model or touches a device. Device and model gates
are feature-gated and need data you already own, not part of the default path.

## Optional: the guardrail tooling

The [Agent Guardrails Template](https://github.com/TheArchitectit/agent-guardrails-template)
supplies safety practices and the [AIGGP Agentic Framework](https://github.com/TheArchitectit/AIGGP-Agentic-Framework)
supplies DevGate tooling, checked locally under `.devgate/` at
`6616fd9045cf7603915d11befe3c22e72a1ee14b` (untracked; never commit it). Gate
inputs are tracked in `.guardrails/scope.json`, `openspec/gate-config.json` and
`.guardrails/spec-dispositions.json`. A missing tool makes its gate `NOT_RUN`
with a named blocker, not a pass or waiver; a green scan is not a support claim
or complete enforcement.

One of those gates is the release checksum manifest. `CHECKSUMS.sha256` covers
112 tracked scripts and binds them by digest, so editing any of them without
the manifest is a `checksums` FAIL on the tag tree. After such an edit run
`python3 -B .devgate/scripts/gen-checksums.py generate`, and before landing run
`... verify`; a tag is never moved to cure the red — the regeneration lands
after it, as `cbd4b73` did for the alpha.33 tree.

## Evidence, privacy, scope and help

Label every nontrivial claim **inspected**, **measured**, **inferred** or
**unverified**, with the command or path. Run gates at the head you hand off; a
green run on an earlier commit is stale. Fail closed: an explicit CUDA request
never falls back to CPU, and no gate is weakened, retried or skipped to get
green. Keep hostnames, usernames, personal paths, serials, private IPs and
hardware topology out of docs, tests, issues and evidence, and keep third-party
weights, benchmark data and private inventories out of the repository; respect
each checkpoint's license.

In scope: GPU product inference on open GGUF weights, request validation, the
greedy and decode loop, EOS and limits, sessions and state, adapters, shared
operators and backend contracts, and placement of weights, state and compute
across GPU, RAM and SSD tiers and devices within a run. CPU work is the test
phase only — fixtures, prototypes and the independent oracle — never a CPU
product backend, serving mode or fallback. Out of scope: cross-model request
routing and model cascades, agent orchestration, and model downloads or weight
redistribution. Device and driver work needs an approved host and an
owner-scheduled window.

The project is licensed under the BSD 3-Clause License (SPDX: BSD-3-Clause);
see [LICENSE](LICENSE). There is no separate product-tier grant — the
boundary declaration lives in
[`fleet-manager/manifest.json`](fleet-manager/manifest.json). Third-party
checkpoints, tokenizers and tools keep their own terms; cite them, do not
vendor them. Open an issue with the revision,
command, expected and actual result, and redact paths and host details. If you
are new, name the area you want to learn: the GPU device path, packed operators,
the placement plan, docs or evidence.
