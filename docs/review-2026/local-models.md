# Local model portfolio (review-2026)

**Status:** architecture-driving portfolio review. Documentation only — no model load or execution,
no hardware/driver action, no network, no acquisition, no commit.
**Provenance correction (2026-12-26, `product-evidence` addendum):** the former
header said this review was read at baseline `188dfde`, but measured
`git cat-file -e 188dfde:docs/review-2026/local-models.md` fails: this post-pin
path did not exist in that tree. Its companion
`docs/review-2026/platform-charter.md` likewise fails `git cat-file -e` at
`188dfde`; both are post-pin review documents. Tree facts here are reads of
post-pin review text, with pinned architectural context from
`docs/architecture.md` at `188dfde` where applicable. This file is later
evidence and never moves the pin. It does not replace
`docs/review-2026/gaps.md` or `docs/review-2026/legacy-crosswalk.md`.

**Purpose:** treat the locally owned model store as the design substrate. The question is which
workload families, graph shapes, layouts, state budgets and failure modes a placement-aware engine
must cover, and which owned models prove each one. Loader support is not a selection criterion.

**Evidence labels:** *metadata-measured* (file type, apparent size, device/inode identity);
*header-measured* (bounded GGUF/safetensors/STRATA headers, tensor counts, declared geometry);
*inferred* (cross-reading the above, not executed); *absent/partial* (a set member not resident or
incomplete); *unknown* (usable context, quality, decoded tensor layout).

**Source note:** asset facts come from a private inventory and an independent header check, both
generated locally and uncommitted. Headers were read within bounded limits; no weight body, no
execution, no network. Private variant labels and paths are withheld. A format or family word in a
local file name is not a claim about behaviour; text labels are not evidence.

---

## 1. Results in brief

1. **The store spans more graphs than one dense decoder.** Header-set architectures include
   `qwen4exp`, `qwen35`, `qwen35moe`, `muse-glimmer`, `inkling2_loop`, `deepseek41`, `bailingmoe3`,
   plus small `qwen2`/`qwen3`/`granite`/`gemma3`/`gemma4` decoders and `bert`/`nomic-bert` encoders
   (encoders, not decoders). A single KV or block model is wrong for several of them.
2. **Resident footprint, not FLOPs, is the defining constraint.** Owned complete base sets span
   roughly 0.6 GB to ~117 GB apparent (the largest complete base is the 116.84 GB DeepSeek 3-shard
   set); the 161 GB 2-of-5 DeepSeek fragment is not a base and is not counted. Sparse families use
   6–10 active experts out of 128–512.
3. **Every sidecar class the platform must treat as first-class is already present:** speculative
   drafters (MTP, DFlash/DFlash2, DSpark, EAGLE3), vision projectors and towers, tokenizer/template
   sidecars, native packed containers, dense-trunk/expert-split carriers.
4. **The prototype's Qwen3.6-35B pin is not an owned workload.** The owned `qwen35` set is a 27B
   hybrid at ~18.5 GB. The prototype stays an oracle, not a release-path checkpoint.
5. **Absent and partial members concentrate in the largest families.** DeepSeek has one full 3-shard
   set and a second 2-of-5 set whose two present shards are engram tables, not a base; its vision
   tower is 1/48 shards. Drafter-only families cannot anchor a gate.
6. **The speculative layer is large enough to distort capacity plans if ignored** — roughly 45 GB of
   drafters and heads across families, all separate files, none implied to pair with a target by
   proximity.

---

## 2. Header-evidenced LLM families

Apparent sizes, deduplicated by device/inode; header geometry from bounded headers. Names are
family/architecture labels; tensor indexes outrank filenames.

| Architecture | Owned assets (apparent size) | Header geometry | What the graph forces |
| --- | --- | --- | --- |
| `qwen4exp` — Qwen4-35B-A3B | One 38.58 GB base (three hardlink aliases, one inode); dense trunk pack 23.58 GB (derived, not a base) | 41 blocks, ctx 1,048,576, 256 experts / 8 active, emb 2048, ssm inner 4096, **30 SSM blocks**, embedded **nextn layer 1** | Hybrid recurrent + attention + sparse FFN in one session; per-block visit schedule; dense-trunk vs expert-bank placement units |
| `qwen4exp` — Flash-Next class | Two 3-shard sets, 94.5 GB and 93.9 GB; **1224 tensors per set**; conversion fragments (dense/expert split packs) are carriers, not bases | 48 blocks, ctx 262,144, 512 experts / 10 active, emb 2560, ssm inner 6144; **general.file_type 28 and 23 (mixed type, not a single quant label)** | Extreme sparsity; mixed-type shard sets; multi-tier residency |
| `muse-glimmer` — Muse 1.5 30B | Four single-file variants by declared file_type: 15, 30, 20, 20 (16.94 / 15.22 / 11.51 / 8.71 GB); quant scheme names are filename labels, not tensor-verified | 52 blocks, ctx 1,048,576, emb 6656, ffn 19968, 32 Q / 2 KV, **sliding-window attention (window 2048; no full-attention presumption)** | Dense-ish long-context block with windowed attention; quant ladder from k-quant to i-quant |
| `deepseek41` — DeepSeek-V4.1-Flash class | One full 3-shard set 116.84 GB (**1042 tensors across 3 shards**); a second **5-shard set, shards 4+5 only (2 of 5)**, 161.28 GB, distinct inodes — partial, **not a base, not counted** | 40 blocks, ctx 1,048,576, YaRN ×16, 384 experts / 6 active, indexer head 32, dspark 128 / 3, **engram vocab 16,000,000 (engram is a model component, not a tokenizer)**; the 3-shard set has **no `engram_embd` tables — gate and kv only** | Largest complete base by apparent size (116.84 GB); indexer + engram are graph state, not vocabulary; sub-2-bit layout |
| `inkling2_loop` — Inkling-2-Mini | GGUF 16.53 GB; native STRATA pack 19.37 GB; vision pack 0.64 GB | 24 blocks, ctx 1,048,576, 128 experts / 8 active, **stored vocab 201,024 rows vs 200,058 text token IDs (966 reserved padding rows, IDs 200,058–201,023; head emits 200,058 scores)**, **sliding-window attention (window 1024) with loop/repeat entries — loop + SWA, not inferred SSM** | Non-GGUF indexed container; repeat-entry controllers as graph state; vision as a separate graph |
| `qwen35` — Qwen3.6 27B | 18.50 GB set (declared file_type 15 = Q4_K_M; header shows mixed Q4_K/Q6_K tensor types) | 65 blocks, ctx 262,144, **ssm inner 6144 (hybrid SSM + attention, not dense)**, **dense FFN and hybrid-mixer tensors held in BF16 (2.54 GB), not F16**, 24 Q / 4 KV, nextn 1, 248,320 tokens | Recurrent state + attention KV + nextn head in one session |
| `qwen35` — Qwen3.8 2B | 1.61 GB (Q6_K) | 25 blocks, ctx 262,144, **ssm inner 2048 (hybrid SSM)**, 8 Q / 2 KV, nextn 1 | Compact hybrid isolator |
| `bailingmoe3` — Ling-3.0-tiny | 8.41 GB (Q8_0) | 24 blocks, ctx 131,072, 128 experts / 8, vocab 157,184, head_count_kv 24, ssm roles present (**hybrid**) | Small hybrid MoE; expert routing at one-tier footprint |
| `qwen35moe` | No base weights; MTP drafter 1.48 GB | 41 blocks, 256 / 8, ctx 262,144 (drafter header only) | Drafter-only family; cannot anchor a gate |
| GLM-5.3 class | No base weights; DFlash2 drafter 0.70 GB | dflash, 5 blocks (drafter header only) | Drafter-only family; cannot anchor a gate |

Sidecars attach to a family only when the header ties them (token vocabulary, block count,
architecture), never by directory proximity:

- **Qwen4 MTP heads:** two 2.79 GB shared-MTP `qwen4exp` files that carry **no `token_embd`** (they
  must borrow the target's embedding) and two 4.14 GB standalone Q8_0 files with their own `token_embd`
  (49-block metadata, 512 / 10; distinct inodes); plus a 0.89 GB `qwen4exp-mtp` head.
- **Vision projectors (`clip` architecture):** BF16 0.90 GB and F16 0.90 GB (27 vision blocks each);
  the header does not tie either to a target family, so pairing is not claimed.
- **Muse:** 8 `dflash` drafters 1.01–5.56 GB (**~19.15 GB decimal / 17.84 GiB total**, Q4_0→BF16;
  shared 202,048 vocab); `clip` projectors BF16 3.85 GB and Q8_0 2.06 GB (50 vision blocks, family
  tie by name only); tokenizer sidecars (no separate tokenizer weight).
- **Inkling:** dflash2 safetensors 0.55 GB (121 tensors), DSpark draft 0.50 GB, HF tokenizer 26 MB;
  a 0.64 GB `clip` projector (23 vision blocks) whose family tie is by name only.
- **DeepSeek:** dspark 4.25 GB; vision tower 0.97 GB whose config declares `deepseek_v41_vision`,
  but only **1 of 48 safetensors shards (partial)**.
- **Ling:** DSpark 0.60 GB (`dflash`, 32 KV heads, 157,184 vocab — matches Ling's vocab).
- **Qwen35 nextn head:** one 1.37 GB `qwen35` file whose header declares 65 blocks but materializes a
  single block of nextn tensors; a head, not a base.
- **EAGLE3:** one 1.47 GB single-block drafter with a 248,320-token vocab (Qwen-token family), so it
  **does not match Ling's 157,184 vocab** — no Ling pairing is claimed.
- **Cross-family drafts:** GLM DFlash2 0.70 GB and one `qwen35moe` MTP 1.48 GB are standalone; no
  target pairing is claimed here.

---

### 2.1 Capacity evidence — packed spans and a 16 GiB envelope

Header/offset arithmetic for the three largest families. A packed span runs from a
tensor's offset to the next tensor's offset or EOF, so it **includes alignment padding**; a span is
neither resident bytes nor bandwidth, and agreement in sizes is **not proof that shards or sidecars
pair**. Sizes are bytes unless marked GiB; 16 GiB = 17,179,869,184 bytes.

**Qwen4 35B-A3B** — one underlying file, 38,576,714,016 B, three hardlink aliases (one inode), 912
tensors, 30 distinct `ssm` blocks plus an embedded `nextn` head; payload starts at 11,006,752.
- Identity: 11,006,752 (data) + 2,600,234,496 (other) + 14,620,659,712 (embedding) + 21,344,813,056
  (expert) = 38,576,714,016 exactly.
- `per_layer_token_embd.weight` alone is 14,080,315,392 B, type 6 (`Q5_0`), `[128, 160003584]`, an
  88 B packed row; `token_embd.weight` is 540,344,320 B. With the other tensors, root `token_embd`
  + `other` = 3,140,578,816 B (~2.925 GiB); the full embedding span including the per-layer table is
  14,620,659,712 B.
- `_exps` tensors total 21,344,813,056 B across all layers (including `nextn`), last dim 256. This is
  an across-layer total, not one expert's size; per-(layer, expert) sizes come from the per-layer
  headers.
- Row gathers: one per-layer row = 128 elems = **88 B**; one `token_embd` row (2,048 elems, `Q8_0`) =
  2,176 B.
- 16 GiB: the core proxy (attention/SSM/norms + root `token_embd` + `other`, excluding the per-layer
  table) is 3,140,578,816 B = **2.925 GiB** and fits. Adding the full per-layer token table makes all
  nonexpert data 17,220,894,208 B = **16.04 GiB**, which exceeds 16 GiB only if the whole per-layer
  table is resident; it need not be. No whole-spine streaming requirement follows.

**Flash-Next** — two 3-shard sets of 94,525,391,424 B (44,866,868,384 + 11,258,338,528 + 38,400,184,512)
and 93,944,958,144 B (44,896,015,360 + 17,048,788,992 + 32,000,153,792); 1,224 tensors per set.
- Each last shard is a single `per_layer_token_embd.weight` `[160, 320001536]`, **38,400,184,320 B
  type 7 (`Q5_1`) or 32,000,153,600 B type 3 (`Q4_1`)** — one table is 1.9–2.2× a 16 GiB envelope.
- Expert spans (across-layer totals, not one expert's size) sum 50,646,220,800 B (40,094,924,800 +
  10,551,296,000) and 56,465,817,600 B (40,461,926,400 + 16,003,891,200); 512 experts / 10 active
  per layer.
- Row gathers: 120 B (`Q5_1`) or 100 B (`Q4_1`) per row; dense core (`other`) is 4,792,532,480 B
  (~4.46 GiB) in both sets.

**DeepSeek-V4.1-Flash** — complete 3-shard set 116,838,698,912 B, 1,042 tensors, 384 experts / 6.
- Expert spans (across-layer totals, not one expert's size) sum 109,565,706,240 B (47,988,080,640 +
  47,421,849,600 + 14,155,776,000); 384 experts / 6 active per layer.
- The 3-shard set has **no `engram_embd` tables**; its only engram span (334,397,440 B) is gate + kv.
- The 5-shard partial's two present shards are each **one `engram_embd.weight`** — 80,641,295,280 B
  and 80,643,503,220 B, type 14 (`Q6_K`), the `blk.1` and `blk.14` tables. Reject this set as a base;
  a possible external companion to the 3-shard set only if a manifest proves it. Each is ~4.7× a
  16 GiB envelope.

**16 GiB placement constraints.** For an envelope `E` = 16 GiB, per-request state is budgeted first;
then core, table, experts and row gathers are placed, and only the plan's total resident bytes are
compared against `E`:
- *Core* — attention + `ssm` + norms + root `token_embd` (+ `other`); for Qwen4 it is 2.925 GiB and
  fits. The per-layer embedding table is a separate lookup unit that need not be wholly resident;
  nothing forces the spine to stream.
- *Row gathers* — embedding tables are tall and narrow (88–2,176 B/row Qwen4; 100–120 B/row
  Flash-Next). Logical bytes = distinct rows touched × row bytes; record distinct rows touched and
  logical bytes separately from physical.
- *Expert banks* — the tiering/read-ahead unit is a per-(layer, expert) sub-tensor; its size comes
  from the per-layer header, never from dividing an across-layer span by the expert count. Record
  bank hit/miss and physical bytes per step.
- *Per-request state* — KV plus recurrent/repeat state per token, measured per family, never inferred
  from base size.
- *IO measurement* — physical traffic, including IO amplification, depends on cache status (page
  cache, OS read-ahead). Record absolute physical IO and absolute logical IO separately, and report
  applicable ratios separately; a ratio is undefined when its logical denominator is zero. Hold cache
  state fixed per session so cold/warm runs are labelled.

---

## 3. Small decoders, encoders and auxiliary candidates

The inventory also holds header-coverage small decoders and encoders that are useful as calibration
and operator isolators, plus separable service models. Sizes apparent, header-measured geometry.

| Asset class | Members | Header facts |
| --- | --- | --- |
| Qwen2-class decoder | `qwen2` ~0.99 GB | 28 blocks, ctx 32,768, kv 2 |
| Qwen3-class decoders | `qwen3` 0.64 / 2.50 / 1.36 GB | 28 blocks / 32k; 36 blocks / 262k; 28 blocks / 40k |
| Granite decoder | `granite` 2.24 GB | 40 blocks, ctx 131,072, vocab 100,352 |
| Gemma3 4B (QAT) | 3.34 GB (declared file_type 15; header tensor types are mixed Q4_K/Q6_K/F16 — filename's Q8 label not corroborated) | 34 blocks, ctx 131,072, 27 vision blocks |
| Gemma4 E2B (QAT) | 2.62 GB (header file_type 2; tensor types Q4_0/F32 — filename's Q4_K_XL label not corroborated) | 35 blocks, ctx 131,072, window 512 |
| BERT encoder | `bert` 1.16 GB | 24 blocks, ctx 8,192, 250k tokens |
| Embedding | embeddinggemma-300M Q8 ×3 inodes + 2 backups (~0.33 GB each); nomic-bert 0.27 GB | 24 blocks / 314 tensors; 12 blocks / 2048 |
| ASR / TTS / face | faster-whisper base/small/medium.en; Kokoro; Chatterbox; LivePortrait + OpenFace | size-counted, not opened |

These are candidates, not assignments. Pairing a small decoder to a family by name or directory is
not evidence; only shared header facts couple an asset.

---

## 4. Header-coverage and identity

Every set is a **header-coverage candidate**: the shard count and tensor count are consistent in
the headers, but no shard was read whole and no model was run. "Header coverage" is not "runnable."

| State | Members | Consequence |
| --- | --- | --- |
| Header-coverage candidate | Qwen4-35B-A3B base; Flash-Next 3-shard sets; Muse quants; Inkling GGUF + native pack; DeepSeek full 3-shard set (`engram_embd` tables absent); Qwen3.6 27B; Ling-tiny; the small decoders and listed drafters/projectors | May be cited as owned workloads or sidecars |
| Partial | DeepSeek 5-shard set (2 of 5, shards 1–3 absent; the two present shards are `blk.1`/`blk.14` `engram_embd` tables that may be an external companion — pairing unproven, manifest required); DeepSeek vision (1 of 48); aborted 27B `.incomplete` fragments; conversion carriers | Not runnable as-is; oracle or research only |
| Absent | Qwen3.6-35B prototype object; a weightless family directory; `qwen35moe` and GLM bases; SmolLM2 weights | Cannot anchor a gate; no acquisition assumed |
| Duplicate / alias | Muse IQ4_XS twice (distinct inodes, ~15.2 GB); a projector `.bak` copy; three EmbeddingGemma inodes plus backups; Qwen4 base and DeepSeek engram hardlinked | Deduplicate backing files by device/inode, not path; account for every separate runtime allocation and replica |

**Identity rule:** an owned asset is `(dev, ino, len, mtime/ctime, whole-file SHA-256,
header-coverage state)`. Duplicates and aliases are normal here, so a same-size different-inode
asset must never pass as verified. This is the exact gap called out in `gaps.md`.

Sizes above are apparent (`st_size`); quant labels are header scalars plus filename, with no
tensor-level verification.

---

## 5. Design crosswalk

Selection is by architectural coverage and the user's daily workload, not by prototype status. Each
row is a design intent, not a measured capability, and cites only header-coverage candidates.

| Role | Candidate | Graph work it earns | Observable (see Sec.6) |
| --- | --- | --- | --- |
| Calibration, not end goal | Compact `qwen3` / Qwen3.8 2B / `qwen2` | Small dense/hybrid decoders for early token/logit/EOS feedback before any tiering | Quality, tool |
| Daily workload | Qwen4-35B-A3B (`qwen4exp`, 41 blocks, 256 / 8, embedded nextn) | The resident real target: hybrid recurrent + attention + sparse FFN | Context, quality, tool |
| Second distinct graph, proving reuse | Inkling-2-Mini (loop + SWA, native container) or Qwen3.6 27B (hybrid SSM) | Same operator and state contract over a different graph and container | Context, vision (Inkling native pack) |
| Constrained placement | Flash-Next (512 / 10, mixed-type shards) and DeepSeek (384 / 6, 1M ctx, engram gate/kv) | Multi-tier residency, mixed-type and sub-2-bit layouts, expert/block locality | Context |
| Muse test | Muse 1.5 30B (52 blocks, windowed attention, 1M ctx) | Long-context dense block; projector co-residency only where a manifest ties it | Context, vision, quality |
| Ling test | Ling-3.0-tiny (small hybrid MoE) | Routing and expert placement at one-tier footprint, separating MoE defects from capacity defects | Quality, tool |

No row depends on a loader accepting an asset today, and no row is ordered by prototype convenience.

---

## 6. Actionable observables

Record these per candidate; a family is claimed capable of a behaviour only after the observable is
seen. Report measurements, never extrapolations from a sparse carrier.

**Context.** Walk a **bounded ladder** (e.g. 4k → 16k → 64k → a fraction of declared context), never
straight to the declared maximum, which can cause an out-of-memory stop before any signal. Record first
divergence, whether EOS was reached or a cap forced the stop, the per-session KV and recurrent/
repeat-state bytes actually observed, and whether the native-container index matched its shards.
Declared context is not usable context.

**Quality.** Two separate checks. *Parity* compares the **same exact quant and settings** against an
independent oracle at a fixed prompt/seed and requires exact tokens (or logits within a stated
tolerance) — a dequant, offload or placement change must not move them. *Quality across quants*
(k-quant vs i-quant vs sub-2-bit of one family) is a quality measure (perplexity or task scores),
**not** exact-token equality: different quants legitimately differ, so a token mismatch is not a
defect by itself.

**Tool.** Emit a structured tool call and record parse success, argument fidelity, and the stop token
after the tool block. The adapter owns the family's template/dialect sidecar; no family is
tool-capable until a call is observed, and presence of a template is not compliance.

**Vision.** Only for projector-bearing families. Check image→token count and projector embeddings
against a reference and confirm the projector is placed in its own budget. A partial tower
(DeepSeek, 1 of 48) must refuse vision, not silently run text-only. Target output must not change
when a drafter is added or removed; acceptance is measured, quality is never inferred from it.

---

## 7. Limitations

- All sizes are apparent metadata; no weight body was read, hashed or decoded, and no model ran.
- Packed spans run from a tensor offset to the next offset or EOF and include alignment padding; they
  are not resident bytes, not bandwidth, and not proof that shards or sidecars pair correctly.
- Quantisation is header scalar plus filename; i-quant, native and SQv2 layouts are not
  tensor-verified.
- Declared context is not usable context; KV, recurrent state and active-set bytes are estimates
  until measured per family.
- The inventory read one host's mounted stores only; reflink copies with distinct inodes are caught
  only where named identically. No store total is reported.
- A partial shard set may exist on unmounted media; that is unverified and not assumed.
- Sidecar presence is not dialect correctness; tool and vision behaviour remain unobserved.
- Private variant names, host identifiers and paths are withheld; this is not a redistribution or
  support statement.

---

## 8. References

- Product charter: `docs/review-2026/platform-charter.md` (platform identity, prototype rule,
  workload classes, release gates).
- Gap register: `docs/review-2026/gaps.md` (asset manifest, identity, gate integrity).
- Prototype oracle facts: `docs/qwen36-gguf.md`, `docs/qwen36-operators.md`, `docs/qwen36-memory.md`;
  bounded CPU oracle, not owned-workload support.
- Architecture boundary: `docs/architecture.md`.
