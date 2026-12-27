# P3.2a demand worksheet - per workload class

**Status:** P3.2a working record; documentation only. Part of the resource
contract in [`../../resource-contract.md`](../../resource-contract.md). No
measurement; no model load, read or run. No task box is ticked.
**Slice:** SL-0011 (P3.2a). **Requirements:** product-measurement-03,
product-measurement-11.
**Recorded at:** `87b52e4873914743192588f0c2b6be2e1fe49a1e`.

Demand is **peak physical resident bytes per pool** at each declared long-context
step, not once at a head value. Logical referenced bytes are recorded beside it
and never used as demand. Terms follow
[resource-contract.md](../../resource-contract.md) Sec. 4.

**Key honesty rule.** The weights term is the **only** demand term with a
measured figure at this revision: the manifest's measured `st_size` (backing
bytes). Every state, scratch, read-ahead and output term is **explicitly
unknown** until its owning slice (P1.2, P4.1, P4.2) produces it, and is recorded
here as `unverified` with an owner and expiry - never as zero and never as an
invented byte count. Where the manifest declares state-bearing metadata, that
metadata is recorded as *inspected geometry*, not as a byte term.

---

## 1. WC-01 - Qwen4 primary daily (M-01)

| Field | Value | Class |
| --- | --- | --- |
| Candidate | Qwen4-35B-A3B base, manifest row M-01 | inspected |
| `W` (backing bytes, one backing file) | 38,576,714,016 B = 35.927 GiB | measured |
| Declared geometry | 41 blocks; 256 experts / 8 active; 30 SSM blocks; emb 2,048; SSM inner 4,096 | inspected |
| Declared packed spans | per-layer token lookup 14,080,315,392 B; expert span 21,344,813,056 B (header arithmetic, **not** resident bytes) | inspected |
| Context floor / ceiling | 8,192 / 32,768 tokens | inspected |
| `KV(s)` (attention) | **unknown** - P1.2 graph state; grows to ceiling in the attention blocks | unverified |
| `REC` (30 SSM blocks) | **unknown** - P1.2; fixed per sequence, does not grow with context | unverified |
| `SWA(s)` | no window declared for M-01; if a window is declared by P1.2, it caps | unverified |
| `ENG` / `NEXTN` | embedded nextn present (1); draft state bounded by depth. **unknown** bytes; MTP sidecars unpaired | unverified |
| `S` (scratch) | **unknown** - P4.1 | unverified |
| `RA(s)` (read-ahead) | **unknown** - P4.2 | unverified |
| `O(s)` (outputs) | **unknown** - P1.2 buffers | unverified |
| `SAFE` | declared margin (5% of tier budget in the exercise) | declared |
| Steps evaluated | 8,192 and 32,768; peak expected at 32,768 in `KV` | - |

## 2. WC-02 - Muse second graph (M-06)

| Field | Value | Class |
| --- | --- | --- |
| Candidate | Muse 1.5 30B variant M-06 (8.71 GB) for the 16 GiB cell; naming not a fit claim | inspected |
| `W` (backing bytes) | 8,713,868,480 B = 8.115 GiB | measured |
| Declared geometry | 52 blocks; 32 Q / 2 KV; sliding window 2,048; emb 6,656 | inspected |
| Context floor / ceiling | 4,096 / 4,096 | inspected |
| `KV(s)` | **unknown** - P1.2; window 2,048 caps the attended span | unverified |
| `SWA(s)` | **unknown** - P1.2; capped at window 2,048 (flat after 2,048 tokens) | unverified |
| `REC` | none declared (dense-ish block) | inspected |
| `ENG` / `NEXTN` | drafters unpaired; no admitted nextn | inspected |
| `S`, `RA(s)`, `O(s)` | **unknown** - P4.1 / P4.2 / P1.2 | unverified |
| `SAFE` | declared margin | declared |
| Steps evaluated | 4,096 | - |

## 3. WC-03 - Qwen3.8 2B calibration (M-13)

| Field | Value | Class |
| --- | --- | --- |
| Candidate | Qwen3.8 2B Q6_K, manifest row M-13 | inspected |
| `W` (backing bytes) | 1,606,323,584 B = 1.496 GiB | measured |
| Declared geometry | 25 blocks; ctx 262,144; SSM inner 2,048; 8 Q / 2 KV; nextn 1; 335 tensors; vocab 248,320 | inspected |
| Context floor / ceiling | 2,048 / 4,096 | inspected |
| `KV(s)` | **unknown** - P1.2 | unverified |
| `REC` | **unknown** - P1.2; fixed per sequence | unverified |
| `SWA(s)` | none declared | inspected |
| `NEXTN` | nextn 1 declared; byte term **unknown** | unverified |
| `ENG` | none declared | inspected |
| `S`, `RA(s)`, `O(s)` | **unknown** - P4.1 / P4.2 / P1.2 | unverified |
| `SAFE` | declared margin | declared |
| Steps evaluated | 2,048 and 4,096 | - |

## 4. WC-04 - Flash-Next beyond memory (M-14)

| Field | Value | Class |
| --- | --- | --- |
| Candidate | Flash-Next 3-shard set A, manifest row M-14 | inspected |
| `W` (backing bytes, sum of 3 measured shards) | 94,525,391,424 B = 88.034 GiB | measured |
| Declared packed spans | per-layer token lookup 38,400,184,320 B; routed-expert span 50,646,220,800 B; dense core 4,792,532,480 B (**across-layer packed spans, not resident bytes**) | inspected |
| Declared geometry | 48 blocks; 512 experts / 10 active; emb 2,560; SSM inner 6,144; ctx 262,144 | inspected |
| Context floor / ceiling | 4,096 / 4,096 | inspected |
| `KV(s)` / `REC` / `SWA(s)` | **unknown** - P1.2 | unverified |
| `ENG` / `NEXTN` | none admitted | inspected |
| `S`, `RA(s)`, `O(s)` | **unknown** - P4.1 / P4.2 / P1.2; read-ahead on/off is the H-DD-10 variable | unverified |
| `SAFE` | declared margin | declared |
| Steps evaluated | 4,096 | - |

**Beyond-memory note.** M-14's backing bytes alone (88.034 GiB) exceed each
pool's usable budget (GPU 15.0 GiB; RAM 52 GiB) and their combined usable
(67 GiB) *before* any state term. A **fully-resident** plan is therefore
refused by arithmetic alone (worked case W7). The tiered/streaming 4k cell is a
separate, unrun H-DD-10/P6.2b path and is **not** a fit claim here.

## 5. Unknown-term example - DeepSeek engram (M-16)

M-16 (DeepSeek-V4.1-Flash full 3-shard set, 116,838,698,912 B = 108.815 GiB
measured) declares "engram gate/kv present (334,397,440 B), no `engram_embd`
tables", and the manifest records "engram semantics blocked while `engram_embd`
is absent". Therefore the `ENG` term is **unknown**, not zero: any closure that
needs it is refused before allocation (worked case W5). This is the required
"missing term refuses instead of reading zero" behaviour at the algebra level
(counter-level enforcement is P3.2b).

## 6. What this worksheet does not establish

- No measured demand for any model: `W` is measured *backing bytes*; residency
  per pool and every state/scratch/read-ahead/output term are unknown.
- No fit, support, quality or performance result; no usable-context claim.
- Header geometry and packed spans are inspected arithmetic, not resident bytes.
- No task box is ticked by this file.
