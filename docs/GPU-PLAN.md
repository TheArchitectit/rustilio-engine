# GPU plan — Rust nvdriver as the current lead GPU path

**Status:** current priority sequencing, 2026-12-25. Rust `nvdriver` is the lead
GPU engineering target now. This records priority only. It authorizes no hardware
step, driver install or load, build, model run, download, CI dispatch or commit,
and it changes no OpenSpec gate or requirement. Everything not already measured
elsewhere stays a hypothesis.

**Product scope.** Product inference is GPU-only on open GGUF weights, with RAM
and SSD as staging tiers inside a run. The CPU path is the test phase only —
fixtures, prototypes and the independent oracle — and is never a product
backend, serving mode or fallback. The CPU oracle is the comparison reference
for a device run, not a substitute deliverable for one.

**Rebuild identity.** Every build, test or oracle command in this plan runs as
one wrapped rebuild, `python3 -B scripts/rebuild.py -- COMMAND`
([CONTRIBUTING.md](../CONTRIBUTING.md#before-every-rebuild)). The wrapper
requires the latest canonical nvdriver tip and the latest official stable Rust
at run start and re-verifies both after the command; neither is a permanent pin.
The nvdriver source is an explicit per-session full clean clone exported as
`NVDRIVER_SOURCE`. A check names the source tree only: the source, the built and
installed module and the running module are distinct, and a source PASS supports
no claim about a loaded module.

Evidence-class labels in this plan are exactly four — measured, inspected,
inferred and unverified. `NOT_RUN` is a gate disposition, never an evidence class
(O-REV-4, owner ruling 2026-12-25); the tri-state gate-value rule and its
BLOCKED-to-`NOT_RUN` mapping are `p5-nv-03`. Tracked text here is sanitized: host
identity, addresses, machine topology, serials and absolute paths stay in the
external infra-info checkout or a gitignored local `infra-info/` drop, never in
this tree (D-REV-1, 2026-12-25).

Requirement id: ev-env-05 (registered 2026-12-27).

## The decision this records

Rust `nvdriver`, the clean-room `#![no_std]` kernel driver, is the current lead
GPU engineering target. It is not a secondary research track and it is not yet a
supported backend or a default; it must earn every claim on hardware the same way
the stock driver does. The research index
[`docs/research/alternate-driver-support/README.md`](research/alternate-driver-support/README.md)
records the same statement: nvdriver is the lead engineering target by priority,
and execution stays HOLD/BLOCKED on approved hardware and approvals. Lead-target
status is priority, not execution approval, and both documents say so.

The stock vendor driver stays the scientific control. The existing P5.1a/b
qualification is not replaced, relaxed or merged with the alternate driver. The
alternate lane requires its own separately approved contract and cell; that
contract has **not** been approved, and this plan confers no approval.

Two cells carry this work and they are never mixed (D-REV-3, 2026-12-25). The
Pascal GP102 card is the research-control cell for the G2/G3 ladder; the 16 GiB
Ada card is the product-qualification cell for P5. They are separate gates: a
result observed in one cell is never credited to the other, and every claim
names the cell it came from.

Requirement id: gpu-cell-01, gpu-cell-02, gpu-cell-03, gpu-cell-04 (registered 2026-12-27).

What nvdriver does and does not touch (inspected,
`docs/research/alternate-driver-support/`):

- It replaces the **kernel module only**. NVIDIA userspace is unchanged and is
  three distinct components, not one backend: `libcuda.so` (CUDA driver API),
  NVML (device management) and NVRTC (runtime compilation). PTX load, context,
  allocations, launches and synchronization all go through the same libraries.
  The GPU math in `cuda/matvec.cu` is identical on either driver.
- There is **no second userspace backend** and no second math path to compile or
  select. Driver selection is already implemented in `src/driver.rs`
  (`drv-sel-01..06`); the engine's seam is observation plus fail-closed
  assertion, not a selector to add.
- The performance edge is a **hypothesis, not a measurement**. Rust's safety
  story is a maintainability and failure-mode argument, not a throughput one. No
  driver-side speedup, latency or memory win exists in this tree. The one
  historical data point is contrary: nvdriver Pascal reports fixed clock and
  lower FMA. Plan to measure, do not assume.

## Live upstream, no pin

The project is young, so the driver source tracks its current upstream tip, never
a frozen commit. The only pinned value in code is the canonical repository URL,
`https://github.com/nvdriver/nvdriver.git`. Upstream HEAD is discovered
symbolically on every run; there is no checked-in commit or pin metadata to age.

The check is [`scripts/check-nvdriver.py`](../scripts/check-nvdriver.py), run as
`python3 -B scripts/check-nvdriver.py`:

```sh
python3 -B scripts/check-nvdriver.py                 # refresh local checkout, then validate
python3 -B scripts/check-nvdriver.py --verify-only   # live identity check; local source untouched
python3 -B scripts/check-nvdriver.py --verify-only --expect <run-start-sha>
```

- The default mode fast-forwards a dedicated local clone to the current canonical
  tip, then validates identity, branch, cleanliness and origin (exactly one
  remote, named `origin`). It prints one `PASS` line with the branch, sha and
  status — no source path.
- `--verify-only` fetches the live upstream identity without changing the local
  source and rejects drift between them, including an already-advanced checkout.
- `--expect` requires the exact run-start commit at handoff. If upstream or the
  checkout advanced since the run began, it fails instead of describing a
  different driver. It implies `--verify-only`.
- The source is `--source PATH` when given, otherwise `$NVDRIVER_SOURCE`, then
  the default clone at `~/nvdriver`. That default is not a separately configured
  or approved checkout; the policy is an explicit per-session full clean clone
  exported as `NVDRIVER_SOURCE`, separate from the engine checkout — never a
  shared worktree or another project's copy. A source PASS names the source
  tree only, not an installed or running module.
- Exit 0 (`PASS`) is the only green result; exit 1 is `FAIL` (drift, dirty or
  diverged clone, non-fast-forward refresh, wrong origin, advanced checkout); exit
  2 is `NOT_RUN` (missing git, timeout, unreachable upstream). There is no skip,
  force or bypass flag and no reset over local work.

**Mandatory use:** every nvdriver task, including review or audit, starts with
the refresh-then-validate command and records the SHA it printed. Before relying
on a prior claim, run `--expect <prior-claim-sha>`; drift invalidates it for
current use, so refresh and re-review or requalify at the new identity. Before
every qualification, evidence write or handoff, run `--expect <run-start-sha>`
and quote the full PASS line. This also applies to reviewers: there is no
once-only or long-review exception. Drift invalidates the current claim and
requires a new run-start identity and repeated affected work. A result measured
at one commit and handed off at another is not current evidence; exact-SHA
citations remain historical records only.

## Historical citations only

Upstream facts here are cited at the exact snapshot
`4df468f70b5034b6bde81078aa619768e1904b9b`; they are history, not a pin and not a
claim about the current tip. This document set was reviewed at run-start
`526f1d916d6c9eb6f981f4cbe8e168ec9f361e10` on 2026-12-25; that SHA labels the
review, never a pin, and each execution discovers its own live identity with
`scripts/check-nvdriver.py` and holds it with `--expect` at handoff.

The current-upstream compatibility review is recorded at
[`docs/review-2026/g1-platform-review.md`](review-2026/g1-platform-review.md)
under review identity `107c1110a4d2defad8a6c8e91f38e81ead25d367` (a label, not a
pin). `526f1d916d6c9eb6f981f4cbe8e168ec9f361e10` is retained as the historical
review label, and `4df468f70b5034b6bde81078aa619768e1904b9b` is retained for
historical citations only.

- At that snapshot, `cold_post_admitted` in
  [`src/nvidia/src/gpu/vbios_devinit.rs`](https://github.com/nvdriver/nvdriver/blob/4df468f70b5034b6bde81078aa619768e1904b9b/src/nvidia/src/gpu/vbios_devinit.rs)
  returns false for GTX 1080 IDs and for GP102 on that path. That is one function
  at one revision, not a blanket unsupported verdict on either die.
- The project's own
  [`docs/GPU_SUPPORT_MATRIX.md`](https://github.com/nvdriver/nvdriver/blob/4df468f70b5034b6bde81078aa619768e1904b9b/docs/GPU_SUPPORT_MATRIX.md)
  rows are nvdriver's dial values. They do not qualify this project's 16 GiB Ada
  target; no row there substitutes for a same-cell run.

## Dependency path

GPU rows sit on the existing plans, not beside them. The execution order is
parallel where the
[local-inference-2026 sprint plan](../openspec/changes/local-inference-2026/sprint-plan.md)
says so, not a single chain:

- After all P0, P1.1, P3.1a and P3.2a can start together; P3.1a and P3.2a are
  designs that run alongside P1.1.
- P1.2 and P4.1 then run in parallel. P1.2 needs P1.1 and the P3.2a contract
  (not measured P3.2b); P4.1 needs P1.1, P3.1a and P3.2a. P3.1b, P3.2b and P4.2
  follow those, and P2 follows P1.2 and P3.2a.
- **P5.1a** needs only all P0 and D-LI-05 (approved host, window, safety). It
  needs no P1–P4 work, so no CPU work is gated on hardware.
- **P5.1b** needs P5.1a PASS, P1.1 identity, the P1.2 independent oracle for that
  graph, P3.2a admission, and P4.1 plus the calibration backend.
- **P5.2** needs P5.1b PASS, P4 and P1.2.
- **P6.1** needs a same-cell P5.2 GPU qualification: a P5.2 PASS recorded in the
  same qualification cell is mandatory before P6.1. A P5.2 result from another
  cell never discharges it (D-REV-3), and P5.2 itself still needs the
  independent stock P5.1a/b controls and a current same-cell nvdriver PASS
  (D-REV-4), in addition to, never replaced by, the alternate result.
- Open gates D-LI-02 (primary/second graph), D-LI-04 (admission/context tier)
  and D-LI-05 (GPU host) keep their defaults until decided; D-LI-07 keeps the
  alternate driver an independent HOLD. D-LI-06 (GPU release envelope) is
  resolved for the GPU requirement only (2026-12-27, recorded in
  `openspec/changes/local-inference-2026/`): every release claim includes the
  GPU envelope and requires measured P5 including the same-cell P5.2 primary
  before P6.1, with no CPU product path; this plan grants no approval itself.

The stock P5.1a/b controls remain mandatory and are never replaced by any
alternate result. Every P5 qualification additionally requires a current
same-cell nvdriver PASS (D-REV-4, ratified 2026-12-25 and recorded in the
evidence-governance-addenda change package); the alternate path itself stays
execution-blocked until its contract and hardware are separately approved, so a
P5 qualification cannot complete while that remains so. The
dependency never reverses: a stock P5 control never depends on any nvdriver
result, a stock P5 row is never supported by alternate-driver evidence, and
neither result is cross-credited to the other.

Requirement id: p5-nv-01, p5-nv-02, p5-nv-04, p5-nv-05 (registered 2026-12-27).

The second graph is split between two gates under O-REV-1 (owner ruling
2026-12-25): P5.2 owns device-path second-graph qualification and P6.2a owns a
separate release-envelope second-graph qualification on the GPU product path
against the independent oracle. Each records its own evidence, neither
cross-credits the other, and with no device claim the P5.2 row stays `NOT_RUN`.
Product inference is GPU-only on open GGUF; the CPU side is test-phase
infrastructure only (fixtures, prototypes and the oracle), never a CPU product
backend, serving path or fallback (RAM/SSD staging is allowed).

## Prioritized plan

Each step's detail is in the prose below the table; keep the table cells short.

| Step | Depends on | Deliverable | Gate |
| --- | --- | --- | --- |
| G0 Offline preflight | nothing; no device | one dispatch-free preflight proving refusals and fail-closed behavior | refusals name the failing stage, no dispatch |
| G1 Platform review | G0 | current-upstream compatibility review ([review](review-2026/g1-platform-review.md)) | review only; no transfer claim |
| G2 Stock Pascal baseline | G0, D-4, approved host | shipped `check-cuda` on the stock driver | exit 0, exact parity line |
| G3 nvdriver same cell | G1 PASS, G2 PASS, separate contract approval, approved host | `check-cuda` in an isolated guest | parity line, clean unload |
| G4 Oracle and packed design | P0, P1.1, P3.1a, P3.2a, P4.1; no hardware | stdlib-only oracle over the real Qwen3.8 file plus packed-operator design | oracle replays exact tokens/stop; design reviewed |
| G5 Driver A/B performance | G3 PASS, G4, approved host, preconditions | matched measurement harness | full metric set, honest tie |
| G6 P5.2 MoE then Qwen4 | P5.1b PASS, P4, P1.2 | tier placement and admission | budget, logged rungs, exact stop |

**Ladder labels.** `G0`–`G6` above are the **plan ladder** and belong to this
document only. The research lane in
[`docs/research/alternate-driver-support/04-ci-runner-infra.md`](research/alternate-driver-support/04-ci-runner-infra.md)
defines a separate **lane ladder** of CI acceptance gates, namespaced there as
`LANE-G0`–`LANE-G7`; the plan ladder stops at `G6`. No label is shared, and the
two ladders are not step-for-step equivalents. The whole mapping:

| Plan ladder (this document) | Lane ladder (`04-ci-runner-infra.md` Sec.7.1) |
| --- | --- |
| G0 Offline preflight | `LANE-G5` Negative, CPU-lane arm only; the other refusal proofs in G0 are not lane gates |
| G1 Platform review | none — paper review has no lane gate |
| G2 Stock Pascal baseline | `LANE-G0`, `LANE-G1`, `LANE-G2`, `LANE-G3`, `LANE-G4`, `LANE-G6`, `LANE-G7` on the stock arm of the same cell (the P5.1a/b control shape) |
| G3 nvdriver same cell | `LANE-G0`–`LANE-G7` on approved bare metal, plus G3's own contract approval, clean unload and no-transfer rules |
| G4 Oracle and packed design | none — off-device |
| G5 Driver A/B performance | none — the lane ladder is acceptance, not A/B |
| G6 P5.2 MoE then Qwen4 | none |

A lane-ladder green row is not a plan-ladder PASS and never substitutes for one;
each gate records its own evidence.

**G0 — offline preflight (first task).** Extend the existing driver probing
(`src/driver.rs` classify/enforce, `src/driver/probe.rs`, `src/cuda_soname.rs`,
`src/nvrtc_compat`) into one dispatch-free preflight that proves the refusal and
fail-closed paths for: kernel-driver identity; selected versus loaded NVRTC
generation; an explicit NVRTC pin and its fallback decision; unknown or mismatched
identity. Refuse before CUDA initialization, with no CPU fallback. Pass: each
refusal names the failing stage, emits no parity line, performs no device
dispatch, and never accepts a stale pinned fixture. Every forced-negative path —
forced identity mismatch, stale fixture, no-dispatch-before-identity — is
exercised behind the real injected probe seam under `tests/`, with test doubles
used solely to prove fail-closed and error-boundary behavior (D-REV-2,
2026-12-25). No success, parity, throughput, quality or acceptance claim may rest
on a double, and no double runs on a device or runner. Any stub or fixture on
that path that is not a fail-closed proof is removed or replaced before G0 can
PASS.

**G1 — platform compatibility on paper.** The deliverable is
[`docs/review-2026/g1-platform-review.md`](review-2026/g1-platform-review.md).
Review the current upstream at the run's identity (not a pinned commit) for
kernel/module parameters, plus the historical cold-POST behavior above. Pass:
the review names what current upstream does and does not cover and states that
neither the matrix nor the historical function qualifies the 16 GiB Ada target.

**G2 — stock Pascal baseline (alternate-driver-support sprint 02).** This is the
research-control cell (D-REV-3): the research baseline on the proprietary Pascal
path, after D-4 names the hardware `NOT_RUN` owner and expiry. It is **not**
P5.1a: P5.1a is the product stock fixture, independent after all P0 and D-LI-05
on a separately approved host. A G2 pass does not discharge P5.1a and a P5.1a
pass does not discharge G2; they are different cells and gates. Pass: exit 0 and
the exact parity line.

**G3 — nvdriver same cell (alternate-driver-support sprint 03, H1).** Depends on
G1 PASS and G2 PASS, a separately approved alternate-driver contract (required
but not currently approved), and the approved host. Test: nvdriver loaded in an
bare-metal run on the same cell. Pass: parity line and exit 0,
clean unload, reproduces. Any error or hang — context 999, RM status,
launch/sync error, a missing or inexact parity line — is a FAIL, not a boundary
pass: stop, preserve the evidence, and refer to the recovery authority named for
the window. A documented boundary is FAIL, never green. It does not lift
D-LI-07; that HOLD changes only by a separate owner decision, and it does not
transfer to Ada.

**G4 — off-device oracle and packed-operator design (parallel).** This step
is off-device and needs no hardware, hardware approval or device window; missing
hardware cannot block it. It produces the independent, stdlib-only oracle for Qwen3.8 2B Q6_K
(`qwen35` hybrid), read from the file's real tensor inventory — no assumed tensor
types and no assumed `nextn` head — for one layer, prefill and multi-step
decode. The oracle stands apart from the engine: the adapter is proven by
running its layer on the device against it at P5.1b. It also produces the reviewed design
for packed operators over an explicit device buffer with resident state, replacing
`PreparedMatvec`'s host `Vec` per operator for the session path. Pass: the oracle, run alone on the real
file, emits exact deterministic token IDs and stops, and the adapter layer
matches it on the device; a natural EOS is a separate real-model case, not
inferred from the deterministic stop. The packed
design specifies the explicit device buffer, resident state and transaction
rollback. No device dispatch happens in G4.

Device execution is a separate step, not part of G4: it belongs to approved
P5.1b on the stock driver and to the separately approved alternate equivalent.
Those steps own the on-device tests for packed operators, explicit-buffer refusal
of CPU fallback, resident state across decode, and reported rollback errors.

**G5 — driver A/B performance cell.** Depends on G3 PASS, G4, the approved host
and the A/B preconditions below. Deliverable: a matched measurement harness, not
a new kernel. Pass: the full metric set — cold and warm TTFT, prefill latency,
actual tokens/s, synchronization and submission overhead, host–device transfers,
peak memory, stability across repeats, and the CPU-vs-GPU split against the
driver effect — with actual generated token counts and a predeclared margin
against clock and power uncertainty. A tie or a slowdown is a valid, recorded
result.

**G6 — P5.2 MoE isolation then Qwen4.** Depends on P5.1b PASS, P4 and P1.2. Run Ling
8.41 GB MoE isolation, then 38.58 GB Qwen4 on 16 GiB as bounded tier placement
that accounts for the non-expert components totaling ~16.04 GiB — the lookup
table alone is 14.080 GB (14,080,315,392 B) — and states each qualifying
component's explicit total plus the 88-byte row staging, plus physical I/O. Pass:
budget, physical reads, exact tokens and stop, and the only permitted fallback
is the explicit, logged smaller-context OOM rung. Stop on any silent quality
downgrade or unlogged rung.

### A/B preconditions, per GPU

Before any paired driver run, on that physical GPU, all four must hold:

1. the separate alternate-driver model contract for that cell is approved;
2. the same-cell stock fixture PASSes;
3. the same-cell alternate fixture PASSes;
4. the real Qwen3.8 2B Q6_K calibration layer matches the independent oracle on
   both arms.

Only then is the driver the single changed variable. Report actual generated
tokens, not requested limits; record clock and power uncertainty as part of the
result. A Pascal result is not transferable to the 16 GiB Ada target, and a
Pascal-versus-Ada comparison is never assembled from different cells.

## Hardware envelope for all device work

Hardware rows stay `NOT_RUN` under separate approvals. Two run classes exist
(`openspec/changes/device-parity-window-2026-12-26/`, the owner ruling of
2026-12-26):

- **Qualification, model-workload and unattended runs** — every device run
  other than a supervised fixture-parity device-lane check, including every run
  feeding a P5 row or a model-parity, quality or performance claim — are
  **bare metal on approved hardware, and bare metal only** (owner ruling
  2027-01-01: "we only support bare metal in today"). The earlier VFIO-guest
  requirement in this paragraph is withdrawn: container, VM and passthrough
  guests are not run targets in either direction, which also matches
  `CLAUDE.md`. A run is an engine process started from a tracked procedure, with
  exactly one assigned GPU, and nothing else on the machine changed. Required
  before such a window opens: verified watchdog, switched PDU, restart alerts,
  and a named owner with window and recovery authority. Never use a desktop or
  shared system whose live services would be displaced.
- **Supervised fixture-parity device-lane checks** — attended, owner-supervised,
  single-GPU runs of the stock fixture gate on the pre-provisioned stock driver,
  with no model artifact and no performance claim — may run on the dev host
  under a recorded run-start readiness record (watchdog loaded and its device
  node present, no model-server ports bound, page-cache mitigation before any
  build, LLM stack off). Their results are labelled measured, name the cell and
  lane, never feed a P5 row and are never cross-credited between lanes (D-REV-3).

Neither class installs, loads, unloads or resets a driver or device; both run on
the pre-provisioned vendor driver exactly as provisioned. Window detail — host identity,
addresses, PCI topology, serials and absolute paths — is recorded in the external
infra-info checkout or a gitignored local `infra-info/` drop, never in this tree
(D-REV-1). Absent these, G2, G3, G5 and device execution under G6 are `NOT_RUN`;
G4 and other CPU, documentation and offline work continue.

## From fixture-only CUDA to a model on the device

Today `src/cuda.rs` proves fixtures only: one primary context, one stream,
`PreparedMatvec` over resident FP32 weights and three kernels in
`cuda/matvec.cu` (`matvec_f32`, `relu_f32`, `add_input_f32`), checked by
`check-cuda`. The path to a real graph, without changing that contract: one
`PreparedModel` layer over a packed operator path with an explicit device buffer;
a `ModelSession::prefill` that keeps KV/recurrent state on the device; `decode`
updating it in place with no host round trip per operator; EOS through the
existing `Runtime`; explicit-ID and tolerance checks against the independent CPU
oracle. `ModelSession` never passes EOS to `decode`, and an explicit CUDA request
never falls back. `PreparedMatvec` remains the fixture path, not the session
path. This execution work lands in approved P5.1b and the alternate equivalent,
not in G4.

## Upstream contributions

Driver defects and missing behavior found on our cell go to the nvdriver project
first, under its contribution rules. A report should:

- isolate the loader from the NVIDIA userspace from the kernel driver with a
  **minimal synthetic reproducer** — public-safe, with no weights, host names,
  machine details or other protected data;
- include a regression test that fails before the fix and passes after it;
- follow the upstream project's own review and style process, with the upstream
  revision recorded in our evidence.

Publishing an issue or pull request upstream always requires explicit user
approval. Upstream maintainer approval never substitutes for it, an agent cannot
grant it, and this plan does not imply it. There
is no local unsafe bypass: no patched kernel module, module parameter or
check-skipping shim may be used to make our gate green while upstream disagrees.
A workaround stays outside the measured path, or the result is a recorded
boundary.

## What is not approved here

This plan records priority only. It does not grant or imply: D-4 (hardware
`NOT_RUN` owner/expiry), D-5 (lane promotion), D-6 (archive), D-LI-05 (GPU host,
window, safety), D-LI-06 (GPU release envelope), or D-LI-07 (driver stays an
independent HOLD). D-4, D-5, D-6, D-LI-05 and D-LI-07 currently default to "no
device run / keep HOLD"; D-LI-06 is resolved for the GPU requirement only in
`openspec/changes/local-inference-2026/` (2026-12-27) and still receives no
approval from this plan. It does not approve the alternate-driver contract and
confers no authority on that contract. A G3 pass does not lift the D-LI-07 HOLD;
only a separate owner decision does. Enabling the inert workflow and any safety
or provisioning change are separate reviewed steps.

### Decision-ID crosswalk

Four identifier families appear across this plan and the documents it depends
on. None is renamed or renumbered here; each ID keeps its defining document as
the authority.

| Namespace | What it identifies | Where it is defined |
| --- | --- | --- |
| `D-REV-1`–`D-REV-7` | Architect decisions of the 2026-12-25 evidence-governance pass: sensitive-data placement, fail-closed-only doubles, the two GPU cells, the P5 nvdriver requirement, SHA provenance, gate wiring, and the BSD-3-Clause / product-tiers boundary | `openspec/changes/evidence-governance-addenda/design.md` (the `D-REV` ruling list) |
| `O-REV-1`–`O-REV-6` | Engineering-owner rulings of the same pass: second-graph split, tracked-only definition of done, docs-only nameplate, evidence vocabulary, cadence blocks, token-budget truth | `openspec/changes/evidence-governance-addenda/design.md` (the `O-REV` ruling list) |
| `D-LI-01`–`D-LI-09` | The local-inference decision register that gates the P-sprints: hypothesis ratification, primary and second graph, ingest authorization, admission tier, GPU host, release envelope, alternate-driver HOLD, expansion order, packaging | `openspec/changes/local-inference-2026/sprint-plan.md` (decision register) |
| `D-4`–`D-7` | Owner decisions of the alternate-driver lane: hardware `NOT_RUN` owner and expiry, lane promotion, archive, optional gap inventory | `openspec/changes/alternate-driver-support/sprint-plan.md` (owner-decision table) |

A `D-REV` ruling constrains the whole tree; an `O-REV` ruling answers a review
question; a `D-LI` decision opens or holds a sprint gate; a `D-4`–`D-7` decision
belongs to the alternate-driver lane only. This plan cites all four families and
confers no decision from any of them.

## Plan amendments and ratified requirements

1. Ratify G0's preflight as the gate every later step depends on. Its negative
   proofs run behind the real injected probe seam under `tests/`, with test
   doubles confined to fail-closed and error-boundary behavior; no success,
   parity or acceptance claim may rest on a double (D-REV-2, 2026-12-25).
2. Name the owner and expiry for the hardware `NOT_RUN` row (D-4).
   BLOCKED: architect input (see evidence-governance-addenda). Keep D-LI-07 an
   independent HOLD, unchanged by any G3 result; no owner or expiry is asserted
   here.
3. Ratified 2026-12-25 (D-REV-4): every P5 qualification requires a current
   same-cell nvdriver PASS, in addition to — never replacing — the stock P5.1a/b
   controls. The alternate-driver contract and hardware are still approved
   separately, and alternate-path execution stays blocked until they are.
4. Record the performance margin, the equal-or-slower decision and the per-GPU
   A/B preconditions in the P3 methodology before any paired run.
5. Keep every revision reference live: the run-start `--expect` at handoff, with no
   fixed pin, and historical snapshots labelled historical.

## Non-claims

No nvdriver result on any GPU; no Rust-driver performance figure; no default
selection; no reduced safety gate. No model run or Rust build is part of this
document's action. PRs, CI and provisioning remain optional and later. This is an
engineering plan in the repository, not a deployment.

See also: [product-accelerator sprint plan](../openspec/changes/product-accelerator/sprint-plan.md),
[alternate-driver-support sprint plan](../openspec/changes/alternate-driver-support/sprint-plan.md).
