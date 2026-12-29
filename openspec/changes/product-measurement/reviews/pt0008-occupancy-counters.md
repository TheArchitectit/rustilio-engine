# PT-0008 review — physical occupancy accounting, hardlink dedupe, and tier counters

- **Reviewer:** independent session (pt0008-review), no writer context.
- **Reviewed commit:** `6a450fa4660272d4853d28dcb5fd53c8265b945e` on `work/2026-12-29-pt-0008-5492f6e5fcb4` (fetched from origin).
- **Scope:** the partition's implementation (`src/graph_state/occupancy.rs` and `src/graph_state/occupancy_types.rs`; the artifact and residency modules are supply inputs (`FileIdentity::residency` `src/artifact/mod.rs:330`, `CacheStats` `src/residency/mod.rs:74`), not the implementation) and its evidence `openspec/changes/product-measurement/evidence/p32b-counters.md`. No cargo or rustc was run by the reviewer; the compile and suite disposition is the writer's battery at the code under review. This note is a review record, not a measurement or a release claim.

## Verdict

The revision is accepted on its stated scope: the counter schema fails closed on missing readings, the physical/logical separation is enforced at the snapshot boundary, the hardlink collapse is measured against real `std::fs::hard_link` fixtures, the shared CPU/GPU pool refuses before allocation on the documented overcommit arithmetic, and every claim in the evidence file is bounded to synthetic CPU cells with the live-model rows honestly `NOT_RUN`. Five low findings stand; none blocks acceptance, and each is dispositioned below.

VERDICT: ACCEPT

FINDINGS: low: the hardlink-dedupe inventory in `BackingInventory` runs beside `ArtifactStore` as a parallel bookkeeping of the same files rather than one inventory; low: `reject_logical_as_physical` rejects only the verbatim substitution of the logical reading for the physical one when the two differ, which is narrower than the evidence's unqualified "rejects substitution" wording; low: `concurrent_requests` is tracked and used in the admission refusal arithmetic but never folded into `peak_physical_bytes`; low: `physical_storage_bytes` sums `identity.len` (apparent length) rather than allocated blocks; low: the evidence file sits at `evidence/p32b-counters.md` while its sibling partition P3.2a used an `evidence/p32a/` subdirectory.

## Disposition (owner, 2026-12-29)

The submission initially carried no review record at its submitted commit and was returned under the house pattern (`PT-0002`: the acceptance must be adjudicated by a record present at the submitted commit). This resubmission adds the record and applies the two evidence-honesty corrections the findings call for:

- **Finding 1 (parallel inventories):** follow-up for the wired tier integration — one inventory should own `(dev, ino)` bookkeeping when the artifact store and the occupancy module are wired to the same allocation path. Tracked here; no code change in this resubmission.
- **Finding 2 (guard breadth vs evidence wording):** corrected in this resubmission. The evidence now says `reject_logical_as_physical` rejects the verbatim substitution of the logical reading for `physical_bytes` when the two differ, and that other mis-reports are not enumerated; the test row is scoped the same way.
- **Finding 3 (concurrent request state outside the peak):** follow-up for the wired tier integration — the peak counter should either fold concurrent request demand in or the schema should say plainly that it does not. Tracked here; no code change in this resubmission.
- **Finding 4 (apparent length):** corrected in this resubmission. The evidence labels `physical_storage_bytes` as an apparent-length sum from `identity.len` and says allocated blocks are not measured. Whether the counter itself should measure allocated blocks is a follow-up for the wired tier integration.
- **Finding 5 (evidence placement):** left as-is. The change spec cites `evidence/p32b-counters.md`; renaming the file would churn the citations for a layout preference. The placement convention for future partitions is noted in this record.

The five findings are review findings on a CPU-verifiable module; the partition makes no real-model, hardware-capacity, quality or performance claim, and nothing here extends its scope. The battery at the submitted commit is the measurement of record for the suite and the AIGGP gates.

## Correction, 2026-12-29 (PT-0023 audit)

The scope line above originally attributed the snapshot mapping to `src/residency/mod.rs` and inventory additions to `src/artifact/mod.rs`. `BackingInventory::record_identity` and `TierSnapshot::from_residency_cache` are implemented in `src/graph_state/occupancy.rs` (`:45` and `:240`, verified at this head); `src/artifact/mod.rs:330` (`FileIdentity::residency`) and `src/residency/mod.rs:74` (`CacheStats`) are their supply inputs.
