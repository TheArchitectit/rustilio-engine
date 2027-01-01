# LQ-018: what the device-to-reference difference is made of

**Partition:** PT-0016 (slice SL-0017, P5.2 backend selection, parity and
transfer), claimed by `lq018-parity`. The row it diagnoses is
`live-lane.LQ-018`, owned by PT-0015.
**State:** the diagnosis is complete and reproduced on a stock cell. The row
stays red; no tolerance moved, no pin regenerated, no `src/` arithmetic changed.
**Cell:** `pascal-cell-1`, the stock proprietary driver the host runs, one cell
per selection. No host name, address, serial, UUID or topology appears here.

Labels: **[measured]** is a value a run of this session printed; **[inspected]**
is a value read from the tree or the host without a run; **[inferred]** is a
reading of the measurements that no single run of this session isolates.

## Revisions exercised

| Object | Value |
| --- | --- |
| Work tree | `d647dd8beddad834679502b846003cf68c746d00` (`origin/main`) plus the diagnostic test this record lands with |
| Artifact | model `qwen3.8-2b`, quant `Q6_K`, 1,606,323,584 bytes, whole-file SHA-256 `0c9fc69b74d8be52ee28c388518f31787b65be35d3db882a66a0d548eba8d4df` [measured] — the identity `tests/calibration_parity.rs` pins |
| Toolchain | `rustc 1.101.0 (4fe83d837 2026-12-22)`, `cargo 1.101.0`, release profile [measured] |
| nvdriver source gate | `PASS nvdriver master 829dc2448171c6c0d5081285c818177d191c2810 up to date` [measured, at task start] |

The runs are history at those revisions. They feed no P5 row, no qualification
row and no cross-cell credit.

## What the row compares

`tests/calibration_parity.rs` opens the pinned artifact once and runs two paths
over the same 28-id prompt and the two compared positions of case S-1 [inspected]:

| Side | Activation at a Q6_K projection | Key/value storage |
| --- | --- | --- |
| reference (`src/oracle`, `Oracle::evaluate`/`step`) | exact F32, its own scalar dot product | F32 |
| product (`FileBackedQwen35` on `Cuda::new(0)`) | Q8_K, the `q6k-q8k` operator | `KvType::Q4_0`, and the row declares that |

The pinned quantity is `Oracle::digest`, the SHA-256 over the logits as native
F32 bytes [inspected, `src/oracle/qwen35.rs:238`]. The compared bound is the
WC-03 pair `atol 1e-3`, `rtol 1e-3` [inspected,
`openspec/changes/product-accelerator/evidence/pt0015-calibration-parity.md`].

## The hypotheses, and what each measurement did to them

| Id | Hypothesis | Verdict |
| --- | --- | --- |
| H1 | the device kernel computes a different function from the CPU operator of the same declaration | **excluded** on one real projection (bit-identical) and by the run-to-run control |
| H2 | a split reduction orders its sums differently | **excluded as a magnitude**: it is present and it is ~1e-7; the whole-matrix arm and the split arm return the same values |
| H3 | the block chain itself (norms, rope, delta rule, attention, head) is wrong | **excluded** when the activations stay F32: 9.3e-4 and 1.3e-3, that is 4e-5 and 5e-5 of the reference peak |
| H4 | a position or KV-offset bug | **excluded**: both paths agree on the token at both positions and the streams are equal; the divergence is in the values, not the ids |
| H5 | the Q8_K activation quantization is the divergence | **supported**: the same chain at exact F32 is 4e-5 of peak from the reference; at Q8_K it is 2.4e-2 to 3.4e-2, and the operator's output moves 1000x more than an exact one under the same sub-step input change |
| H6 | the Q4_0 key/value cache is a second divergence term | **supported**: at `KvType::F16` the exact-F32 chain reaches the reference to 4e-5 of peak; at the row's Q4_0 it is 2.4e-2 to 3.3e-2 |
| H7 | the device path is nondeterministic | **excluded**: two runs of the same backend returned exactly 0.0 at both positions, on all three backends |

## The row, reproduced on this cell

Run [measured]:

```text
CUDA_VISIBLE_DEVICES=1 RUSTILIO_CALIBRATION_MODEL=<artifact> \
  cargo test --release --locked --features gguf,qwen-tokenizer,cuda \
  --test calibration_parity the_device_reproduces_the_reference_within_the_declared_tolerance \
  -- --ignored --nocapture
```

Result: **FAIL**, the same row failure the ada cell reported, and at this
revision the oracle is anchored to the pin at both positions, so the failure is
the comparison alone and not the anchor [measured]:

```text
DEVICE case=S-1 tokens=[57590] stop=eos eos=248046
POSITION position=0 passes=false max_abs_diff=7.738166e-1 at=217385 ref_argmax=57590 actual_argmax=57590 not_finite=false
POSITION position=1 passes=false max_abs_diff=8.763494e-1 at=175267 ref_argmax=248046 actual_argmax=248046 not_finite=false
```

The two numbers are the ada cell's two numbers to the digit, on a different
cell, a different architecture and a different host [measured]. Nothing was
retried into green and the tolerance was not moved.

## The attribution matrix

One diagnostic run, four paths, the same prompt and the same two positions
[measured, `tests/lq018_divergence.rs`, `the_divergence_is_attributed_to_one_declared_arithmetic_choice`].
`max_abs` is over the whole 248,320-value vocabulary; the reference peak of the
same vector is 22.864 at position 0 and 26.658 at position 1, its rms 2.30 and
1.84, and its largest-logit margin 4.36 and 7.14 [measured].

| Key/value | Compared | Position 0 `max_abs` | Position 1 `max_abs` | Fraction of peak (0 / 1) |
| --- | --- | --- | --- | --- |
| `F16` | reference vs engine, exact F32 | `9.336472e-4` | `1.339912e-3` | 4.1e-5 / 5.0e-5 |
| `F16` | reference vs engine, Q8_K on Cpu | `5.434620e-1` | `4.506283e-1` | 2.4e-2 / 1.7e-2 |
| `F16` | reference vs engine, Q8_K on the cell | `5.736827e-1` | `4.903617e-1` | 2.5e-2 / 1.8e-2 |
| `F16` | the cell vs Cpu, both Q8_K | `6.101561e-1` | `6.613669e-1` | 2.7e-2 / 2.5e-2 |
| `Q4_0` | reference vs engine, exact F32 | `5.559726e-1` | `8.744469e-1` | 2.4e-2 / 3.3e-2 |
| `Q4_0` | reference vs engine, Q8_K on Cpu | `7.480631e-1` | `8.038821e-1` | 3.3e-2 / 3.0e-2 |
| `Q4_0` | reference vs engine, Q8_K on the cell | `7.738166e-1` | `8.763494e-1` | 3.4e-2 / 3.3e-2 |
| `Q4_0` | the cell vs Cpu, both Q8_K | `8.261329e-1` | `5.878352e-1` | 3.6e-2 / 2.2e-2 |

The `Q4_0` row of that table is the row under diagnosis: **7.738166e-1** at
position 0 and **8.763494e-1** at position 1, the same two numbers the ada cell
reported.

Three facts follow, and none of them is a device defect:

1. With exact F32 activations and F16 keys the engine reproduces the reference
   to `9.3e-4` and `1.3e-3`. That is below `atol` at position 0; at position 1
   it is 1.3x `atol`, so that arm would fail the declared pair only at values
   whose reference magnitude is below `3.4e-1` (the pair allows
   `atol + rtol * |reference|`). It is not the row under diagnosis and this
   record does not turn it into one.
2. The Q8_K activation quantization, not the device, moves the answer to
   `5.7e-1`: the same engine code with a backend that declines the kernel is
   three orders of magnitude closer.
3. The device kernel is the operator, not an approximation of it: over the
   whole `blk.0.attn_qkv.weight` tensor — 6,144 rows, 2,048 columns, read in the
   engine's 512-row tiles — the device and the CPU operator differ by
   `8.381903e-9` at worst, and both sit `1.485e-4` from the same rows'
   exact-F32 projection over rows 0..128 [measured].

## Why two implementations of the same operator also differ

The device returns the CPU operator's values exactly for one projection, yet the
two chains end `6.1e-1` and `6.6e-1` apart. The per-layer trace of the two
backends at `F16` keys [measured] shows where that comes from:

| Layer | `values` `max_abs` |
| --- | --- |
| 0 | `1.192093e-7` |
| 1 | `1.485348e-3` |
| 2 | `4.856458e-3` |
| 4 | `1.278129e-2` |
| 12 | `2.507843e-2` |
| 20 | `1.584783e-1` |
| 23 | `1.780877e-1` |

The first difference is one F32 step in the residual stream. The operator turns
it into a step-sized difference. Measured directly on the same real projection
[measured], with the activation moved by a fraction of the quantizing block:

| Activation moved by | Q8_K codes changed | exact-F32 projection moves | Q6_K x Q8_K projection moves |
| --- | --- | --- | --- |
| peak x 1e-7 | 2 of 2048 | `1.35e-8` | `1.41e-5` |
| peak x 1e-6 | 2 of 2048 | `9.17e-8` | `1.41e-5` |
| peak x 1e-5 | 4 of 2048 | `9.60e-7` | `2.23e-5` |
| peak x 1e-4 | 37 of 2048 | `9.68e-6` | `6.35e-5` |

The quantized projection is a step function of its input with the step of one
Q8_K code: every code that flips carries a whole step, which is
`absmax_block / 254` of the activation, and `2.4e-2` of the vector's peak. The
gain over the exact projection is about 10^3 at the smallest input move and the
output does not shrink below one step however small the input move becomes.
So two correct implementations of the operator, whose intermediate F32 values
differ in the last bit because their reductions are ordered differently, cannot
agree to better than one code per changed element — and 24 blocks of residual
additions carry that to `1.8e-1` in the last hidden state and `6e-1` in the
logits. This is [inferred] as the whole of the chain-level difference: the trace
and the operator measurement are separate runs, and no single run of this
session carries one perturbation through all 24 blocks.

## Where the Q4_0 key/value cache adds its own term

At the row's declared `KvType::Q4_0` the exact-F32 chain is `5.6e-1` and
`8.7e-1` from the reference, against `9.3e-4` and `1.3e-3` at `F16` [measured].
The reference keeps keys and values in F32. So the row's declared comparison
carries a second quantization the reference does not have, and on this artifact
it costs about as much as the activation quantization [measured].

## The pinned digest does not reproduce on a second host

`the_pinned_reference_reproduces_from_the_artifact` on this host prints
`pin=match` for both positions, against `8dccc98bfb3f72b…` and `5d490939d37bc34…`
[measured]. The ada cell printed `4e75385a…` and `62466d22…` for the same two
positions of the same artifact at `9c4f4457`, with the whole-file digest checked
against the pin first [measured, the model-workload record]. The oracle source
is unchanged between those revisions [inspected]: no commit after the pin was
filled touches `src/oracle/` except the crate split and a clippy rewrite.

The digest is a SHA-256 over the raw bytes of 248,320 F32 values, and the oracle
computes them with `exp`, `ln_1p`, `sqrt`, `powf`, `sin` and `cos`
[inspected, `src/oracle/ops.rs`]. One last-bit difference anywhere in those
values changes the digest completely. The anchor therefore holds only on a host
whose libm and codegen match the host that filled the pin. The discriminator
that would settle it is one run of the same oracle binary on the ada cell with
its logits diffed element by element against this host's; that needs the ada
window and is `NOT_RUN`.

## Outcome

- **`live-lane.LQ-018` stays red.** The row is not softened by a tolerance, the
  pin is not regenerated, and no `src/` arithmetic changed.
- The divergence class is **the declared precision of the product operator set**
  — Q8_K activations and a Q4_0 key/value cache compared against an exact-F32
  reference — and not the device path. The device returns the CPU operator's
  values exactly, twice in a row, on a real projection.
- The measured distance of the product path from the reference on this artifact
  is `2.4e-2` to `3.4e-2` of the reference peak, 25x the declared `rtol`, with
  the same token at every compared position.
- What an owner ruling must decide, and what this record does not decide: either
  the row's declaration gains a quantized-operator tolerance class carrying
  that measured bound and an equal-token condition, with the exact-F32 arm kept
  as its own stricter row, or the product stops quantizing activations and key
  values for a parity row. Widening `1e-3` in this lane was refused: it is a
  product accuracy decision, not a lane's.
- A second finding is opened for the anchor: a bit-exact digest over F32 logits
  is not portable across hosts, so "the oracle reproduces the pin" fails for a
  reason unrelated to the model. Its resolution is to pin the oracle to a
  declared tolerance instead of a bit digest, or to record the digest beside the
  libm and codegen identity that produced it. Neither is done here.

## What this record does and does not establish

Establishes: the root cause class with a reproduced row failure, an attribution
matrix on four paths, the device operator's exact parity on a real projection,
bit-identical repeat runs, and the requantization step that carries a last-bit
difference to the observed magnitude.

Does not establish: any P5 row, any qualification, any speed, fit or quality
claim; any statement about the alternate driver; any cross-cell credit. No
artifact was downloaded and no host state was changed: the run used an artifact
already on the host and the cell it runs on for its own services.
