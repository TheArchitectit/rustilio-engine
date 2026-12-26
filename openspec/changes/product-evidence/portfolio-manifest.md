# Portfolio manifest — product evidence (P0.1b)

**Authored:** 2026-12-26, inside `product-evidence` (task 1.3). This is a
candidate record for independent review, not an execution admission or support
matrix. No task box is ticked by this artifact.

**Safety and admissibility:** P0 is documentation-only. No model file, weight
body, device or live service was read for this manifest, and nothing was
downloaded or run. All rows are closed to execution until the full identity,
required whole-file verification and an independently reviewed workload
contract exist. Header coverage does not establish a runnable asset.

## 1. Provenance and identity contract

- **Tracked inventory source, class `inspected`:** `docs/review-2026/local-models.md`
  at source revision `36ebf8bc7cf4b7b66dea07dd5737239dea830369`, tracked blob
  `9af7285f07c47c76d19f56409bd15683e6c9ef7b`; section 2 (families), section
  2.1 (exact spans), section 3 (compact decoders), section 4 (coverage) and
  section 7 (limitations). These are inspected statements about an earlier
  private bounded-header inventory, **not** new measurements by this writer.
  The original artifact commit is
  `05d65a823657a2f5e314e3dcc59076979c3b013a`; its corrected local-model blob
  is `3b21dc19b76c7bd13f3561437ddfa68aedc03f0a`. The source-revision/blob
  citation above is a post-audit working-tree correction, not content already
  present in that artifact commit. Neither revision is the baseline.
- **Private underlying source, class `unverified`:** the uncommitted local
  inventory and independent private header check described in section 1's
  Source note of that file. The tracked source does not expose its path or
  values by design (D-REV-1). This manifest does not claim access to them.
- **Measured source correction (2026-12-26):** `git cat-file -e
  188dfde:docs/review-2026/local-models.md` fails because the path does not
  exist in the pinned tree. The file's former "read at baseline `188dfde`"
  header was wrong. The existing-source addendum in `design.md` records this
  distinction and the corrected source citation at `188dfde`; the baseline pin
  is unchanged. No inventory fact is retroactively labelled baseline evidence.
- **Portfolio selection input, class `inspected`:**
  `docs/review-2026/platform-charter.md` at source revision
  `36ebf8bc7cf4b7b66dea07dd5737239dea830369`, tracked blob
  `d294ebbc8d5e252b604a51d05d60132492d8176d`, sections 6–7. Measured
  2026-12-26: this path is also absent at `188dfde`; the charter is a post-pin
  planning lens, never a baseline input. Pinned architectural context comes
  from `docs/architecture.md` at `188dfde`, rather than relabelling a
  post-pin review.

Every row carries one tuple with the fields `(dev, ino, len, mtime/ctime,
whole-file SHA-256 where available, header-coverage state)`. The tracked
source deliberately withholds `dev`, `ino`, `mtime` and `ctime`; they are
recorded below as **unavailable-in-tracked-source**, not invented. Length is
apparent `st_size`, not allocated bytes. No whole-file digest is available, so
`whole-file SHA-256 = unverified` throughout. A private identity value cannot
be supplied merely because a row names a family.

Evidence class is `inspected` for every inventory-derived row. Coverage is a
separate state from the design vocabulary: **header-coverage candidate**,
**partial**, **absent** or **rejected**. "Header coverage" means only bounded
header/tensor-index counts consistent with the documented format; it never
means a complete verified model, device fit, sidecar pairing or usable context.

## 2. Candidate rows

Rows are candidates only. All exact byte lengths below are decimal bytes;
`GB` values are the source document's approximate decimal apparent sizes.
Private variant labels remain withheld.

### Qwen4 35B-A3B — primary daily candidate

| Field | Record |
| --- | --- |
| Identity | `dev`: unavailable-in-tracked-source; `ino`: unavailable-in-tracked-source (documented as one backing inode); `len`: **38,576,714,016 B**; `mtime/ctime`: unavailable-in-tracked-source; `whole-file SHA-256`: unverified; `header-coverage state`: **header-coverage candidate** |
| Source and evidence class | `local-models.md:55,98-114` at blob `9af7285f07c47c76d19f56409bd15683e6c9ef7b`; **inspected** |
| Declared geometry | `qwen4exp`; 41 blocks; declared context 1,048,576; 256 experts / 8 active; embedding 2048; SSM inner 4096; 30 distinct SSM blocks; embedded nextn layer 1; 912 documented tensors |
| Aliases / budget | Three hardlink aliases resolve to one backing file. Paths are not three assets or three independent model budgets. Each actual runtime allocation must still be accounted separately; a hardlink is not a free copy on a device. |
| Derived and sidecar records | Dense-trunk pack, approximately 23.58 GB, is a derived carrier, not another base. Two shared-MTP files (~2.79 GB each) have no `token_embd`; two standalone Q8_0 files (~4.14 GB each) declare a different 49-block, 512/10 geometry; a ~0.89 GB `qwen4exp-mtp` head also exists. BF16/F16 ~0.90 GB `clip` files have no documented family tie. No sidecar pairing or allocation is admitted from proximity. |
| Unknowns / admissibility | Exact private tuple values, whole-file digest, weight/tensor integrity, actual sidecar pairing, fit, usable context and behavior are unknown. **Not admitted to execution.** |

### Muse Glimmer 30B — dense second-graph/long-context candidate

| Field | Record |
| --- | --- |
| Identity | `dev`: unavailable-in-tracked-source; `ino`: unavailable-in-tracked-source for each variant; `len`: four separate single-file variants, approximately **16.94 / 15.22 / 11.51 / 8.71 GB**, corresponding by source order to declared file types **15 / 30 / 20 / 20**; `mtime/ctime`: unavailable-in-tracked-source; `whole-file SHA-256`: unverified; `header-coverage state`: **header-coverage candidate** for each variant |
| Source and evidence class | `local-models.md:57,74-76,187` at the section-1 blob; **inspected** |
| Declared geometry | `muse-glimmer`, 52 blocks, declared context 1,048,576, embedding 6656, FFN 19968, 32 Q / 2 KV, sliding-window attention window 2048. No full-attention assumption and no tensor-level quant verification. |
| Duplicates / aliases | Muse IQ4_XS occurs twice with **distinct inodes** (~15.2 GB each). Equal size and filename labels do not establish duplicate byte identity or license aliasing; each inode needs its own verification and allocation accounting. |
| Sidecars / pairing | Eight `dflash` drafters, ~1.01–5.56 GB each, shared declared vocabulary 202048; BF16 ~3.85 GB and Q8_0 ~2.06 GB `clip` projector candidates; tokenizer sidecars. Projector family ties are **name-only**, so no projector-drafter-base pair is admitted. |
| Unknowns / admissibility | Exact per-file identities and byte lengths, digest, tensor layout, sidecar ties and usable context are unknown. **Not admitted to execution.** |

### Inkling-2-Mini — native-container second-graph candidate

| Field | Record |
| --- | --- |
| Identity | `dev`: unavailable-in-tracked-source; `ino`: unavailable-in-tracked-source for each file; `len`: GGUF approximately **16.53 GB**, native indexed container approximately **19.37 GB**, separate files rather than interchangeable identities; `mtime/ctime`: unavailable-in-tracked-source; `whole-file SHA-256`: unverified for both; `header-coverage state`: **header-coverage candidate** for both containers |
| Source and evidence class | `local-models.md:59,77-78,207` at the section-1 blob; **inspected** |
| Declared geometry | `inkling2_loop`, 24 blocks, declared context 1,048,576, 128 experts / 8 active, sliding-window attention window 1024 plus loop/repeat entries. Stored vocabulary has 201024 rows; text token IDs are 0–200057, head emits 200058 scores, and IDs 200058–201023 are 966 named **reserved padding rows**, not ordinary tokens. Output-token equality must not assume a vocabulary with no reserved rows. |
| Sidecars / pairing | ~0.55 GB `dflash2`, ~0.50 GB DSpark and ~26 MB tokenizer sidecars; ~0.64 GB, 23-block `clip` projector with a name-only family tie. Native and GGUF artifacts are not a verified exact-artifact pair, and vision is not admitted. |
| Unknowns / admissibility | Native/index integrity, shard/index agreement, exact identity, reserved-row handling, projector tie, fit and usable context are unverified. **Not admitted to execution.** |

### Ling 3.0 — compact hybrid-MoE candidate

| Field | Record |
| --- | --- |
| Identity | `dev`: unavailable-in-tracked-source; `ino`: unavailable-in-tracked-source; `len`: approximately **8.41 GB**; `mtime/ctime`: unavailable-in-tracked-source; `whole-file SHA-256`: unverified; `header-coverage state`: **header-coverage candidate** |
| Source and evidence class | `local-models.md:62,80` at the section-1 blob; **inspected** |
| Declared geometry | `bailingmoe3` Ling-3.0-tiny; 24 blocks; declared context 131072; 128 experts / 8 active; vocabulary 157184; 24 KV heads; SSM roles present, hence hybrid rather than dense-only. Q8_0 is the source's declared label, not independent tensor-level verification. |
| Sidecars / pairing | ~0.60 GB DSpark declares `dflash`, 32 KV heads and vocabulary 157184. Vocabulary agreement alone does not verify a complete base/drafter pair. The unrelated EAGLE3 draft has vocabulary 248320 and **must not pair** with Ling. |
| Unknowns / admissibility | Exact tuple, whole-file digest, graph behavior and drafter pairing remain unverified. **Not admitted to execution.** |

### Compact Qwen3 and Qwen3.8 2B — calibration candidates

| Candidate | Identity and coverage | Declared geometry | Aliases / unknowns / admissibility | Source; class |
| --- | --- | --- | --- | --- |
| Compact Qwen3, candidate A | `dev`/`ino`: unavailable-in-tracked-source; `len`: approximately **0.64 GB**; `mtime/ctime`: unavailable; whole-file SHA-256: unverified; header-coverage candidate | `qwen3`, 28 blocks, declared context 32768 | Separate candidate; no aliases asserted. Exact identity, tensor integrity and behavior unknown; not admitted | `local-models.md:164`; inspected |
| Compact Qwen3, candidate B | Same unavailable private fields; `len`: approximately **2.50 GB**; SHA-256 unverified; header-coverage candidate | `qwen3`, 36 blocks, declared context 262144 | Independent inode/asset, not an alias or quant substitute for A/C; not admitted | `local-models.md:164`; inspected |
| Compact Qwen3, candidate C | Same unavailable private fields; `len`: approximately **1.36 GB**; SHA-256 unverified; header-coverage candidate | `qwen3`, 28 blocks, declared context 40960 | Independent candidate with a distinct geometry from A; not admitted | `local-models.md:164`; inspected |
| **Qwen3.8 2B Q6_K — first calibration artifact** | `dev`/`ino`: unavailable-in-tracked-source; `len`: approximately **1.61 GB**; `mtime/ctime`: unavailable; SHA-256 unverified; header-coverage candidate | `qwen35`, 25 blocks, declared context 262144, SSM inner 2048, 8 Q / 2 KV, embedded nextn 1; Q6_K is the declared label | Distinct from every compact Qwen3 row and from Qwen3.6 27B. Nextn presence is not proof of speculative output equivalence. Not admitted | `local-models.md:61`; inspected |

The README milestone order is explicit: the Qwen3.8 2B Q6_K calibration
artifact comes before the large daily-driver claim. Compact Qwen3 is a separate
calibration ladder, never a substitute identity.

### Flash-Next — beyond-memory candidate

| Field | Record |
| --- | --- |
| Identity | `dev`/`ino`: unavailable-in-tracked-source for every shard of two distinct three-shard sets. Set A: `len` **94,525,391,424 B total = 44,866,868,384 + 11,258,338,528 + 38,400,184,512 B**. Set B: `len` **93,944,958,144 B total = 44,896,015,360 + 17,048,788,992 + 32,000,153,792 B**. `mtime/ctime` and per-shard private tuple values: unavailable-in-tracked-source. Whole-file SHA-256: unverified for all six files. State: **header-coverage candidate, beyond memory** for each set. |
| Source and evidence class | `local-models.md:56,116-124` at the section-1 blob; **inspected** |
| Declared geometry | `qwen4exp`; 48 blocks; context 262144; 512 experts / 10 active; embedding 2560; SSM inner 6144; 1224 tensors per set by header indices. Declared file types are 28 and 23 (mixed), so neither set has a single verified quant label. |
| shards / variants | Both header sets declare three shards with consistent documented counts, but whole-file digest and complete tensor verification are absent. Set B is not a quantized substitute for Set A without an independent quality protocol. Dense/expert split packs are conversion carriers, not additional bases. |
| Unknowns / admissibility | No fit, usable context, read-ahead, complete artifact integrity or quality is claimed. **Not admitted to execution.** |

### DeepSeek V4.1 — beyond-memory candidate

| Field | Record |
| --- | --- |
| Identity | `dev`/`ino`: unavailable-in-tracked-source for each full-set shard; `len`: **116,838,698,912 B total across three shards**; `mtime/ctime`: unavailable-in-tracked-source; whole-file SHA-256: unverified for all shards; state: **header-coverage candidate, beyond memory** |
| Source and evidence class | `local-models.md:58,79,126-133` at the section-1 blob; **inspected** |
| Declared geometry | `deepseek41`; 40 blocks; context 1,048,576; YaRN ×16 declared; 384 experts / 6 active; indexer head 32; dspark 128 / 3; 1042 tensors across three shards. Engram vocabulary 16000000 is a model component, not tokenizer size. |
| Component boundary | The three-shard header set has **no `engram_embd` tables**; its documented ~334,397,440 B engram span is gate + kv only. Do not silently substitute engram tables from another shard set. A component manifest is required. |
| Sidecars / pairing | A separate ~4.25 GB DSpark sidecar and a ~0.97 GB vision tower fragment exist, unpaired. The vision tower is **1 of 48 shards**, rejected for vision; text-only fallback must not masquerade as vision. |
| Unknowns / admissibility | Whole-set integrity, required engram topology, fit, context, pairing and graph behavior are unverified. **Not admitted to execution; not rejected as a design candidate.** |

### Distinct Qwen3.6 27B record — not the absent historical 35B

| Field | Record |
| --- | --- |
| Identity | `dev`/`ino`: unavailable-in-tracked-source; `len`: approximately **18.50 GB**; `mtime/ctime`: unavailable-in-tracked-source; whole-file SHA-256: unverified; header-coverage candidate |
| Declared geometry | `qwen35`; 65 blocks; context 262144; SSM inner 6144; dense FFN and hybrid-mixer tensors documented as BF16; 24 Q / 4 KV; nextn 1; 248320 tokens. Declared file type 15, mixed Q4_K/Q6_K header types. |
| Distinction | The owned 27B candidate does **not** satisfy an absent Qwen3.6-35B identity. Its ~1.37 GB single-block nextn materialization is a head, not a base; aborted `.incomplete` fragments are partial, not this complete header candidate. |
| Source; class; admissibility | `local-models.md:60,82-83,185-186`; inspected. No baseline substitution, exact identity, fit or behavior claim; not admitted to execution. |

## 3. Rejection, partial-set and duplicate controls

| Asset offered | State | Required disposition | Source; class |
| --- | --- | --- | --- |
| DeepSeek five-shard set with only shards 4+5 present | **Partial; rejected as a base** | Only two `engram_embd.weight` tables (`blk.1` and `blk.14`), 80,641,295,280 B and 80,643,503,220 B, on distinct inodes. Shards 1–3 are absent. Possible external companion to the full three-shard set only after a manifest proves it; no base, optional-feature eligibility or fitting claim. | `local-models.md:58,130-133,185`; inspected |
| Historical Qwen3.6-35B prototype object | **Absent** | Not owned, not required for the open-model portfolio, no acquisition assumed; cannot anchor any gate. The owned 27B object is a different identity. | `local-models.md:37-38,186`; inspected |
| DeepSeek vision tower | **Partial; rejected for vision** | 1 of 48 shards; must refuse vision rather than silently reclassify a text run as vision. | `local-models.md:79,241`; inspected |
| `qwen35moe` / GLM drafter-only material | **Base absent** | ~1.48 GB MTP / ~0.70 GB DFlash2 are standalone drafts, never target bases. | `local-models.md:63-64,86-87`; inspected |
| Conversion carriers / dense-trunk or expert-split packs | **Derived or partial as named by the source** | Never promote to a base through filename, tensor count or directory proximity. | `local-models.md:55-56,185`; inspected |
| Aborted 27B `.incomplete` fragments | **Partial; rejected** | No runnable-base claim; separate from the ~18.50 GB header candidate. | `local-models.md:185`; inspected |
| Two same-label ~15.2 GB Muse files on distinct inodes | **Potential duplicate, not established alias** | Verify each inode and digest separately. Never accept equal size as identity, or charge only one runtime replica without measured allocation evidence. | `local-models.md:187,189-194`; inspected |
| Hardlinked Qwen4 aliases; DeepSeek engram hardlink(s); projector `.bak` | **Aliases / possible copy as documented** | Deduplicate underlying files by `(dev, ino)` for storage accounting, but record each actual runtime allocation. Keep the partial DeepSeek engram set rejected as a base despite aliases. | `local-models.md:187-191`; inspected |
| EmbeddingGemma inodes/backups | **Distinct inodes plus backups, not decoder candidates** | Approximately 0.33 GB each; never use to satisfy a decoder workload or merge distinct inodes based on equal size. | `local-models.md:169`; inspected |

## 4. Manifest check (binding on subsequent work)

Before calling an asset **complete**, **fit**, **paired** or **usable**, a
reviewer must find the corresponding positive evidence and an admissible
identity:

1. `complete` requires whole-file verification and the component/shard
   manifest; bounded header coverage alone never suffices.
2. `fit` requires measured resident/active/KV/repeat/IO state inside a declared
   envelope, not base-file length, packed spans or header arithmetic.
3. `paired` requires an explicit manifest tying exact base and sidecar
   identities; filenames, directory proximity, vocabulary alone or hardlinks
   never suffice.
4. `usable context` requires a bounded ladder run reaching a real stop/EOS or
   reporting first divergence and cap-only stops; a declared header context is
   never usable-context evidence.

Any such label applied to a header-only, partial, alias-only or absent row
fails this manifest check; the affected gate remains `NOT_RUN`. This file
claims none of those labels.
