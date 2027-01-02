# RUSTILIO gap register — ranked, actionable (review-2026)

Sanitized 2026-12-25 (D-REV-1): host identity and absolute paths removed; unredacted copy in the local infra-info drop.

Baseline tree: `188dfde` ("Wire the AIGGP gate overlay and register the size policy"). Snapshot commit `582794f` adds review docs only and changes no tree fact used here. Scope is documentation and planning only: no implementation, no sign-off, no hardware, no CI dispatch, no new model runs, no merges, no driver handoff, no staging/commit. Every row below is a proposal, not an approval.

Evidence labels used on each row:

- **measured** — a result recorded in a repo doc and quoted here; a provenance/era note names when, and it is not re-executed or re-accepted.
- **inspected** — static read of a committed file at `188dfde`.
- **inferred** — arithmetic or cross-document inference from inspected facts.
- **unverified** — claimed somewhere, not re-checkable here.
- **blocked** — a gate disposition, never an evidence class: an owner-scheduled window, decision or host is missing and nothing ran, so the row stays `unverified`.

Cross-references to the current snapshots live in `docs/review-2026/snapshots/` (`logs0..4`, `queues`, `research`, `spec-diffs`, `wave`).

Proposed sprint map (P = zero-based phase index; `.x` = child slug). These child changes are proposed under `openspec/changes/<slug>` with parent `local-inference-2026`; none exist at `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5`.

| Phase | Child paths | Scope |
| --- | --- | --- |
| P0 product-evidence | `product-evidence/baseline-ledger` (.1), `product-evidence/gate-integrity` (.2) | Portfolio manifest and workload contracts including quality and performance targets declared before results; reference provenance; tri-state gates; safety. Pin `1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5` against historical snapshots. |
| P1 product-core | `product-core/artifact-lifecycle` (.1), `product-core/graph-state` (.2) | Checked ingest and stable identity, shard joins, tensor-level types vs labels, native and GGUF adapter contract; immutable model vs request state, operator capability matching, independent CPU oracle, transaction/rollback, two graph contracts (primary hybrid plus a materially different contrast graph). |
| P2 product-loopback | `product-loopback/text-contract` (.1), `product-loopback/request-lifecycle` (.2) | Template, stops, reasoning, structured tools and malformed inputs; SSE/JSON differential tests; API/SDK limits; overlap/cancellation/backpressure, per-session isolation, bounded scheduler. |
| P3 product-measurement | `product-measurement/matched-benchmark` (.1), `product-measurement/resource-accounting` (.2) | Baselines and methodology declared before runs, cold/warm pages, prefill/TTFT/actual decode, percentiles, comparable cells and quality; concrete resource algebra per tier and state, memory/IO counters, physical vs logical, long-context steps, fail before allocation. |
| P4 product-efficiency | `product-efficiency/packed-operators` (.1), `product-efficiency/residency-policy` (.2) | Packed per-tensor layout and kernel conformance, bounded scratch, heterogeneous quants; tier policy GPU/RAM/SSD, route locality/bank-hit traces, read-ahead, cancellation, spill and visible budget fallback vs reject. |
| P5 product-accelerator | `product-accelerator/device-qualification` (.1a stock fixture, .1b calibration), `product-accelerator/accelerated-inference` (.2) | ~~Interchangeable backends~~ **superseded 2026-12-25 as a driver claim**: nvdriver replaces the kernel module only, the NVIDIA userspace is unchanged and there is no second userspace backend to select ([GPU-PLAN](../GPU-PLAN.md)); P5.1a stock-fixture qualification after P0 and D-LI-05, then P5.1b calibration-model parity through a minimal calibration backend; P5.2 adds general backend coverage, measured transfer, explicit multi-device split plan and rollback, and the primary model. The alternate driver is a separate self-authorized track (D-LI-07) and no driver is implemented here, but a current same-cell nvdriver PASS is an additional requirement for every P5 qualification, never a replacement for the stock controls (D-REV-4, ratified 2026-12-25); its contract and hardware are approved separately and execution is self-authorized. |
| P6 product-release | `product-release/release-readiness` (.1), `product-release/expansion-qualification` (.2) | P6.1 is a one-model daily release; P6.2a makes a distinct second graph mandatory for any platform claim; P6.2b keeps every other expansion separate. Quality/tool/error and sustained performance gates; packaging, operator controls. Separate future qualification: native, vision-embedding parity, verifier-only speculative differential, wider parity backlog including product surfaces and multi-device, each gated independently. |

Order is dependency order, not numeric. P0 first; then P1.1 with P3 design only (P3.2a resource/admission algebra and P3.1a benchmark methodology) in parallel. P3 execution and measurement require a real graph and repeat per path; no P3 measurement precedes P1.2. P1.2 and P4.1 require P1.1 and the resource contract; P4.2 requires P1.2, P4.1 and the contract; P2 requires P1.2 and the admission contract. Only the P5.1a stock fixture is independent at entry after P0 and the D-LI-05 safety decision, on a named GPU host and not dependent on the alternate driver lane; D-REV-4 separately makes a current same-cell nvdriver PASS an additional completion requirement for every P5 qualification, in addition to the stock controls and never replacing them. P5.1b requires a current same-cell P5.1a PASS, P1.1 verified identity, the P1.2 CPU oracle for that calibration graph, P3.2a admission and the P4.1 packed path for the Qwen3.8 2B Q6_K calibration; P5.1b brings up its own minimal calibration backend and does not depend on P5.2. P5.2 requires P5.1, P4 and P1.2 and covers the primary model plus transfer/split. P6.1 requires P0–P4 results including actual measurements, and P5 if the envelope is claimed; P6.2a needs P6.1, P1.2, P4.1 and the resource contract, and P6.2b is separate. The alternate driver is a separate self-authorized track; H1 is a self-authorized track. Never test negatives on a device: refusal and fail-closed proofs run off-device behind the real injected probe seam under `tests/`, with test doubles used only to prove refusal, fail-closed or error-boundary behaviour and never a success, parity, quality or acceptance claim (D-REV-2, 2026-12-25). LLMs OFF: every run named here is a proposed future experiment.

Design target is constrained local consumer hardware (GPU/RAM/SSD): tiering, read-ahead and interchangeable Rust operators, with local serving in scope. Cross-model routing/cascades and agent orchestration are out of scope. Owned models drive design, not loader support; no download.

Severity: **S1** blocks any product/parity claim; **S2** blocks one inventory row or a correctness/security assumption; **S3** evidence-integrity or quality; **S4** hygiene.

---

## Ranked gap register

### GAP-001 — Full-file vs sparse proof (S1, measured; recorded-run history, not re-executed here)
- **Location:** `docs/qwen36-greedy.md:17`, `docs/qwen36-head.md:20`, `docs/qwen36-local-api.md:18`, `src/local_chat_api.rs:900-912`.
- **Observed impact:** every Qwen3.6 result in the recorded runs is bounded range emulation over the 22,853,663,008-byte pinned GGUF (pinned 16 MiB prefix + selected spans; head = 61 spans / 540,344,320 bytes). No whole-file install, no whole-file SHA at serve time in any recorded run, and `docs/qwen36-local-api.md:18` states the whole-file CLI startup "is not exercised here with a full model file." Head logits and token IDs agree on the selected ranges, but the object is never authenticated end-to-end.
- **Owner / sprint:** engine core eng → P1 `.1 artifact-lifecycle`.
- **Fix / exit gate:** verify the exact full owned object at whole-file SHA-256 (the owned Qwen4 38.58 GB base is the first candidate), then drive a real prefill/decode from it. Exit: one whole-file-SHA-verified owned artifact produces independently matched tokens; sparse and prototype-oracle results stay labelled separately.
- **Blocked decision:** needs an owner-authorized host and a full-file verification window; no download and no new acquisition. The prototype Qwen3.6-35B pin is a historical oracle, not the release path.

### GAP-002 — Artifact continuity: metadata tuple, not inode (S2, inspected)
- **Location:** `src/local_chat_api.rs:850-895` (`open_verified_pack`), comment at `:848-850`; related claim `src/gguf.rs:466`.
- **Observed impact:** the SHA is computed once at open, then every later reopen re-checks only `(len, mtime, ctime, ctime_nsec)` (`:868-872`, `:891`). The doc comment asserts "a path swap cannot present a different inode as verified," but the guard never records `st_dev`/`st_ino`. A different inode of equal size whose timestamps are reproduced can pass the reopen guard without re-hashing. `src/gguf.rs:466`'s "inode is the authority" wording is likewise unsupported by the closure.
- **Owner / sprint:** serving/API eng → P1 `.1 artifact-lifecycle` (with P0 `.2 gate-integrity`).
- **Fix / exit gate:** hold the original fd for the run (dup per read) or compare `(dev, ino, len)`; add a test that swaps to a same-size, same-times different inode. Exit: the swap is rejected, or continuity is proven by descriptor identity.
- **Blocked decision:** none; this is local code + test.

### GAP-003 — Real EOS, token cap, output quality unproven (S1, measured; recorded-run history, not re-executed here)
- **Location:** `docs/qwen36-local-stream.md:21`, `docs/qa/2026-12-22-qwen36-local-api.md:3`, `docs/parity/strata-v0.2.38.md:13` (INF-01), `src/local_chat_api.rs:27` (`MAX_NEW=96`, raised from 32 at `ec04189`), `:929` (context `1..=1024`).
- **Observed impact:** every real loopback answer ends at `TokenLimit` (`Hello!`), not model EOS; EOS is exercised only by shared-loop fixtures (`tests/local_chat_api.rs:262,374`). Product output is ≤96 tokens into a ≤1024-position context (the observation below was written when the ceiling was 32), so there is no evaluated full answer, no real stop-on-EOS, and no output-quality gate. The prototype Qwen3.6-35B is a historical oracle; no owned graph has passed this gate.
- **Owner / sprint:** model integration → P1 `.2 graph-state`.
- **Fix / exit gate:** on the prototype or an owned graph, a real run reaches the model EOS with `finish_reason: stop`, plus 100% exact deterministic tokens/stops/EOS and finite logits against an independent same-artifact reference on a fixed corpus. Task/tool quality is scored separately under a predeclared tolerance. Exit: at least one real EOS emission with matching tokens/logits, or the cap is documented as a non-product slice.
- **Blocked decision:** longer-context/quality-gate scope; ties to GAP-005/GAP-009 limits.

### GAP-004 — CLI negative-route matrix is fixture-only; live loopback is happy-path (S2, measured; recorded-run history, not re-executed here)
- **Location:** `tests/local_chat_api.rs:73` (405/404 negatives), `:157`, `:210`, `:368` (live text), `:481` (real reset), `:939` (Anthropic reset); `docs/qwen36-local-api.md:27`.
- **Observed impact:** measured historically, real live loopback tests do exist and are genuine (JSON `Hello`; live SSE with the decode held behind a gate; observed TCP reset with server reuse). The live SSE answer is two tokens and stops at `TokenLimit`, not EOS. But 404/405/Origin/oversized/chunked refusal is proven against fixtures, and the CLI `serve-qwen36` real-pack startup is unexercised (GAP-001). The negative matrix and the real path are never combined.
- **Owner / sprint:** serving/API → P2 `.1 text-contract`.
- **Fix / exit gate:** run the refusal matrix through the real pack path, or split the evidence labels honestly. Exit: real CLI pack passes at least 404/405/Origin/body-limit negatives, or the register records the matrix as fixture-only by design.
- **Blocked decision:** GAP-001 full-file artifact.

### GAP-005 — Scaling/memory: 485-tile head vs four-block anecdote (S2, inferred; arithmetic over inspected doc figures)
- **Location:** `docs/qwen36-head.md:20` (485 x 512-row tiles, 540,344,320 bytes), `docs/qwen36-memory.md:24` (table: resident VmHWM 540,748 KiB / file-backed 39,976 KiB on a 465-range, 4-block sparse carrier).
- **Observed impact:** 248,320 rows / 512 = 485 head tiles; the only process-memory figure is a four-block sparse-carrier anecdote (its own text excludes page cache, allocator overhead, and the other 36 blocks). No measured RSS, admission bound, or read count exists for the full head or the 40-block stack. Treating 540,748 KiB as the model footprint would be wrong.
- **Owner / sprint:** perf → P3 `.2 resource-accounting`.
- **Fix / exit gate:** measure VmHWM + packed-read counts for a full-head (485-tile) and a full-stack run under the P3.2 resource algebra. Exit: a measured budget at the named tile count/bytes, not extrapolated from the 4-block carrier.
- **Blocked decision:** GAP-001 full-file artifact.

### GAP-006 — Real performance and fit missing (S2, inspected; committed docs at `188dfde`)
- **Location:** `docs/parity/strata-v0.2.38.md:26` (PERF-01), `docs/architecture.md:9`.
- **Observed impact:** no target prefill/decode, latency, draft-acceptance, long-context memory, concurrency or sustained-run numbers; only fixture and CPU slices. Release-table Strata numbers are publisher-reported and explicitly not reproduced.
- **Owner / sprint:** perf → P3 `.1 matched-benchmark`.
- **Fix / exit gate:** declare the baseline and methodology before the run; pair prefill/decode + RSS on one pinned target vs a named reference at identical model/quant/backend/settings, raw samples included. Exit: the same cell measured on both sides, or the RUSTILIO number alone labelled non-comparative.
- **Blocked decision:** device cell (GAP-011) for any GPU number.

### GAP-007 — Inkling2 is bounded operator slices plus a short native scalar text sample (S2, measured; recorded-run history, not re-executed here)
- **Location:** `docs/parity/strata-v0.2.38.md:34`, `docs/inkling2-*.md` (layer proofs through physical layer 17, repeat controllers), `docs/inkling2-native-index.md` (`native-text`).
- **Observed impact:** real descriptors, layer-zero through final-core visits, and repeat-entry controllers are independently verified. The two proof paths differ: the native `.strata` raw scalar CPU path does generate short bounded text (`native-text` / `generate_native_scalar_text`; the pinned two-token `!` sample stops at `TokenLimit`, with no native EOS, long-context, chat, serving or device proof), while the Inkling GGUF work is operator slices only with no text generation. Neither path has device execution or parallel slots, and the native sample does not establish unbounded generation or EOS. The two raw global K-convolution deviations are recorded separately from verified values.
- **Owner / sprint:** model adapter → P6 `.2 expansion-qualification`.
- **Fix / exit gate:** one Inkling pack generates text tokens matching the reference over a multi-position pass. Exit: real output tokens + stop, labelled separately from operator proofs.
- **Blocked decision:** pack choice + full artifact (GAP-001 pattern).

### GAP-008 — SmolLM2 is bring-up/oracle, not a product target (S3, measured; recorded-run history, not re-executed here)
- **Location:** `docs/smollm2.md`, `docs/parity/strata-v0.2.38.md:13`.
- **Observed impact:** measured (recorded-run history, not re-executed here): 135M CPU FP32, 1024-token cap, independent Transformers oracle, no speed/quality/long-context/CUDA/Strata claim. The weights are absent in the owned store, so it cannot anchor a product gate. Correct as an oracle; must not be cited as a target row.
- **Owner / sprint:** parity → P1 `.2 graph-state`.
- **Fix / exit gate:** keep as reference; no product claim. Exit: no SmolLM2 number presented as a target.

### GAP-009 — Service limits and lifecycle unproven (S2, inspected)
- **Location:** `src/local_chat_api.rs:27` (≤96 new, raised from 32 at `ec04189`), `:929` (context 1..=1024), `:26` (64 KiB body), single serial handler (`docs/qwen36-local-api.md:18`); `docs/parity/strata-v0.2.38.md:19` (INF-07).
- **Observed impact:** fixed loopback only, one synchronous request, no auth/remote/chunked bodies/overload/queue bounds; cancellation during CPU compute is not preempted (`docs/qwen36-local-stream.md:21`). No scheduling, slots, or recovery.
- **Owner / sprint:** serving → P2 `.2 request-lifecycle`.
- **Fix / exit gate:** declared limit policy plus queue/overload/cancellation behavior tested, or the slice is documented as non-product. Exit: INF-07 cases (overlap, isolation, bounds, recovery) either measured or explicitly out of scope.
- **Blocked decision:** GAP-001 + GAP-011 for realistic load.

### GAP-010 — No packaging, version, installer, or update (S3, inspected)
- **Location:** `Cargo.toml:1-5` (`version = "0.1.0"`, `publish = false`); `docs/parity/strata-v0.2.38.md:25` (CTL-03).
- **Observed impact:** no artifact, identity, install path, resumable package acquisition, or single-pass update. Independent engine/control/app versioning absent.
- **Owner / sprint:** release → P6 `.1 release-readiness`.
- **Fix / exit gate:** an installable artifact with a pinned version identity and an update/validation path. Exit: fresh install + prior-version upgrade + failure recovery all traced.
- **Blocked decision:** packaging policy (license/redistribution) is an owner decision; no weights ship.

### GAP-011 — GPU path is fixture-only; no model runs on device (S1, measured; out-of-envelope 2026-12-24 history)
- **Location:** `README.md` CUDA section, `docs/qa/2026-12-24-cuda-device-parity.md` ("does not prove" list), `docs/architecture.md:35`.
- **Observed impact:** measured in out-of-envelope 2026-12-24 history: real Ada `sm_89` JIT, launch and fixture parity passed at `atol=0.00001, rtol=0.00001` (2026-12-24 QA note), but there is no Qwen/Glimmer/SmolLM2 CUDA model path, no quantized kernels, no multi-device/throughput/memory. Those 2026-12-24 records are labelled history: they support no acceptance, parity or performance claim and earn no PASS/FAIL disposition, and no in-envelope GPU run exists (see [README.md](README.md), "Scope and validation limitations"). The CUDA fixture path exists; model acceleration is not.
- **Owner / sprint:** backend → P5 `.2 accelerated-inference`.
- **Fix / exit gate:** only after a current same-cell P5.1a PASS, P1.1 verified identity, the P1.2 CPU oracle, P3.2a admission and the P4.1 packed path, a minimal calibration backend brought up in P5.1b runs the owned Qwen3.8 2B Q6_K (not Qwen3 2B) on device matching the CPU reference; P5.2 then covers the primary model and measured transfer/split. Exit: a real model's tokens/logits match the independent oracle on the device, or the device row stays fixture-only.
- **Blocked decision:** GPU host/window and safety prerequisites (D-LI-05) for stock P5.1a; the alternate-driver lane is a separate self-authorized track and not a prerequisite for entering the stock lane, but D-REV-4 separately makes a current same-cell nvdriver PASS an additional completion requirement for every P5 qualification, in addition to the stock controls and never replacing them (ratified 2026-12-25).

---

## Driver brief concerns (F1–F9) — all nine, preserved

These are the reviewed driver concerns; none is a support claim. They belong to
the alternate-driver lane, which is a separate self-authorized track. None is a requirement
for stock P5 `.1 device-qualification`: only the P5.1a stock fixture is
independent after P0 and the D-LI-05 safety decision, on its own separately
approved host/window, and its entry does not require nvdriver, H1 or F1–F9 evidence; D-REV-4 separately makes a current same-cell nvdriver PASS an additional completion requirement for every P5 qualification, in addition to the stock controls and never replacing them (ratified 2026-12-25). H1 is
self-authorized, and no negative/failure case is tested on a device:
refusal and fail-closed proofs run off-device behind the real injected probe
seam under `tests/`, with test doubles confined to refusal, fail-closed and
error-boundary behaviour and never cited for a success, parity or acceptance
claim (D-REV-2, 2026-12-25).

### GAP-DRV-01 — F1 topology (S2, inspected)
- **Location:** `src/driver.rs:139-186` (`classify`, `modules_disagree`), `src/driver/probe.rs:20-52`.
- **Observed impact:** identity is inferred from a single `/proc` banner plus `/sys/module/{nvidia,nvidia_rs}` presence; nvdriver presents `nvidia` as a link, and multi-GPU topology is untested. A host with mixed module state or a renamed/linked module can misclassify; device ordinal beyond 0 is unproven.
- **Owner / sprint:** alternate-driver lane (self-authorized); not stock P5.1.
- **Fix / exit gate:** classify a real nvdriver host and a mixed module state. Exit: recorded banner+module agreement on a real host, or the topology limits documented.

### GAP-DRV-02 — F2 failed-insmod dmesg not captured (S2, unverified; disposition blocked — nothing ran)
- **Location:** `docs/research/alternate-driver-support/01-nvdriver-platform.md:638`, `openspec/changes/alternate-driver-support/sprints/03-vfio-nvdriver-experiment.md:71`.
- **Observed impact:** the required full pre-insmod `dmesg`, RM/UVM statuses, `nvidia-smi -q`, `modinfo`, `srcversion` capture has never executed (no nvdriver boot exists).
- **Owner / sprint:** alternate-driver lane (self-authorized); not stock P5.1.
- **Fix / exit gate:** a failed-insmod bundle with those fields + exit status. Exit: the bundle exists and names a blocker.

### GAP-DRV-03 — F3 separate loader proof (S2, inspected)
- **Location:** `src/cuda_soname.rs:87-116` (`dlopen` and `interposed_open`; anchor at `:121-123`).
- **Observed impact:** the interposed `dlopen` that maps `libcuda.so → libcuda.so.1` is proven only by unit tests and the Ada run where it loaded. It has no separate proof on a host whose `LD_LIBRARY_PATH` actually shadows the toolkit stub (the failure it exists to fix), and no negative proof that a stub shadow is avoided.
- **Owner / sprint:** alternate-driver lane (self-authorized); not stock P5.1.
- **Fix / exit gate:** run on a stub-shadowing `LD_LIBRARY_PATH` and show the real driver binds. Exit: the stub-shadow host passes parity with the interposer, and fails without it (non-vacuous).

### GAP-DRV-04 — F4 version + GPU binding (S2, unverified; disposition blocked — nothing ran)
- **Location:** `openspec/changes/alternate-driver-support/specs/nvdriver-ci-lane/spec.md` (drv-lane-01), `.guardrails/spec-dispositions.json` (drv-lane-01/03/05 NOT_RUN).
- **Observed impact:** the lane must assert a pinned driver version and the requested device before any GPU work; no such run exists. Driver×userspace×NVRTC cells beyond the single Ada pair are NOT_RUN.
- **Owner / sprint:** alternate-driver lane (self-authorized); not stock P5.1.
- **Fix / exit gate:** one lane run records version + device + command + exit + whether device execution occurred. Exit: the case is green or NOT_RUN with named owner; promotion stays a recorded decision.

### GAP-DRV-05 — F5 authority before assignment (S2, inspected)
- **Location:** `docs/research/alternate-driver-support/04-ci-runner-infra.md:1459` (recovery authority), `docs/parity/strata-v0.2.38.md` (S5 safety).
- **Observed impact:** recovery is human power-cycle, automation alerts only; no assignment may precede the recorded authority/window. Documented, never exercised; no approval artifact exists anywhere in the snapshots.
- **Owner / sprint:** owner + alternate-driver lane (self-authorized); not stock P5.1.
- **Fix / exit gate:** the authority/window is recorded before any assignment, and the job refuses without it. Exit: a run (or a refused run) that names the authority first.
- **Blocked decision:** owner power-cycle/window authority (tracked, open).

### GAP-DRV-06 — F6 wave2-only lint class (S3, inspected; wave2 branch file and snapshot logs)
- **Location:** `gh/queue-wave2:src/quant_codecs.rs:135` (absent on `188dfde`); `Cargo.toml` has no `rust-version`; host clippy `0.1.97` vs lane `0.1.100` (`snapshots/logs3.md`).
- **Observed impact:** an eight-site `needless_range_loop`/`chunks_exact_to_as_chunks` class fails the lane only on wave2; the shipped tree cannot name it. The `gqa.rs:148` single suppression is not the whole class.
- **Owner / sprint:** toolchain/CI → P0 `.2 gate-integrity`.
- **Fix / exit gate:** pin `rust-version`, or apply the eight-site `as_chunks` rewrite. Exit: local clippy reproduces and passes the class.

### GAP-DRV-07 — F7 override fallthrough vs first-only (S2, inspected)
- **Location (as found, pre-exit):** `src/cuda.rs:20-27` (comment "compiled alone, an explicit pin never silently falls back"), `src/nvrtc_compat/mod.rs` (`select` fell through to discovered candidates after a rejected override, then at `:233-260`), `openspec/changes/nvrtc-generation-selection/specs/nvrtc-generation-selection/spec.md` (nvrtc-sel-02 said only "before discovery").
- **Observed impact (pre-exit):** two semantics coexisted: the offline `compile_ada_ptx` treated `RUSTILIO_NVRTC` as absolute first-only; the runtime `select()` would try discovered toolkits after an explicit override PTX was rejected. The spec did not say which was intended, so an operator pin could silently be bypassed at runtime.
- **Owner / sprint:** CUDA backend → P5 `.2`.
- **Fix / exit gate:** one stated policy (first-only vs first-then-fallthrough) enforced in both paths with a test. Exit: the override behaves identically in `compile-ptx` and `check-cuda`, matching the spec.
- **Status 2026-12-25:** exit implemented on code at this commit -- first-only pin policy in runtime `select` (`src/nvrtc_compat/mod.rs:241-270`; pin branch before discovery), enforced again at the `select_from` seam (`:279-314`, attempt list taken from the `pinned` argument, never the caller's slice) with pinned refusal `:319-324`, plus always-run seam tests (`src/nvrtc_compat/pin_policy_tests.rs`, GAP-DRV-07/nvrtc-sel-01/nvrtc-sel-02). Re-documented by the dated addendum in `openspec/changes/driver-offline-preflight/design.md` (addendum #3), the drv-pf-04 parenthetical, and the companion package `openspec/changes/nvrtc-pin-first-only/`. Proof NOT_RUN(builds paused); the box stays unchecked -- the post-commit audit owns the tick.

### GAP-DRV-08 — F8 mixed compiler calls into device (S3, inspected)
- **Location:** `src/nvrtc_compat/mod.rs:241-270` (`select` compiles each generation then `ctx.load_module` in `src/cuda.rs:63,114`).
- **Observed impact:** acceptance testing loads PTX from successive NVRTC generations into one live device/module loader; alternating compilers on a single process is unproven for side effects or leaks. The design accepts the first load and drops the rest.
- **Owner / sprint:** CUDA backend → P5 `.2`.
- **Fix / exit gate:** a multi-toolkit run shows clean module lifecycle across rejected generations. Exit: repeated mixed-compiler selection leaves no loadable-module leak (or documented bound).

### GAP-DRV-09 — F9 global loader stub exposure (S3, inspected)
- **Location:** `src/cuda_soname.rs:87-93` (`#[unsafe(no_mangle)] extern "C" fn dlopen`), forward in `interposed_open` (`:98-116`); anchor at `src/cuda_soname.rs:121-123`.
- **Observed impact:** the process exports a global `dlopen` that redirects exactly `libcuda.so` and forwards everything else. The blast radius is one name and the forward is faithful, but global symbol interposition is not proven non-exploitable: any in-process `dlopen("libcuda.so")` is redirected, and the anchor (`:121-123`) must stay live or the interposition vanishes silently. Before this exit, no test bounded this to the CUDA loader.
- **Owner / sprint:** CUDA backend / security review → P5 `.2`.
- **Fix / exit gate:** a test that enumerates the interposer's effect and shows only the intended name changes. Exit: the exposure is bounded and documented, not "no exploit found."
- **Status 2026-12-25:** exit implemented on code at this commit -- an always-run decision table in the `src/cuda_soname_tests.rs` module (`driver_alias_decision_table_covers_exact_name_and_near_misses`) enumerates the exact unversioned final component and every named near miss, prefix preservation is asserted separately, the real forward is run against recording loaders (`interposer_forwards_the_alias_first_then_the_original_name`: alias first with the caller's flags, original retried on failure, near miss direct, null forwarded), the two anchor call sites are pinned by a source test, a second source test pins the single `#[unsafe(no_mangle)]` export (`exactly_one_symbol_is_interposed`), and the module docs carry a `# Bound` section (path-preserving rewrite, original-name fallback, flags/null forwarded, no other symbol, anchor requirement). The duplicated table at the old `src/cuda.rs:420-447` moved here. Re-documented by addendum #4 in `openspec/changes/driver-offline-preflight/design.md` and the package `openspec/changes/cuda-loader-interposer-bound` (requirement `drv-sel-07`). Tests NOT_RUN(builds paused); the box stays unchecked -- the post-commit audit owns the tick.

---

## Evidence-integrity and merge notes

### GAP-DOC-01 — Exact-line gate is impossible at `src/main.rs:176` (S2, inferred; committed code plus 2026-12-24 history)
- **Location:** `src/main.rs:89-90` (`ATOL/RTOL: f32 = 1e-5`), `:176` (`println!("CUDA parity PASS (atol={ATOL}, rtol={RTOL})")`); gates `openspec/changes/alternate-driver-support/sprints/02-proprietary-baseline.md:60-61` and `05-first-green-and-evidence.md:25-28` plus `docs/research/alternate-driver-support/03-engine-integration-design.md:691` and `04-ci-runner-infra.md:31,181,918` grep the literal `atol=1e-5, rtol=1e-5`.
- **Observed impact:** Rust `f32` `Display` prints `1e-5` as `0.00001`, so the emitted line is `atol=0.00001, rtol=0.00001`, measured historically in [the 2026-12-24 Ada QA note](../qa/2026-12-24-cuda-device-parity.md). `README.md:36` states a formula (`1e-5 + 1e-5 * abs(cpu)`), not the gate literal. A gate matching `atol=1e-5` never matches. The three cited sprints/docs are self-inconsistent with the actual output.
- **Owner / sprint:** QA → P0 `.2 gate-integrity`.
- **Fix / exit gate:** gates match the printed `0.00001` (or the format is pinned). Exit: the gate reproduces the real line and a doctored line fails.
- **Status 2026-12-25:** every gate now names the printed literal `CUDA parity PASS (atol=0.00001, rtol=0.00001)`. `sprints/02-proprietary-baseline.md:52-61` already carried the display explanation and a literal `grep -Fq`; corrected here are `sprints/05-first-green-and-evidence.md:25-28`, `03-engine-integration-design.md` (the sample line read `atol=1e-05`, a third spelling) and `04-ci-runner-infra.md` (three sites: `:31`, `:181`, `:918`; the earlier status mis-cited `:178`, corrected 2026-12-25 by review D3). Correction 2026-12-25 (review D1): this status previously said the two added diagnostic prints were at `src/main.rs:92` and `:106`. `:92` is the existing `CUDA {description}` line; `:106` is the pre-existing FP32 matvec metric print, not a diagnostic line the design adds; and the planned driver-detail `println!` the integration design samples (`driver detail: NVRM version: …`, `03-engine-integration-design.md:689`) does not exist in `src/` (`grep "driver detail" src/` is empty). The prints are planned, not landed. Exit demonstrated statically: `grep -Fq` on the literal accepts the real line (exit 0) and rejects a doctored `atol=1e-5` line (exit 1). No build, no device, no tick.

### GAP-DOC-02 — Stale CUDA/NVRTC path docs vs real Ada QA (S2, inspected; committed code and docs, 2026-12-24 QA as history)
- **Location:** `docs/research/alternate-driver-support/02-cuda-path-compatibility.md:7,23` (the 2026-12-25 re-derivation: a 13-only install is found and tried, citing `src/nvrtc_compat/discovery.rs:102-185`); branch-only `driver-matrix.md` C10/S12; real Ada results in `docs/qa/2026-12-24-cuda-device-parity.md` and `docs/qa/2026-12-24-nvrtc-generation-selection.md`.
- **Observed impact:** on `188dfde` the discovery seeds `/usr/local/cuda` and `/opt/cuda`, scans `cuda-*` trees, and probes loader-visible `libnvrtc.so.13` (`src/nvrtc_compat/discovery.rs:137-172`), so a 13-only install is found and tried. The former `02-...md:20-21` claim and the branch C10/S12 were stale; the `research` snapshot already flags the `/opt/cuda` premise reversal. The real Ada evidence is the two QA docs, not the prose.
- **Owner / sprint:** docs/QA → P0 `.2 gate-integrity`.
- **Fix / exit gate:** re-derive C10/S12 against `188dfde`, delete the 13-only miss claim. Exit: no doc states a path behavior the code contradicts.
- **Status 2026-12-25:** re-derived against shipped HEAD `cce13f5`. The 13-only miss claim is deleted from `02-...md` section 1 and replaced with the code truth: discovery seeds `/usr/local/cuda` and `/opt/cuda`, adds every `cuda`/`cuda-*` tree, scans the multiarch dirs and `LD_LIBRARY_PATH`, and probes `libnvrtc.so.13` first, so a 13-only install is found and tried newest-first and fails closed only when no candidate compiles the kernel source. Three further section 6/7 claims were contradicted by the same rewrite and are corrected with HEAD citations: `nvrtcVersion` is queried per candidate and the accepted version is carried, the cudarc `.so.12` list is kept as a branch-era premise only, and no-NVRTC is reported by the dispatch-free preflight before any context. C10 is a policy constraint (do not claim driver support), not a path behaviour, and stands unchanged; `driver-matrix.md` C10/S12 are branch-only with no file in this repository and are recorded as superseded. Re-documented by the dated addendum in `openspec/changes/nvrtc-generation-selection/design.md`. Evidence: inspected (code at HEAD); no build, no device, no tick.

### GAP-DOC-03 — Quant label drift: UD-Q4_K_XL vs Q4_K_M (S2, inspected)
- **Location:** `docs/qwen36-gguf.md:10` (Unsloth `UD-Q4_K_XL`, 22,853,663,008 bytes, SHA `55983c5a...`), `src/local_chat_api.rs:906-908` (same size/SHA); `docs/qwen36-local-stream.md:21` calls it "the pinned Q4_K_M Qwen3.6".
- **Observed impact:** the pinned artifact is a mixed UD-Q4_K_XL pack, not a plain Q4_K_M. The streaming parity numbers are attributed to Q4_K_M, understating the mixed quant and mislabelling the exact object the `serve-qwen36` SHA gate enforces. This is prototype-oracle material; the owned Qwen3.6 27B is a different graph and no acquisition is assumed.
- **Owner / sprint:** docs/QA → P1 `.2 graph-state`.
- **Fix / exit gate:** all references name UD-Q4_K_XL (or state the exact object SHA). Exit: one label across GGUF, serve, and stream docs matching the SHA-pinned file.
- **Status 2026-12-25:** `docs/qwen36-local-stream.md` now names the pinned `UD-Q4_K_XL` object with its 22,853,663,008 bytes and SHA-256 `55983c5a...`, the same size/digest the `serve-qwen36` gate enforces (`src/local_chat_api.rs:907-908`), so the GGUF, serve and stream documents carry one label and one object digest. This is prototype-oracle material on the 35B; the owned Qwen3.6 27B remains a different graph. Re-documented by the dated addendum in `openspec/changes/qwen36-local-chat-stream/design.md`. Evidence: inspected; no build, no device, no tick.

### GAP-MERGE-01 — 9 overlapping files vs 135 wave2 changed; no automatic merge (S1, inferred; git diff counts at the named refs)
- **Location:** `git diff --name-only 94789b7 188dfde` = 23 files; `git diff --name-only 94789b7 gh/queue-wave2` = 135; intersection = **9**: `.gitignore`, `.guardrails/failure-registry.jsonl`, `scripts/qwen36-answer-oracle.py`, `scripts/qwen36-chat-continuation-oracle.py`, `src/cuda.rs`, `src/gguf.rs`, `src/lib.rs`, `src/main.rs`, `src/nvrtc_compat.rs`. Snapshot: `snapshots/logs1.md`, `logs3.md`, `research.md`.
- **Observed impact:** the two lines forked at `94789b7` and diverge in opposite directions (HEAD split `nvrtc_compat.rs` into a module dir and added `cuda_soname.rs`; wave2 changed 135 files and never rebased). `nvrtc_compat.rs` is add/add-deleted on HEAD. Item 38 would be a 23-file/2-module move, not a formality; the wave's checked `tasks.md` state contradicts HEAD's unchecked state. **No automatic merge is safe.**
- **Owner / sprint:** integration lead → P0 `.1 baseline-ledger` (record only).
- **Fix / exit gate:** keep the wave as a read-only snapshot and record; this register proposes no rebase, replay, cherry-pick or merge. A future separately authorized change would need its own per-file disposition; none is requested here. Three overlaps are CUDA/NVRTC path (`src/cuda.rs`, `src/main.rs`, `src/nvrtc_compat.rs`) and six are stock or gate files; only the driver-policy conflicts are driver-specific. Exit: the snapshot stays labelled history and no merge or replay is claimed.
- **Stale decisions to retire:** item-16 "propose the queue edit" (landed at tip); "zero source bytes since 4780c247bbdad709e1384cc27ea1ed7d059163e8" (false at tip); "dispatch structurally closed" (false); "one-line `as_chunks` allow" (eight-site, disproved); "no GPU on a CPU host" (retracted); "62/67 covered" means 62 test markers, not 62 verified behaviours (`snapshots/queues.md`).

### GAP-GUARD-01 — Guardrail notes (S3, inspected)
- **Location:** `.guardrails/scope.json` (overlay replaces `skip_dirs`), `.guardrails/spec-dispositions.json`, `docs/research/alternate-driver-support/01-...md` and `05-...md` (`PREVENT-DRV-003` allow annotations only on HEAD).
- **Observed impact:** the AIGGP overlay replaces the baseline `skip_dirs`, so the names must be repeated or `target`/`node_modules` get scanned; PREVENT-003 has a known false positive on `token` print labels (memory precedent) and PREVENT-DRV-003 scans `*.md`, so bringing the stale branch research docs forward verbatim re-adds false positives. Size overrides list 14 pre-existing files as visible "overridden" warnings, not skips.
- **Owner / sprint:** tooling/docs → P0 `.2`.
- **Fix / exit gate:** keep HEAD's annotated docs; confirm `skip_dirs` parity with the `.devgate` baseline. Exit: a gate run shows the expected findings with zero new FPs from prose.

### GAP-TRANS-01 — Transport notes (S3, inspected)
- **Location:** `docs/qwen36-local-stream.md` (SSE HTTP/1.1 only, raw chunk framing, reset semantics), `src/local_chat_api.rs` (serial handler), commit `dafc569d29eeb46866a3b0d7011708c91bda7711` ("Unify stream and JSON transport gates; pin pack reads to the authorized file").
- **Observed impact:** SSE and JSON share one admission path and one stop header is dropped on the stream; only HTTP/1.1 is accepted; a write error stops future decode but does not preempt an in-flight CPU decode. These are deliberate, but the preemption and overload gaps bound any service claim.
- **Owner / sprint:** serving → P2 `.2`.
- **Fix / exit gate:** document the preemption/overload boundary; test or scope it. Exit: the transport limits are stated in the contract and not contradicted by evidence.

---

## Strata parity inventory — linked mapping (all rows)

Source: `docs/parity/strata-v0.2.38.md`. Every row is a workstream, not a checked box. "State" is the baseline label; links are the gaps that block it. These are Strata parity workstreams, not design anchors; the owned portfolio above drives design.

| Row | Baseline state | Primary gap(s) |
| --- | --- | --- |
| INF-01 prepared local model, prefill/decode/EOS | Foundation only | GAP-001, GAP-003, GAP-005 |
| INF-02 tokenizers, chat/reasoning/tool dialects | Foundation only | GAP-003, GAP-004, GAP-009 |
| INF-03 native/external packs, conversions, provider/quant | Foundation only | GAP-001, GAP-011, GAP-DOC-03 |
| INF-04 long context, rolling/prefix/disk reuse, quantized KV, isolation | Foundation only | GAP-005, GAP-009, GAP-TRANS-01 |
| INF-05 Dense/MoE, hybrid, GPU/RAM/SSD placement | Foundation only | GAP-007, GAP-011, GAP-005 |
| INF-06 lossless drafting / fast paths | Open | GAP-006 |
| INF-07 parallel serving, scheduling, fit, multi-GPU | Open | GAP-009, GAP-011, GAP-DRV-01 |
| DEV-01 NVIDIA CUDA generations, OS, ARM64 | Hardware open | GAP-011, GAP-DOC-02, GAP-DRV-04 |
| DEV-02 AMD HIP | Open | Open parity row, not outside product scope; no device plan here |
| DEV-03 Intel SYCL / Apple Metal | Open | (scope outside engine team) |
| API-01 OpenAI/Anthropic/count-token routes | Local answer-only slice | GAP-003, GAP-004, GAP-DOC-01 |
| API-02 local access defaults, remote bind/auth, discovery | First local slice | GAP-009, GAP-TRANS-01 |
| APP-01 desktop/web chat, selection, state | Open | (scope outside engine team) |
| APP-02 Agent/MCP lifecycle, tools, approvals | Open | (scope outside engine team) |
| APP-03 vision input / image workflows | Open | (scope outside engine team) |
| CTL-01 terminal/TUI launch, presets, status | Open | GAP-010 |
| CTL-02 hardware/fit probes, GPU select, autotune | Open | GAP-006, GAP-011 |
| CTL-03 verified packages, versioning, update | Open | GAP-010 |
| PERF-01 measured prefill/decode/memory/draft/concurrency | Open | GAP-005, GAP-006 |

Owned portfolio anchors — design-driving, not loader or support claims. Facts are header/metadata candidates from [local-models.md](local-models.md); header evidence is not proof of completeness, fit, sidecar pairing or usable context. No download; roles are design intent.

| Family / role | Owned metadata (apparent) | Graph work forced | Primary gap(s) |
| --- | --- | --- | --- |
| Qwen4-35B-A3B — primary daily tool/long-context | 38.58 GB single GGUF, one inode / three hardlink aliases; no mandatory extra trunk; 14.08 GB per-layer token lookup; 41 blocks, 256 experts / 8 active, SSM+attention, embedded nextn | Hybrid recurrent + attention + sparse FFN in one session; per-block visit schedule; dense spine, 14.08 GB per-layer token lookup and expert bank as separate placement units | GAP-001, GAP-004, GAP-005, GAP-011 |
| Muse Glimmer 1.5 30B — second-graph option | Four single-file quants 8.71–16.94 GB; 52 blocks, window 2048, 1M ctx | Dense long-context block with sliding-window KV and a quant ladder | GAP-001, GAP-003, GAP-005, GAP-011 |
| Inkling-2-Mini — second-graph option | GGUF 16.53 GB + native STRATA 19.37 GB; 24 blocks, 128 / 8, loop/SWA, vocab 201,024 | Non-GGUF container, repeat-entry controllers as graph state, vision sidecar | GAP-007, GAP-001, GAP-005 |
| Ling-3.0-tiny — small hybrid MoE | 8.41 GB Q8_0; 24 blocks, 128 / 8, 131k ctx | Routing and expert placement at one-tier footprint, separating MoE defects from capacity defects | GAP-001, GAP-003, GAP-005 |
| Compact Qwen3 candidates / Qwen3.8 2B — calibration | Compact Qwen3 0.64 / 1.36 / 2.50 GB, 28–36 blocks; Qwen3.8 2B 1.61 GB Q6_K, 25 blocks, hybrid SSM | Compact dense calibration separate from the Qwen3.8 2B hybrid isolator; a result on one does not transfer | GAP-003, GAP-008 |
| Flash-Next — beyond-memory | Two 3-shard sets 93.9 / 94.5 GB; 48 blocks, 512 / 10, mixed file types; per-layer token lookup 38.40 / 32.00 GB; routed-expert span 50.65 / 56.47 GB | Mixed-type shard sets, extreme sparsity, multi-tier residency; place the 32.0 / 38.4 GB per-layer token lookup separately from the routed experts | GAP-001, GAP-005, GAP-011 |
| DeepSeek-V4.1-Flash — beyond-memory | Full 3-shard 116.84 GB (complete shard headers only; weights not read), 40 blocks, 384 / 6; engram gate/kv present but `engram_embd` absent; separate 2-of-5 fragment set (161.28 GB) is unclassified, not a base | Indexer as graph state; engram semantics blocked without `engram_embd`; the 2-of-5 tables may be an external companion pending a proven manifest | GAP-001, GAP-005 |
| Qwen3.6 27B — owned hybrid, distinct from the prototype | 18.50 GB; 65 blocks, 262k ctx, SSM+attention | Second hybrid graph, not the prototype 35B | GAP-001, GAP-003, GAP-005 |
| Qwen3.6-35B prototype pin — historical oracle only | Not owned / not found; 22,853,663,008-byte UD-Q4_K_XL sparse carrier in docs | Bounded CPU oracle; not a release path and not required | GAP-001, GAP-DOC-03 |
| SmolLM2 135M — bring-up/oracle | Weights absent | Small oracle; not a product target | GAP-008 |

The parity inventory's other family rows (Ornith, NemoChonk, Hy4) remain parity workstreams; they are not design anchors because no complete owned set is present. Selectability is not support on any device.

---

## Independence and boundary (preserved, not assumed)

- No approvals exist in any source. Owner-gated items 16/38/39 stay `[~]`/`[ ]`; H1–H6, D-01…D-13, G-01…G-07 remain open. This register claims none of them.
- D-4 and D-5 remain unapproved. A `2027-03-31` expiry or owner string found in a branch or working-tree ledger is a proposal, not a host window or permission. D-7 (optional gap inventory for the advisory scan) is also not host permission.
- Driver-specific blockers (F1–F9, H1–H6, `drv-lane-01/03/05`) belong to the alternate-driver lane self-authorized and do not gate stock P5.1's own evidence. Only the P5.1a stock fixture is independent at entry after P0 and the D-LI-05 approved host/window and safety prerequisites; P5.1b additionally requires the current same-cell P5.1a PASS and the P1.1/P1.2/P3.2a/P4.1 prerequisites named above, and D-REV-4 separately makes a current same-cell nvdriver PASS an additional completion requirement for every P5 qualification, never a replacement for the stock controls. Stock CPU/product gaps are separate. Never test negatives on a device: refusal and fail-closed cases run off-device behind the real injected probe seam under `tests/`, with test doubles confined to refusal, fail-closed and error-boundary behaviour and never cited for a success, parity or acceptance claim (D-REV-2, 2026-12-25).
- No D-LI decision is assumed by this register. Hypotheses and conservative defaults are not sign-off; owner-gated choices stay open until recorded.
- The watchdog/PDU/restart-checklist and the pre-GPU-run gate are prerequisites, not satisfied by this document.
- self-authorized stands on: new live model runs, CI dispatch, merges, driver handoff implementation, and any device window. LLMs OFF; every run named here is a proposed future experiment.
- Historical QA notes (Ada fixture parity, live loopback JSON/SSE) are measured results retained as out-of-envelope history: labelled history, not current pass/fail, supporting no acceptance claim and not product claims.
- Full parity remains open; this register only ranks what blocks each row. No accepted Strata cell is unproved here, and no row is marked complete.
