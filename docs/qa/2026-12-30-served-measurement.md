# 0018 — served-path measurement instrumentation and client harness (W-7 half)

Status: **patch, apply-ready, validated on the CPU suite only.** No device run,
no model run, no served request, no timing. Every number below is a count or an
exit status from a gate. The runs this patch prepares are the lead's measured
work and none of them is claimed here.

Corrections applied to this record at landing (both prose-only; no line of the
patch changes):

1. Sec. 3, the `build_rev` key — the variable is exported by the client harness, not
   by `scripts/rebuild.py`; the corrected sentence is the one written out in the
   shelf correction record for this patch.
2. Sec. 4, the pack-pin address — the pins sit at
   `src/local_chat_api/qwen35.rs:211-212` at the landing tree, not at the
   `:142-143` the shelf draft quoted.

Both were found by the independent landing review. The values each sentence
states agree with the tree; only the producer and the address moved.

Base tree of the shelf cut: branch `work/2026-12-30-perf-resume`, HEAD
`b81be0a2dfa8ab6d38028fc043de21cae034de37` (`v0.1.0-alpha.56-6-gb81be0a`).
Patch: `0018-served-measurement.patch`, 20 files, +1272/−66,
`sha256 472c492147c234c4e3136c53e448255b4838d844420d4430fdb2c4b703aeab00`.

**Prerequisite: `0007-profiling-instrumentation.patch` (W-1 items 1–3) applied
first.** `git apply --check ../0007-profiling-instrumentation.patch` then
`git apply --check 0018-served-measurement.patch` in that order: both exit 0.
0018 calls `crate::metrics::Counters` and `Counters::line()`, which 0007
creates; the patch applies textually to base HEAD (the hunks do not overlap
0007's) but **does not compile without 0007**. Apply order is not optional.

Design implemented: `perf-plan/0001-profiling-baseline-design.md` Sec. 3.4, Sec. 4
(served half), Sec. 5, Sec. 8.4, Sec. 10 items 3–5. The counter carriers, the device
wrappers and the in-process `PROFILE`/`PROFILE_OP` rows stay in 0007 and are
untouched here.

---

## 1. The advance points the design names — verified to exist at HEAD

Design Sec. 5 names the interval endpoints. Before writing a line of code I checked
each one against that base tree; all exist and are cited [measured] below. The patch
adds a clock read at those points and changes no control flow decision.

| Interval | Design's named point | Present at that base tree | What the patch does |
| --- | --- | --- | --- |
| `accept_ms` | `serve` after `server.recv()` → `read_body` return | `src/local_chat_api.rs:548` and `:563` | `life.received()` after `recv`, `life.body_read()` after the body match |
| `prepare_ms` | `life.validated()` … `life.running()` | `src/local_chat_api.rs:594` … `:607` | marks inside `advance`; `Timeline::prepare()` |
| `queue_ms` | the `try_admit` window | `src/local_chat_api.rs:595-598` (`admission.rs:587`) | `Timeline::queue()` = validated→admitted |
| `prompt_ms` | prefill start → prefill return, plumbed | `src/lib.rs:503-507` `generate_with`, session built at `src/packed_generate.rs:214` | `Generation::prefill_ms`, minus the session share (Sec. 3) |
| `first_token_ms` | `Sse::content` → `EventWriter::event` flush | `src/local_chat_api.rs:1194`, `:1199`, flush at `:1147` | one `Instant` stored before the flush returns |
| `ttft_ms` (client) | client send → first `delta.content` | role frame `Sse::start` at `:1171`; envelope id `:1188` | client harness, not the server |
| `total_ms` | `started.elapsed()` in `generate_with` | `src/lib.rs:526-532` | carried on `Generation::total_ms` as well as the stderr line |

`req` exists on both surfaces as the design says: `LoopbackChat::identity`
(`src/local_chat_api.rs:680-690`, used at `:604`) mints `chatcmpl-<stamp>` for
the OpenAI body id, the stream envelope (`Sse::envelope`, `:1188-1193`) and the
Anthropic `msg_<stamp>` id.

Two of these points are deliberately *not* phases and are recorded as
observations, because the phase machine has none between them: the accept
endpoint (`body_read`) and the first content frame (`Sse::content`). The one
addition to the design's `marks: [Option<Instant>; 5]` is a sixth slot for the
body-read observation; the five phase marks are exactly as designed.

## 2. What the patch adds

| Piece | Where | Design |
| --- | --- | --- |
| `marks: [Option<Instant>; 6]`, `Timeline` (`accept/queue/prepare/run`, `since_running`) | `src/local_chat_api/lifecycle.rs` | Sec. 5 |
| `SessionFacts { alloc_bytes, source_open_us, init_us }`, `ModelSession::session_facts()` (defaulted) | `src/lib.rs` | Sec. 3.4 |
| `Generation::prefill_ms`, `Generation::total_ms`, `Generation::session` | `src/lib.rs` | Sec. 5 |
| session allocation accounting: `BaseDecoderSession::alloc_bytes`, `DecoderBlockSession`, `GatedDeltaSession`, `AttentionSession` | `src/packed_decoder.rs`, `src/packed_operators.rs` | Sec. 3.4 |
| source-open and `decoder.start` timing, `FileBackedQwen35::backend()` | `src/packed_generate.rs` | Sec. 3.4 |
| `verified_bytes()` + one increment per served chunk read | `src/verified_pack.rs` | Sec. 3.4 |
| the served `PROFILE` row and its key order | `src/local_chat_api/served.rs` (new) | Sec. 4, Sec. 5 |
| first content frame on both streaming surfaces | `src/local_chat_api.rs`, `src/local_chat_api/anthropic.rs` | Sec. 5 |
| per-request facts the model side owns (verify bytes, RAM delta, head share, counters) | `src/local_chat_api/qwen35.rs` | Sec. 3.3, Sec. 3.4 |
| client harness: identity, matrix, calibration, `CLIENT` rows, join check | `scripts/measure-served-qwen35.py` (new) | Sec. 2, Sec. 4, Sec. 5 |

### 2.1 `verify_bytes` — the SHA-256 the in-process harness cannot see

`VerifiedPack::read` re-hashes every covering chunk before copying it
(`src/verified_pack.rs:148`). The patch adds one process-cumulative
`AtomicU64` incremented by the bytes that read served, behind the same
`metrics::compiled()` gate as the device counters, so the `counter_build=off`
build has no counter state at all. `verified_bytes()` answers `Option<u64>`,
and `None` is printed `-`: a zeroed claim is never made. The served path is
single-threaded, so snapshot-before and snapshot-after one request is exactly
that request's figure.

### 2.2 `session_alloc_bytes` / `session_init_ms`

`decoder.start(limit)` allocates 24 layer sessions including
`VALUE_HEADS*LINEAR_DIM*LINEAR_DIM` recurrent state per recurrent layer. The
allocation is measured by the sessions themselves
(`alloc_bytes` sums the mixers' live capacity: recurrent state plus
convolution history, or the quantized KV rows), not computed from a formula
that could drift. `session_init_ms` is source open (`CachedReader::new`)
plus `decoder.start`.

Both happen **inside** the lazy session, which the served path opens after
`life.running()`. Rather than restructure the request path to move them, the
row reports the assembly explicitly:

```
prepare_ms = (validated -> running) + session construction   # both halves printed
prompt_ms  = Generation::prefill_ms - session construction   # so neither claims it twice
```

`session_init_ms` and `prepare_ms` are separate keys, and `prompt_ms` excludes
the session build. Design Sec. 3.4's requirement — the allocation sits in
preparation, not in prompt processing — is met in the *accounting* and stated
in the row, not achieved by moving the open earlier. That choice is deliberate:
moving the session open ahead of `life.running()` would change when a request
holds resources relative to admission, which is a behaviour change 0018 does
not need and cannot validate without a device.

Resolution caveat, stated because it is real: `prefill_ms` is integer
milliseconds (the design's `Option<u64>` ms field), the session figures are
microseconds, so `prompt_ms` carries a sub-millisecond truncation. If a cell
ever needs finer granularity, the field widens in one place.

## 3. The served row and the join key

Printed to the server's stdout, only with `RUSTILIO_PROFILE=1`, one line per
admitted request, in the design's fixed key order:

```
PROFILE v=1 req=<chatcmpl-id> cell=<declared> lane=<declared> backend=cuda path=batched
 prompt_tokens=<n> cache=<fresh|warm|-> build_rev=<sha|-> counter_build=<on|off>
 launches=<n|-> launch_failures=<n|-> syncs=<n|-> h2d_copies=<n|-> h2d_bytes=<n|->
 dtoh_copies=<n|-> dtoh_bytes=<n|-> alloc_calls=<n|-> alloc_bytes=<n|->
 scratch_bytes=<n|-> reduction_scratch_bytes=<n|-> file_bytes=<n> verify_bytes=<n|->
 cache_hits=<n> cache_misses=<n> head_resident=<true|false|-> head_calls=<n|->
 head_bytes=<n|-> session_alloc_bytes=<n> session_init_ms=<n> prepare_ms=<n>
 queue_ms=<n> prompt_ms=<n> first_token_ms=<n|-> total_ms=<n> shape=<stream|json>
 stop=<eos|token_limit|context_limit> generated_tokens=<n> n=1
```

- `cell`/`lane`/`cache` come from `RUSTILIO_PROFILE_CELL` / `_LANE` / `_CACHE`,
  set by the harness at server start; unset is `-`, never invented.
- `build_rev` is `RUSTILIO_BUILD_REV`, which **the harness exports, not the
  wrapper**: `scripts/rebuild.py` exports `RUST_VERSION`, `RUST_COMMIT`,
  `CARGO_COMMIT`, `CARGO_TARGET_DIR`, `RUSTUP_TOOLCHAIN` and `NVDRIVER_SOURCE`
  and nothing else. The harness sets the variable on the server line from
  `git rev-parse HEAD` — the same call that prints `PROFILE_CELL build_rev=…` —
  so the two carriers agree by construction; a bare wrapped run with the
  variable unset prints `-`.
- the counter block is `metrics::Counters::line()` **verbatim**, the same
  function 0007's in-process row uses, so the two row kinds cannot disagree
  about a counter name or order (Sec. 6, the seam).
- `accept_ms` is measured (`Timeline::accept()`) but not a key: the design's
  served row does not carry it and this patch does not invent one. It is
  available for the record if the run wants it.
- unknown is `-`. The `counter_build=off` run still prints the row — its
  intervals are the ones that carry a timing statement (design Sec. 8.4) — with the
  counter block and `head_*` and `verify_bytes` as `-`.
- `path=batched` is not a variable: the served surface prefills batched only
  (`Qwen35GenerationSession::prefill`, `src/packed_generate.rs:273`).
- three keys follow the design's row on purpose: `shape`, `stop` and
  `generated_tokens`. `product-measurement-05` excludes token-cap rows from any
  throughput figure, and the server knows the stop reason while the client only
  knows it after the last frame; recording it once, server-side, keeps the two
  rows joinable without the client re-deriving it. Key order is otherwise the
  design's.

The client harness prints one row per request, joined by the same `req`:

```
CLIENT req=<chatcmpl-id> sent_ns=<monotonic-ns> first_byte_ns=<ns> first_token_ns=<ns>
 done_ns=<ns> ttft_ms=<n|-> total_ms=<n> shape=<stream|json> stop=<...>
 generated_tokens=<n> prompt_tokens=<n>
```

then one `SERVED_JOIN req=<id> profile=<yes|no>` per client row and a
`SERVED_JOIN clients=.. profiles=.. unmatched=..` summary. A `CLIENT` row with
`profile=no` is a rejected request: it is named, not averaged in, and the
script exits nonzero.

## 4. The client harness

`scripts/measure-served-qwen35.py` (Python 3, standard library only — no SDK
pin, because the SDK cannot time the first SSE frame). It is operator-run like
`tests/prefill_scaling.rs`; nothing in a gate invokes it.

What it needs:

- the pinned Q6_K pack (whole-file SHA-256 and byte length checked against the
  values the served path pins at `src/local_chat_api/qwen35.rs:211-212`,
  `PACK_SIZE = 1_606_323_584` and `PACK_SHA = 0c9fc69b…8d4df`, and against the
  harness's own `PINNED_PACK_SHA`/`PINNED_PACK_BYTES`,
  `scripts/measure-served-qwen35.py:65-66`, compared at `:351`) and its
  tokenizer;
- a binary built with `--features local-chat-api,cuda` (the served surface has
  no CPU mode);
- a device window: it starts a process that makes device calls.

What it does per point: sizes the prompt with the server's own tokenizer through
`/v1/messages/count_tokens` until the rendered prompt is exactly 512/1024/2048
tokens (bisection, never an estimate), then sends the stream shape (timing
first byte and first `delta.content`) and the json shape. `fresh` starts a new
server process — the only way an HTTP request meets an empty engine
`RangeCache`; `warm` repeats the same prompt on the same process. The OS page
state is a separate axis: the script records `page_state=unknown` and never
claims a drop.

**None of these runs happened here. The patch contains no measurement and
claims no speed, fit or scaling number.**

## 5. Run matrix — exact commands, both hosts

### 5.1 the approved single-GPU machine — the served device run (needs the window)

```sh
cd <checkout at the measured revision>
export NVDRIVER_SOURCE=<explicit per-session nvdriver clone>
[ -d "$NVDRIVER_SOURCE/.git" ] || git clone https://github.com/nvdriver/nvdriver.git "$NVDRIVER_SOURCE"
python3 -B scripts/check-nvdriver.py                     # run-start identity; quote the PASS line

# the on build: the counters feature is off by default, so it is named here
DEVGATE_ROOT="$PWD/.devgate" python3 -B scripts/rebuild.py -- \
  bash -c 'cargo build --locked --release --features local-chat-api,cuda,cuda-counters'

python3 scripts/measure-served-qwen35.py \
  --pack "$RUSTILIO_Q35_MODEL" --tokenizer "$RUSTILIO_Q35_TOKENIZER" \
  --binary target/release/rustilio-engine \
  --cell A16 --lane stock --context 4096 --device 0 --kv Q4_0 \
  --lengths 512,1024,2048 --repeat 3 --counter-build on --out runs/tk0127/on

# the off build: the same command without cuda-counters, then the same matrix
DEVGATE_ROOT="$PWD/.devgate" python3 -B scripts/rebuild.py -- \
  bash -c 'cargo build --locked --release --features local-chat-api,cuda'
python3 scripts/measure-served-qwen35.py ... --counter-build off --out runs/tk0127/off

python3 -B scripts/check-nvdriver.py --verify-only --expect <run-start-sha>
```

The in-process half of the same campaign is 0007's matrix
(`RUSTILIO_PREFILL_SCALING=1 RUSTILIO_Q35_MODEL=… RUSTILIO_Q35_BACKEND=cuda
cargo test --locked --features cuda,cuda-counters --test prefill_scaling --
--ignored`); the served rows are comparable to it only where Sec. 6.2's fields
agree, and are never averaged with it.

### 5.2 a CPU-only host — served rows are `NOT_RUN`, with the named blocker

`serve-qwen35` exists only under `all(local-chat-api, cuda)` and
`serve_verified_qwen35` constructs `Cuda` before it binds the listener, so the
served surface has no CPU mode and this patch adds none (a CPU serving mode is
forbidden by the rules this repository runs under). Such a host therefore cannot
produce a served row from any artifact copy. Its contribution to the campaign
is the in-process CPU-oracle rows only:

```sh
RUSTILIO_PREFILL_SCALING=1 RUSTILIO_Q35_MODEL="$RUSTILIO_Q35_MODEL" \
  cargo test --locked --features gguf,qwen-tokenizer --test prefill_scaling -- --ignored
```

Those rows carry `backend=cpu` and print every device key as `-` (0007), so
they never join a served row: a served row and an oracle row are two cells, not
a comparison.

### 5.3 Expected rows

Declared before the first sample, never edited (design Sec. 1, Sec. 2):

```
PROFILE_CELL v=1 cell=A16 lane=stock backend=cuda device=0
PROFILE_CELL artifact_sha256=0c9fc69c…8d4df artifact_bytes=1606323584 kv=Q4_0 context=4096
PROFILE_RUN v=1 lengths=512,1024,2048 paths=batched cache_states=fresh,warm served=stream,json sample_floor=BLOCKED:architect-input repeat=3 page_drop=none page_state=unknown
```

then per request one `PROFILE …` (Sec. 3) and one `CLIENT …` plus its
`SERVED_JOIN req=… profile=yes`, and `n=3` per (length, cache, shape) cell with
the `smoke` label until `product-measurement-09` names a numeric floor.

## 6. Interaction with W-1 (0007) — the seam

Two patches, one row format, and a named seam so no print site has two owners:

- **0007 owns** `src/metrics.rs`, the carriers, and the in-process print site in
  `tests/prefill_scaling.rs`.
- **0018 owns** `src/local_chat_api/served.rs` and the served print sites
  (`src/local_chat_api.rs`, `src/local_chat_api/anthropic.rs`). It never edits
  0007's print site.
- **The seam is `Counters::line()`.** The served row calls the same function for
  its counter block, so a change to a counter name, order or set lands once and
  both rows follow. If 0007 later adds a counter, 0018 needs no edit and the two
  rows cannot drift.
- **`prefill_ms` moved halves on purpose.** 0007's Sec. 10 item 3 says it
  deliberately did not add `Generation::prefill_ms`; 0018 adds it (with
  `total_ms` and the session facts) because it is only consumed by the served
  row. If W-1 also adds it, drop that hunk from 0018 and keep the rest.
- **Both patches extend the same key space.** 0018's row is a superset:
  `req`, `cell`, `lane`, `build_rev`, `v=1`, the interval keys, `verify_bytes`,
  `head_*`, `shape`, `stop`, `generated_tokens`. 0007's row is unchanged by
  0018, so a reader diffing the two sees only the keys the served path adds —
  exactly what design Sec. 4 asks for.

Order: 0007 first (0018 does not compile without `src/metrics.rs`), then 0018,
then re-run the gates. Neither patch touches the other's byte range, so a
different order of *review* is fine; a different order of *apply* is not.

## 7. Validation record (CPU only)

Scratch trees at the shelf cut, each with its own `CARGO_TARGET_DIR`. The
repository checkout was not written.

| Check | Result |
| --- | --- |
| `git apply --check` on a clean 0007 tree | exit 0 |
| `cargo fmt --all -- --check` | clean |
| `cargo check --locked --all-targets --all-features` | ok |
| `cargo clippy --locked --all-targets --all-features -- -D warnings` | ok |
| `RUSTDOCFLAGS=-D warnings cargo doc --locked --no-deps --all-features` | ok |
| `cargo test --locked` (CPU default) | 342 passed, 0 failed — **identical count to 0007-only** |
| default-feature suite output, before vs after (every printed fixture line, sorted) | **byte-identical** |
| `cargo test --locked --all-features` | 560 → **566** passed, 0 failed |
| all-features suite output, before vs after | 6 added lines, no other line differs |
| test inventory delta | +6 (4 `lifecycle` timeline tests, 2 `served` row-contract tests), 0 removed, 0 renamed |
| `implementation_audit.py --report` | **byte-identical** to 0007-only |
| `openspec_proof_gate.py --check` | 147/265 proven both sides; failures 154 → 157; checked 1141 → 1143 (Sec. 8) |
| `tests/citation_policy.rs` | 4 passed / 4 |
| harness script syntax | `ast.parse` clean; not executed (no artifact, no device) |

The inertness claim is the two "identical" rows: the local-chat-api module is
feature-gated, so the default CPU build compiles none of the new code, and the
all-features suite prints every existing value unchanged with six new tests.
`RUSTILIO_PROFILE` unset leaves the phase marks in place (five clock reads per
request) but prints nothing and allocates nothing; `counter_build=off` removes
the counters and `verify_bytes` entirely.

Eight test-fixture sites construct the extended public structs and needed the
new field or the plain constructor: `Answer`/`StreamAnswer` in
`tests/local_chat_api.rs` (4 sites), `tests/request_lifecycle.rs` (3) and
`tests/support/qwen35_chat_budget.rs` (1); `Generation` in `tests/runtime.rs`,
`tests/sessions.rs` (six literals) and `tests/smollm2_batching.rs` (now
`Generation::plain`). **No assertion changed.** `Generation`'s `PartialEq` is
now written by hand to compare tokens and stop reason only: the interval fields
are observations and a parity control must not compare a wall clock. That is the
one semantic edge of the patch and it is deliberate.

## 8. Proof-gate drift (for W-5)

This patch changes bytes of bound sources, so `--check` re-hashes them. At the
0007-only tree versus 0018: **15 rows' recorded hashes move, no requirement
gained or lost a marker, proven stays 147/265, failures 154 → 157, checked
1141 → 1143.**

| Requirement | Moved sources |
| --- | --- |
| `product-accelerator-18` | `src/local_chat_api/served.rs` (**new source in the row**), `src/packed_generate.rs` |
| `product-core-06` | `src/packed_decoder.rs`, `src/packed_generate.rs`, `src/packed_operators.rs` |
| `product-core-07` | `src/packed_decoder.rs`, `src/packed_operators.rs` |
| `product-core-08` | `src/packed_generate.rs` |
| `product-loopback-01` | `src/local_chat_api/lifecycle.rs`, `src/local_chat_api/qwen35.rs`, `tests/request_lifecycle.rs`, `tests/support/qwen35_chat_budget.rs` |
| `product-loopback-02` | `tests/support/qwen35_chat_budget.rs` |
| `product-loopback-04` | `src/local_chat_api/qwen35.rs` |
| `qwen36-anthropic-local-messages-01` | `src/local_chat_api/anthropic.rs` |
| `qwen36-local-chat-api-01/-02/-04` | `src/local_chat_api.rs` |
| `qwen36-local-chat-stream-01` | `src/local_chat_api.rs` |
| `qwen36-standard-sdk-interop-01` | `src/local_chat_api.rs` |
| `qwen36-packed-text-chat-03` | `src/lib.rs` |
| `chat-api-02` | `tests/local_chat_api.rs` |

Only three of the fifteen were hash-clean at base before this patch; the other
twelve were already inside the 25-row drift set W-5 adjudicates. No marker was
removed, no `spec:` comment moved to a different statement, and the ledger was
not touched. The per-row census belongs to W-5's single reviewed rebuild at its
own commit; this list is the delta 0018 adds to that review.

Two files are new and carry their own marker: `src/local_chat_api/served.rs`
opens with `// spec: product-accelerator-18` (it is the served half of that
requirement's evidence path), and it enters `product-accelerator-18`'s source
list on the next `--build`. That is the only source-list change in the patch.

## 9. What this patch deliberately does not do

- No measurement, no run, no row produced. `PROFILE_CELL` and `PROFILE_RUN` are
  printed by the harness at run time, not by the patch.
- No device call, no driver action, no window opened.
- No CPU serving mode: the served surface stays explicit-CUDA and a CPU-only
  host's served rows stay `NOT_RUN` with the blocker named in Sec. 5.2.
- No change to the request state machine's decisions: only clock reads. The one
  observable addition is that `life.received()` and `life.body_read()` are now
  called; both are no-ops after the phase moved on, and both are refused rather
  than stamped when their precondition is missing.
- No rates, no bandwidth, no occupancy (design Sec. 3.5), no page-drop method.
- No claim that the serial surface is throughput: `max_in_flight=1,
  max_queue=0`, so `queue_ms` is 0 by construction and is recorded, not omitted.
