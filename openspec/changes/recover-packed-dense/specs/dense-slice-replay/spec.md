# dense-slice-replay (proposed)

<!-- validator-conformance-corrections (2026-12-27): over-long requirement text restructured (D2): examples, edge cases and quoted outputs moved verbatim into that requirement's scenarios; SHALL wording, ids and states unchanged. -->

<!-- validator-conformance-corrections (2026-12-27): SPLIT-NEEDED requirements split into one-behavior requirements per O-REV-7; new ids continue the package slug scheme. -->

## ADDED Requirements

### Requirement: Packed codec rows match pinned geometry and reference bits
<!-- id: recover-packed-dense-03 -->

The engine SHALL decode each replay codec only from its pinned GGML block geometry and SHALL compare decoded values to reference vectors as bits, not tolerance; `Q2_0` SHALL use 64 values per 18-byte block and SHALL NOT inherit the 64-value, 36-byte NVFP4 fallback.

#### Scenario: Q2_0 geometry is distinct from NVFP4
- **WHEN** a `Q2_0` row is indexed or decoded
- **THEN** it resolves to 64 values and 18 bytes per block, while NVFP4 remains 64 values and 36 bytes

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| recover-packed-dense-03 | RECORD | `openspec/changes/recover-packed-dense/design.md` | NOT_RUN - docs-only proposed contract: no implementation, path, cell or measured result exists and no review record adjudicates this requirement. |

### Requirement: A replay row must match the declared tensor length
<!-- id: recover-packed-dense-04 -->

The engine SHALL consume exactly the row length declared by the tensor geometry and SHALL refuse any other length before producing a value, including a row that is a whole number of blocks but longer than declared.

#### Scenario: Short, overlong or partial row
- **WHEN** a row is empty, ends in a partial block, is shorter than the declared length, or carries whole extra blocks beyond it
- **THEN** decode fails with a shape error before producing any value, and a whole number of blocks longer than declared is not accepted in place of the declared length

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| recover-packed-dense-04 | RECORD | `openspec/changes/recover-packed-dense/design.md` | NOT_RUN - docs-only proposed contract: no implementation, path, cell or measured result exists and no review record adjudicates this requirement. |

### Requirement: IQ and K-quant replay preserves tables and scales
<!-- id: recover-packed-dense-05 -->

`IQ2_XS`, `IQ1_S`, `IQ1_M`, `Q2_K`, `Q3_K` and `Q4_K` SHALL decode with the pinned grid or scale rules and SHALL reject a block whose bytes cannot produce the declared layout.

#### Scenario: Reference vectors match
- **WHEN** the pinned structured and pseudo-random blocks are decoded
- **THEN** every expected `f32` bit pattern matches, and the pinned grid bytes retain their recorded digest

#### Scenario: Table or block drift
- **WHEN** a grid table, sign table or block extent differs from the pinned reference
- **THEN** the replay gate fails instead of accepting approximate output

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| recover-packed-dense-05 | RECORD | `openspec/changes/recover-packed-dense/design.md` | NOT_RUN - docs-only proposed contract: no implementation, path, cell or measured result exists and no review record adjudicates this requirement. |

### Requirement: A shard set is closed or refused
<!-- id: recover-packed-dense-06 -->

The engine SHALL accept a shard set only when it tiles `[0, intermediate)` in whole banks with consecutive indices, codec-derived byte lengths and matching digests; any missing, duplicate, unknown, short, long or mismatched shard SHALL fail with no partial plan or unsharded fallback.

#### Scenario: Closed set binds
- **WHEN** every shard is present once at the derived length and digest for the named target and geometry
- **THEN** the loader returns a plan carrying ranges, lengths and digests but no decoded weights

#### Scenario: Corrupt or fallback request
- **WHEN** a payload is truncated, extended, byte-flipped, duplicated or supplied under an unknown codec or digest scheme
- **THEN** binding fails closed and names the offending shard, without assembling a plan from the shards that did verify

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| recover-packed-dense-06 | RECORD | `openspec/changes/recover-packed-dense/design.md` | NOT_RUN - docs-only proposed contract: no implementation, path, cell or measured result exists and no review record adjudicates this requirement. |

### Requirement: Dense FFN replay separates exact and order-dependent halves
<!-- id: recover-packed-dense-07 -->

The FFN replay SHALL produce bitwise-identical `gate` and `up` results at every whole-bank shard count, and SHALL bound the `down` result against an FP64 accumulation of the same activation rather than claim bitwise equality.

#### Scenario: One, two and four ways
- **WHEN** the same inputs are replayed at 1, 2 and 4 shards over whole banks
- **THEN** `gate`/`up` bits are equal across counts and `down` stays inside the recorded FP64-relative bound

#### Scenario: Partial or malformed partition
- **WHEN** a split is uneven outside whole banks, empty, overlapping or has the wrong tensor shapes
- **THEN** replay refuses before computing rather than rounding or repairing the partition

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| recover-packed-dense-07 | RECORD | `openspec/changes/recover-packed-dense/design.md` | NOT_RUN - docs-only proposed contract: no implementation, path, cell or measured result exists and no review record adjudicates this requirement. |

### Requirement: Text, head and ring boundaries fail closed
<!-- id: recover-packed-dense-08 -->

The text adapter SHALL assert every config value against the pinned target table, SHALL accept raw token ids only within the model vocabulary, and SHALL require exactly one finite hidden vector of the configured width.

#### Scenario: Config or tokenizer disagrees
- **WHEN** a config value differs from the pinned target, automatic specials are requested, an id is outside the vocabulary or a prompt is empty or over the caller's limit
- **THEN** the adapter refuses before scoring and does not substitute a default

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| recover-packed-dense-08 | RECORD | `openspec/changes/recover-packed-dense/design.md` | NOT_RUN - docs-only proposed contract: no implementation, path, cell or measured result exists and no review record adjudicates this requirement. |

### Requirement: The head binds only an exact [vocab, hidden] projection
<!-- id: recover-packed-dense-01 -->

The head SHALL bind only a projection whose weight shape is exactly `[vocab, hidden]` and SHALL accept output from it only when that output is exactly `vocab` finite logits, with the runtime's lowest-id tie-break.

#### Scenario: Head input, projection or logits disagree
- **WHEN** the hidden input is short, doubled or non-finite, the projection weight shape is not exactly `[vocab, hidden]`, or the projection returns fewer or more than `vocab` logits, a non-finite logit, or a transposed shape
- **THEN** the adapter refuses before scoring; it never pads, truncates, reshapes or rescales to fit, and a logit-vector fault is reported as the runtime's logits error

### Requirement: The async ring bounds occupancy and emits in source order
<!-- id: recover-packed-dense-02 -->

The async ring SHALL bound occupancy and emit in source order even when completions arrive out of order.

#### Scenario: Out-of-order completions
- **WHEN** ring completions arrive newest-first, middle-first or in a seeded order
- **THEN** emission remains byte-identical in source order, a full ring refuses further admission, and a slot is reused only after its chunk drains
