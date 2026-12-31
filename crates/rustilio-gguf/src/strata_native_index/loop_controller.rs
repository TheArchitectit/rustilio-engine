//! Source-bound rank-64 scalar loop control for Inkling-2-Mini core layers.

use std::io::{Read, Seek};

use crate::Result;

use super::attention_projection::LAYERS;
use super::expert_rows::SCALAR_HIDDEN as H;
use super::mlp_boundary::rms_unweighted;
use super::routed_experts::scalar_dense_dot;
use super::{Kind, NativeTensorReader, invalid};

pub(super) const CORE_START: usize = 6;
pub(super) const CORE_END: usize = 18;
const PASSES: usize = 3;
const RANK: usize = 64;

pub(super) fn supports_controller_profile(config: Option<&serde_json::Value>) -> bool {
    config
        .and_then(|c| c.get("text_config"))
        .and_then(|c| c.get("loop_config"))
        .is_some_and(|c| {
            let matches = |key: &str, value: usize| {
                c.get(key).and_then(serde_json::Value::as_u64) == Some(value as u64)
            };
            matches("core_start", CORE_START)
                && matches("core_end", CORE_END)
                && matches("num_passes", PASSES)
                && matches("gate_rank", RANK)
                && c.get("is_varloop").and_then(serde_json::Value::as_bool) == Some(false)
        })
}

/// Select the tagged controller weight family for one pre-normalization input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NativeScalarControllerKind {
    Attention,
    Key,
    Value,
    Mlp,
}

impl NativeScalarControllerKind {
    fn label(self) -> &'static str {
        match self {
            Self::Attention => "attn",
            Self::Key => "k",
            Self::Value => "v",
            Self::Mlp => "mlp",
        }
    }
}

/// Loaded scalar controller weights for one physical core layer and family.
/// Message production, visit order and pass selection remain caller-owned.
pub struct NativeScalarLoopController {
    down: Vec<f32>,
    gain: Vec<f32>,
    forget: Vec<f32>,
}

impl<R: Read + Seek> NativeTensorReader<R> {
    /// Load exactly three tagged F32 matrices after checking all descriptors.
    pub fn load_native_scalar_loop_controller(
        &mut self,
        layer: usize,
        kind: NativeScalarControllerKind,
    ) -> Result<NativeScalarLoopController> {
        if !matches!(
            self.index.kind,
            Kind::Text {
                physical_layers: LAYERS,
                ..
            }
        ) || !self.index.scalar_controller_profile
            || self.index.scalar_attention_profile.is_none()
            || !(CORE_START..CORE_END).contains(&layer)
        {
            return Err(invalid(
                "unsupported native loop controller profile or layer",
            ));
        }
        let prefix = format!("model.llm.layers.{layer}.controllers.{}", kind.label());
        let plans = [
            ("down_weight", RANK, 2 * H),
            ("gain_weight", H, RANK),
            ("forget_weight", H, RANK),
        ]
        .map(|(name, rows, cols)| {
            (
                format!("{prefix}.{name}"),
                [rows as u64, cols as u64],
                rows * cols,
            )
        });
        if plans
            .iter()
            .any(|(name, shape, count)| !self.is_exact_f32_tensor(name, shape, *count))
        {
            return Err(invalid("invalid native loop controller matrix descriptor"));
        }
        let mut weights = Vec::with_capacity(plans.len());
        for (name, _, count) in plans {
            let values = self.read_fp32(&name, 0, count)?;
            if values.iter().any(|x| !x.is_finite()) {
                return Err(invalid("non-finite native loop controller weight"));
            }
            weights.push(values);
        }
        let [down, gain, forget] = weights
            .try_into()
            .expect("exactly three controller matrices");
        Ok(NativeScalarLoopController { down, gain, forget })
    }
}

impl NativeScalarLoopController {
    /// Apply the tagged controller to a caller's current vector and prior-pass
    /// message, retaining neither. The raw vectors feed the final interpolation;
    /// their RMS-normalized versions feed the rank-64 controller projection.
    pub fn eval(&self, current: &[f32], message: &[f32]) -> Result<Vec<f32>> {
        if current.len() != H
            || message.len() != H
            || current.iter().chain(message).any(|x| !x.is_finite())
        {
            return Err(invalid("invalid native loop controller input"));
        }
        let mut normalized = rms_unweighted(current)?;
        normalized.extend(rms_unweighted(message)?);
        let mut gate = [0.0; RANK];
        for (g, row) in gate.iter_mut().zip(self.down.as_chunks::<{ 2 * H }>().0) {
            *g = scalar_dense_dot(row, &normalized);
            if !g.is_finite() {
                return Err(invalid("non-finite native loop controller rank projection"));
            }
        }
        let mut result = Vec::with_capacity(H);
        for (i, (wg, wf)) in self
            .gain
            .as_chunks::<RANK>()
            .0
            .iter()
            .zip(self.forget.as_chunks::<RANK>().0)
            .enumerate()
        {
            let gain = scalar_dense_dot(wg, &gate);
            let forget = scalar_dense_dot(wf, &gate);
            if !gain.is_finite() || !forget.is_finite() {
                return Err(invalid(
                    "non-finite native loop controller gain or forget projection",
                ));
            }
            let value = (1.0 - forget.tanh()) * current[i] + gain.tanh() * message[i];
            if !value.is_finite() {
                return Err(invalid("non-finite native loop controller interpolation"));
            }
            result.push(value);
        }
        Ok(result)
    }
}
