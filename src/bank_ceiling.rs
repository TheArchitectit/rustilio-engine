// spec: recover-cpu-verification-05
//! Per-bank ceiling harness for the dense FFN intermediate activation.
//!
//! A packed dense FFN decodes a bank of `bank` intermediate values (both dense
//! targets use the GGML block quantum of 256 values per bank) and multiplies
//! that bank by `ffn_down`. What a packed engine needs to know before it routes
//! a layer to a device is how coarsely a bank may be represented while the
//! down-projection error stays inside a declared share of the residual stream it
//! is added to. This module answers that question and nothing else.
//!
//! It is pure arithmetic. The caller supplies real residual rows, real
//! intermediate activations and the real `ffn_down` rows; nothing here opens a
//! pack, a device, a driver or a weight download. Activations come from
//! `SmolLM2` today; the dense target packs are `NOT_RUN` until their weights
//! exist locally.

use crate::{Error, Result};

/// Candidate bits per intermediate value, coarsest first. Every step refines the
/// symmetric absmax grid, so each element's error shrinks; the projected error is
/// a signed sum and can move either way at a single step, which is why the report
/// keeps every candidate instead of only the chosen ceiling.
pub const BITS: [u8; 6] = [2, 3, 4, 5, 6, 8];

/// How many prompt positions one run samples. Each sampled position costs
/// `hidden * intermediate` multiplies per candidate width, so the cap keeps a
/// full thirty-layer run to a few seconds on CPU.
pub const MAX_POSITIONS: usize = 16;

/// Per-bank quantization settings plus the residual budget the harness judges
/// against.
#[derive(Clone, Copy, Debug)]
pub struct Config {
    /// Intermediate values per bank. Must be a power of two of at least eight so
    /// a packed bank is a whole number of bytes at every candidate width.
    pub bank: usize,
    /// Largest acceptable `||ffn_down * error|| / ||residual||` at the sampled
    /// positions.
    pub budget: f32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            bank: 256,
            budget: 0.02,
        }
    }
}

impl Config {
    pub fn validate(&self) -> Result<()> {
        if self.bank < 8 || !self.bank.is_power_of_two() {
            return Err(Error::Request(
                "bank quantum must be a power of two of at least eight",
            ));
        }
        if !self.budget.is_finite() || self.budget <= 0.0 {
            return Err(Error::Request(
                "bank ceiling budget must be a positive finite share",
            ));
        }
        Ok(())
    }
}

/// Number of banks a dense FFN of `width` intermediate values needs. The last
/// bank may be partial.
pub fn bank_count(width: usize, bank: usize) -> usize {
    if bank == 0 {
        return 0;
    }
    width.div_ceil(bank)
}

/// Encoded bytes of one whole bank at `bits` per value.
pub fn encoded_bank_bytes(bank: usize, bits: u8) -> usize {
    bank * bits as usize / 8
}

/// Symmetric absmax quantization inside each bank, in place of the real codec.
/// This is the ceiling question, not a bit-exact codec: it asks what error a
/// per-bank scale costs, so the arithmetic stays independent of any one layout.
pub fn quantize(values: &[f32], bank: usize, bits: u8) -> Vec<f32> {
    let qmax = ((1u32 << (bits - 1)) - 1) as f32;
    let mut out = values.to_vec();
    for chunk in out.chunks_mut(bank) {
        let max = chunk.iter().fold(0f32, |m, v| m.max(v.abs()));
        if max == 0.0 {
            continue;
        }
        let step = max / qmax;
        for value in chunk.iter_mut() {
            *value = (*value / step).round() * step;
        }
    }
    out
}

fn norm(values: &[f32]) -> f32 {
    values.iter().map(|v| v * v).sum::<f32>().sqrt()
}

/// `||down * values||` over the residual width.
fn magnitude(down: &[Vec<f32>], values: &[f32]) -> f32 {
    let mut total = 0f32;
    for row in down {
        let mut sum = 0f32;
        for (weight, value) in row.iter().zip(values) {
            sum += weight * value;
        }
        total += sum * sum;
    }
    total.sqrt()
}

/// `||down * error||` over the residual width, where `error` is
/// `reconstructed - original`.
fn project(down: &[Vec<f32>], original: &[f32], reconstructed: &[f32]) -> f32 {
    let mut total = 0f32;
    for row in down {
        let mut sum = 0f32;
        for ((weight, was), now) in row.iter().zip(original).zip(reconstructed) {
            sum += weight * (now - was);
        }
        total += sum * sum;
    }
    total.sqrt()
}

/// Worst bank for one reconstructed row: the bank with the largest summed
/// absolute error.
fn worst_bank(original: &[f32], reconstructed: &[f32], bank: usize) -> usize {
    let mut worst = 0;
    let mut worst_error = -1f32;
    for (index, (was, now)) in original
        .chunks(bank)
        .zip(reconstructed.chunks(bank))
        .enumerate()
    {
        let error: f32 = was.iter().zip(now).map(|(a, b)| (b - a).abs()).sum();
        if error > worst_error {
            worst_error = error;
            worst = index;
        }
    }
    worst
}

/// One layer's worst measured ratio per candidate width.
#[derive(Clone, Debug)]
pub struct LayerRow {
    pub layer: usize,
    pub ratios: [f32; BITS.len()],
    pub worst_bank: [usize; BITS.len()],
    /// `||ffn_down * activation|| / ||residual||` with no quantization at all.
    /// The error ratios above are read against this: a small share of a large
    /// FFN contribution is not the same as a small share of a small one.
    pub exact_ratio: f32,
    pub samples: usize,
}

/// Accumulates per-layer, per-width measurements from real activations.
pub struct Observer {
    config: Config,
    intermediate: usize,
    hidden: usize,
    banks: usize,
    layer: usize,
    rows: Vec<LayerRow>,
}

impl Observer {
    pub fn new(config: Config, layers: usize, intermediate: usize, hidden: usize) -> Result<Self> {
        config.validate()?;
        if layers == 0 || intermediate == 0 || hidden == 0 {
            return Err(Error::Shape(
                "bank ceiling needs a nonzero layer, hidden and intermediate size",
            ));
        }
        let banks = bank_count(intermediate, config.bank);
        Ok(Self {
            config,
            intermediate,
            hidden,
            banks,
            layer: 0,
            rows: (0..layers)
                .map(|layer| LayerRow {
                    layer,
                    ratios: [0.0; BITS.len()],
                    worst_bank: [0; BITS.len()],
                    exact_ratio: 0.0,
                    samples: 0,
                })
                .collect(),
        })
    }

    /// Select the layer the next observation belongs to. Layers are visited in
    /// order; a repeated layer keeps accumulating into the same row.
    pub fn begin_layer(&mut self, layer: usize) -> Result<()> {
        if layer >= self.rows.len() {
            return Err(Error::Shape("bank ceiling layer index out of range"));
        }
        self.layer = layer;
        Ok(())
    }

    /// Observe the final position of the supplied rows. The final prompt token
    /// is the position whose FFN output feeds the router's first decode step, so
    /// one position per prompt keeps the run cheap and comparable.
    pub fn observe_last(
        &mut self,
        residual: &[Vec<f32>],
        activation: &[Vec<f32>],
        down: &[Vec<f32>],
    ) -> Result<()> {
        let layer = self.layer;
        let residual = residual
            .last()
            .ok_or(Error::Shape("bank ceiling needs at least one position"))?;
        let activation = activation.last().ok_or(Error::Shape(
            "bank ceiling needs at least one activation position",
        ))?;
        if residual.len() != self.hidden {
            return Err(Error::Shape(
                "bank ceiling residual width does not match the hidden size",
            ));
        }
        if activation.len() != self.intermediate {
            return Err(Error::Shape(
                "bank ceiling activation width does not match the intermediate size",
            ));
        }
        if down.len() != self.hidden || down.iter().any(|row| row.len() != self.intermediate) {
            return Err(Error::Shape(
                "bank ceiling down-projection shape does not match the FFN",
            ));
        }
        let residual_norm = norm(residual);
        let share = |value: f32| {
            if residual_norm == 0.0 {
                if value == 0.0 { 0.0 } else { f32::INFINITY }
            } else {
                value / residual_norm
            }
        };
        let row = self
            .rows
            .get_mut(layer)
            .ok_or(Error::Shape("bank ceiling layer index out of range"))?;
        let exact = share(magnitude(down, activation));
        if exact > row.exact_ratio {
            row.exact_ratio = exact;
        }
        for (slot, bits) in BITS.iter().copied().enumerate() {
            let reconstructed = quantize(activation, self.config.bank, bits);
            let ratio = share(project(down, activation, &reconstructed));
            if row.samples == 0 || ratio > row.ratios[slot] {
                row.ratios[slot] = ratio;
                row.worst_bank[slot] = worst_bank(activation, &reconstructed, self.config.bank);
            }
        }
        row.samples += 1;
        Ok(())
    }

    /// Finish the run. Every layer must have been observed the same number of
    /// times, so a partial forward can never be read as a ceiling.
    pub fn finish(self) -> Result<Report> {
        if let Some(row) = self.rows.iter().find(|row| row.samples == 0) {
            return Err(Error::Backend(format!(
                "bank ceiling layer {} was never observed",
                row.layer
            )));
        }
        let positions = self.rows[0].samples;
        if let Some(row) = self.rows.iter().find(|row| row.samples != positions) {
            return Err(Error::Backend(format!(
                "bank ceiling layer {} saw {} positions, layer 0 saw {positions}",
                row.layer, row.samples
            )));
        }
        if let Some(row) = self
            .rows
            .iter()
            .find(|row| !row.exact_ratio.is_finite() || row.ratios.iter().any(|r| !r.is_finite()))
        {
            return Err(Error::Backend(format!(
                "bank ceiling layer {} measured a non-finite ratio",
                row.layer
            )));
        }
        Ok(Report {
            config: self.config,
            intermediate: self.intermediate,
            hidden: self.hidden,
            banks: self.banks,
            positions,
            rows: self.rows,
        })
    }
}

/// A complete measurement over one supplied pack and prompt set.
#[derive(Clone, Debug)]
pub struct Report {
    pub config: Config,
    pub intermediate: usize,
    pub hidden: usize,
    pub banks: usize,
    pub positions: usize,
    pub rows: Vec<LayerRow>,
}

impl Report {
    pub fn layers(&self) -> usize {
        self.rows.len()
    }

    pub fn fp32_bank_bytes(&self) -> usize {
        self.config.bank * 4
    }

    pub fn encoded_bank_bytes(&self, bits: u8) -> usize {
        encoded_bank_bytes(self.config.bank, bits)
    }

    /// Largest measured ratio over all layers at one width.
    pub fn ratio_at(&self, bits: u8) -> Option<f32> {
        let slot = BITS.iter().position(|&candidate| candidate == bits)?;
        self.rows
            .iter()
            .map(|row| row.ratios[slot])
            .fold(None, |worst: Option<f32>, ratio| {
                Some(worst.map_or(ratio, |worst| worst.max(ratio)))
            })
    }

    /// The coarsest width that holds the declared budget on every layer, or
    /// `None` when even the finest candidate width does not.
    pub fn ceiling_bits(&self) -> Option<u8> {
        BITS.into_iter().find(|&bits| {
            self.ratio_at(bits)
                .is_some_and(|ratio| ratio <= self.config.budget)
        })
    }

    /// Whether any candidate width holds the declared budget. A missing ceiling
    /// is a measurement, not a harness failure: it says the coarsest bank this
    /// report can offer is already outside the budget.
    pub fn budget_met(&self) -> bool {
        self.ceiling_bits().is_some()
    }

    /// The layer with the largest ratio at the finest candidate width, which is
    /// the layer that decides the ceiling in practice.
    pub fn deciding_layer(&self) -> Option<usize> {
        let slot = BITS.len() - 1;
        self.rows
            .iter()
            .max_by(|a, b| {
                a.ratios[slot]
                    .partial_cmp(&b.ratios[slot])
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|row| row.layer)
    }
}
