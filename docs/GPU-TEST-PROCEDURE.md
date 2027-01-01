# GPU test procedure — the acceptance battery and the model-workload rows

**Status:** current procedure, 2026-12-31. It defines two run classes and the
scripts that execute them: the fixture battery (`scripts/run-gpu-tests.sh`) and
the model-workload rows (`scripts/run-gpu-workload.sh`). It authorizes no driver
install, no module load or unload, no reset, reboot or power cycle, no container
or guest, no download and no service change; it grants no P5 row, no
qualification and no performance claim.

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
| Qualification runs (any P5 row) | Need a recorded safety approval, an approved host and window, and bare metal on that host; a result here never feeds a P5 row |
| Model-workload runs | Need an open GGUF artifact and are their own class, defined below; neither script downloads anything |
| Unattended runs | These two classes are attended only |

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
- **The cell ordinal is the visible one, never the physical slot.** A cell a run
  names is the argument it passes to the backend (`Cuda::new(cell)`), and the
  driver answers it from the list `CUDA_VISIBLE_DEVICES` exposes. With exactly
  one visible card the only legal cell is therefore `0`, whatever that card's
  slot on the board is: `CUDA_VISIBLE_DEVICES=1` pairs with cell `0`, and a run
  that passes `1` fails with an ordinal refusal that names the wrong cause.
  `scripts/check-minicpm5-device.sh` requires exactly one numeric visibility
  ordinal and cell `0`. It refuses an unset value, lists and other selectors
  before running the oracle. [measured: a MiniCPM5 device row on 2027-01-01 selected
  the single visible card of the host this way]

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
   live-lane LQ-016, LQ-018, LQ-023 and LQ-024 (all four need the pinned Qwen3.8 Q6_K artifact), the
   served device request, and every model-workload row. Those rows are the second
   class below, and they execute there.

## The model-workload run class

The second class this procedure defines, and the one the battery names but
cannot execute. It runs the rows that need a real artifact on the device:
live-lane LQ-016 (the batched-prefill repeatability control), LQ-018 (the
packed calibration path judged under the engine-parity class), LQ-023 (the
engine's exact-F32 path judged under the strict pair), LQ-024 (the pinned CPU
reference itself, which fills the digests), and
`served.device-request` — a real request through the engine's loopback chat
surface on the device, with the residency rows that request prints.

| Property | This class |
| --- | --- |
| Hardware | Bare metal, the approved machine that owns exactly one GPU, one device via `CUDA_VISIBLE_DEVICES`, engine process only |
| Artifact | An open GGUF the host **already holds**; nothing is downloaded, copied or staged for a run |
| Artifact provenance | The evidence records the model name and the quant type; no path, no store layout, no host identity |
| Supervision | Attended, started from this tracked procedure; nothing else on the host is changed |
| Live services | Never stopped, throttled, reconfigured or displaced for a run |
| Output | The same `GPU tests executed:` rows, and the rows one request printed, with the request id redacted to its shape |

### Live-service safety before a run

A machine that owns exactly one GPU usually serves something with it. Before any
row starts, `scripts/run-gpu-workload.sh` reads the free memory on the selected
device and compares it with a declared floor (`GPU_WORKLOAD_MIN_FREE_MIB`,
default 6144). Two outcomes, both recorded:

- At or above the floor: the class proceeds, and the headroom row states the free
  figure and that nothing on the host was stopped or reconfigured.
- Below the floor: the class runs nothing. LQ-016, LQ-018, LQ-023 and the served request
  are `NOT_RUN` with the blocker "the serving stack holds the device", the run
  exits 0 with no executed row, and the operator's decision — never a script's —
  is what would make room.

The engine never binds a port a live service owns: the served row uses a private
loopback port, refuses the row when that port is already bound, and stops only
the engine process it started itself.

### Artifact provenance

- The artifact must already be on the host. A model-workload row on a host whose
  store holds no artifact of the engine's model is `NOT_RUN` with "no artifact of
  the engine's model on this host"; it is never downloaded and never borrowed from
  another machine.
- LQ-018 and LQ-023 compare against one declared identity (model `qwen3.8-2b`,
  quant `Q6_K`, its byte length and its whole-file digest, as
  `tests/calibration_parity.rs` declares them) and the same pinned digests. A
  file that is not that artifact fails the row by name; a different open GGUF
  may run LQ-016, and the evidence then records its own model name and quant.
- The served request needs a tokenizer for the artifact's token vocabulary. The
  row is `NOT_RUN` when the host holds none, never loaded from a download.

### Rows

1. **LQ-016, device prefill repeatability.**

   ```sh
   RUSTILIO_Q35_MODEL=<artifact> cargo test --locked --features cuda,gguf,qwen-tokenizer \
     --test prefill_batched_parity device_prefill_is_repeatable_within_each_path \
     -- --ignored --nocapture
   ```

2. **LQ-018, device calibration parity under the engine-parity class.**

   ```sh
   RUSTILIO_CALIBRATION_MODEL=<artifact> cargo test --locked \
     --features cuda,gguf,qwen-tokenizer --test calibration_parity \
     the_quantized_path_tracks_the_reference_within_the_engine_parity_class -- --ignored
   ```

   Pass: the greedy stream, the stop and the EOS equal the pin's, the argmax is
   equal at every compared position, and every value is inside the declared
   class bound of that position's reference peak
   (`ENGINE_PARITY_PEAK_FRACTION` in the oracle contract, derived from the
   measured divergence recorded in
   `openspec/changes/product-accelerator/evidence/pt0049-engine-parity-class.md`).
   This row exists because the engine quantizes activations and the key/value
   cache; it is judged the way every engine that does is judged.

3. **LQ-023, exact-F32 parity under the strict pair.**

   ```sh
   RUSTILIO_CALIBRATION_MODEL=<artifact> cargo test --locked \
     --features gguf,qwen-tokenizer --test calibration_parity \
     the_exact_f32_path_reproduces_the_reference_within_the_strict_tolerance -- --ignored
   ```

   Pass: the same stream and stop, and every value inside the predeclared
   `atol 1e-3`, `rtol 1e-3`. The arm declines the Q6_K x Q8_K kernel by name and
   keeps an F16 cache, so it adds no quantization the reference does not have.
   This row is never widened and the class is never applied to it: a lane may
   report the class row green and this row red, and that is a finding.

4. **The served device request.** The engine serves the artifact on a loopback
   port with `RUSTILIO_PROFILE=1`; two requests are sent and answered, then the
   process is stopped. Pass requires, per request: exactly two residency rows —
   the request's own under `scope=request` and the cumulative row beside it — the
   request row joining the admitted id (`chatcmpl-…` or `msg_…`) and never the
   placeholder `-`, and a served row carrying whether the tied head was
   device-resident.

The headroom, artifact-identity, tokenizer, per-request-pair and head-resident
rows are the parts of this class a `PASS` line may cite; a row that could not
execute keeps its state and its blocker like every other row here.

### A shared machine runs one named cell

Where the engine's host has more than one GPU and those GPUs are shared with
unrelated services (an image-generation service on one cell, a speech service on
another, or a live serving stack on the only GPU), the model-workload class runs
pinned to **one named cell** selected by its own ordinal, and it never displaces
them: below the free-memory floor the row is `NOT_RUN` with that blocker, and a
host that holds no artifact of the engine's model records `NOT_RUN` with the
artifact as the blocker. The cell label in the evidence is the only identity the
rows carry.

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

The model-workload class runs the same way from its own script, on the host that
holds the artifact and with its own loopback port:

```sh
GPU_WORKLOAD_CELL=<public cell label> CUDA_VISIBLE_DEVICES=0 \
RUSTILIO_WORKLOAD_GGUF=<artifact> RUSTILIO_WORKLOAD_TOKENIZER=<tokenizer> \
GPU_WORKLOAD_MODEL=<model name> GPU_WORKLOAD_QUANT=<quant> \
  python3 -B scripts/rebuild.py -- bash scripts/run-gpu-workload.sh
```

Its summary schema is `rustilio-gpu-workload/v1`; the artifact path never reaches
the summary, the rows or the evidence.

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

A model-workload record is accepted in the same shape, from the row set its own
summary carries:

```markdown
GPU tests executed:
  workload.headroom              PASS | NOT_RUN <blocker>
  workload.artifact-identity     PASS   model=<name> quant=<quant>
  workload.tokenizer             PASS
  live-lane.LQ-016               PASS | FAIL | NOT_RUN <blocker>
  live-lane.LQ-018               PASS | FAIL | NOT_RUN <blocker>
  workload.served.device-request PASS | FAIL | NOT_RUN <blocker>
  workload.rows.pair             PASS   two rows per request
  workload.rows.head-resident    PASS
```

Both calibration rows are of this class and a record names both:

```text
  live-lane.LQ-018               PASS | FAIL | NOT_RUN <blocker>   engine-parity class
  live-lane.LQ-023               PASS | FAIL | NOT_RUN <blocker>   strict exact-F32 pair
```

The rows one request printed follow the block, with the request id redacted to
its shape; `scripts/run-gpu-workload.sh --summary-out PATH` writes the summary.

## NOT_RUN discipline

A row that could not execute keeps its name, its state `NOT_RUN` and a real
blocker that names the missing artifact or capability; it is never a silent skip,
never dropped from the summary and never counted as a pass. A refusal (exit 2) is
recorded the same way. A single failure stops the acceptance chain: the run is
reported FAIL, the failed row is named, and no later row is re-run until it passes
(this battery runs the other rows so the failure set is whole; it does not retry).

## The oracle anchor

A pinned logit digest is comparable only on a host whose toolchain and libm
produced it: the oracle's values are built from `exp`, `ln_1p`, `sqrt`, `powf`,
`sin` and `cos`. The pin file therefore records the declared toolchain and a
libm fingerprint beside the digests, and a row prints `ANCHOR … verdict=` per
compared position. `proven` is the anchor; `REGRESSION` fails the row; `foreign`
means the host did not produce the digests, so the anchor is not run here and the
tolerance rows judge what remains. A foreign anchor is never a pass and never a
model failure.

## What these classes do not establish

No token, quality, throughput or memory claim, no sustained-run or stability
claim, no other driver, no qualification cell, no cross-cell or cross-lane credit
(D-REV-3). The model-workload rows prove that a named open artifact runs on one
cell and that one request's rows join; they are correctness and repeatability
rows, and the timing a served row carries is recorded, never claimed. The CPU
side here is the oracle; it is not a product backend, serving mode or fallback.
