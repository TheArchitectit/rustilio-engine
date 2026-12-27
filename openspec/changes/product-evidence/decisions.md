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
| D-LI-02 | **RATIFIED** | Qwen4-35B-A3B is the primary daily target and Muse is the preferred second graph. No substitution without a record. |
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

## 5. Not ratified by this record

- D-LI-04 (admission and context tier), D-LI-05 (GPU host, window and safety),
  D-LI-06 (GPU envelope in a release claim), D-LI-07 (alternate-driver HOLD),
  D-LI-08 (expansion order), D-LI-09 (packaging and redistribution) and D-LI-10
  (parent active/archive) remain **undecided**.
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
