# Independent review: PT-0028 scope migration (2026-12-30)

Reviewed commit: `0ccc90ce7fafb5b1d9bf2bb9967484f007c451db`, base
`27f354827527ca142745040ea62ea8688a3e2c60`, ref
`refs/heads/work/2026-12-30-reviewed-scope-migration`.

REVIEW PASS — 0ccc90ce7fafb5b1d9bf2bb9967484f007c451db

The reviewer's measured findings, transcribed without alteration:

1. Diff scope: 13 files, exactly the scope metadata, generator, tests,
   design, proposal, traceability, the new structural spec and
   `CHECKSUMS.sha256`. No Rust or Cargo file, and no task checkbox line
   added or removed.
2. Generator: compare mode clean (`28 / 134 / 62 / 9`, exit 0); `--write`
   leaves a clean tree and is byte-idempotent.
3. Row scope: line 28 of `partitions.jsonl` and line 62 of
   `requirement-tasks.jsonl` are the only row changes. Identities across
   registry, partitions, task map and dispositions keep their counts, sets
   and order (27/28/134/9). `task-map.jsonl` and `dispositions.jsonl` are
   byte-identical; all checked flags and historical spec digests are
   unchanged. The one identity change is the intended repair: the
   empty-digest, directory-only `qwen36-local-chat-api-02` row becomes
   `validator-conformance-corrections-01` on the same partition, slice,
   sources and TK-0132/0133/0134.
4. PT-0028 owns one requirement at a real spec file whose digest matches the
   bytes. Its two edit targets carry input revision `27f3548…` and digests
   recomputed from that revision; both are disjoint from the owned
   requirements and name tasks in the partition. PT-0006 still owns
   `product-loopback-08` and `product-loopback-03`.
5. Claim guard, proven in a private scratch clone with its own remote: with
   PT-0028 claimed, a changed target makes `--write` fail with
   `PT-0028 must be released before publishing its scope` (exit 1) and
   leaves the metadata untouched; after release it writes only that row. A
   clone without the input revision reports `NOT_RUN` (exit 3).
6. Gates: tracker 12 tests/31 subtests; gate-wiring 8/77; floors pass with
   `expected-counts.json` at 12; openspec-sync OK (22 checked);
   claim-ledger OK (56 checked, 0 findings); checksums 115 listed and
   verified; `validator-conformance-corrections` valid on the pinned 1.14.3
   CLI; strict totals 62 passed / 2 failed, identical to base.
7. Both target spec files are byte-identical to base; the two strict
   failures remain for the fresh claim to correct.
8. Checksums: only the header timestamp and the generator digest changed.
   No private path, account, host, address or serial appears in the diff.

Non-blocking notes recorded by the reviewer: the one-time repair exemption
in the identity guard is named only in its code comment; the binding sort
uses a special case for the loopback row; the full external deny-list scan
was NOT_RUN in the reviewer's checkout (the list is a private input), and
its substitute checks found nothing.
