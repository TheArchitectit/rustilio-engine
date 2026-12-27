
<!-- validator-conformance-corrections (2026-12-27): `## Closure` section dissolved; each row moved byte-for-byte into a `#### Closure` table under the requirement it names, per D1. -->
## ADDED Requirements

### Requirement: Exact supported Inkling tokenizer artifact
<!-- id: inkling2-raw-tokenizer-01 -->
The engine SHALL load only the pinned first-party Inkling-2-Mini tokenizer artifact for this adapter, and its real proof SHALL verify all vocabulary IDs, token classifications and ordered merge pairs against the pinned packed GGUF prefix.

#### Scenario: Different artifact or invalid inventory fails closed
- **WHEN** the verifier or loader encounters the wrong digest, changed artifact geometry, or a nonmatching token inventory
- **THEN** it rejects the input without guessing a token table or falling back to generic o200k ranks

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| inkling2-raw-tokenizer-01 | PARTIAL | `src/inkling2_tokenizer.rs` | NOT_RUN - the real-range integration test is `#[ignore]` and needs external provider artifacts; it carries no // spec: marker, so no test is bound; promotion-stage independent QA review and the guarded authenticated import stay open (tasks 5-6); cargo validation measured green 2026-12-27 (59 passed / 0 failed); the gap is the unbound test, not the build |


### Requirement: Explicit raw control parsing
<!-- id: inkling2-raw-tokenizer-02 -->
The codec SHALL encode plain text without recognizing type-3 control literals or inserting any wrapper ID, and SHALL offer explicitly control-aware encoding for already-framed text.

#### Scenario: Adjacent controls and ordinary text have exact IDs per mode
- **WHEN** both modes encode a real Inkling input with known control markers, partial lookalikes, and ordinary Unicode text
- **THEN** each output matches the corresponding pinned Strata raw encode and only the control-aware output can contain the recognized type-3 IDs

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| inkling2-raw-tokenizer-02 | PARTIAL | `src/inkling2_tokenizer.rs` | NOT_RUN - the real-range integration test is `#[ignore]` and needs external provider artifacts; it carries no // spec: marker, so no test is bound; the encode-mode comparison is recorded in the package state note but the promotion QA review is open; cargo validation measured green 2026-12-27 (59 passed / 0 failed); the gap is the unbound test, not the build |


### Requirement: Lossless valid token bytes and checked text decode
<!-- id: inkling2-raw-tokenizer-03 -->
The codec SHALL preserve valid token bytes across ID boundaries, expose Strata-compatible lossy UTF-8 text decoding, and reject IDs outside the pinned vocabulary or missing from it.

#### Scenario: An incomplete scalar can complete across token boundaries
- **WHEN** byte pieces for a multi-byte scalar and a control ID are decoded together
- **THEN** the joined bytes and UTF-8 text match the independent interpreter, while decoding only an incomplete scalar substitutes the UTF-8 replacement character and decoding a padded ID fails

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| inkling2-raw-tokenizer-03 | PARTIAL | `src/inkling2_tokenizer.rs` | NOT_RUN - the real-range integration test is `#[ignore]` and needs external provider artifacts; it carries no // spec: marker, so no test is bound; the byte/decode comparison is recorded in the package state note but the promotion QA review is open; cargo validation measured green 2026-12-27 (59 passed / 0 failed); the gap is the unbound test, not the build |

