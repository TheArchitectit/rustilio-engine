//! Native scalar attention O projection, static ShortConv and residual split.

use std::io::{Read, Seek};

use crate::Result;

use super::attention_precache::convolve;
use super::attention_projection::{LAYERS, Matrix, Q, TAPS};
use super::expert_rows::SCALAR_HIDDEN as H;
use super::lag_stage::NativeScalarLagStage;
use super::{Kind, NativeSourceBinding, NativeTensorReader, invalid};

const BLOCK_SIZE: usize = 6;
const LAGS: usize = TAPS - 1;
const LAST_POSITION: u32 = i32::MAX as u32 - 1;

pub(super) fn supports_tail_profile(config: Option<&serde_json::Value>) -> bool {
    config
        .and_then(|c| c.get("text_config"))
        .and_then(|c| c.get("n_layers_per_attn_res_block"))
        .and_then(serde_json::Value::as_u64)
        == Some(BLOCK_SIZE as u64)
}

/// One staged post-attention result before MLP input mixing. Where a layer
/// starts a block, the caller may append `saved_residual` to its block list.
#[derive(Debug)]
pub struct NativeScalarAttentionTailStep {
    pub position: u32,
    pub output_projection: Vec<f32>,
    pub convolved: Vec<f32>,
    pub current: Vec<f32>,
    pub saved_residual: Option<Vec<f32>>,
}

/// Zero-initialized static attention ShortConv history for one physical-layer
/// visit. This does not map visits or slots or alter a residual-block list.
pub struct NativeScalarAttentionTail<'a, R> {
    reader: &'a mut NativeTensorReader<R>,
    core: NativeScalarAttentionTailCore,
}

pub(super) struct NativeScalarAttentionTailCore {
    source_binding: NativeSourceBinding,
    matrix: Matrix,
    taps: Vec<f32>,
    history: Vec<u16>,
    starts_block: bool,
    position: u32,
}

impl<R: Read + Seek> NativeTensorReader<R> {
    /// Start one isolated visit. A nonzero starting position does not restore
    /// any earlier lags. Both weight descriptors are checked before any read.
    pub fn start_native_scalar_attention_tail(
        &mut self,
        layer: usize,
        first_position: u32,
    ) -> Result<NativeScalarAttentionTail<'_, R>> {
        let core = self.load_native_scalar_attention_tail_core(layer, first_position)?;
        Ok(NativeScalarAttentionTail { reader: self, core })
    }

    pub(super) fn load_native_scalar_attention_tail_core(
        &mut self,
        layer: usize,
        first_position: u32,
    ) -> Result<NativeScalarAttentionTailCore> {
        if !matches!(
            self.index.kind,
            Kind::Text {
                physical_layers: LAYERS,
                ..
            }
        ) || self.index.scalar_attention_profile.is_none()
            || !self.index.scalar_attention_tail_profile
            || layer >= LAYERS
            || first_position > LAST_POSITION
        {
            return Err(invalid(
                "unsupported native attention tail profile, layer or position",
            ));
        }
        let prefix = format!("model.llm.layers.{layer}");
        let matrix = self.projection_matrix_width(&prefix, "wo_ud.weight", H, Q)?;
        let name = format!("{prefix}.attn_sconv.weight");
        if !self.is_exact_f32_tensor(&name, &[H as u64, 1, TAPS as u64], H * TAPS) {
            return Err(invalid("invalid native attention tail static tensor"));
        }
        let taps = self.read_fp32(&name, 0, H * TAPS)?;
        if taps.iter().any(|v| !v.is_finite()) {
            return Err(invalid("non-finite native attention tail static weight"));
        }
        Ok(NativeScalarAttentionTailCore {
            source_binding: self.index.source_binding.clone(),
            matrix,
            taps,
            history: vec![0; LAGS * H],
            starts_block: layer.is_multiple_of(BLOCK_SIZE),
            position: first_position,
        })
    }
}

impl<R: Read + Seek> NativeScalarAttentionTail<'_, R> {
    pub fn next_position(&self) -> u32 {
        self.core.next_position()
    }

    /// Exact BF16 lag bits in `[oldest, middle, newest]` order.
    pub fn history_bf16_bits(&self) -> &[u16] {
        self.core.history_bf16_bits()
    }

    /// Evaluate the next position from attention output and its original
    /// residual. A read or math error leaves the position and lags unchanged.
    pub fn step(
        &mut self,
        attention: &[f32],
        residual: &[f32],
    ) -> Result<NativeScalarAttentionTailStep> {
        Ok(self.prepare(attention, residual)?.commit())
    }

    /// Prepare the output and post-attention lag delta without advancing the session.
    pub fn prepare(
        &mut self,
        attention: &[f32],
        residual: &[f32],
    ) -> Result<NativeScalarLagStage<'_, NativeScalarAttentionTailStep, 1>> {
        self.core.prepare(self.reader, attention, residual)
    }
}

impl NativeScalarAttentionTailCore {
    pub(super) fn next_position(&self) -> u32 {
        self.position
    }
    pub(super) fn history_bf16_bits(&self) -> &[u16] {
        &self.history
    }
    pub(super) fn prepare<R: Read + Seek>(
        &mut self,
        reader: &mut NativeTensorReader<R>,
        attention: &[f32],
        residual: &[f32],
    ) -> Result<NativeScalarLagStage<'_, NativeScalarAttentionTailStep, 1>> {
        self.source_binding.check(&reader.index.source_binding)?;
        if self.position > LAST_POSITION
            || attention.len() != Q
            || residual.len() != H
            || attention.iter().chain(residual).any(|v| !v.is_finite())
        {
            return Err(invalid("invalid native attention tail position or input"));
        }
        let output_projection = reader.project(self.matrix, attention)?;
        let (convolved, newest) =
            convolve::<H>(&output_projection, &self.taps, None, &self.history)?;
        let (current, saved_residual) = if self.starts_block {
            (convolved.clone(), Some(residual.to_vec()))
        } else {
            let current: Vec<_> = residual
                .iter()
                .zip(&convolved)
                .map(|(r, c)| r + c)
                .collect();
            if current.iter().any(|v| !v.is_finite()) {
                return Err(invalid("non-finite native attention tail residual"));
            }
            (current, None)
        };
        let output = NativeScalarAttentionTailStep {
            position: self.position,
            output_projection,
            convolved,
            current,
            saved_residual,
        };
        Ok(NativeScalarLagStage::new(
            output,
            [(&mut self.history, newest)],
            Some(&mut self.position),
        ))
    }
}
