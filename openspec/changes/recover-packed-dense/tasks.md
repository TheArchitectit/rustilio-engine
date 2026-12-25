# Tasks — dense-slice-replay (proposed, none started)

- [ ] R1.1 Re-read the recovered sources at the recorded SHA and confirm each file still matches its stated boundary; record drift.
- [ ] R1.2 Re-run the codec geometry and reference-bit oracles on CPU: `Q2_0` 64/18 versus NVFP4 64/36, `Q2_K`, `Q3_K`, `Q4_K`, `IQ2_XS`, `IQ1_S`, `IQ1_M`.
- [ ] R1.3 Add negative cases for short, overlong (including extra whole blocks), partial-block and table-drift rows; require the exact declared row length before decode; keep `Q2_0` out of the NVFP4 geometry fallback.
- [ ] R1.4 Resolve the static `chunks_exact` sites against the pinned CI toolchain. The only recorded Clippy hit is `src/quant_codecs.rs:135` on historical head `46a2fa9`; seven further sites were identified by static reading, not by a run at the pinned snapshot. Record a disposition; no waiver, and do not hide the lint to force green.
- [ ] R2.1 Re-run the closed shard manifest accept and all four negative groups: malformed, not closed, corrupt, fallback.
- [ ] R2.2 Prove declared shard bytes are derived from codec constants for both dense target geometries; reject an unlisted codec instead of guessing.
- [ ] R3.1 Re-run FFN shard replay at 1/2/4 ways: bitwise `gate`/`up`, `down` versus FP64 at the historical synthetic `5e-6` bound (`1e-5` for the full pass), uneven whole-bank split, malformed partitions.
- [ ] R3.2 Re-run the bounded async ring across in-order, reverse, middle-first and seeded schedules; assert source-order emission and slot reuse.
- [ ] R4.1 Re-run the text boundary suite: pinned config assertions, raw tokenizer limits, a `[vocab, hidden]` head projection, one finite hidden vector in and exactly `vocab` finite logits out, lowest-id tie-break, all negatives.
- [ ] R4.2 Keep the real layer-0 FFN gate `NOT_RUN` until exact ranges, pack length, per-range digests, activation and an external oracle are supplied.
- [ ] R5.1 Record which replay surfaces P4.1/P4.2 can adopt. The concrete surfaces are the codec geometry and row decode, shard-manifest closure, FFN shard summation order, dense-text head and async ring enumerated with their source and test paths in [traceability.md](traceability.md); each is a PR2-tree path absent at this head, so the adoption record is a GAP per surface, never a proof. Do not amend or silently extend the existing product contracts, and do not claim a formal child relationship to the seven-track plan.
- [ ] R5.2 Hand the replay evidence and caveats to a separate reviewer; no runtime acceptance, support or speed claim is made by this package.
