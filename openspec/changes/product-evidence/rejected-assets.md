# Rejected and historical assets (P0.1b)

**Status:** P0.1b working record; documentation only. No asset listed here is a
base, a workload candidate or a support claim. No model was read or run.
**Package:** `product-evidence` under `local-inference-2026`.
**Sources:** [`docs/review-2026/local-models.md`](../../../docs/review-2026/local-models.md)
(blob `9af7285f07c47c76d19f56409bd15683e6c9ef7b`; post-pin review evidence),
[`docs/review-2026/gaps.md`](../../../docs/review-2026/gaps.md) (blob
`c60d54507345ee33f3cfeec5b720d2f775ec5632`), and the owned-portfolio table in
[`../local-inference-2026/design.md`](../local-inference-2026/design.md) (blob
`3ae67e9a4f331576fbbf5fdec6e6428e5bb18381`). See
[portfolio-manifest.md](portfolio-manifest.md) Sec. 1 for the measured post-pin
provenance correction: none of these paths exists at the baseline pin.

**Binding rule:** none of the assets below may be cited as a base, a completeness
or fit case, a sidecar pairing, or a release checkpoint. A rejected asset cannot
be promoted by a filename, a size, a tensor count, an alias or a later result.

---

## 1. DeepSeek five-shard partial set (2 of 5) - partial, rejected as a base

| Field | Record |
| --- | --- |
| Identity | A second 5-shard DeepSeek set with only shards 4 and 5 present; shards 1-3 absent. State: **partial**. `dev`/`ino`: unavailable-in-tracked-source for each present shard; the two present shards are on distinct inodes. |
| `len` (apparent) | 161.28 GB recorded; the two present shards are 80,641,295,472 B and 80,643,503,412 B (sum 161,284,798,500 B, arithmetic; approximate GB value is the source's). |
| Content | Each present shard is one `engram_embd.weight` table: `blk.1` and `blk.14`, type 14 (`Q6_K`). The set has no dense trunk, attention stack or complete shard chain. |
| Why rejected as a base | Two embedding tables are not a model. Shards 1-3 are absent, so no base, fit, pairing or usable-context claim is possible. The set is not counted in the owned-portfolio footprint. |
| Permitted use | **External table companion only** to the complete full 3-shard set (M-16), and only after a proven manifest binds exact identities and shows the tables are optional or compatible. A companion relation is not a standalone base, and no pairing is claimed here. |
| Whole-file SHA-256 | Not measured; no digest is inferred from the recorded sizes. |

## 2. Prototype Qwen3.6-35B pin - absent, historical oracle only

| Field | Record |
| --- | --- |
| Identity | Not owned and not found in the local store. The recorded historical object is a 22,853,663,008-byte `UD-Q4_K_XL` sparse carrier described in `docs/qwen36-*.md`; no whole-file install or serve-time whole-file SHA exists in any recorded run (`gaps.md` GAP-001). |
| State | **absent** from the owned portfolio; historical evidence, not a candidate. |
| Why rejected as a base | The prototype is a bounded CPU oracle, not an owned artifact and not a release path. It is not required by this plan and no acquisition is assumed. |
| Permitted use | Historical comparison only. The owned Qwen3.6 **27B** hybrid set (18.50 GB) is a different identity and is **not** a substitute for the 35B pin; it needs its own manifest row and its own contract before any use. |
| Whole-file SHA-256 | Not available; the sparse carrier is not authenticated end-to-end. |

## 3. Derived dense-trunk carrier - derived, rejected as a base

| Field | Record |
| --- | --- |
| Identity | A 23.58 GB dense-trunk pack derived from the Qwen4-35B-A3B base; `dev`/`ino`/`mtime`/`ctime` unavailable-in-tracked-source; no whole-file digest. |
| State | **derived carrier**, not a base and not a second model. |
| Why rejected as a base | It is produced from another asset, so it cannot establish the identity, completeness or behaviour of that asset. It has no independent provenance and no digest. |
| Permitted use | Optional research carrier for placement experiments only. A result on the carrier does not transfer to the Qwen4 base, and the carrier cannot anchor a gate. |

## 4. Other rejected, partial or absent material

| Asset | State | Required disposition |
| --- | --- | --- |
| DeepSeek vision tower, 1 of 48 safetensors shards | Partial | Rejected for vision. A text-only run must not masquerade as a vision result; vision stays `NOT_RUN` until the full tower is identity-bound and verified. |
| Flash-Next dense/expert split conversion packs | Derived / partial carrier | Not bases. Only the two 3-shard sets (M-14, M-15) are manifest assets; a carrier result does not transfer. |
| Aborted Qwen3.6 27B `.incomplete` fragments | Partial | Rejected as a runnable base; separate from the ~18.50 GB header-coverage candidate. |
| `qwen35moe` MTP drafter, 1.48 GB | Base absent | Drafter-only material; cannot anchor a gate. |
| GLM DFlash2 drafter, 0.70 GB | Base absent | Drafter-only material; no target pairing is claimed. |
| SmolLM2 weights | Absent | Bring-up/oracle only; not a product target and not a manifest row. |
| Muse duplicate ~15.2 GB file on a distinct inode | Duplicate, not an established alias | Not rejected as an asset, but never merged with M-03 by equal size or filename label; both replicas are charged separately. |
| Qwen3.6 27B hybrid set, 18.50 GB | Owned adjacent asset, outside the eight named families | Not the prototype 35B and not a substitute for it; needs its own row and contract before use. |

## 5. Consequence for this slice

- The rejected and historical assets above are **not** counted in the portfolio
  footprint and are **not** cited in any workload contract.
- The 2-of-5 fragment may appear only as an external table companion pending a
  proven manifest; no such manifest exists at this revision.
- No rejected asset becomes admissible through a later result, an alias, a size
  match or a filename. A change of state requires a new dated record with the
  evidence, not an edit to this one.
- No task box is ticked by this file.

_Shard lengths corrected 2026-12-27 to the measured on-disk sizes (the two
figures inherited from the local-models notes were each 192 B short). The
identity claims beyond the lengths are unchanged._
