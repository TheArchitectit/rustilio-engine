// completion audit wiring (2027-01-01): requirements this file proves.
// spec: recover-packed-dense-07
//   recover-packed-dense-07 - Dense FFN replay separates exact and order-dependent halves

//! Queue item 34 — dense FFN row-shard operator, synthetic 1/2/4-way.
//!
//! The gate has two halves and they are proven differently:
//!
//! - **`gate`/`up` bitwise.** Every intermediate value belongs to exactly one
//!   shard, so the sharded projection must reproduce the unsharded one to the
//!   bit at 1, 2 and 4 ways — and reproduce the engine's own [`Cpu`] matvec over
//!   the same row block, which is the unsharded path the shard replaces.
//!   Bitwise means `f32::to_bits`, not a tolerance.
//! - **`down` against FP64.** The down projection sums over the intermediate
//!   axis, so a shard count changes the summation order. The sharded f32 result
//!   is compared against an independent FP64 accumulation of the *same* f32
//!   activation (isolating the accumulation error) and against a fully FP64
//!   SwiGLU pass (the end-to-end error). Both are relative L2, both are printed
//!   so the run log can quote them.
//!
//! Weights and inputs are synthetic (fixed-seed LCG). No pack, no model file, no
//! device, no driver, no weight download, no `.devgate/` scanner.

use rustilio_engine::ffn_shard::{BANK, Ffn, Shard, silu};
use rustilio_engine::{Backend, Cpu, Matrix};

/// Hidden width of the primary synthetic FFN. Small enough to run in
/// milliseconds, wide enough that a shard boundary is not the whole tensor.
const HIDDEN: usize = 64;
/// Intermediate width of the primary synthetic FFN: four banks, so 1/2/4-way
/// splits are all whole banks and an 8-way split is not.
const INTERMEDIATE: usize = 4 * BANK;
/// Banks in the Glimmer dense FFN (`docs/research/dense-targets.md`: 19,968
/// intermediate values over a 256-value quantum is exactly 78 banks). Used to
/// pin that an even 4-way split is *not* expressible at bank granularity.
const GLIMMER_BANKS: usize = 78;

/// Largest accepted relative L2 error of the sharded down projection against an
/// FP64 accumulation of the same f32 activation. Measured values are
/// 2.8e-7…5.6e-7 on the synthetic tensor (see the report test), so the bound is
/// roughly ten times the observed drift; an order-of-summation bug lands at
/// 1e-2 and above, which this cannot hide.
const DOWN_TOLERANCE: f64 = 5e-6;
/// Largest accepted relative L2 error of a whole sharded FFN pass against the
/// fully FP64 SwiGLU reference. Wider than [`DOWN_TOLERANCE`] because it also
/// carries the f32 rounding of `gate`, `up` and `silu`; measured 3.6e-7…5.7e-7.
const FULL_TOLERANCE: f64 = 1e-5;

/// xorshift64* with a fixed seed; no `rand` dependency and no host entropy, so
/// two runs on two hosts see the same tensors.
struct Lcg(u64);

impl Lcg {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    /// Uniform in `[-0.5, 0.5)`.
    fn unit(&mut self) -> f32 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        let bits = self.0.wrapping_mul(0x2545_f491_4f6c_dd1d);
        ((bits >> 40) as f32 / (1u32 << 24) as f32) - 0.5
    }

    fn fill(&mut self, len: usize, scale: f32) -> Vec<f32> {
        (0..len).map(|_| self.unit() * scale).collect()
    }
}

/// All tensors of one synthetic FFN plus one input vector.
struct Tensors {
    hidden: usize,
    intermediate: usize,
    gate: Vec<f32>,
    up: Vec<f32>,
    down: Vec<f32>,
    x: Vec<f32>,
}

impl Tensors {
    fn synthetic(hidden: usize, intermediate: usize, seed: u64) -> Self {
        let mut rng = Lcg::new(seed);
        Self {
            hidden,
            intermediate,
            gate: rng.fill(intermediate * hidden, 0.2),
            up: rng.fill(intermediate * hidden, 0.2),
            down: rng.fill(hidden * intermediate, 0.2),
            x: rng.fill(hidden, 2.0),
        }
    }

    fn primary() -> Self {
        Self::synthetic(HIDDEN, INTERMEDIATE, 0x51ed_2701_2026_1224)
    }

    fn ffn(&self) -> Ffn<'_> {
        Ffn::new(
            Matrix::new(self.intermediate as u32, self.hidden as u32, &self.gate)
                .expect("gate shape"),
            Matrix::new(self.intermediate as u32, self.hidden as u32, &self.up).expect("up shape"),
            Matrix::new(self.hidden as u32, self.intermediate as u32, &self.down)
                .expect("down shape"),
        )
        .expect("ffn shape")
    }

    /// `gate` and `up` rows `[start, end)` as the engine sees them.
    fn gate_block(&self, start: usize, end: usize) -> Matrix<'_> {
        Matrix::new(
            (end - start) as u32,
            self.hidden as u32,
            &self.gate[start * self.hidden..end * self.hidden],
        )
        .expect("gate block")
    }

    fn up_block(&self, start: usize, end: usize) -> Matrix<'_> {
        Matrix::new(
            (end - start) as u32,
            self.hidden as u32,
            &self.up[start * self.hidden..end * self.hidden],
        )
        .expect("up block")
    }
}

/// FP64 accumulation of `down * act` from the f32 operands the sharded pass
/// actually used. Isolates order-of-summation error from rounding of `act`.
fn fp64_down(down: &[f32], act: &[f32], hidden: usize) -> Vec<f64> {
    let intermediate = act.len();
    (0..hidden)
        .map(|row| {
            let block = &down[row * intermediate..(row + 1) * intermediate];
            block
                .iter()
                .zip(act)
                .map(|(w, h)| f64::from(*w) * f64::from(*h))
                .sum()
        })
        .collect()
}

/// Whole SwiGLU pass in FP64 over the same f32 weights and input. This is the
/// end-to-end oracle: it never sees a shard and never sums in f32.
fn fp64_ffn(t: &Tensors) -> Vec<f64> {
    let act: Vec<f64> = (0..t.intermediate)
        .map(|row| {
            let gate = (0..t.hidden)
                .map(|col| f64::from(t.gate[row * t.hidden + col]) * f64::from(t.x[col]))
                .sum::<f64>();
            let up = (0..t.hidden)
                .map(|col| f64::from(t.up[row * t.hidden + col]) * f64::from(t.x[col]))
                .sum::<f64>();
            gate / (1.0 + (-gate).exp()) * up
        })
        .collect();
    (0..t.hidden)
        .map(|row| {
            let block = &t.down[row * t.intermediate..(row + 1) * t.intermediate];
            block.iter().zip(&act).map(|(w, h)| f64::from(*w) * h).sum()
        })
        .collect()
}

/// `||a - b|| / ||b||` with the differences squared in f64.
fn relative_l2(a: &[f64], b: &[f64]) -> f64 {
    assert_eq!(a.len(), b.len());
    let diff: f64 = a.iter().zip(b).map(|(a, b)| (a - b) * (a - b)).sum();
    let norm: f64 = b.iter().map(|b| b * b).sum();
    assert!(norm > 0.0, "reference norm must be nonzero");
    (diff / norm).sqrt()
}

fn widen(values: &[f32]) -> Vec<f64> {
    values.iter().map(|v| f64::from(*v)).collect()
}

/// FNV-1a 64 over the bit patterns, so "bitwise equal" can be stated as one
/// digest per shard count as well as per element.
fn digest(values: &[f32]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for value in values {
        for byte in value.to_bits().to_le_bytes() {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    hash
}

#[test]
fn split_tiles_the_intermediate_range() {
    let tensors = Tensors::primary();
    let ffn = tensors.ffn();
    assert_eq!(ffn.hidden(), HIDDEN);
    assert_eq!(ffn.intermediate(), INTERMEDIATE);

    for shards in [1usize, 2, 4] {
        let parts = ffn.split(shards, BANK).expect("whole-bank split");
        assert_eq!(parts.len(), shards);
        assert_eq!(parts[0].range().start, 0);
        assert_eq!(parts[shards - 1].range().end, INTERMEDIATE);
        for (index, part) in parts.iter().enumerate() {
            assert_eq!(part.index(), index, "shard order");
            assert_eq!(part.len(), INTERMEDIATE / shards);
            assert_eq!(part.len() % BANK, 0, "whole banks per shard");
            assert!(!part.is_empty());
            if index > 0 {
                assert_eq!(parts[index - 1].range().end, part.range().start);
            }
        }
        ffn.check_partition(&parts).expect("partition validates");
    }

    // Per-shard quantum is a boundary rule, not a rounding detail.
    assert!(ffn.split(8, BANK).is_err(), "128 values is not a bank");
    assert_eq!(ffn.split(8, 1).expect("quantum 1 allows halves").len(), 8);
    assert!(ffn.split(3, 1).is_err(), "1024 does not divide by 3");
    assert!(ffn.split(0, BANK).is_err(), "zero shards");
    assert!(ffn.split(1, 0).is_err(), "zero quantum");

    // Equal whole-bank splits where the bank count allows them.
    let parts = ffn.split_banks(4).expect("four banks into four");
    assert_eq!(parts.len(), 4);
    assert!(parts.iter().all(|part| part.len() == BANK));
    assert!(ffn.split_banks(0).is_err(), "zero shards");
    assert!(ffn.split_banks(5).is_err(), "more shards than banks");
}

#[test]
fn uneven_whole_bank_split_covers_the_glimmer_bank_count() {
    let intermediate = GLIMMER_BANKS * BANK;
    let tensors = Tensors::synthetic(HIDDEN, intermediate, 0x1a2b_3c4d_5e6f_2026);
    let ffn = tensors.ffn();
    assert_eq!(ffn.intermediate(), 19_968);

    // 78 banks cannot be split four ways evenly; split_banks gives 20/20/19/19.
    assert!(
        ffn.split(4, BANK).is_err(),
        "78 banks do not divide by four"
    );
    let parts = ffn.split_banks(4).expect("uneven whole-bank split");
    ffn.check_partition(&parts).expect("uneven partition tiles");
    let widths: Vec<usize> = parts.iter().map(|part| part.len() / BANK).collect();
    assert_eq!(widths, vec![20, 20, 19, 19]);
    assert_eq!(
        parts.iter().map(|part| part.len()).sum::<usize>(),
        intermediate
    );

    // The uneven split is still exact on gate/up and inside the down bound.
    let one = ffn.forward(&tensors.x, 1, BANK).expect("1-way");
    let uneven = ffn.forward_shards(&tensors.x, &parts).expect("uneven pass");
    assert_eq!(uneven.partials, 4);
    assert_eq!(digest(&uneven.gate), digest(&one.gate));
    assert_eq!(digest(&uneven.up), digest(&one.up));
    let reference = fp64_down(&tensors.down, &one.act, HIDDEN);
    let error = relative_l2(&widen(&uneven.out), &reference);
    assert!(
        error <= DOWN_TOLERANCE,
        "uneven down error {error:e} exceeds {DOWN_TOLERANCE:e}"
    );
    let one_error = relative_l2(&widen(&one.out), &reference);
    assert!(
        one_error <= DOWN_TOLERANCE,
        "1-way down error {one_error:e} exceeds {DOWN_TOLERANCE:e}"
    );
}

#[test]
fn gate_and_up_are_bitwise_across_shard_counts() {
    let tensors = Tensors::primary();
    let ffn = tensors.ffn();
    let one = ffn.forward(&tensors.x, 1, BANK).expect("1-way");
    assert_eq!(one.partials, 1);

    for shards in [2usize, 4] {
        let many = ffn.forward(&tensors.x, shards, BANK).expect("n-way");
        assert_eq!(many.partials, shards);
        assert_eq!(many.gate.len(), INTERMEDIATE);
        assert_eq!(many.up.len(), INTERMEDIATE);
        assert_eq!(
            digest(&many.gate),
            digest(&one.gate),
            "{shards}-way gate differs from 1-way"
        );
        assert_eq!(
            digest(&many.up),
            digest(&one.up),
            "{shards}-way up differs from 1-way"
        );
        assert_eq!(digest(&many.act), digest(&one.act), "activation differs");
        for (element, (many, one)) in many.gate.iter().zip(&one.gate).enumerate() {
            assert_eq!(
                many.to_bits(),
                one.to_bits(),
                "{shards}-way gate element {element}"
            );
        }
        for (element, (many, one)) in many.up.iter().zip(&one.up).enumerate() {
            assert_eq!(
                many.to_bits(),
                one.to_bits(),
                "{shards}-way up element {element}"
            );
        }
        for (element, (many, one)) in many.act.iter().zip(&one.act).enumerate() {
            assert_eq!(
                many.to_bits(),
                one.to_bits(),
                "{shards}-way act element {element}"
            );
        }
    }
}

#[test]
fn shard_gate_up_is_the_engine_projection_of_its_own_rows() {
    let tensors = Tensors::primary();
    let ffn = tensors.ffn();
    let whole = ffn.forward(&tensors.x, 1, BANK).expect("1-way");

    for shard in ffn.split(4, BANK).expect("4-way") {
        let range = shard.range();
        // The unsharded engine path over exactly these rows.
        let gate_expected = Cpu
            .matvec(tensors.gate_block(range.start, range.end), &tensors.x)
            .expect("cpu gate");
        let up_expected = Cpu
            .matvec(tensors.up_block(range.start, range.end), &tensors.x)
            .expect("cpu up");

        let (gate, up) = ffn.gate_up(&tensors.x, shard).expect("shard gate_up");
        assert_eq!(digest(&gate), digest(&gate_expected), "shard gate rows");
        assert_eq!(digest(&up), digest(&up_expected), "shard up rows");
        // And the assembled pass carries the same bits at the same offsets.
        assert_eq!(digest(&whole.gate[range.clone()]), digest(&gate));
        assert_eq!(digest(&whole.up[range]), digest(&up));

        for (offset, ((gate, up), act)) in gate
            .iter()
            .zip(&up)
            .zip(ffn.activation(&tensors.x, shard).expect("activation"))
            .enumerate()
        {
            assert_eq!(
                act.to_bits(),
                (silu(*gate) * *up).to_bits(),
                "activation element {offset} of shard {}",
                shard.index()
            );
        }
    }
}

#[test]
fn down_matches_fp64_accumulation_within_tolerance() {
    let tensors = Tensors::primary();
    let ffn = tensors.ffn();
    let one = ffn.forward(&tensors.x, 1, BANK).expect("1-way");
    let reference = fp64_down(&tensors.down, &one.act, HIDDEN);
    let one_error = relative_l2(&widen(&one.out), &reference);
    assert!(
        one_error <= DOWN_TOLERANCE,
        "1-way down error {one_error:e} exceeds {DOWN_TOLERANCE:e}"
    );

    for shards in [2usize, 4] {
        let many = ffn.forward(&tensors.x, shards, BANK).expect("n-way");
        // The activation is bitwise the same input the oracle consumed.
        assert_eq!(digest(&many.act), digest(&one.act));
        let error = relative_l2(&widen(&many.out), &reference);
        assert!(
            error <= DOWN_TOLERANCE,
            "{shards}-way down error {error:e} exceeds {DOWN_TOLERANCE:e}"
        );
    }
}

#[test]
fn whole_ffn_matches_the_fp64_reference_within_tolerance() {
    let tensors = Tensors::primary();
    let ffn = tensors.ffn();
    let reference = fp64_ffn(&tensors);
    for shards in [1usize, 2, 4] {
        let pass = ffn.forward(&tensors.x, shards, BANK).expect("pass");
        let error = relative_l2(&widen(&pass.out), &reference);
        assert!(
            error <= FULL_TOLERANCE,
            "{shards}-way FFN error {error:e} exceeds {FULL_TOLERANCE:e}"
        );
        assert!(pass.out.iter().all(|v| v.is_finite()));
    }
}

#[test]
fn repeated_passes_are_bitwise_stable() {
    let tensors = Tensors::primary();
    let ffn = tensors.ffn();
    for shards in [1usize, 2, 4] {
        let first = ffn.forward(&tensors.x, shards, BANK).expect("first");
        let second = ffn.forward(&tensors.x, shards, BANK).expect("second");
        assert_eq!(digest(&first.gate), digest(&second.gate));
        assert_eq!(digest(&first.up), digest(&second.up));
        assert_eq!(digest(&first.act), digest(&second.act));
        assert_eq!(digest(&first.out), digest(&second.out));
    }
}

#[test]
fn malformed_shapes_and_partitions_are_rejected() {
    let tensors = Tensors::primary();
    let ffn = tensors.ffn();
    let parts = ffn.split(4, BANK).expect("4-way");
    let gate = tensors.gate_block(0, INTERMEDIATE);
    let down = Matrix::new(HIDDEN as u32, INTERMEDIATE as u32, &tensors.down).unwrap();

    // Shape contract at construction.
    let up_short = Matrix::new(
        INTERMEDIATE as u32 - 1,
        HIDDEN as u32,
        &tensors.up[..(INTERMEDIATE - 1) * HIDDEN],
    )
    .unwrap();
    assert!(
        Ffn::new(gate, up_short, down).is_err(),
        "gate/up rows mismatch"
    );
    let up_narrow = Matrix::new(
        INTERMEDIATE as u32,
        HIDDEN as u32 - 1,
        &tensors.up[..INTERMEDIATE * (HIDDEN - 1)],
    )
    .unwrap();
    assert!(
        Ffn::new(gate, up_narrow, down).is_err(),
        "gate/up columns mismatch"
    );
    let down_narrow = Matrix::new(
        HIDDEN as u32,
        INTERMEDIATE as u32 - 1,
        &tensors.down[..HIDDEN * (INTERMEDIATE - 1)],
    )
    .unwrap();
    assert!(
        Ffn::new(gate, gate, down_narrow).is_err(),
        "down columns mismatch"
    );
    let down_tall = Matrix::new(
        HIDDEN as u32 - 1,
        INTERMEDIATE as u32,
        &tensors.down[..(HIDDEN - 1) * INTERMEDIATE],
    )
    .unwrap();
    assert!(
        Ffn::new(gate, gate, down_tall).is_err(),
        "down rows mismatch"
    );

    // A partition must tile [0, I) exactly.
    assert!(ffn.check_partition(&[]).is_err(), "empty partition");
    assert!(
        ffn.check_partition(&[parts[0], parts[2], parts[3]])
            .is_err(),
        "gap"
    );
    assert!(
        ffn.check_partition(&[parts[0], parts[0], parts[1]])
            .is_err(),
        "overlap"
    );
    assert!(
        ffn.check_partition(&[parts[0], parts[1], parts[2]])
            .is_err(),
        "does not reach the intermediate size"
    );
    assert!(
        ffn.check_partition(&[parts[1], parts[0], parts[2], parts[3]])
            .is_err(),
        "out of order"
    );

    // An explicit shard must be a non-empty range, and a partition of a smaller
    // FFN does not tile this one.
    assert!(Shard::new(0, 8, 8).is_err(), "empty explicit shard");
    assert!(Shard::new(0, 16, 8).is_err(), "inverted explicit shard");
    let half = Tensors::synthetic(HIDDEN, INTERMEDIATE / 2, 0x00c0_ffee_2026_1224);
    let half_ffn = half.ffn();
    let half_parts = half_ffn.split(2, BANK).expect("half split");
    assert!(
        ffn.check_partition(&half_parts).is_err(),
        "foreign partition"
    );
    assert!(
        ffn.forward_shards(&tensors.x, &half_parts).is_err(),
        "foreign partition is refused by a pass"
    );

    // Input and activation lengths are checked, not assumed.
    assert!(
        ffn.forward(&tensors.x[..HIDDEN - 1], 1, BANK).is_err(),
        "short input"
    );
    assert!(
        ffn.down_partial(&tensors.x, parts[0]).is_err(),
        "activation length"
    );
    let mut out_short = vec![0.0f32; HIDDEN - 1];
    assert!(
        ffn.down_accumulate(&vec![0.0f32; parts[0].len()], parts[0], &mut out_short)
            .is_err(),
        "output length"
    );
}

#[test]
fn report() {
    let tensors = Tensors::primary();
    let ffn = tensors.ffn();
    let reference = fp64_ffn(&tensors);
    let one = ffn.forward(&tensors.x, 1, BANK).expect("1-way");
    let act_reference = fp64_down(&tensors.down, &one.act, HIDDEN);

    eprintln!(
        "synthetic FFN hidden={HIDDEN} intermediate={INTERMEDIATE} bank={BANK} \
         gate_digest={:016x} up_digest={:016x}",
        digest(&one.gate),
        digest(&one.up)
    );
    eprintln!("shards | gate_bits_equal | down_vs_fp64_act | ffn_vs_fp64");
    for shards in [1usize, 2, 4] {
        let pass = ffn.forward(&tensors.x, shards, BANK).expect("pass");
        let gate_equal = pass
            .gate
            .iter()
            .zip(&one.gate)
            .all(|(a, b)| a.to_bits() == b.to_bits())
            && pass
                .up
                .iter()
                .zip(&one.up)
                .all(|(a, b)| a.to_bits() == b.to_bits());
        let down_error = relative_l2(&widen(&pass.out), &act_reference);
        let ffn_error = relative_l2(&widen(&pass.out), &reference);
        eprintln!("{shards:>6} | {gate_equal:>15} | {down_error:>16.3e} | {ffn_error:>11.3e}");
    }
    // The report is evidence, not an assertion; every bound is asserted above.
    assert!(reference.iter().all(|v| v.is_finite()));
}
