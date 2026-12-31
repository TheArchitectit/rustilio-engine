//! One bounded native top-eight CPU routed token with a caller-supplied input.

use std::io::{Read, Seek};

use crate::Result;

use super::expert_rows::{SCALAR_HIDDEN as HIDDEN, SCALAR_INTERMEDIATE as INTER};
use super::{Kind, NativeTensorReader, invalid};
const EXPERTS: usize = 128;
const TOP_K: usize = 8;
const ROUTE_SCALE: f32 = 8.0;

/// Fixed tagged CPU router profile, not a default for missing manifest claims.
pub(super) fn supports_router_profile(config: Option<&serde_json::Value>) -> bool {
    config.and_then(|c| c.get("text_config")).is_some_and(|tc| {
        let uint = |key| tc.get(key).and_then(serde_json::Value::as_u64);
        let number = |key| tc.get(key).and_then(serde_json::Value::as_f64);
        uint("num_experts_per_tok") == Some(TOP_K as u64)
            && uint("n_routed_experts") == Some(EXPERTS as u64)
            && uint("n_shared_experts") == Some(0)
            && number("route_scale") == Some(f64::from(ROUTE_SCALE))
    })
}

/// Single native layer's scalar MLP result, before post-MLP ShortConv and residual.
#[derive(Debug)]
pub struct NativeRoutedExpertOutput {
    /// Router projection by local expert ID, before sigmoid and bias.
    pub logits: Vec<f32>,
    /// Selected local IDs and route-scaled weights, in ascending ID scatter order.
    /// Each weight is `p * (8 / (rank_order_sum(p) + 1e-20))` for unbiased
    /// sigmoid probability `p`; all eight can be zero after underflow.
    pub selected: Vec<(u16, f32)>,
    /// Weighted outputs reduced in ascending local expert ID order.
    pub values: Vec<f32>,
}

impl<R: Read + Seek> NativeTensorReader<R> {
    /// Run bounded tagged scalar CPU routing, expert evaluation and reduction
    /// for one pre-normalized caller-supplied native Inkling-2-Mini vector.
    /// Requests only the layer's F32 router weight and bias, then one complete
    /// body per selected supported expert (SF4, MX8, or S2_K through S5_K).
    /// One logical span per tensor/body at
    /// the supplied reader; adapters may short-fill or read ahead. No result is
    /// returned unless all selected experts and the reduction succeed. Does
    /// not run normalization, post-MLP ShortConv, residual or the model graph.
    /// The bit comparison covers the sampled accepted scalar inputs, not the
    /// tagged backend's behavior on non-finite logits, scores or reductions.
    pub fn eval_native_routed_experts_scalar_fp32(
        &mut self,
        physical_layer: usize,
        input: &[f32],
    ) -> Result<NativeRoutedExpertOutput> {
        if input.len() != HIDDEN || input.iter().any(|v| !v.is_finite()) {
            return Err(invalid(
                "native scalar routing requires a finite full hidden vector",
            ));
        }
        let (weight_name, bias_name) = self.checked_routing_tensors(physical_layer)?;
        let weight = self.read_fp32(&weight_name, 0, EXPERTS * HIDDEN)?;
        let bias = self.read_fp32(&bias_name, 0, EXPERTS)?;
        let logits: Vec<_> = weight
            .as_chunks::<HIDDEN>()
            .0
            .iter()
            .map(|row| scalar_logit(input, row))
            .collect();
        let selected = select(&logits, &bias)?;
        let plans = selected
            .iter()
            .map(|&(id, _)| self.scalar_expert_plan(physical_layer, id))
            .collect::<Result<Vec<_>>>()?;
        let mut values = vec![0.0; HIDDEN];
        for (plan, &(_, scale)) in plans.iter().zip(&selected) {
            let output = self.eval_planned_scalar_expert(plan, input)?;
            for (sum, val) in values.iter_mut().zip(output) {
                *sum += val * scale;
            }
            if values.iter().any(|x| !x.is_finite()) {
                return Err(invalid("non-finite native scalar expert reduction"));
            }
        }
        Ok(NativeRoutedExpertOutput {
            logits,
            selected,
            values,
        })
    }
    pub(super) fn checked_routing_tensors(
        &self,
        physical_layer: usize,
    ) -> Result<(String, String)> {
        let Kind::Text {
            physical_layers,
            experts_per_layer,
            ..
        } = &self.index.kind
        else {
            return Err(invalid("native scalar routing requires a text pack"));
        };
        if physical_layer >= *physical_layers
            || *experts_per_layer != EXPERTS
            || self.index.expert_geometry != Some((HIDDEN as u64, INTER))
            || !self.index.scalar_router_profile
        {
            return Err(invalid("unsupported native scalar routing geometry"));
        }
        let prefix = format!("model.llm.layers.{physical_layer}.mlp.gate");
        let weight_name = format!("{prefix}.weight");
        let bias_name = format!("{prefix}.bias");
        for (name, shape, n) in [
            (
                &weight_name,
                &[EXPERTS as u64, HIDDEN as u64][..],
                EXPERTS * HIDDEN,
            ),
            (&bias_name, &[EXPERTS as u64][..], EXPERTS),
        ] {
            if !self.is_exact_f32_tensor(name, shape, n) {
                return Err(invalid("missing or invalid native F32 router tensor"));
            }
        }
        Ok((weight_name, bias_name))
    }
}

fn scalar_logit(x: &[f32], weight: &[f32]) -> f32 {
    // Tagged scalar router matmul adds a zero bias; the correction bias
    // applies to the sigmoid scores, not to the logits.
    scalar_dense_dot(x, weight) + 0.0
}

pub(super) fn scalar_dense_dot(x: &[f32], weight: &[f32]) -> f32 {
    let mut lanes = [0.0; 4];
    for (a, b) in x.as_chunks::<4>().0.iter().zip(weight.as_chunks::<4>().0) {
        for i in 0..4 {
            lanes[i] += a[i] * b[i];
        }
    }
    (lanes[0] + lanes[1]) + (lanes[2] + lanes[3])
}

fn select(logits: &[f32], bias: &[f32]) -> Result<Vec<(u16, f32)>> {
    if logits.len() != EXPERTS || bias.len() != EXPERTS {
        return Err(invalid("invalid native scalar router vector dimensions"));
    }
    let mut ranked = Vec::with_capacity(EXPERTS);
    for (i, (&logit, &bias)) in logits.iter().zip(bias).enumerate() {
        let p = 1.0 / (1.0 + (-logit).exp());
        let score = p + bias;
        if !logit.is_finite() || !score.is_finite() {
            return Err(invalid("non-finite native scalar router logits or scores"));
        }
        ranked.push((i as u16, p, score));
    }
    ranked.sort_unstable_by(|a, b| {
        if a.2 == b.2 {
            a.0.cmp(&b.0)
        } else {
            b.2.total_cmp(&a.2)
        }
    });
    ranked.truncate(TOP_K);
    let mut sum = 0.0;
    for &(_, p, _) in &ranked {
        sum += p;
    }
    let scale = ROUTE_SCALE / (sum + 1e-20);
    ranked.sort_unstable_by_key(|x| x.0);
    Ok(ranked
        .into_iter()
        .map(|(id, p, _)| (id, p * scale))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scalar_router_manifest_requires_explicit_tagged_profile() {
        let profile = serde_json::json!({"text_config":{"num_experts_per_tok":8,"n_routed_experts":128,"n_shared_experts":0,"route_scale":8.0}});
        assert!(supports_router_profile(Some(&profile)));
        assert!(!supports_router_profile(None));
        for key in [
            "num_experts_per_tok",
            "n_routed_experts",
            "n_shared_experts",
            "route_scale",
        ] {
            let mut altered = profile.clone();
            altered["text_config"][key] = serde_json::json!(42);
            assert!(!supports_router_profile(Some(&altered)), "{key}");
            altered["text_config"].as_object_mut().unwrap().remove(key);
            assert!(!supports_router_profile(Some(&altered)), "{key}");
        }
        assert!(select(&[0.0], &[0.0; EXPERTS]).is_err());
    }

    #[test]
    fn scalar_router_bias_breaks_rank_ties_without_adding_mass() {
        let mut bias = [0.0; EXPERTS];
        let mut logits = [0.0; EXPERTS];
        bias[126] = 0.75;
        bias[127] = 0.75;
        logits[126] = -2.0;
        let selected = select(&logits, &bias).unwrap();
        assert_eq!(
            selected.iter().map(|v| v.0).collect::<Vec<_>>(),
            vec![0, 1, 2, 3, 4, 5, 126, 127]
        );
        assert!(selected[6].1 < selected[7].1);
        assert_eq!(selected[0].1, selected[7].1);
        assert!((selected.iter().map(|v| v.1).sum::<f32>() - 8.0).abs() < 2e-6);
        assert_eq!(
            select(&[-2304.0; EXPERTS], &[0.0; EXPERTS]).unwrap(),
            (0..8).map(|i| (i, 0.0)).collect::<Vec<_>>()
        );
        logits[127] = f32::NAN;
        assert!(select(&logits, &bias).is_err());
    }
}
