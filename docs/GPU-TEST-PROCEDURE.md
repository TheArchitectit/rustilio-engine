# GPU test procedure — the acceptance battery

**Status:** current procedure, 2026-12-31. It defines one run class and the
battery that executes it. It authorizes no driver install, no module load or
unload, no reset, reboot or power cycle, no container or guest, no download and
no model run; it grants no P5 row, no qualification and no performance claim.

Requirement id: device-parity-window-2026-12-26-01, product-accelerator-06.

## The one run class this procedure executes

This is the **supervised fixture-parity device-lane check** defined by the owner
ruling of 2026-12-26 (`openspec/changes/device-parity-window-2026-12-26/`) and
restated in [GPU-PLAN.md](GPU-PLAN.md#hardware-envelope-for-all-device-work): an
attended, owner-supervised, single-GPU run of the stock fixture gate and the
declared parity fixtures on the pre-provisioned vendor driver, with no model
artifact, no performance claim and no unattended execution.

Three neighbouring classes are **outside** this procedure and are never mixed
into it:

| Class | Why it is not here |
| --- | --- |
| Qualification runs (any P5 row) | Need a recorded safety approval, an approved host and window, and a VFIO guest; a result here never feeds a P5 row |
| Model-workload runs | Need a pinned open GGUF artifact and are a separate class; the battery downloads nothing |
| Unattended runs | This procedure is attended only |

A FAIL, a NOT_RUN or a refusal is never converted into a green row, and a
fixture-parity PASS is never cited as parity, quality, performance or support
evidence for a model.

## Hardware and selection

- One designated GPU per run, chosen with `CUDA_VISIBLE_DEVICES` set to exactly
  one ordinal. The battery refuses a list such as `0,1`.
- Evidence uses the public label `gpu-0` and a cell label; the device name,
  serial, UUID, driver version detail and any topology stay out of this tree
  (CLAUDE.md; D-REV-1). The engine's own identity line is redacted to
  `gpu-0 cell=<label> sm_<capability>, driver=<kind>, nvrtc=<major>.<minor>`
  before it is printed: ordinal, capability, driver kind and NVRTC generation are
  recorded, the identifying fields are not.
- Bare metal, on the host that owns the display-free card, exactly as the vendor
  driver was provisioned. Nothing in the battery installs, loads, unloads,
  resets, reboots or power-cycles; nothing runs in a container, VM or guest.
- An identity field the engine does not read — for example a CUDA runtime
  version — is recorded `NOT_RUN` with its blocker, never defaulted.

### Readiness record before a run

The battery records these rows itself, at the start of the run, and a row that
cannot be satisfied is a named `NOT_RUN`:

| Row | Satisfied when |
| --- | --- |
| `readiness.device-node` | the vendor device node is present |
| `readiness.watchdog` | a watchdog device node is present |
| `readiness.model-server-ports` | no model-server port is bound |
| `readiness.clean-tree` | the checkout is clean, so the result belongs to the recorded revision |
| `readiness.page-cache` | page-cache mitigation applied before the build |

`readiness.page-cache` is `NOT_RUN` on a run that cannot change host state: the
battery measures no timing, and fixture parity is bitwise, so cache warmth cannot
bias the result. The row is recorded rather than skipped.

## The battery

Every row below is a named invocation. `gpu-0` is the only visible device.

The battery builds the engine once and then runs that binary, so that every
executed row runs the same executable at the same revision:

```sh
cargo build --locked --features cuda --bin rustilio-engine
BIN="${CARGO_TARGET_DIR:-target}/debug/rustilio-engine"
```

`cargo run --locked --features cuda -- <args>` is the equivalent one-shot form of
the same invocation; it builds and runs the same binary with the same arguments.
The subcommands and arguments below are written with `$BIN` because that is what
the battery executes, and an executor who substitutes `cargo run … --` for
`$BIN` runs the rows the acceptance finding names.

1. **CLI fixture parity, three integer fixtures.** The invocation the acceptance
   finding names, executed and compared against the CPU oracle's payload:

   ```sh
   "$BIN" run cuda bigram
   "$BIN" run cuda residual
   "$BIN" run cuda contextual
   ```

   One-shot equivalent: `cargo run --locked --features cuda -- run cuda bigram`
   (and the same for `residual` and `contextual`).

   Pass: for each fixture the CUDA payload (`model=… tokens=[…] stop=…`) equals
   the `run cpu` payload exactly. The fixture set is the three integer fixtures,
   not `tiny` (a request-boundary fixture, not a parity target).

2. **The stock fixture gate.** One command, one parity line:

   ```sh
   "$BIN" check-cuda 0
   ```

   One-shot equivalent: `cargo run --locked --features cuda -- check-cuda 0`.

   Pass: the final line is exactly `CUDA parity PASS (atol=0.00001, rtol=0.00001)`
   and the run exits 0. The gate compares every prepared fixture's logits and
   generation, the FP32 and resident matvecs and the resident activation widths
   against the in-process CPU oracle, and it also asserts the two contextual
   prompts' exact tokens and EOS. A missing or inexact parity line is a FAIL.

3. **Device-gated cargo tests that execute on the device.**

   ```sh
   CUDA_VISIBLE_DEVICES=0 cargo test --locked --features cuda,gguf --lib packed_q6k -- --ignored
   ```

   Pass: `cuda::tests::packed_q6k_rows_match_the_cpu_reference` and
   `cuda::tests::packed_q6k_split_reduction_is_repeatable` both report `ok`
   (live-lane LQ-009 and LQ-010).

4. **Residency row format in the CUDA build.**

   ```sh
   RUSTILIO_PROFILE=1 cargo test --locked --features cuda,local-chat-api \
     --lib local_chat_api::served::tests -- --nocapture
   RUSTILIO_PROFILE=1 cargo test --locked --features cuda,local-chat-api \
     --test reqid_join -- --nocapture
   ```

   Pass: the `residency-request: scope=request req=…` row keeps the declared key
   order and ends with `window_bytes=<n> read_ahead_bytes=<n>`, the cumulative
   row carries no `req=` key, and — when the revision carries the request-id join
   — a served request's row carries the admitted id (`chatcmpl-…` or `msg_…`),
   never the placeholder `-`. This row is a **row-format** check in the CUDA
   build: it dispatches no device work, and a served request on the device stays
   `NOT_RUN` while no pinned model artifact is staged.

5. **The rows this class cannot run**, recorded every time with their blocker:
   live-lane LQ-016 and LQ-018 (both need the pinned Qwen3.8 Q6_K artifact), the
   served device request, and every model-workload row.

## Running it

One wrapped rebuild, so the live nvdriver and Rust identities are established
around the whole run ([CONTRIBUTING.md](../CONTRIBUTING.md#before-every-rebuild)):

```sh
export NVDRIVER_SOURCE=<this session's own clean full nvdriver clone>
CARGO_TARGET_DIR=/var/tmp/gpu-battery-target TMPDIR=/var/tmp/gpu-battery-tmp \
CARGO_BUILD_JOBS=2 GPU_TEST_CELL=<public cell label> CUDA_VISIBLE_DEVICES=0 \
  python3 -B scripts/rebuild.py -- bash scripts/run-gpu-tests.sh
```

The script builds once, runs the four executed rows and prints a JSON summary
(`schema rustilio-gpu-battery/v1`) followed by the evidence block. Exit 0 means
every executed row passed and every remaining row names its blocker; 1 means an
executed row failed; 2 is a refusal.

## Evidence format

Every run writes a `GPU tests executed:` section listing the invocation names and
their state, then the readiness record, at this revision. A battery record is
accepted in an evidence note as:

```markdown
GPU tests executed:
  fixtures.cuda.bigram      PASS
  fixtures.cuda.residual    PASS
  fixtures.cuda.contextual  PASS
  check-cuda                PASS   CUDA parity PASS (atol=0.00001, rtol=0.00001)
  live-lane.LQ-009          PASS
  live-lane.LQ-010          PASS
  rows.residency-format     PASS
  rows.request-id-join      PASS | NOT_RUN <blocker>
```

Labelled `measured` with the revision, the cell and the lane, and with `gpu-0` as
the only device label; nothing here is a performance, quality or support claim.
The battery's own machine-readable summary is the authority for the row set:
`scripts/run-gpu-tests.sh --summary-out PATH` writes it.

## NOT_RUN discipline

A row that could not execute keeps its name, its state `NOT_RUN` and a real
blocker that names the missing artifact or capability; it is never a silent skip,
never dropped from the summary and never counted as a pass. A refusal (exit 2) is
recorded the same way. A single failure stops the acceptance chain: the run is
reported FAIL, the failed row is named, and no later row is re-run until it passes
(this battery runs the other rows so the failure set is whole; it does not retry).

## What this battery does not establish

No real-weight GPU run, no token, quality, throughput or memory claim, no
sustained-run or stability claim, no other driver, no qualification cell, no
cross-cell or cross-lane credit (D-REV-3). The CPU side here is the oracle; it is
not a product backend, serving mode or fallback.
