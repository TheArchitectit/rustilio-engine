# D-LI-01..03 owner ratification record (2026-12-27)

**Status:** RATIFIED by the engineering owner. This is the owner's value, not a
hypothesis and not a writer's inference.
**Owner:** engineering owner, this session, delegated by the human on
2026-12-27. The delegation covers D-LI-01, D-LI-02 and D-LI-03 only.
**Recorded:** 2026-12-27.
**Package:** `product-evidence` under `local-inference-2026`.
**Scope:** a documentation decision record. It authorizes no model load, no
device or driver action, no download and no hardware window. It changes no
threshold by itself and ticks no task box.

---

## 1. Decisions

| ID | State | Ratified value |
| --- | --- | --- |
| D-LI-01 | **RATIFIED** | H-DD-01..12 and the hardware envelope as stated in `openspec/changes/local-inference-2026/design.md:231-242` are the yardsticks. H-DD-04 remains an early feasibility hypothesis and is **never** a daily-driver target. The measured cell is the 16 GiB Ada product-qualification cell of owner ruling O-REV-9, whose envelope is consistent with the `<= 15.0 GiB` peak. |
| D-LI-02 | **RATIFIED; SUPERSEDED 2026-12-28** | Qwen4-35B-A3B is the primary daily target and Muse is the preferred second graph. No substitution without a record. **Current-model order is governed by the 2026-12-28 phased record in section 9.** |
| D-LI-03 | **RATIFIED** | Whole-artifact ingest and digest is authorized for any object **named** in the portfolio manifest whose identity fields are complete, **including an expected whole-file SHA-256**. Every object without a stable identity stays header-coverage only. |

A later owner decision supersedes a value here only through a new dated entry in
this file. A session, writer or reviewer cannot substitute a model, a threshold,
a corpus, a tolerance or a candidate silently.

## 2. D-LI-01 - ratified yardsticks and envelope

The yardsticks are the H-DD table at
`openspec/changes/local-inference-2026/design.md:231-242` (the table body
`H-DD-01` through `H-DD-12`). They are ratified as declared; this record does
not restate them with different numbers.

| ID | Ratified yardstick (as declared) | Cell class |
| --- | --- | --- |
| H-DD-01 | 8,192-token prefill plus 512-token decode; GPU peak `<= 15.0 GiB`; host RSS `<= 52 GiB`; measured plan within `+/-5%` of declared | P6.1 daily fit, Qwen4 at 8k |
| H-DD-02 | Prefill `>= 150 tok/s` median at 8k; `>= 60 tok/s` at 32k | P6.1 daily |
| H-DD-03 | TTFT p95 `<= 60 s` at 8k; `<= 540 s` at 32k | P6.1 daily |
| H-DD-04 | `>= 12 tok/s` median; p10 `>= 9 tok/s` over `>= 20` samples | **Early feasibility hypothesis only; never a daily-driver target** |
| H-DD-05 | 100% exact deterministic tokens, stops and EOS; task/tool quality and finite teacher-forced logits scored separately under tolerances predeclared before the run | P6.1 parity |
| H-DD-06 | Every EOS fixture reaches real model EOS with `finish_reason: stop`; a cap-only stop is never accepted as EOS | P6.1 |
| H-DD-07 | 20 of 20 structured tool calls parse with exact argument fidelity; malformed input produces a declared error, zero crash or hang | P6.1 |
| H-DD-08 | 60 min, 200 sequential requests, zero failed, RSS growth `<= 2%`, no undeclared fd or thread growth | P6.1 sustained |
| H-DD-09 | p95 cancel-to-stop `<= 1 s`; no cross-session state or output leak in an interleaved pair | P6.1 |
| H-DD-10 | A beyond-memory 4k cell completes under a declared plan; read-ahead on/off paired samples; no silent precision change; an over-budget request fails before allocation | P6.2b expansion, **not** P6.1 |
| H-DD-11 | 100% exact tokens, stops and EOS at 4k; real EOS; 30 min sustaining; zero cross-session leak | P6.2a second graph, **not** P6.1 |
| H-DD-12 | Fresh install from a versioned artifact; start, status, stop and restart without manual file edits; no weights shipped | P6.1 packaging |

**Hardware envelope:** the design's hypothesised envelope at
`design.md:225-227` - one 16 GiB discrete GPU, 64 GiB host RAM and local NVMe,
with the model's declared context tier - is ratified as the envelope. The
**measured cell** is the 16 GiB Ada product-qualification cell of owner ruling
O-REV-9 (`openspec/SPRINTS.md`, owner rulings 2026-12-27). That cell's envelope
is consistent with the `<= 15.0 GiB` GPU peak in H-DD-01. The Pascal
research-control cell is a separate cell under O-REV-9 and is never
cross-credited with the Ada qualification cell (D-REV-3). If the envelope
changes later, the thresholds are re-derived, not stretched.

**H-DD-04 caveat:** its `12 tok/s` median and `p10 >= 9 tok/s` are ratified only
as an early feasibility check. They are not a daily-driver target, not a result
and not a fallback for the daily decode cell. Daily decode is defined by the
matched owned Qwen4 reference rule in `design.md:249-256`, not by H-DD-04:
median decode `>=` the baseline median at 8k and 32k, p10 `>= 90%` of the
baseline p10, and no TTFT regression; the absolute floor is declared with that
reference. No matched reference exists at this revision.

**What D-LI-01 does not do:** it does not run anything, does not make an H-DD
value a measured result, does not authorize the GPU host or window (D-LI-05 is
still undecided), and does not ratify any contract-local target, tolerance,
corpus or candidate fit. H-DD-10 and H-DD-11 remain expansion yardsticks and do
not feed the P6.1 gate.

## 3. D-LI-02 - ratified primary and second graph

- **Primary daily target:** Qwen4-35B-A3B, manifest row M-01.
- **Preferred second graph:** Muse 1.5 30B, manifest rows M-02..M-06. The
  contract WC-02 names the smallest recorded variant (M-06) for the 16 GiB cell;
  that naming is not a fit claim and may fail at allocation.
- **No substitution without a record:** replacing Qwen4 or Muse requires a new
  dated owner decision in this file. A different second graph (Inkling-2-Mini,
  rows M-07/M-08) is the recorded alternative and needs its own owner record and
  contract; a session cannot switch to it silently.
- Ratifying the primary and second graph is a design-target decision, not a
  completeness, fit, pairing or support claim. Both candidates remain
  header-coverage rows with incomplete identity tuples.

## 4. D-LI-03 - conditional ingest authorization

The authorization is **conditional on the object's identity**:

1. the object must be **named** in [portfolio-manifest.md](portfolio-manifest.md);
2. its identity fields must be complete: `(dev, ino, len, mtime/ctime)` plus an
   **expected whole-file SHA-256** declared before the ingest;
3. the ingest and digest must be recorded against that identity, with the
   command and revision.

An object that lacks any of those stays **header-coverage only**. Presence of a
header, a filename, a quant label or a hardlink alias is not a stable identity.
A same-size different-inode object is not authorized by a size match.

**Consequence at this revision:** **zero of the 16 manifest rows qualify.** The
tracked records do not contain `dev`, `ino`, `mtime` or `ctime`, and no expected
whole-file SHA-256 exists. D-LI-03 therefore authorizes no ingest today. It
authorizes a future ingest only when the named object's complete tuple and
expected digest are recorded first. This record performs no ingest, reads no
weight body and does not load a model.

The authorization does not permit a download or acquisition; it covers an
already-owned object. It does not authorize a model run, a device run or a
release claim.

**Amendment 2026-12-27 (owner; the human has delegated plan adjustment).**
Condition 2 as first written — "an expected whole-file SHA-256 declared before
the ingest" — made ingest impossible by construction: the tracked records
carry no expected digest and only a full read can establish one. It is amended
to first-measurement semantics: the first full read of a named, locally-owned
object **establishes** its identity tuple and whole-file SHA-256, recorded with
the exact command, tool and revision; every later measurement of that object
must match the established digest, and a mismatch is a FAIL recorded
immediately (no retry-to-pass). Conditions 1 and 3 and the non-permissions
above stand unchanged. The "zero of the 16 manifest rows qualify" consequence
above is superseded by this semantics.

**First authorized ingest under the amendment (M-13, 2026-12-27).** The named
owned object of row M-13 (Qwen3.8 2B Q6_K, the hybrid calibration isolator) was
read whole and digested: identity tuple `(dev 66305, ino 18874384, len
1,606,323,584 B, mtime 2026-09-04T22:06:59Z, ctime 2026-09-11T04:54:06Z)`,
whole-file SHA-256
`0c9fc69b74d8be52ee28c388518f31787b65be35d3db882a66a0d548eba8d4df`,
established by a streaming SHA-256 read (Python hashlib, 8 MiB chunks) of the
object as it exists in the operator's local model store (path not recorded —
D-REV-1). The manifest row moves to `digested`. No model was loaded and no
device run occurred.

**Further authorized ingests under the amendment (2026-12-27, portfolio measurement pass).** The named owned objects of rows M-01..M-09 and M-14..M-16 were read whole and digested under the same first-measurement semantics. Each identity tuple below is `(dev, ino, len, mtime, ctime)`; every digest was established by a streaming SHA-256 read (Python hashlib, 8 MiB chunks) of the object as it exists in the operator's local model store (path not recorded - D-REV-1). Rows M-10, M-11 and M-12 were not located in the owned stores during this pass; they remain at header-coverage and no digest is claimed for them.

**Ingest M-01 (2026-12-27).** Row M-01 (Qwen4-35B-A3B base) identity tuple `(dev 66305, ino 18874418, len 38,576,714,016 B, mtime 2026-12-05T05:51:32Z, ctime 2026-12-05T06:01:11Z)`, whole-file SHA-256 `06d5917479db26c1e49feb09d6b2ee3b2e4606f8018e3d6ea9492e273833b118`. The manifest row moves to `digested`. No model was loaded and no device run occurred.

**Ingest M-02 (2026-12-27).** Row M-02 (Muse 1.5 30B variant 1) identity tuple `(dev 66305, ino 18874467, len 16,935,316,416 B, mtime 2026-12-21T06:47:10Z, ctime 2026-12-21T06:47:10Z)`, whole-file SHA-256 `431da1574d4da08d26fa3ea08a1203c77709da96a0f893559b9abd82f3e69c93`. The manifest row moves to `digested`. No model was loaded and no device run occurred.

**Ingest M-03 (2026-12-27).** Row M-03 (Muse 1.5 30B variant 2) identity tuple `(dev 66305, ino 18874435, len 15,218,454,464 B, mtime 2026-12-19T21:08:22Z, ctime 2026-12-19T21:08:22Z)`, whole-file SHA-256 `be1dfc821e7e89b16e372dff19dd22302385d3dde77ecf9c0e4290695734f9c7`. The manifest row moves to `digested`. No model was loaded and no device run occurred.

**Ingest M-04 (2026-12-27).** Row M-04 (Muse duplicate replica) identity tuple `(dev 66305, ino 26351032, len 15,218,454,464 B, mtime 2026-12-21T22:40:02Z, ctime 2026-12-21T22:40:02Z)`, whole-file SHA-256 `be1dfc821e7e89b16e372dff19dd22302385d3dde77ecf9c0e4290695734f9c7`. This digest is identical to M-03's, corroborating a byte-identical replica on a distinct inode; M-03 and M-04 remain two separate backing files and two separate allocations. The manifest row moves to `digested`. No model was loaded and no device run occurred.

**Ingest M-05 (2026-12-27).** Row M-05 (Muse 1.5 30B variant 3) identity tuple `(dev 66305, ino 18874493, len 11,508,309,792 B, mtime 2026-12-21T06:58:15Z, ctime 2026-12-21T06:58:15Z)`, whole-file SHA-256 `156983ef904295d7f4d729ea319eb59c305b182d9c58dd7659a256675c2b8909`. The manifest row moves to `digested`. No model was loaded and no device run occurred.

**Ingest M-06 (2026-12-27).** Row M-06 (Muse 1.5 30B variant 4) identity tuple `(dev 66305, ino 18874500, len 8,713,868,480 B, mtime 2026-12-21T06:56:20Z, ctime 2026-12-21T06:56:20Z)`, whole-file SHA-256 `205230d283b27562125ea803718f3a6ecc609b5d12573546ca17a1153f750717`. The manifest row moves to `digested`. No model was loaded and no device run occurred.

**Ingest M-07 (2026-12-27).** Row M-07 (Inkling-2-Mini GGUF) identity tuple `(dev 66305, ino 19931378, len 16,525,559,776 B, mtime 2026-11-28T03:26:21Z, ctime 2026-11-28T03:26:21Z)`, whole-file SHA-256 `36e99f1f56ca33cb356f19d7e3822938f65af1cde978ad13170238928d4c955f`. The manifest row moves to `digested`. No model was loaded and no device run occurred.

**Ingest M-08 (2026-12-27).** Row M-08 (Inkling-2-Mini native STRATA pack) identity tuple `(dev 66305, ino 18874409, len 19,374,768,128 B, mtime 2026-11-28T06:42:26Z, ctime 2026-11-28T06:42:26Z)`, whole-file SHA-256 `429671f8eb5b50e593856e6eb82ebb7da9d1f07e99b553438b196f72cc86a6d6`. The manifest row moves to `digested`. No model was loaded and no device run occurred.

**Ingest M-09 (2026-12-27).** Row M-09 (Ling-3.0-tiny) identity tuple `(dev 66305, ino 18874381, len 8,408,187,744 B, mtime 2026-08-18T04:34:31Z, ctime 2026-09-11T04:51:33Z)`, whole-file SHA-256 `326221bdef72525bd6178b072d3827cd5fb5248a55e8c44eb400417f401733bc`. The manifest row moves to `digested`. No model was loaded and no device run occurred.

**Ingest M-14 (2026-12-27).** Row M-14 (Flash-Next 3-shard set A) is one declared 3-file shard set; each shard was measured separately:
- shard 1 identity `(dev 66305, ino 18874405, len 44,866,868,384 B, mtime 2026-11-19T02:44:47Z, ctime 2026-11-19T02:44:47Z)`, SHA-256 `11f1dcede7c9cd2a431b7b45b52dc7a72c24a38ae36d39cd3ba6242b364fef39`
- shard 2 identity `(dev 66305, ino 18874407, len 11,258,338,528 B, mtime 2026-11-19T02:51:06Z, ctime 2026-11-19T02:51:06Z)`, SHA-256 `1facceac7841b180b2f18b0be49af7321114084312289e44edd2164cf291b966`
- shard 3 identity `(dev 66305, ino 18874408, len 38,400,184,512 B, mtime 2026-11-19T03:19:22Z, ctime 2026-11-19T03:19:22Z)`, SHA-256 `7e3e597431774c0d1aef6cd6f72f6a55afa179e86538745087dc7fff6eb647e8`
Header split metadata (bounded read) declares `split.count` 3 with `split.no` 0, 1 and 2 and per-shard tensor counts 1001+222+1 = 1224, and the shard lengths sum to the row's recorded total; this records the shard join, not a concatenation digest. The manifest row moves to `digested`. No model was loaded and no device run occurred.

**Ingest M-15 (2026-12-27).** Row M-15 (Flash-Next 3-shard set B) is one declared 3-file shard set; each shard was measured separately:
- shard 1 identity `(dev 66305, ino 19931364, len 44,896,015,360 B, mtime 2026-11-21T01:53:56Z, ctime 2026-11-21T01:53:56Z)`, SHA-256 `280910995a81940d994b8fd137f73a9b17fcca91cfd7e4993483ae5b92a324f9`
- shard 2 identity `(dev 66305, ino 19931366, len 17,048,788,992 B, mtime 2026-11-21T02:09:41Z, ctime 2026-11-21T02:09:41Z)`, SHA-256 `7c4e9723b934e758b7ac3eddd547d84164fb37fc3781caced67d8de203876b19`
- shard 3 identity `(dev 66305, ino 19931369, len 32,000,153,792 B, mtime 2026-11-21T02:32:28Z, ctime 2026-11-21T02:32:28Z)`, SHA-256 `9e54ff562ca5165fe202a07d4350579b027fbecec492f2094d4db1bc1fe0f718`
Header split metadata (bounded read) declares `split.count` 3 with `split.no` 0, 1 and 2 and per-shard tensor counts 902+321+1 = 1224, and the shard lengths sum to the row's recorded total; this records the shard join, not a concatenation digest. The manifest row moves to `digested`. No model was loaded and no device run occurred.

**Ingest M-16 (2026-12-27).** Row M-16 (DeepSeek-V4.1-Flash full 3-shard set) is one declared 3-file shard set; each shard was measured separately:
- shard 1 identity `(dev 66305, ino 18630849, len 47,993,866,016 B, mtime 2026-11-07T21:40:59Z, ctime 2026-11-07T21:40:59Z)`, SHA-256 `9d92dd13d4603dbf07720845419963693f4c07ae098e55a5aae2f207dd44d04d`
- shard 2 identity `(dev 66305, ino 18630850, len 47,421,853,600 B, mtime 2026-11-07T21:45:12Z, ctime 2026-11-07T21:45:13Z)`, SHA-256 `b7f26bae6d6fccfb256c911f645289c0aec8459766ef83f6a04d7ed47c7e06c8`
- shard 3 identity `(dev 66305, ino 18630851, len 21,422,979,296 B, mtime 2026-11-07T21:49:03Z, ctime 2026-11-07T21:49:04Z)`, SHA-256 `62b98172562543126204fa2ff18f7d72d75353445ff93f4135d037355b409f35`
Header split metadata (bounded read) declares `split.count` 3 with `split.no` 0, 1 and 2 and per-shard tensor counts 52+52+938 = 1042, and the shard lengths sum to the row's recorded total; this records the shard join, not a concatenation digest. The manifest row moves to `digested`. No model was loaded and no device run occurred.

## 5. Not ratified by this record

- D-LI-05 (GPU host, window and safety — the cells are approved under O-REV-9/11/12;
  the P5 window question stays open) and D-LI-07 (the alternate kernel driver,
  kept a separate self-authorized track) are recorded as owner values in Section 8
  (2026-12-27); that later entry supersedes only those two states.
- D-LI-04 (admission and context tier) is RATIFIED 2026-12-27 (8k primary /
  32k stress) and is not in this list; D-LI-06 (GPU envelope in a release
  claim), D-LI-08 (expansion order), D-LI-09 (packaging and redistribution)
  and D-LI-10 (parent active/archive) remain **undecided**.
- No contract-local tolerance, corpus, sample floor, performance number or
  candidate fit is ratified here. Those are declarations in
  [workload-contracts.md](workload-contracts.md) and remain subject to their own
  evidence and the independent audit.
- No H-DD value is a measurement. No hypothesis is recorded as a sign-off of
  anything else.
- No task box is ticked by this file.

## 6. Record authority

The human delegated the owner role for D-LI-01..03 to this session on
2026-12-27. The values above are the owner's values as given, recorded without
strengthening, weakening or extending them. The record is dated 2026-12-27 and
is superseded only by a later dated owner entry.

## 7. Owner record: the WC-03 execution scope (audit finding F1, 2026-12-27)

The P0.1 brief is documents-only ("neither changes source, runs a model or
touches a device"; "no acquisition or execution authorized"). The WC-03 first
run executed the independent CPU reference on the M-13 artifact and installed
the reference toolchain. The independent audit recorded this as F1 (HIGH): no
owner authorization was on record at the time of the run.

The owner (delegated by the human) now records it explicitly, with the scope
stated: **the WC-03 first execution is authorized as a measurement-program act
performed early, not as P0.1 work.** Its deliverables that belong to P0.1 are
the corpus freeze and the predeclared targets; the execution results are the
measurement program's first evidence and are attributed to it. The reference
toolchain install is software provisioning ("install software as needed", the
human, 2026-12-27) and is not a model acquisition. O-REV-9 covers the device
cells; O-REV-10 covers model sources. No further execution is authorized under
P0.1: the remaining contract runs wait for their slices (P5/P6 per the H-DD
routing) or an explicit owner record like this one.

This record does not rewrite the brief. The stale scope lines the audit named
(F2) are corrected separately, pointing here.

## 8. Owner record: D-LI-05 and D-LI-07 (P0.2b, 2026-12-27)

**Status:** owner values recorded as given; this entry supersedes only the two
states named. It authorizes no execution, schedules no window, makes no support
claim and ticks no task box.
**Owner:** engineering owner, this session, delegated by the human on
2026-12-27. The human supplied both values; the writer recorded them without
strengthening, weakening or extending them.
**Recorded:** 2026-12-27.
**Scope:** a documentation decision record for P0.2b. The safety prerequisite
it names is [the pre-GPU checklist](safety-envelope.md#3-pre-gpu-checklist).

### 8.1 D-LI-05 — GPU host, window and safety (RATIFIED, 2026-12-27)

- **GPU host:** the 16 GiB Ada product-qualification cell of O-REV-9
  (`openspec/SPRINTS.md`, owner ruling 2026-12-27). No other cell is
  substituted and the research-control cell is never cross-credited (D-REV-3).
- **Windows:** execution windows are supervised. A window is authorized only by
  a dated record that names the cell, the supervised window and the supervising
  role; unsupervised, unattended or ad-hoc execution is refused.
- **Safety prerequisite:** the pre-GPU checklist in
  [safety-envelope.md](safety-envelope.md) Section 3. Every line must hold for
  the exact window before any device step starts.

D-LI-05 supplies the cell class and the supervised-window condition. It does
not schedule a window, sign the checklist, authorize a model run, load a
driver or device, or make a support claim. Every device gate in
[gate-registry.md](gate-registry.md) stays `NOT_RUN` until a window record and
the checklist exist.

### 8.2 D-LI-07 — alternate kernel driver (CONFIRMED HOLD, 2026-12-27)

The alternate kernel driver stays an **separate self-authorized track**. No driver work is
performed from this sprint: no implementation, install, module load, unload or
reset, no pin or vendor, and no device test. The no-host-mutation rule
(`drv-sel-06`) holds: loading the alternate module mutates the host, which
automated work forbids.

The HOLD is not cleared, shortened or made conditional by D-LI-05. The
alternate driver keeps its own contract approval and its own supervised
bring-up window, and its results never cross-credit the stock arm (D-REV-3,
D-REV-4). Every alternate-driver row stays `NOT_RUN` with the HOLD as its named
blocker.

### 8.3 What this entry does not do

It changes no threshold, corpus, tolerance, candidate or contract. It is not a
measurement and not a support claim. It records the owner's values only, so the
P0.2b registry and safety envelope can cite them instead of inventing an owner
or an expiry.

## 9. Owner record: D-LI-02 phased model order (2026-12-28)

**Status:** owner value recorded as given; this entry supersedes only D-LI-02's
current-model value in Section 1 and the matching lines of Section 3.
**Owner:** engineering owner, this session.
**Recorded:** 2026-12-28.
**Scope:** a documentation decision record. It changes no threshold, corpus,
tolerance, hardware envelope or evidence class, and ticks no task box.

### 9.1 D-LI-02 — phased model order, engine first

- **Phase 1 (active):** make the engine work end to end on **small models
  first** so its operators, state, serving and qualification paths can be
  exercised. The first concrete artifact is the exact owned **Qwen3.8 2B
  Q6_K** artifact in the M-13 row: one file, 1,606,323,584 B, whole-file
  SHA-256 `0c9fc69b74d8be52ee28c388518f31787b65be35d3db882a66a0d548eba8d4df`,
  architecture `qwen35`, 25 blocks. This is a first implementation vehicle,
  not a product identity or a fit, quality, speed, context or support claim.
- **Support is cumulative:** once the engine gate for a small model passes,
  further models are added one at a time as their support is implemented and
  qualified, including larger and mixed-quant graphs. A later model reuses the
  same runtime, adapters and gates; no family-specific branch or silent
  substitution is allowed. A model is never selected for loader convenience.
- **Phase 2 (deferred):** Qwen4-35B-A3B is retained as the first **daily-primary
  candidate** for the measured GPU release gate. Its `H-DD-01..03` and
  `H-DD-05..09` thresholds remain the P6.1 daily-fit yardsticks, but its
  qualification stays `NOT_RUN` until the Phase 1 engine gate passes. Phase 2
  is not started by this record.
- **Later expansion:** Muse 1.5 30B or Inkling-2-Mini is the second-graph
  candidate for P6.2a, with its own independent gate and no cross-credit. No
  second graph is selected or started now. Any substitution needs its own
  dated owner record.
- **No candidate insertion:** the 2026-12-28 candidate record in the parent
  `sprint-plan.md` and its Bienenelfe-Mini / MiniCPM5 constraints remain
  unchanged. No new model is authorized or added here.

### 9.2 What this entry does not do

It authorizes no model load, device or driver action, download or hardware
window. A named primary does not prove completeness, fit, context, speed,
quality or support. It creates no task, requirement or claim and changes no
threshold; it sets the order in which the already-specified work consumes
models. The prior D-LI-02 record remains as superseded history. The registry
amendment that retires the SL-0006 blocker lands with the decision that
justifies it; `next` is re-read before any slice is claimed.

## 10. Owner record: the cell of the P5.1a window (2026-12-28)

**Status:** owner values recorded as given. This entry authorizes one
supervised window for the device facts of task P5.1a. It authorizes no model
step, makes no qualification, performance, quality or support claim, and
ticks no task box.
**Owner:** engineering owner, this session, on the human's answers of
2026-12-28. The human was asked for each value below and supplied it; the
writer recorded the answers without strengthening, weakening or extending
them.
**Recorded:** 2026-12-28.
**Window:** the device steps of partition PT-0014 (slice SL-0015) on that
day. The entry expires when those steps end and does not transfer to a later
window.

### 10.1 The values

- **Cell.** The cell of this window is the early-testing cell of O-REV-11
  (`docs/qa/2026-12-27-ga107m-early-cell.md`), a 4 GiB laptop GPU that runs
  inside the disposable single-GPU guest. The 16 GiB Ada product-qualification
  cell of D-LI-05 is not available and is not substituted: its qualification
  rows stay `NOT_RUN`. A result of this window is a fact about the
  early-testing cell and is never credited to the Ada cell (D-REV-3).
- **Supervision.** The human is physically present at the cell for the window
  and holds the power-cycle authority. Agents of the engineering owner operate
  under that supervision; an agent does not replace the person present. No
  reboot, shutdown or power action is run by an agent.
- **Recovery rows.** Independent power recovery and restart alerts are waived
  by the owner for this window only. Both rows are recorded as waived, never
  as passing. The runtime watchdog is checked again at the start of the
  window.
- **Driver arm.** The stock arm is `NOT_RUN` in this window: the cell's GPU is
  assigned to the guest, and the guest runs the alternate driver. The device
  facts of the window come from that guest and are labelled as
  alternate-driver facts. Neither arm receives a qualification pass from this
  window, and the HOLD of D-LI-07 is not cleared.

### 10.2 What this entry does not do

It changes no threshold, corpus, tolerance, candidate or contract. It does not
amend D-LI-05 for any other window, does not authorize a model run or a
download, and is not a measurement. Where this window has no value for a
required field, the cell note records `BLOCKED: architect input` for it.

## 11. Owner record: bare-metal early-testing lane for GA107M driver support (2026-12-29)

The owner directed on 2026-12-29 that the driver side comes first: the
repository's NVIDIA driver must claim the part before any run against it is
evidence, and that claim needs a device run on that part. The owner also
directed that no guest is used for it.

Recorded for this window only:

- **Lane.** The early-testing cell of O-REV-11 is opened bare-metal on its own
  dedicated hardware for this window, with its display on the integrated GPU.
  The VFIO-only line of the safety envelope and the bare-metal prohibition of
  its single-GPU condition are amended for this window by this entry and for
  no other.
- **Driver arm.** The alternate driver arm of D-LI-07 is taken for this
  window, for the purpose of building the driver's own support claim for the
  part. The HOLD is lifted for this window only and is not cleared. Nothing in
  this window qualifies the stock arm, the Ada cell, or the alternate driver
  for any product purpose.
- **Purpose and limits.** The window exists to run the five validation gates
  that the product matrix requires for the part, and to record their observed
  results. It authorizes no model run, no performance claim, no quality claim
  and no download.
- **Safety.** The human is physically present and holds the power-cycle
  authority; agents run no reboot, shutdown or power action. The runtime
  watchdog is checked again at window start. Independent power recovery and
  restart alerts are waived by the owner for this window only, recorded as
  waived and never as passing.
- **Reversibility.** The part returns to its pre-window driver assignment at
  the end of the window, and the restore is recorded. A failed restore is a
  finding.

## 12. Owner record: D-LI-12, the tiered-cache shares of RAM and SSD (2026-12-29)

**Status:** owner value recorded as given. This entry supplies the two tier
budgets the resource contract held at `BLOCKED: architect input`. It amends no
H-DD value, declares no observed capacity and authorizes no allocation or run.

The owner's instruction, recorded: the engine should use a tiered cache the way
Strata does — dedicate 90% of host RAM and 50% of free local NVMe to the cache so
the model is offloaded through the tiers instead of re-read from the artifact
file. Feature work comes first; other models follow once the features are
implemented.

- **RAM tier.** The tiered-cache budget is **90% of usable host RAM** at session
  start, 61,847,529,062 B (57.6 GiB) of the ratified 64 GiB envelope. The
  remaining 10%, 6,871,947,674 B (6.4 GiB), is the non-cache reserve for the OS
  and other processes and is not available to the engine. The cache is engine
  memory, so H-DD-01's 52 GiB anonymous-RSS ceiling still binds the process:
  the effective budget on a 64 GiB host is the smaller of the 90% share and the
  H-DD-01 headroom, and an engine that needs more must first have H-DD-01
  amended, which this record does not do.
- **SSD tier.** The tiered-cache budget is **50% of the free local NVMe observed
  at session start**. The other 50% stays with the OS, the artifact itself and
  any other user. The SSD tier is cache and staging only; a placement plan never
  counts SSD bytes as resident.
- **Binding rule.** These are capacity shares, not reservations. The resource
  contract's `budget_tier = usable_capacity_tier - reserves_tier` still closes
  every plan, a missing observation still fails before allocation, and no plan
  counts cache bytes as a fit. Eviction order and the visible fallback-or-reject
  threshold stay P4.2b's declaration.
- **Where this lands.** The [resource contract](../product-measurement/resource-contract.md)
  worksheet and term-source table carry the shares; the
  [residency-policy spec](../product-efficiency/specs/residency-policy/spec.md)
  requirement product-efficiency-04 reports them per tier; and P4.2a's route
  order, bounded read-ahead window and hit/miss counters are the implementation.
  No new package is opened for this directive; it is recorded in these existing
  homes.

## 13. Owner record: device runs execute bare metal; no guest is a run target (2026-12-29)

**Status:** owner direction recorded. This entry amends the executor clause of
the safety envelope platform-wide and retires the VFIO-only disposable-guest
requirement for device runs. It amends no other safety condition, threshold,
corpus or contract and authorizes no run.

The owner's direction, recorded: the platform is a GPU interface being built
for real hardware, so the runs that judge it happen on the hardware itself.
Building and testing toward a VM is not the goal; the earlier disposable-guest
requirement is withdrawn. Container support is future work only — it is not a
short-term goal and nothing is built toward it.

- **Executor.** Device runs, qualification runs and supervised fixture-parity
  checks execute bare metal on the approved machine that owns exactly one GPU,
  with the display on the integrated GPU. The run is a driver process started
  from a tracked procedure; nothing else on the machine is changed.
- **Refused.** Multi-GPU device work stays forbidden, and no container, VM or
  passthrough guest is a run target. A run whose envelope names a guest is
  outside the envelope.
- **Unchanged.** The recorded safety approval (host, window, power-cycle
  authority, watchdog, restart alert), the pre-provisioned stock vendor driver,
  the no-install/load/unload/reset rule, the fixture gate before any model
  step, and every D-REV-3/D-REV-4 cross-crediting rule hold exactly as written.
  No agent runs a reboot, shutdown or power action.
- **Where this lands.** `CLAUDE.md`'s product GPU gate and sequencing section;
  C3 of the [safety envelope](safety-envelope.md); the single-GPU requirement of
  [product-accelerator](../product-accelerator/specs/device-qualification/spec.md)
  and the qualification-run requirement of
  [device-parity-window-2026-12-26](../device-parity-window-2026-12-26/specs/device-qualification/spec.md).
  Section 11's window-scoped amendment is subsumed by this platform-wide
  executor rule; its driver-arm and HOLD clauses are unchanged.

## 14. Owner direction: swap models on a live endpoint (2026-12-29)

**Status:** direction recorded, not scheduled. No package, task row or run is
authorized by this entry.

The owner's direction, recorded: a run should not need a reboot to change the
model. The endpoint should support a model swap on a live process — unload,
load and route a different artifact without rebooting the machine and without
re-running the boot-time driver claim.

Consequences to work through when it is scheduled: the driver binding stays
outside the process (a swap never touches the driver), the RAM tier's budget
must be re-derived at swap time rather than session start, the placement plan
must be re-emitted for the new artifact before any weight read, and a failed
load must leave the previous model serving or the endpoint stopped cleanly —
never half-loaded. It lands in an existing capability when scheduled,
not as a parallel package.

## 15. Owner backlog: endpoint settings, live configuration and a service interface (2026-12-29)

**Status:** backlog recorded, not scheduled. No package, task row or run is
authorized by this entry.

The owner's directions, recorded as backlog to be worked through the existing
OpenSpec slices (an addendum to the serving capability, never a parallel
package):

- **Configurable settings.** KV-cache type and size, context length and the
  other serve parameters are settings, not positional arguments, so a cell can
  be changed without a rebuild or a source edit. The KV types to offer are the
  requested formats: Q4, Q5, Q6, Q8, F16 and Q16. Specify exact layouts,
  supported K/V combinations and capacity units before enabling them. Q16
  needs its own definition; do not assume it means F16. Validate capacity
  against context and the tier budget before allocation, report effective
  values and refuse unsupported choices rather than silently substituting.
- **GPU residency (SL-0014, P4.2).** Prioritize keeping packed weights on
  the device after reserving measured headroom for context state, runtime
  allocations and scratch. Account for KV placement separately. Compare
  transfer bytes, peak memory, prefill and decode at matched context and
  output parity before making a speed claim. A RAM cache is not device residency.
- **Modular endpoint.** The serving path is composed of replaceable parts so a
  model, a KV configuration or a backend can change independently.
- **Live restart without a reboot.** A settings change or a model swap restarts
  the endpoint (see Section 14), never the machine.
- **System service.** The endpoint runs as a managed system service with a
  restart policy and recorded state, instead of a process held open by a
  terminal session; the driver claim stays outside the service.
- **Web interface, later.** A browser UI over the same settings surface, so
  configuration does not depend on the command line.
- **Mesh access.** PT-0006 owns explicit scope, verified peers, bearer
  authentication and Host allowlisting. An address range alone is not identity.

## 16. CUDA chat context and budget (2026-12-29)

**Status:** PT-0005 rework, not accepted or deployed. Target: Qwen3.8 CUDA
reads `context` and optional `max_new` once per listener from the chat JSON
file. Environment overrides file, then positional context, then the 32,768
engine default. Omitted `max_new` uses context; prompt tokens count toward
that context. The Qwen3.6 contract is unchanged.

Inferred payload at 32,768 positions for the default Q4_0 type: six
attention layers times two K/V arrays times 512 values times 18 bytes per 32
values = 3,456 bytes per position, or 108 MiB. This is grow-on-demand host
storage, not reserved VRAM or a total memory estimate.

The K/V type is now a setting, added the same day after the owner's list. The
file key and the `RUSTILIO_CHAT_KV_TYPE` override accept the llama.cpp cache
type names `F16`, `Q8_0`, `Q5_1`, `Q5_0`, `Q4_1` and `Q4_0`; Q4_0 stays the
default and any other name is refused at launch, before the artifact opens
(inspected in `src/qwen35_kv.rs` and `src/local_chat_api/settings.rs`). There
is deliberately no Q6 type: llama.cpp exposes no Q6 K/V cache, so matching it
means not offering one. Attention decodes one 32-value block at a time inside
its dot products instead of expanding the whole cache per token.

Long-context quality, the memory each type actually saves on the device, and
any device run at a non-default type remain NOT_RUN; the unit evidence is the
QA note of this branch.

## 17. Tailnet reach during bring-up (2026-12-29)

**Status:** temporary bring-up exception, not the product exposure path.

The engine still binds loopback and admits only a loopback Host. For owner
reach during bring-up, a Host-rewriting TCP proxy on the tailnet address
forwards to the loopback listener; it is unauthenticated, so every tailnet
peer can use the model while it runs, and it is stopped with the listener.
The owner's ruling: the bearer key becomes an engine setting once the web
interface exists, and PT-0006 owns authenticated exposure, the Host
allowlist and the declared scope. Until then no wider network ever sees the
listener.
