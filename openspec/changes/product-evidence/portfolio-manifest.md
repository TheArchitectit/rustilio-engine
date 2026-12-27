# Portfolio manifest - product evidence (P0.1b)

**Status:** P0.1b working record; documentation only. No row is admitted to
execution or to a workload claim. Independent audit not yet performed. No task
box is ticked by this file.
**Package:** `product-evidence` under `local-inference-2026`.
**Entry dependency:** P0.1a pin and provenance, accepted as SL-0001 at
integration `1c138bc84bfbcafa3a6ccc56f1bfb440c55cd2ee`. This manifest restates
no pin of its own; the dated P0.1b ledger entry is
[ledger-p01b.md](ledger-p01b.md).
**Safety:** P0 is documentation only. The inventory facts remain `inspected`; a
document is not a measurement. Under the D-LI-03 amendment a separate pass
streamed whole-file bytes of named, locally-owned objects solely to establish
their identity tuples and SHA-256 digests (rows M-01..M-09 and M-14..M-16;
M-13 was measured earlier; the owner record is decisions.md section 7); no weights were loaded or interpreted, nothing was
downloaded or run, and no device, driver or CI action was taken.

## 1. Provenance and the post-pin correction

- **Tracked inventory source, class `inspected`:** `docs/review-2026/local-models.md`
  at this branch's review tip `1820a6faa7e6a807beddfc1f2e8f2354fb57dbc2`, blob
  `9af7285f07c47c76d19f56409bd15683e6c9ef7b`. Sections 2, 2.1, 3, 4 and 7 are
  read. These are inspected statements about an earlier private bounded-header
  inventory, not new measurements by this writer.
- **Private underlying source, class `unverified`:** the uncommitted local
  inventory and independent private header check described in the source note
  of that file. The tracked source does not expose its path or values by design.
  This manifest does not claim access to them.
- **Measured correction (2026-12-27):** `git cat-file -e
  1ad0c7c40a7f8a2cb85ca0fe89291f098b9da4d5:docs/review-2026/local-models.md`
  exits 128. The path did **not** exist in the pinned tree, so the file's
  "read at baseline `188dfde`" header is wrong about its own provenance. The
  review document was added at `4402c5433cb73d35ea24bac423b7fd91a114c02b`
  (2026-12-25 03:32:57Z) and last touched at
  `9695fbbb145421e19e387b7c301afd9e16eaf416` (2026-12-25 07:44:55Z); it is
  post-pin review evidence and never moves the pin. The same `git cat-file -e`
  check exits 128 for `docs/review-2026/platform-charter.md`,
  `docs/review-2026/gaps.md` and
  `openspec/changes/local-inference-2026/design.md`; all are post-pin planning
  or review material.
- **Portfolio selection input, class `inspected`:** the owned-portfolio table in
  `openspec/changes/local-inference-2026/design.md` (blob
  `3ae67e9a4f331576fbbf5fdec6e6428e5bb18381`, added at
  `0a71ba5bac476d79a6733d6819b5b47e3079bfba`, 2026-12-25 03:52:25Z) and
  `docs/review-2026/gaps.md` (blob
  `c60d54507345ee33f3cfeec5b720d2f775ec5632`). Neither is a baseline input.
- **Pinned architecture context:** `docs/architecture.md` exists at the pin and
  is the only architecture text treated as baseline; the review documents are
  later evidence about the owned store.

Consequence: the portfolio manifest is `inspected` review evidence at the
post-pin revisions above, not a set of baseline measurements. The baseline pin
is unchanged, and no review-document fact is relabelled as baseline.

## 2. Identity rule and the Stop

An owned asset is `(dev, ino, len, mtime/ctime, whole-file SHA-256 where
measured, header-coverage state)`.

- `len` and the header-coverage state are recorded from the tracked source.
  Rows upgraded by a measured ingest (first-measurement semantics, D-LI-03 as
  amended 2026-12-27) carry the measured `dev`/`ino`/`len`/`mtime`/`ctime` and
  the established whole-file SHA-256; M-13 is the first such row.
- `dev`, `ino`, `mtime` and `ctime` are **not present in the tracked source**
  for rows that were not digested. They are recorded as
  `unavailable-in-tracked-source`, never inferred from a path, a filename, a
  size or an alias.
- The whole-file SHA-256 is measured only where a row was digested under D-LI-03
  as amended; rows that stayed unmatchable keep `not measured`. No digest is
  invented.
- A same-size different-inode asset is not a match. Hardlink aliases collapse to
  one backing-file identity for storage accounting, not to one runtime
  allocation.

**The brief's Stop applies:** rows without a measured tuple stop at their
header-coverage label; digested rows carry the full tuple and a digest but are
still not complete, fit, paired or usable. No row is promoted to a daily target
by this manifest, and digesting a file is not a completeness, fit or run claim.

## 3. Identity, size and coverage - one row per owned asset

Scope: the eight named families of the owned portfolio. A multi-shard set is one
asset; its member shards are named because each is a separate backing file. For
digested shard sets (M-14..M-16) each shard's identity and digest is recorded,
while the set remains one asset for accounting. Rows M-02..M-06 and M-14/M-15 are
distinct backing files, never one budget because their sizes agree.

| Row | Family | Asset (member) | Role | Backing files / aliases | `len` (apparent, as recorded) | `dev` | `ino` | `mtime`/`ctime` | Whole-file SHA-256 | Header-coverage state |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| M-01 | Qwen4 | Qwen4-35B-A3B base | Primary daily (D-LI-02) | 1 backing file (nlink 3): three names on one inode, collapsed | 38,576,714,016 B (measured) | 66305 | 18874418 | mtime 2026-12-05T05:51:32Z; ctime 2026-12-05T06:01:11Z | `06d5917479db26c1e49feb09d6b2ee3b2e4606f8018e3d6ea9492e273833b118` (whole-file, measured 2026-12-27) | digested |
| M-02 | Muse | Muse 1.5 30B, variant 1 (declared file_type 15) | Second graph (Muse preferred, D-LI-02) | 1 backing file | 16,935,316,416 B (measured) | 66305 | 18874467 | mtime 2026-12-21T06:47:10Z; ctime 2026-12-21T06:47:10Z | `431da1574d4da08d26fa3ea08a1203c77709da96a0f893559b9abd82f3e69c93` (whole-file, measured 2026-12-27) | digested |
| M-03 | Muse | Muse 1.5 30B, variant 2 (declared file_type 30) | Second graph | 1 backing file | 15,218,454,464 B (measured) | 66305 | 18874435 | mtime 2026-12-19T21:08:22Z; ctime 2026-12-19T21:08:22Z | `be1dfc821e7e89b16e372dff19dd22302385d3dde77ecf9c0e4290695734f9c7` (whole-file, measured 2026-12-27) | digested |
| M-04 | Muse | Muse duplicate replica (~same size as M-03; variant assignment unrecorded) | None; distinct replica | 1 backing file, distinct inode from M-03 | 15,218,454,464 B (measured) | 66305 | 26351032 | mtime 2026-12-21T22:40:02Z; ctime 2026-12-21T22:40:02Z | `be1dfc821e7e89b16e372dff19dd22302385d3dde77ecf9c0e4290695734f9c7` (whole-file, measured 2026-12-27) | digested |
| M-05 | Muse | Muse 1.5 30B, variant 3 (declared file_type 20) | Second graph | 1 backing file | 11,508,309,792 B (measured) | 66305 | 18874493 | mtime 2026-12-21T06:58:15Z; ctime 2026-12-21T06:58:15Z | `156983ef904295d7f4d729ea319eb59c305b182d9c58dd7659a256675c2b8909` (whole-file, measured 2026-12-27) | digested |
| M-06 | Muse | Muse 1.5 30B, variant 4 (declared file_type 20) | Second graph | 1 backing file | 8,713,868,480 B (measured) | 66305 | 18874500 | mtime 2026-12-21T06:56:20Z; ctime 2026-12-21T06:56:20Z | `205230d283b27562125ea803718f3a6ecc609b5d12573546ca17a1153f750717` (whole-file, measured 2026-12-27) | digested |
| M-07 | Inkling | Inkling-2-Mini GGUF | Second graph (alternative) | 1 backing file | 16,525,559,776 B (measured) | 66305 | 19931378 | mtime 2026-11-28T03:26:21Z; ctime 2026-11-28T03:26:21Z | `36e99f1f56ca33cb356f19d7e3822938f65af1cde978ad13170238928d4c955f` (whole-file, measured 2026-12-27) | digested |
| M-08 | Inkling | Inkling-2-Mini native STRATA pack | Second graph (alternative container) | 1 backing file | 19,374,768,128 B (measured) | 66305 | 18874409 | mtime 2026-11-28T06:42:26Z; ctime 2026-11-28T06:42:26Z | `429671f8eb5b50e593856e6eb82ebb7da9d1f07e99b553438b196f72cc86a6d6` (whole-file, measured 2026-12-27) | digested |
| M-09 | Ling | Ling-3.0-tiny | Small hybrid MoE isolator | 1 backing file | 8,408,187,744 B (measured) | 66305 | 18874381 | mtime 2026-08-18T04:34:31Z; ctime 2026-09-11T04:51:33Z | `326221bdef72525bd6178b072d3827cd5fb5248a55e8c44eb400417f401733bc` (whole-file, measured 2026-12-27) | digested |
| M-10 | compact Qwen3 | Qwen3-class decoder, 28 blocks / 32k | Dense calibration | 1 backing file | 0.64 GB apparent | unavailable-in-tracked-source | unavailable-in-tracked-source | unavailable-in-tracked-source | not measured | header-coverage candidate |
| M-11 | compact Qwen3 | Qwen3-class decoder, 36 blocks / 262k | Dense calibration | 1 backing file | 2.50 GB apparent | unavailable-in-tracked-source | unavailable-in-tracked-source | unavailable-in-tracked-source | not measured | header-coverage candidate |
| M-12 | compact Qwen3 | Qwen3-class decoder, 28 blocks / 40k | Dense calibration | 1 backing file | 1.36 GB apparent | unavailable-in-tracked-source | unavailable-in-tracked-source | unavailable-in-tracked-source | not measured | header-coverage candidate |
| M-13 | Qwen3.8 2B | Qwen3.8 2B Q6_K | Hybrid calibration isolator | 1 backing file | 1,606,323,584 B (measured) | 66305 | 18874384 | mtime 2026-09-04T22:06:59Z; ctime 2026-09-11T04:54:06Z | `0c9fc69b74d8be52ee28c388518f31787b65be35d3db882a66a0d548eba8d4df` (whole-file, measured 2026-12-27) | digested |
| M-14 | Flash-Next | Flash-Next 3-shard set A | Beyond memory | 3 shards (one 3-file set) | 94,525,391,424 B (measured; sum of 3 shards) | 66305 | s1 18874405; s2 18874407; s3 18874408 | s1 mtime 2026-11-19T02:44:47Z ctime 2026-11-19T02:44:47Z; s2 mtime 2026-11-19T02:51:06Z ctime 2026-11-19T02:51:06Z; s3 mtime 2026-11-19T03:19:22Z ctime 2026-11-19T03:19:22Z | s1 `11f1dcede7c9cd2a431b7b45b52dc7a72c24a38ae36d39cd3ba6242b364fef39`; s2 `1facceac7841b180b2f18b0be49af7321114084312289e44edd2164cf291b966`; s3 `7e3e597431774c0d1aef6cd6f72f6a55afa179e86538745087dc7fff6eb647e8` (per-shard, measured 2026-12-27) | digested |
| M-15 | Flash-Next | Flash-Next 3-shard set B | Beyond memory | 3 shards (one 3-file set) | 93,944,958,144 B (measured; sum of 3 shards) | 66305 | s1 19931364; s2 19931366; s3 19931369 | s1 mtime 2026-11-21T01:53:56Z ctime 2026-11-21T01:53:56Z; s2 mtime 2026-11-21T02:09:41Z ctime 2026-11-21T02:09:41Z; s3 mtime 2026-11-21T02:32:28Z ctime 2026-11-21T02:32:28Z | s1 `280910995a81940d994b8fd137f73a9b17fcca91cfd7e4993483ae5b92a324f9`; s2 `7c4e9723b934e758b7ac3eddd547d84164fb37fc3781caced67d8de203876b19`; s3 `9e54ff562ca5165fe202a07d4350579b027fbecec492f2094d4db1bc1fe0f718` (per-shard, measured 2026-12-27) | digested |
| M-16 | DeepSeek | DeepSeek-V4.1-Flash full 3-shard set | Beyond memory | 3 shards (one 3-file set) | 116,838,698,912 B (measured; sum of 3 shards) | 66305 | s1 18630849; s2 18630850; s3 18630851 | s1 mtime 2026-11-07T21:40:59Z ctime 2026-11-07T21:40:59Z; s2 mtime 2026-11-07T21:45:12Z ctime 2026-11-07T21:45:13Z; s3 mtime 2026-11-07T21:49:03Z ctime 2026-11-07T21:49:04Z | s1 `9d92dd13d4603dbf07720845419963693f4c07ae098e55a5aae2f207dd44d04d`; s2 `b7f26bae6d6fccfb256c911f645289c0aec8459766ef83f6a04d7ed47c7e06c8`; s3 `62b98172562543126204fa2ff18f7d72d75353445ff93f4135d037355b409f35` (per-shard, measured 2026-12-27) | digested; `engram_embd` component absent |

Rows: **16** asset rows covering the eight named families. **13** are digested
(M-01..M-09, M-13, M-14..M-16); **3** remain header-coverage candidates because
their objects were not located in the owned stores on 2026-12-27 (M-10..M-12).
None is complete, fit, paired or usable.

`len` is apparent size. For digested rows it is the measured `st_size` in exact
bytes. For the unmatchable rows (M-10..M-12) the decimal GB value keeps the
source's precision and is not converted to exact bytes. The exact byte lengths
for M-01, M-14, M-15 and M-16 originally came from the packed-span arithmetic in
`local-models.md` Sec. 2.1 and now match the measured file sizes; each shard
set's byte total equals the sum of its measured shards. M-04 was recorded as an
approximate size and is now measured; it is a byte-identical replica of M-03 on a
distinct inode. The Muse file-type-to-size
mapping is the source order, not a tensor-level verification. The three hardlink
aliases of M-01 are one backing file, but each runtime allocation still counts
separately; a hardlink is not a free copy on a device.

## 4. Declared geometry and admissibility

Geometry is header-declared, not tensor-level verified. It records the graph
work, not completeness, fit or usable context.

| Row | Declared geometry (inspected) | Admissibility at this revision |
| --- | --- | --- |
| M-01 | `qwen4exp`; 41 blocks; ctx 1,048,576; 256 experts / 8 active; emb 2,048; SSM inner 4,096; 30 SSM blocks; embedded nextn layer 1; 912 tensors; per-layer token lookup 14,080,315,392 B; expert span 21,344,813,056 B | Not admitted. Named primary by D-LI-02; whole-file digest and identity tuple established 2026-12-27, but no completeness, fit or run evidence exists; the row is `digested`, not admitted. |
| M-02 | `muse-glimmer`; 52 blocks; ctx 1,048,576; 32 Q / 2 KV; sliding window 2,048; emb 6,656; ffn 19,968 | Not admitted; whole-file digest established 2026-12-27, but the quant label is a declared-file-type/filename label and no completeness, fit or run evidence exists. |
| M-03 | Same declared family geometry as M-02 | Not admitted; distinct backing file, digested 2026-12-27; no completeness, fit or run evidence. |
| M-04 | Same declared family geometry as M-02 (variant unrecorded) | Not admitted; separate replica on a distinct inode (byte-identical digest to M-03); charge separately, never merge with M-03. |
| M-05 | Same declared family geometry as M-02 | Not admitted; digested 2026-12-27; no completeness, fit or run evidence. |
| M-06 | Same declared family geometry as M-02 | Not admitted; digested 2026-12-27. It is named in the second-graph contract because it has the largest apparent headroom for KV, state and scratch on a 16 GiB cell; apparent size is arithmetic, not a fit result, and allocation may fail. |
| M-07 | `inkling2_loop`; 24 blocks; ctx 1,048,576; 128 experts / 8 active; sliding window 1,024; stored vocab 201,024 rows vs 200,058 text token IDs; IDs 200,058-201,023 are 966 reserved padding rows; head emits 200,058 scores | Not admitted; digested 2026-12-27; loop/SWA graph, no SSM inference; no completeness, fit or run evidence. |
| M-08 | Native STRATA pack; same declared family as M-07; index is not verified against shards | Not admitted; digested 2026-12-27, but native-container install and index fidelity unproven. |
| M-09 | `bailingmoe3`; 24 blocks; ctx 131,072; 128 experts / 8 active; vocab 157,184; 24 KV heads; SSM roles present | Not admitted; digested 2026-12-27; hybrid roles unproven. |
| M-10 | `qwen3`; 28 blocks; ctx 32,768; kv 2 | Not admitted; object not located in the owned stores on 2026-12-27; identity incomplete. |
| M-11 | `qwen3`; 36 blocks; ctx 262,144 | Not admitted; a result on another compact Qwen3 does not transfer. |
| M-12 | `qwen3`; 28 blocks; ctx 40,960 | Not admitted; a result on another compact Qwen3 does not transfer. |
| M-13 | `qwen35`; 25 blocks; ctx 262,144; SSM inner 2,048; 8 Q / 2 KV; nextn 1; 335 tensors; vocab 248,320 (243 unused pad IDs); chat template SHA-256 `273d8e0e683b885071fb17e08d71e5f2a5ddfb5309756181681de4f5a1822d80`; model EOS 248046 `<|im_end|>` (also the template's end-of-turn); family tokenizer.json 12,809,320 B, `0997f410c57a1f4e53b09e4be8f4a172d90edd9564368fb0847030937229b9f3` (248,077 declared IDs) | Not admitted; not a compact Qwen3 and not the 27B hybrid. WC-03 (2026-12-27) froze `C-CAL-1` against this row and recorded FAIL: the runtime has no `qwen35` dense path (`serve-qwen36` is pinned to the 22.85 GB MoE artifact). The geometry, template and tokenizer facts are measured; they are not a completeness, fit or run claim. |
| M-14 | `qwen4exp`; 48 blocks; ctx 262,144; 512 experts / 10 active; emb 2,560; SSM inner 6,144; declared `general.file_type` 28 (mixed); 1,224 tensors; per-layer token lookup 38,400,184,320 B | Not admitted; digested 2026-12-27 (per-shard); header split metadata recorded, but shard-join completeness unproven; beyond a 16 GiB envelope by design. |
| M-15 | `qwen4exp`; 48 blocks; ctx 262,144; 512 experts / 10 active; emb 2,560; SSM inner 6,144; declared `general.file_type` 23 (mixed); 1,224 tensors; per-layer token lookup 32,000,153,600 B | Not admitted; digested 2026-12-27 (per-shard); header split metadata recorded, but shard-join completeness unproven; beyond a 16 GiB envelope by design. |
| M-16 | `deepseek41`; 40 blocks; ctx 1,048,576; YaRN x16; 384 experts / 6 active; indexer head 32; dspark 128 / 3; engram vocab 16,000,000; 1,042 tensors; engram gate/kv present (334,397,440 B), no `engram_embd` tables | Not admitted; digested 2026-12-27 (per-shard); engram semantics blocked while `engram_embd` is absent; beyond a 16 GiB envelope by design. |

## 5. Aliases, duplicates and unknown fields

| Item | Recorded fact | Disposition |
| --- | --- | --- |
| Qwen4 base aliases | One 38,576,714,016 B backing file with three names on one inode (nlink 3) (`local-models.md` Sec. 2.1) | Collapsed to one storage row (M-01). Deduplicate by device/inode, not by path. Record every actual runtime allocation. |
| Muse duplicate | Muse IQ4_XS appears twice on distinct inodes at ~15.2 GB (`local-models.md` Sec. 4) | M-03 and M-04 are separate backing files and separate allocations; equal size is not identity. Their measured digests agree (byte-identical replica), which does not merge the two allocations. |
| Muse ladder | Four declared-file-type variants 15 / 30 / 20 / 20 at 16.94 / 15.22 / 11.51 / 8.71 GB, in source order; the mapping is not a tensor-level check and quant scheme names are filename labels | Four variant rows plus one duplicate row. No tensor-level quant verification exists. |
| Inkling containers | GGUF 16.53 GB and native STRATA 19.37 GB are two files, not interchangeable identities | Both rows are owned; a run uses one container, so the two are not added to one resident budget. |
| Flash-Next sets | Two 3-shard sets with distinct sizes and tensor counts | Separate assets; header split metadata records a 3-file split for each set, but that is not a completeness proof. Dense/expert split packs are conversion carriers, not bases; Set B is not a quantized substitute for Set A. |
| DeepSeek sets | Full 3-shard set (M-16) is one base; the 2-of-5 fragment is a different identity | The 2-of-5 set is rejected as a base in [rejected-assets.md](rejected-assets.md). |
| Same-size different-inode | A same-size different-inode asset is not a match (`gaps.md` GAP-002) | No row is matched to another by size; continuity needs the identity tuple and a digest. |
| Unknown fields | tensor-level quant layout, full shard-join completeness, sidecar pairing, usable context | `dev`/`ino`/`mtime`/`ctime` and whole-file SHA-256 are recorded for digested rows (M-01..M-09, M-13..M-16), not for M-10..M-12; the remaining fields stay unavailable or unverified and are never inferred. |

## 6. Members not admitted (partial or absent)

These are named so no reader treats a family row as covering them. They are not
manifest budget rows and must not be cited as a base.

| Family | Member | State | Treatment |
| --- | --- | --- | --- |
| Qwen4 | Derived 23.58 GB dense-trunk pack | Derived carrier | Rejected as a base in [rejected-assets.md](rejected-assets.md); research only. |
| Qwen4 | MTP heads (2.79 GB shared, 4.14 GB standalone Q8_0, 0.89 GB head) | Sidecars, unpaired | No pairing claim; adding or removing a drafter must not change target output. |
| Muse | 8 dflash drafters (~1.01-5.56 GB each), clip projectors (BF16 3.85 GB, Q8_0 2.06 GB), tokenizer sidecars | Sidecars, unpaired | Projector family ties are name-only; no projector-drafter-base pair is admitted. |
| Inkling | Vision pack 0.64 GB; DFlash2 0.55 GB; DSpark 0.50 GB; HF tokenizer 26 MB | Sidecars, unpaired | Vision is a separate graph; projector tie by name only. |
| Ling | DSpark 0.60 GB (vocab 157,184); EAGLE3 1.47 GB (vocab 248,320) | Sidecars, unpaired | DSpark vocab matches Ling but no pairing is claimed; EAGLE3 must not pair with Ling. |
| Qwen3.8 2B | No sidecar in the owned set | None recorded | No pairing claim. |
| Flash-Next | Conversion fragments (dense/expert split packs) | Carriers | Not bases; no completeness claim. |
| DeepSeek | Vision tower 1 of 48 shards; dspark 4.25 GB | Partial / sidecar | Vision must refuse, not silently run text-only; no pairing claim. |
| DeepSeek | 5-shard set, shards 4+5 only (2 of 5) | Partial, rejected as a base | See [rejected-assets.md](rejected-assets.md); may be an external table companion only after a proven manifest. |
| Drafter-only | `qwen35moe` MTP 1.48 GB; GLM DFlash2 0.70 GB | No base weights | Cannot anchor a gate. |
| Historical | Qwen3.6-35B prototype pin | Absent from the owned store | Historical oracle only; see [rejected-assets.md](rejected-assets.md). |
| Adjacent owned | Qwen3.6 27B hybrid set (18.50 GB) | Owned, outside the eight named families | Distinct from the prototype pin; not admitted here and not a substitute for it. |

## 7. Manifest check (binding on later work)

Before any asset is called **complete**, **fit**, **paired** or **usable**, a
reviewer must find the positive evidence and an admissible identity:

1. **Complete** requires whole-file verification and a component/shard manifest;
   bounded header coverage alone never suffices.
2. **Fit** requires measured resident, active, KV, repeat-state and IO bytes
   inside a declared envelope, not base-file length, packed spans or header
   arithmetic.
3. **Paired** requires an explicit manifest tying exact base and sidecar
   identities; filenames, directory proximity, vocabulary agreement or hardlinks
   never suffice.
4. **Usable context** requires a bounded ladder run reaching a real stop/EOS or
   reporting first divergence and cap-only stops; a declared header context is
   never usable-context evidence.

Any such label on a header-only, partial, alias-only or absent row fails this
check, and the affected gate stays `NOT_RUN`. This file claims none of them.

## 8. What this manifest does not establish

- No row is complete, fit, paired or usable; header presence, a filename, a
  quant label or an alias is not proof of any of those.
- No whole-file digest, `dev`, `ino`, `mtime` or `ctime` is recorded for a row
  that was not digested; digested rows record only the numeric tuple and digest,
  never a store path (D-REV-1).
- No shard set is proven complete; header split metadata (`split.count`,
  `split.no` and per-shard tensor counts) is recorded for M-14..M-16, but a
  header-level split is not a component manifest, and packed-span agreement is
  arithmetic over headers that includes alignment padding.
- No sidecar is paired; pairing needs a manifest that binds identities and an
  adapter that checks compatibility, never family name or directory proximity.
- The absence of a member is not evidence that it exists on unmounted media; no
  acquisition is assumed.
- No task box is ticked by this file; the independent audit owns that.
