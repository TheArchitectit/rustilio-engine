// spec: recover-packed-dense-07
//! Dense FFN row-shard operator for the SwiGLU trunk both dense targets use.
//!
//! Queue item 34. A dense FFN is `down(silu(gate(x)) * up(x))` with
//! `gate/up: [intermediate, hidden]` and `down: [hidden, intermediate]`
//! (`docs/history/dense-targets.md`, both packs are row-major with the
//! intermediate dimension on `gate`'s row axis and `down`'s column axis).
//!
//! Splitting the *intermediate* dimension into `n` contiguous shards gives every
//! shard the same slice of all three tensors: `gate` rows `[start, end)`, `up`
//! rows `[start, end)` and `down` columns `[start, end)`. That split has two
//! distinct error properties, and this module is built to keep them separate:
//!
//! - **`gate` and `up` are exact.** Each intermediate value is produced by
//!   exactly one shard, from that row's own left-to-right dot product over the
//!   same input, so every shard count emits the *same bits* as the unsharded
//!   projection. [`Ffn::gate_up`] delegates to the engine's own [`Cpu`]
//!   projection on the shard's row block, so this is structural, not luck.
//! - **`down` is an order-of-summation change.** `down[o] = sum_j h[j] *
//!   w[o][j]` becomes `sum_k partial_k`, so the f32 result drifts from a
//!   straight left-to-right sum and from the FP64 reference. The drift is
//!   bounded and measured, never assumed: the gate in
//!   `tests/ffn_row_shard.rs` checks the sharded result against an independent
//!   FP64 accumulation of the same f32 activation.
//!
//! Shard boundaries default to whole GGML banks ([`BANK`] intermediate values),
//! because a packed engine decodes a bank at a time and a shard boundary inside
//! a block would force two decoders over one block.
//!
//! Everything here is pure arithmetic on caller-supplied slices: no pack is
//! opened, no device, no driver, no weight download, and the only activations
//! used by the tests are synthetic.

use crate::{Backend, Cpu, Error, Matrix, Result};

/// Intermediate values per GGML bank. Both dense targets use 256
/// (`docs/history/dense-targets.md`: 78 banks for Glimmer, 68 for Qwen), and
/// 256 is the block length of Q2_K/Q3_K/Q4_K and of the IQ series.
pub const BANK: usize = 256;

/// One contiguous slice of the intermediate dimension. A shard owns the same
/// index range in `gate` rows, `up` rows and `down` columns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shard {
    index: usize,
    start: usize,
    end: usize,
}

impl Shard {
    /// Build an explicit shard range. [`Ffn::check_partition`] is what validates
    /// how shards combine; this only rejects an empty or inverted range, because
    /// targets differ in bank count (78 and 68) and an even split is not always
    /// expressible there.
    pub fn new(index: usize, start: usize, end: usize) -> Result<Self> {
        if start >= end {
            return Err(Error::Shape("shard range must be non-empty"));
        }
        Ok(Self { index, start, end })
    }

    /// Position of this shard in its partition.
    pub fn index(self) -> usize {
        self.index
    }

    /// Half-open intermediate range this shard owns.
    pub fn range(self) -> core::ops::Range<usize> {
        self.start..self.end
    }

    /// Intermediate values this shard owns.
    pub fn len(self) -> usize {
        self.end - self.start
    }

    /// No intermediate value at all. [`Ffn::check_partition`] rejects these.
    pub fn is_empty(self) -> bool {
        self.start == self.end
    }
}

/// The output of one FFN pass. `gate`, `up` and `act` have one entry per
/// intermediate value; `out` has one entry per hidden value.
#[derive(Clone, Debug)]
pub struct Forward {
    pub gate: Vec<f32>,
    pub up: Vec<f32>,
    /// `silu(gate) * up`, the value `down` consumes.
    pub act: Vec<f32>,
    pub out: Vec<f32>,
    /// Down partials summed, i.e. the shard count this pass used.
    pub partials: usize,
}

/// One dense SwiGLU FFN bound to caller-owned weights.
///
/// Shape contract, checked once at [`Ffn::new`]: `gate` and `up` share
/// `[intermediate, hidden]`, `down` is `[hidden, intermediate]`.
#[derive(Clone, Copy)]
pub struct Ffn<'a> {
    gate: Matrix<'a>,
    up: Matrix<'a>,
    down: Matrix<'a>,
}

impl<'a> Ffn<'a> {
    pub fn new(gate: Matrix<'a>, up: Matrix<'a>, down: Matrix<'a>) -> Result<Self> {
        if gate.rows() != up.rows() || gate.cols() != up.cols() {
            return Err(Error::Shape("gate and up must share their shape"));
        }
        if down.cols() != gate.rows() {
            return Err(Error::Shape(
                "down columns must equal the intermediate size",
            ));
        }
        if down.rows() != gate.cols() {
            return Err(Error::Shape("down rows must equal the hidden size"));
        }
        Ok(Self { gate, up, down })
    }

    /// Hidden width `H`.
    pub fn hidden(&self) -> usize {
        self.gate.cols() as usize
    }

    /// Intermediate width `I`.
    pub fn intermediate(&self) -> usize {
        self.gate.rows() as usize
    }

    /// Split `I` into exactly `shards` equal parts, each a whole number of
    /// `quantum` values. Both conditions are hard requirements: a partial shard
    /// or a shard boundary inside a bank is a modelling error, not a rounding
    /// detail, so it fails instead of being rounded away.
    pub fn split(&self, shards: usize, quantum: usize) -> Result<Vec<Shard>> {
        if shards == 0 {
            return Err(Error::Request("shard count must be nonzero"));
        }
        if quantum == 0 {
            return Err(Error::Request("shard quantum must be nonzero"));
        }
        let total = self.intermediate();
        if !total.is_multiple_of(shards) {
            return Err(Error::Shape(
                "intermediate size must divide into equal shards",
            ));
        }
        let len = total / shards;
        if !len.is_multiple_of(quantum) {
            return Err(Error::Shape("shard length must be a whole number of banks"));
        }
        Ok((0..shards)
            .map(|index| Shard {
                index,
                start: index * len,
                end: (index + 1) * len,
            })
            .collect())
    }

    /// Split `I` into equal whole-bank parts when the bank count allows it, else
    /// the smallest imbalance of whole banks: the first `I / BANK % shards`
    /// shards get one bank more. Both dense targets have an intermediate size
    /// that is a whole number of banks but not always divisible by the shard
    /// count (Glimmer: 78 banks, Qwen: 68 banks), so four ways is only legal for
    /// Qwen as an equal split.
    pub fn split_banks(&self, shards: usize) -> Result<Vec<Shard>> {
        if shards == 0 {
            return Err(Error::Request("shard count must be nonzero"));
        }
        let banks = self.intermediate() / BANK;
        if banks == 0 || !self.intermediate().is_multiple_of(BANK) {
            return Err(Error::Shape("intermediate size must be whole banks"));
        }
        if shards > banks {
            return Err(Error::Shape("each shard must own at least one bank"));
        }
        let extra = banks % shards;
        let base = banks / shards;
        let mut parts = Vec::with_capacity(shards);
        let mut start = 0usize;
        for index in 0..shards {
            let width = (base + usize::from(index < extra)) * BANK;
            parts.push(Shard::new(index, start, start + width)?);
            start += width;
        }
        Ok(parts)
    }

    /// Validate an explicit partition: indices in order, non-empty, tiling
    /// `[0, I)` with no gap, no overlap and no value outside the range.
    pub fn check_partition(&self, shards: &[Shard]) -> Result<()> {
        if shards.is_empty() {
            return Err(Error::Request("partition must hold at least one shard"));
        }
        let mut next = 0usize;
        for (index, shard) in shards.iter().enumerate() {
            if shard.index != index {
                return Err(Error::Request("shard indices must match their order"));
            }
            if shard.start != next {
                return Err(Error::Shape(
                    "shards must tile the intermediate range without gaps or overlap",
                ));
            }
            if shard.is_empty() {
                return Err(Error::Shape("shards must not be empty"));
            }
            next = shard.end;
        }
        if next != self.intermediate() {
            return Err(Error::Shape("partition must end at the intermediate size"));
        }
        Ok(())
    }

    /// `gate` and `up` rows for one shard. Each row is the engine's own
    /// left-to-right [`Cpu`] projection over that row, so the values are
    /// bitwise independent of the shard count.
    pub fn gate_up(&self, x: &[f32], shard: Shard) -> Result<(Vec<f32>, Vec<f32>)> {
        self.check_shard(shard)?;
        self.gate.check_input(x)?;
        let gate = Cpu.matvec(self.row_block(self.gate, shard)?, x)?;
        let up = Cpu.matvec(self.row_block(self.up, shard)?, x)?;
        Ok((gate, up))
    }

    /// `silu(gate) * up` for one shard, in shard order.
    pub fn activation(&self, x: &[f32], shard: Shard) -> Result<Vec<f32>> {
        let (gate, up) = self.gate_up(x, shard)?;
        Ok(gate
            .iter()
            .zip(&up)
            .map(|(gate, up)| silu(*gate) * *up)
            .collect())
    }

    /// One `down` partial: the hidden vector contributed by this shard's
    /// intermediate columns. Callers sum partials in shard order; that sum is
    /// the only place a shard count changes the f32 result.
    pub fn down_partial(&self, act: &[f32], shard: Shard) -> Result<Vec<f32>> {
        let mut out = vec![0.0f32; self.hidden()];
        self.down_accumulate(act, shard, &mut out)?;
        Ok(out)
    }

    /// Add one shard's `down` contribution into `out`. This is the allocation
    /// free form of [`Ffn::down_partial`] and sums identically.
    pub fn down_accumulate(&self, act: &[f32], shard: Shard, out: &mut [f32]) -> Result<()> {
        self.check_shard(shard)?;
        if act.len() != shard.len() {
            return Err(Error::Shape(
                "activation length must equal the shard length",
            ));
        }
        if out.len() != self.hidden() {
            return Err(Error::Shape("output length must equal the hidden size"));
        }
        let cols = self.intermediate();
        let weights = self.down.data();
        for (row, slot) in out.iter_mut().enumerate() {
            let block = &weights[row * cols + shard.start..row * cols + shard.end];
            *slot += block.iter().zip(act).fold(0.0, |sum, (w, h)| sum + w * h);
        }
        Ok(())
    }

    /// One whole FFN pass over an explicit partition. The weights are never
    /// gathered: each shard reads only its own rows and columns.
    pub fn forward_shards(&self, x: &[f32], shards: &[Shard]) -> Result<Forward> {
        self.check_partition(shards)?;
        self.gate.check_input(x)?;
        let mut gate = vec![0.0f32; self.intermediate()];
        let mut up = vec![0.0f32; self.intermediate()];
        let mut act = vec![0.0f32; self.intermediate()];
        let mut out = vec![0.0f32; self.hidden()];
        for shard in shards {
            let (shard_gate, shard_up) = self.gate_up(x, *shard)?;
            let range = shard.range();
            gate[range.clone()].copy_from_slice(&shard_gate);
            up[range.clone()].copy_from_slice(&shard_up);
            for (slot, (g, u)) in act[range.clone()]
                .iter_mut()
                .zip(shard_gate.iter().zip(&shard_up))
            {
                *slot = silu(*g) * *u;
            }
            self.down_accumulate(&act[range], *shard, &mut out)?;
        }
        Ok(Forward {
            gate,
            up,
            act,
            out,
            partials: shards.len(),
        })
    }

    /// Split into `shards` parts of `quantum` values and run one pass.
    pub fn forward(&self, x: &[f32], shards: usize, quantum: usize) -> Result<Forward> {
        let parts = self.split(shards, quantum)?;
        self.forward_shards(x, &parts)
    }

    fn check_shard(&self, shard: Shard) -> Result<()> {
        if shard.start > shard.end || shard.end > self.intermediate() {
            return Err(Error::Shape(
                "shard range must fall inside the intermediate size",
            ));
        }
        Ok(())
    }

    fn row_block(&self, weights: Matrix<'a>, shard: Shard) -> Result<Matrix<'a>> {
        let cols = weights.cols() as usize;
        let data = &weights.data()[shard.start * cols..shard.end * cols];
        Matrix::new(shard.len() as u32, weights.cols(), data)
    }
}

/// SiLU exactly as the GGML reference spells it (`x / (1 + exp(-x))`), in f32.
/// A shard count cannot change this value: it sees the same bitwise `gate`
/// argument either way.
pub fn silu(x: f32) -> f32 {
    x / (1.0 + (-x).exp())
}
