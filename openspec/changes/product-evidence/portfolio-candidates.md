# Portfolio candidates (review 2026-12-27)

Companion to [portfolio-manifest.md](portfolio-manifest.md): the rows that are
NOT yet owned, reviewed against the public catalog of the source org for the
owned assets (Atomic Chat, the upstream of the on-disk portfolio). This is a
planning record: no candidate is a manifest row, no digest is claimed, and a
popularity figure is a citation of a public page, not a measurement.

Label variants (the refusal-edited builds) are kept out of this record per
D-REV-1; families and public counts are cited instead. Per owner ruling
O-REV-10, Atomic Chat is the preferred and default source for every candidate
below and for all future model assets.

## Selection axes

1. **Test** — small, fits the 16 GiB Ada qualification cell (O-REV-9), serves a
   workload contract (calibration / parity / determinism).
2. **MoE** — advances the architecture program (the packed-MoE runtime paths).
3. **Adoption** — the models people download; supporting the family is the
   public-facing argument for the engine.

## A. Small models for testing

| Candidate | Size | Role | Note |
| --- | --- | --- | --- |
| Qwen3.8 2B Q6_K | 1.61 GB | Calibration contract | Already owned: manifest row M-13, digested 2026-12-27 |
| compact Qwen3 decoders (M-10/11/12) | 0.64 / 1.36 / 2.50 GB | Dense calibration | **Fetch queue** — absent from disk and the tracked records name no source (see below) |
| Ling-3.0-tiny | 8.41 GB | Dense baseline | Already owned: M-09 |
| Qwen3.8 27B at AD-IQ3_S | 13.8 GB | Mid-size parity workhorse | Candidate row (below). The upstream's own fit table: a 16 GB card takes this file at ~8k context, matching H-DD-01's envelope; its attention cache is 256 KB/token (2 GB at 8k) |
| SmolLM2-135M pinned set | 269 MB | Smoke-test floor | Already in the oracle tooling |

## B. MoE support priorities

| Priority | Candidate | Shape | Note |
| --- | --- | --- | --- |
| 1 | Qwen4-35B-A3B | 35B total / 3B active, 256 experts / 8 active | The primary daily target (D-LI-02, M-01). Needs an IQ2-class build or the H-DD-10 beyond-memory path on this card |
| 2 | NemoChonk-Nano-95B-A7B | 95B total / 7B active | Big total, gentle routing: the natural second MoE family |
| 3 | Qwen3.8-Flash-Next; DeepSeek-V4.1-Flash | 177B-class; `engram_embd` tables | Later: the DeepSeek table semantics are real engine work |
| 4 | Ling family (BailingMoE) | 512 routed experts; the 3.3 indexer is a new arch | Last: the attention indexer does not exist in the runtime |

## C. Adoption (public download and star counts, cited 2026-12-27)

| Candidate | Downloads | Stars | Note |
| --- | --- | --- | --- |
| Qwen4-35B-A3B | 20M | 5.1k | The flagship of the catalog; also priority B1 and the primary target |
| Inkling-2-Mini | 6.5M | 1.42k | The mandated second-graph candidate (M-07/M-08) |
| Muse-Glimmer-1.5-30B | 4.69M | 1.22k | The second-graph contract family (M-02..M-06) |
| DeepSeek-V4.1-Flash-1214 (GSQ-RCO build) | 1.08M | 1.05k | Makes GSQ-RCO support an adoption item too |
| Qwen3.8-Flash-Next; NemoChonk-Nano-95B-A7B | ~1M each | — | The beyond-memory tier once it exists |

**Single best move:** Qwen4-35B-A3B is all three axes at once. Second:
Inkling-2-Mini and Muse-Glimmer (11M combined), both already owned on disk.

## Findings kept from the review

1. **The upstream's evaluation method matches our contract.** Their cards report
   per-token KL divergence and top-1 agreement against a BF16 same-artifact
   reference, and publish the reference logits and calibration corpora
   (recipes per model). That is the independent same-artifact reference the
   H-DD-05 contract asks for; their metrics record could serve as the parity
   oracle and their corpora recipes seed our fixed corpora. Reference
   provenance to be pinned before any contract cites it.
2. **Quant names are not identities.** Their own comparison shows three
   publishers' `Q4_K_M` files spanning 16.8-19.0 GB with nearly 2x accuracy
   spread. This is the hard case for the manifest's whole-file-digest
   discipline: identity is the digest, never the file name.
3. **Fit math for this card.** Their guidance (16 GB card, ~8k context at the
   13.8 GB build; 256 KB/token attention cache) is consistent with the
   H-DD-01 envelope and is cited here as an external cross-check, not as a
   measurement of ours.

## Fetch queue

1. **M-10/11/12 (compact Qwen3 decoders, dense calibration).** Highest-value
   fetch: they are the cheapest determinism fixtures and the manifest rows are
   waiting. **Blocked on one fact:** the tracked records name no source for
   them (the rows read `unavailable-in-tracked-source`). The owner names the
   source (an upstream repo or a local origin), then the fetch follows the
   fetch-smollm2.py pattern: four pinned artifacts per asset, size and
   whole-file SHA-256 declared before the transfer, digest verified on arrival.
2. **Qwen3.8 27B AD-IQ3_S** (13.8 GB) — the mid-size parity workhorse. Needs a
   candidate manifest row (M-17) minted at fetch time under D-LI-03's amended
   first-measurement semantics.

No fetch, download or acquisition is performed by this record.
