# PT-0049 — the engine-parity class for the calibration rows

**Partition:** PT-0049 (slice SL-0048, P5.2f), claimed by `calib-parity`, change
`product-accelerator`.
**Requirements:** product-accelerator-23 (with -02 and -10, which the two rows
serve).
**Date:** 2027-01-01.
**Ruling this lands:** the owner's answer on LQ-018 — "we have to have feature
parity to strata and other inference engines in this regard." Every engine that
quantizes activations and the key/value cache diverges from an exact-F32
reference by this class and is validated against a quantized reference and a
tolerance class appropriate to quantization. This engine is now validated the
same way, and the exact-F32 comparison stays its own stricter row.
**Cell label:** `pascal-cell-2` (selected by its own ordinal through
`CUDA_VISIBLE_DEVICES=1`; the other cell of the host held 4089 MiB free, below
the declared floor, so it was not touched). No host name, address, serial, UUID,
path or topology appears here.
**Artifact:** model `qwen3.8-2b`, quant `Q6_K`, already held by the host; nothing
downloaded, copied or staged.

Labels: **[measured]** is a value a run of this partition printed; **[inspected]**
is a value read from the tree; **[inferred]** is a reading of measurements that
no single run isolates.

## Revisions exercised

| Object | Value |
| --- | --- |
| Code | `work/2027-01-01-pt-0049-48cde3795edd`, cut from `273976a65d25489ab7d5ad7cf7a529bad3543ebb` (`origin/main`, the scope commit of this partition); the row outputs below were reproduced at the tip submitted for review |
| Artifact | 1,606,323,584 bytes, whole-file SHA-256 `0c9fc69b74d8be52ee28c388518f31787b65be35d3db882a66a0d548eba8d4df` [measured] — the identity the pin carries |
| Toolchain | `PASS rust stable 1.101.0 4fe83d837d4fb63f0c49e9bf5c74ea07cb8ced25`, release profile, the wrapper's own target directory [measured] |
| nvdriver source gate | first run `PASS nvdriver master b1fed2bf3e1602f74669d72e9c8fae25a26f7ee6 up to date` and `PASS rebuild verified nvdriver b1fed2bf3e1602f74669d72e9c8fae25a26f7ee6 rust 1.101.0 4fe83d837d4fb63f0c49e9bf5c74ea07cb8ced25`; after the drift below, `PASS nvdriver master 40ce1cfc58c60dd10154e4eafcdcb88843323d7b matches expected 40ce1cfc58c60dd10154e4eafcdcb88843323d7b` and `PASS rebuild verified nvdriver 40ce1cfc58c60dd10154e4eafcdcb88843323d7b rust 1.101.0 4fe83d837d4fb63f0c49e9bf5c74ea07cb8ced25`, with both rows re-run there [measured] |
| Wrapper | the whole row sequence ran inside `python3 -B scripts/rebuild.py -- …`, from this session's own full nvdriver clone |

Both rows ran inside one supervised window: one device named by its ordinal,
bare metal, engine process only, nothing installed, loaded, reset or stopped,
and the cell's other services left running.

**The source gate drifted during the work and the rows were repeated.** The
handoff check found the upstream tip had advanced to
`40ce1cfc58c60dd10154e4eafcdcb88843323d7b` [measured], so the qualification at
`b1fed2bf` was no longer current. The one commit between them touches
`src/nvidia/kernel/gsp_bringup/vf_session.rs` alone — an alternate-driver VF
session helper, not the engine, not the packed path and not the cell's stock
driver [inspected]. Both rows were then re-run under the wrapper at the new
identity and returned the same numbers, to the digit, and the same anchor
verdicts [measured]; the outputs quoted below are those runs.

## The class, and the bound derived from measurement

`inspected`, from the LQ-018 diagnosis
(`openspec/changes/product-accelerator/evidence/pt0016-lq018-divergence.md`) and
landed as `ENGINE_PARITY_PEAK_FRACTION` in
`crates/rustilio-fixtures/src/oracle/contract.rs`.

Every reference-versus-engine value of the quantized class, as a fraction of the
compared position's reference peak, from that record:

| Cache | Activation | Position 0 | Position 1 |
| --- | --- | --- | --- |
| F16 | Q8_K, host operator | 2.4e-2 | 1.7e-2 |
| F16 | Q8_K, the cell | 2.5e-2 | 1.8e-2 |
| Q4_0 | Q8_K, host operator | 3.3e-2 | 3.0e-2 |
| Q4_0 | Q8_K, the cell (this row) | 3.4e-2 | 3.3e-2 |

The class bound is the largest of those eight, `3.4e-2`: 7.738166e-1 over a
reference peak of 22.864 is 3.384419e-2, and the declaration rounds it up at the
third significant figure. Nothing was added on top of the measurement and no
rounder number was chosen.

**The pass condition, in full.** A position passes when every value of both
vectors is finite, the largest logit is the same token in both, and
`max_abs_diff <= 3.4e-2 * peak(reference)`. The token condition is separate: a
regression that moves a token or an argmax fails at any magnitude, which a bound
alone cannot carry. The class is judged per position against that position's own
peak, so a scale change cannot hide a value change.

**The strict row is kept, unchanged.** The engine's exact-F32 activations and
F16 cache are still compared under the predeclared WC-03 pair `atol 1e-3`,
`rtol 1e-3` (`compare_logits`, untouched). The class is a second row; it never
replaces, widens or removes the first.

## The rows, executed

Command, both rows, one wrapper run each [measured]:

```text
CUDA_VISIBLE_DEVICES=1 RUSTILIO_CALIBRATION_MODEL=<artifact> \
  python3 -B scripts/rebuild.py -- cargo test --release --locked \
  --features cuda,gguf,qwen-tokenizer --test calibration_parity \
  <the_exact_f32_path_reproduces_the_reference_within_the_strict_tolerance |
   the_quantized_path_tracks_the_reference_within_the_engine_parity_class> \
  -- --ignored --nocapture
```

### The engine-parity row — PASS

```text
CLASS case=S-1 kv=Q4_0 tokens=[57590] stop=eos eos=248046 fraction=3.400000e-2
ANCHOR position=0 verdict=proven
CLASS position=0 passes=true max_abs_diff=7.738166e-1 peak=2.286409e1 fraction=3.384419e-2 at=217385 ref_argmax=57590 actual_argmax=57590 not_finite=false
ANCHOR position=1 verdict=proven
CLASS position=1 passes=true max_abs_diff=8.763494e-1 peak=2.665804e1 fraction=3.287374e-2 at=175267 ref_argmax=248046 actual_argmax=248046 not_finite=false
CLASS_ANCHOR positions=2 foreign=0
test result: ok. 1 passed; 0 failed
```

The two numbers are the row's own two numbers, to the digit, on a third
measurement: 7.738166e-1 and 8.763494e-1 are what the ada cell and the earlier
run of this host reported. The greedy stream is `[57590]`, the stop is `eos`,
EOS is 248046 and the argmax matches at both compared positions [measured].

### The strict exact-F32 row — PASS

```text
STRICT case=S-1 kv=F16 tokens=[57590] stop=eos eos=248046
ANCHOR position=0 verdict=proven
STRICT position=0 passes=true max_abs_diff=9.336472e-4 peak=2.286409e1 fraction=4.083465e-5 at=10191 ref_argmax=57590 actual_argmax=57590 not_finite=false
ANCHOR position=1 verdict=proven
STRICT position=1 passes=true max_abs_diff=1.339912e-3 peak=2.665804e1 fraction=5.026297e-5 at=14477 ref_argmax=248046 actual_argmax=248046 not_finite=false
STRICT_ANCHOR positions=2 foreign=0
test result: ok. 1 passed; 0 failed
```

Position 1 is 1.3x the absolute term of the pair and passes inside
`atol + rtol * |reference|`, which is the predeclared condition and not a
widened one: the same pair, the same comparison function and the same pinned
reference as before this partition. The arm is the engine's own block code with
the Q6_K x Q8_K kernel declined by name, so every projection takes the engine's
F32 decode arm; the cache is F16 and the reference keeps its cache in F32, so
this is the setting that adds no quantization the reference does not have
[inspected, `tests/calibration_parity.rs`].

**What this establishes.** The engine reproduces the reference under the strict
pair when it does not quantize, and inside the declared class when it does — the
same two facts every engine that quantizes reports, on one real cell, with one
artifact, in one window. **What it does not establish:** any speed, fit, quality
or support claim, any qualification row, any cross-cell credit, and no second
cell (below).

## The anchor, made portable (F-PT-0016-02)

The owner area asked for either a declared toolchain and libm profile beside the
digest or a transcendental-free intermediate. **This partition records the
identity beside the digest**, and the libm half is observable at run time rather
than merely declared:

- the pin file is `Q35PIN2` and carries, between the tolerance pair and the
  cases, the declared toolchain text and a 32-byte libm fingerprint
  [inspected, `crates/rustilio-fixtures/src/oracle/contract.rs`];
- the fingerprint is the SHA-256 of the oracle's own `exp`, `ln_1p`, `sqrt`,
  `powf`, `sin` and `cos` outputs over declared inputs — eight gate exponentials,
  six softplus arguments, five root-mean-squares, four power pairs and four
  rotary positions of cos/sin pairs — so it moves exactly when the values the
  oracle is made of move [inspected, `oracle/profile.rs`];
- `judge_anchor` maps a compared position to `proven` (digest equal),
  `REGRESSION` (digest differs on the pinned fingerprint) or `foreign` (a
  different fingerprint: the anchor is not run on this host and no model failure
  is inferred). A regression fails the row; a foreign anchor is printed and the
  tolerance rows still run [inspected];
- `scripts/gen-graph-oracle-pins.py --fill` refuses a log whose `ANCHOR libm=`
  line is not the script's declaration, so the pin cannot be silently
  regenerated somewhere else. The digests in the pin are the ones it already
  held: the eight case digests were transplanted byte for byte into the v2
  layout and `--check` prints the same slot inventory as before
  (S-1 2, S-2 4, S-3 4, S-4 6, S-5 17, S-6 3, T-20 0, LC-4096 0) [measured].

**Why the declaration alone was not enough.** A declaration names a library; the
fingerprint is what the host that is comparing can check, without a dependency
and without introspecting the platform. **Why a transcendental-free intermediate
was refused:** every intermediate that drops `exp`, `sin` or `powf` drops the
gates, the rotary angles and part of the head from the anchor, which is most of
what the anchor exists to prove.

**Measured on this partition.** On `pascal-cell-2` the running fingerprint is
`f4e6371535538fc2de571542e7c426ec61d5a216e9dde0b5fb502c45cc7db2fb` and every
compared position reads `proven` in both rows [measured]. The same fingerprint
appears in a debug build of the same tree (`toolchain=oracle x86_64-linux debug`
against `… release`) with the same two digests, so on this host the fingerprint
tracks the libm and not the build profile [measured] — a profile switch is not a
second cell and does not stand in for one.

**What is NOT_RUN.** The discriminator that would settle portability is the same
oracle on the ada cell, whose digests differed at `9c4f4457`: it needs that
machine's own window and is `NOT_RUN` here. The mechanism is unit-tested
(`a_differing_digest_is_a_regression_only_on_the_same_libm`) but a unit test is
not a cell.

## Findings

| Id | State after this partition | Basis |
| --- | --- | --- |
| F-MW-01 | **CLOSED** | the row it names is re-declared by the owner ruling and its two rows both passed on `pascal-cell-2` against the same pinned artifact and the same digests: tokens `[57590]`, stop `eos`, argmax equal at both positions, engine-parity fractions 3.384419e-2 and 3.287374e-2 inside the 3.4e-2 class, strict row 9.336472e-4 and 1.339912e-3 under WC-03. The ada-cell leg stays `NOT_RUN` and is F-PT-0016-02's row, not a second failure of this one |
| F-PT-0016-02 | **OPEN** | the fix is implemented and executed on one cell; it is resolvable only by the same oracle on the second cell, which is `NOT_RUN` |

F-MW-01 is closed in
`openspec/changes/product-evidence/evidence/gpu-model-workload-2026-12-31.md`
with a pointer to this record; nothing was retried into green, no tolerance of
the strict row moved, no digest was regenerated and the anchor of the cell that
did not produce the pin is not called a model failure.

## What this partition does not do

No device, driver or module state was changed, nothing was installed, loaded or
reset, and no host service was stopped or reconfigured. No qualification row, no
P5 row and no P6 row is claimed; `live-lane.LQ-018` and the new
`live-lane.LQ-023` are correctness rows of one cell. No CPU product backend or
fallback was added: the strict row's arm is the engine's F32 decode arm inside a
test, which is the test-phase oracle lane the project already declares.
