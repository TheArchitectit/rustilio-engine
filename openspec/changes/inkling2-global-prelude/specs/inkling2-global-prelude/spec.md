
<!-- validator-conformance-corrections (2026-12-27): `## Closure` section dissolved; each row moved byte-for-byte into a `#### Closure` table under the requirement it names, per D1. -->
## ADDED Requirements

### Requirement: Exact packed global attention boundary
<!-- id: inkling2-global-prelude-01 -->
The six-layer Inkling prelude SHALL validate and use the global layer-five tensor layout: three learned depth queries, separate normalization, dynamic head taps, causal global KV, zero relative bias outside its extent and position scaling.

#### Scenario: First global layer on actual causal input
- **WHEN** exact packed weights process the previously verified five static layers followed by physical layer five
- **THEN** dynamic tap values, attention, value convolution and the complete prelude hidden state agree with an independent reference within the unchanged static prelude tolerance
- **AND** the isolated key convolution given the same preceding independent activations also satisfies that bound

#### Scenario: Global span crosses static extent
- **WHEN** a controlled diagnostic includes a key farther than the relative bias extent
- **THEN** the key remains eligible in global attention, relative contribution is zero and no new cache state is committed on a late failure

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| inkling2-global-prelude-01 | PARTIAL | `src/inkling2/layer_zero.rs` | `tests/inkling2_prelude.rs` `actual_inkling2_complete_prelude_matches_global_dynamic_reference_and_retries` - an #[ignore] real-range test: it reads the provider artifact ranges named by its RUSTILIO_INK2_*_PROOF environment directory and compares against the independent oracle, so it is NOT_RUN in CI and the row stays PARTIAL |


### Requirement: Raw key-convolution deviation is reported, not absorbed
<!-- id: inkling2-global-prelude-02 -->
A strict end-to-end key-convolution comparison that lands outside the unchanged static prelude tolerance SHALL be reported as its own unadjusted deviation, accounted for by measured BF16 history rounding crossings, and SHALL NOT be folded into the layer-five agreement, widened into a new tolerance or recorded as a pass.

#### Scenario: Strict end-to-end key convolution outside the bound
- **WHEN** the strict end-to-end key-convolution comparison of the six-layer prelude exceeds the unchanged static prelude tolerance
- **THEN** the proof records the measured value and its attribution as a separate deviation, while the layer-five agreement claim rests only on the isolated key-convolution and complete prelude comparisons that are inside the bound

#### Scenario: Deviation is neither hidden nor a new tolerance
- **WHEN** a deviation is reported under the previous scenario
- **THEN** no tolerance is widened and no composite pass is recorded, so the deviation remains visible as its own checkable clause

#### Closure

| Requirement | State | Implementation | Verification |
| --- | --- | --- | --- |
| inkling2-global-prelude-02 | RECORD | `docs/inkling2-global-prelude.md`, `src/inkling2/layer_zero.rs` | NOT_RUN - the deviation is reported in `docs/inkling2-global-prelude.md` as its own unadjusted clause; the strict end-to-end replay that would confirm it is the ignored real-range test `tests/inkling2_prelude.rs` `actual_inkling2_complete_prelude_matches_global_dynamic_reference_and_retries`, which needs external provider artifacts and does not assert the raw key-convolution deviation itself, so no test is named as verification |

