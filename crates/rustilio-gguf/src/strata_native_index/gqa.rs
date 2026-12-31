//! Scalar sink-normalized GQA over prepared native FP16 K/V rows.

use std::io::{Read, Seek};

use crate::Result;

use super::attention_projection::{HEAD_DIM, HEADS, KV_HEADS, LAYERS, Q, REL_DIM};
use super::kv_fp16::NativeScalarKvView;
use super::routed_experts::scalar_dense_dot;
use super::{
    Kind, NativeScalarFp16Kv, NativeScalarFp16KvAppend, NativeScalarKvMode, NativeTensorReader,
    invalid,
};

const EXTENT: usize = 1024;
const REL_WIDTH: usize = EXTENT + 1;

pub(super) fn supports_gqa_profile(config: Option<&serde_json::Value>) -> bool {
    config.and_then(|c| c.get("text_config")).is_some_and(|c| {
        c.get("rel_extent").and_then(serde_json::Value::as_u64) == Some(EXTENT as u64)
            && c.get("sliding_window_size")
                .and_then(serde_json::Value::as_u64)
                == Some(EXTENT as u64)
    })
}

/// One token's prepared, post-clip/log-scale inputs to scalar GQA.
#[derive(Clone, Copy)]
pub struct NativeScalarGqaInputs<'a> {
    pub query: &'a [f32],
    pub relative: &'a [f32],
    pub sink: &'a [f32],
    pub gate: &'a [f32],
}

/// Relative bias by query head and distance, plus gated pre-O attention.
#[derive(Debug)]
pub struct NativeScalarGqaOutput {
    /// Layout `[24, 1025]`, with a zero-bias distance-overflow sentinel.
    pub relative_bias: Vec<f32>,
    pub attention: Vec<f32>,
}

/// One physical layer's tagged scalar attention evaluator with its matched
/// relative projection weights. Evaluation borrows cache read-only.
pub struct NativeScalarGqa {
    mode: NativeScalarKvMode,
    weights: Vec<f32>,
}

impl<R: Read + Seek> NativeTensorReader<R> {
    /// Load one exact F32 relative position projection tensor. Does not load
    /// other attention weights or infer the physical layer from a cache.
    pub fn load_native_scalar_gqa(&mut self, layer: usize) -> Result<NativeScalarGqa> {
        if !matches!(
            self.index.kind,
            Kind::Text {
                physical_layers: LAYERS,
                ..
            }
        ) || layer >= LAYERS
            || !self.index.scalar_gqa_profile
        {
            return Err(invalid("unsupported native GQA profile or layer"));
        }
        let profile = self
            .index
            .scalar_attention_profile
            .as_ref()
            .ok_or_else(|| invalid("unsupported native attention profile"))?;
        let mode = if profile.is_local(layer) {
            NativeScalarKvMode::Local
        } else {
            NativeScalarKvMode::Global
        };
        let name = format!("model.llm.layers.{layer}.attn.rel_logits_proj.proj");
        if !self.is_exact_f32_tensor(&name, &[REL_DIM as u64, EXTENT as u64], REL_DIM * EXTENT) {
            return Err(invalid("invalid native relative projection geometry"));
        }
        let weights = self.read_fp32(&name, 0, REL_DIM * EXTENT)?;
        if weights.iter().any(|x| !x.is_finite()) {
            return Err(invalid("non-finite native relative projection weight"));
        }
        Ok(NativeScalarGqa { mode, weights })
    }
}

impl NativeScalarGqa {
    /// Evaluate the latest accepted position in a same-mode caller cache. The
    /// caller establishes the visit/source correspondence between cache and
    /// pre-attention vectors. No KV write, O projection, or residual occurs.
    pub fn eval(
        &self,
        cache: &NativeScalarFp16Kv,
        position: u32,
        inputs: NativeScalarGqaInputs<'_>,
    ) -> Result<NativeScalarGqaOutput> {
        self.eval_view(cache, position, inputs)
    }

    /// Evaluate the pending position with the row rounded to tagged FP16 and
    /// included in attention. Neither this call nor evaluation failure commits
    /// the staged cache row; the caller owns the enclosing transaction.
    pub fn eval_staged(
        &self,
        cache: &NativeScalarFp16KvAppend<'_>,
        inputs: NativeScalarGqaInputs<'_>,
    ) -> Result<NativeScalarGqaOutput> {
        self.eval_view(cache, cache.position(), inputs)
    }

    fn eval_view(
        &self,
        cache: &impl NativeScalarKvView,
        position: u32,
        inputs: NativeScalarGqaInputs<'_>,
    ) -> Result<NativeScalarGqaOutput> {
        if cache.mode() != self.mode || position.checked_add(1) != Some(cache.next_position()) {
            return Err(invalid(
                "native GQA requires the latest position in a matching cache mode",
            ));
        }
        let range = cache.readable_positions();
        if range.is_empty() {
            return Err(invalid("native GQA cache has no accepted positions"));
        }
        for (slice, length) in [
            (inputs.query, Q),
            (inputs.relative, HEADS * REL_DIM),
            (inputs.sink, HEADS),
            (inputs.gate, Q),
        ] {
            if slice.len() != length || slice.iter().any(|x| !x.is_finite()) {
                return Err(invalid(
                    "invalid native GQA input dimensions or non-finite values",
                ));
            }
        }
        let mut relative_bias = vec![0.0; HEADS * REL_WIDTH];
        let last = (position as usize).min(EXTENT - 1);
        for (rh, th) in inputs
            .relative
            .as_chunks::<REL_DIM>()
            .0
            .iter()
            .zip(relative_bias.as_chunks_mut::<REL_WIDTH>().0)
        {
            for d in 0..=last {
                let mut acc = 0.0;
                for (rc, &x) in rh.iter().enumerate() {
                    acc += x * self.weights[rc * EXTENT + d];
                }
                if !acc.is_finite() {
                    return Err(invalid("non-finite native relative bias"));
                }
                th[d] = acc;
            }
        }
        let mut attention = vec![0.0; Q];
        let mut head_max = inputs.sink.to_vec();
        let mut sum = [1.0; HEADS];
        let scale = 1.0 / (HEAD_DIM as f32).sqrt();
        for i in range {
            let [k, value] = cache.load(i)?;
            let dist = ((position - i) as usize).min(EXTENT);
            for h in 0..HEADS {
                let group = h / (HEADS / KV_HEADS);
                let qh = inputs.query.as_chunks::<HEAD_DIM>().0[h];
                let kh = k.as_chunks::<HEAD_DIM>().0[group];
                let vh = value.as_chunks::<HEAD_DIM>().0[group];
                let score =
                    scalar_dense_dot(&qh, &kh) * scale + relative_bias[h * REL_WIDTH + dist];
                if !score.is_finite() {
                    return Err(invalid("non-finite native GQA score"));
                }
                let out = &mut attention.as_chunks_mut::<HEAD_DIM>().0[h];
                if score > head_max[h] {
                    let prev = (head_max[h] - score).exp();
                    sum[h] = sum[h] * prev + 1.0;
                    for (x, v) in out.iter_mut().zip(vh) {
                        *x = *x * prev + v;
                    }
                    head_max[h] = score;
                } else {
                    let w = (score - head_max[h]).exp();
                    sum[h] += w;
                    for (x, v) in out.iter_mut().zip(vh) {
                        *x += w * v;
                    }
                }
            }
        }
        for (h, (out, gate)) in attention
            .as_chunks_mut::<HEAD_DIM>()
            .0
            .iter_mut()
            .zip(inputs.gate.as_chunks::<HEAD_DIM>().0)
            .enumerate()
        {
            let inv = 1.0 / sum[h];
            for (x, &g) in out.iter_mut().zip(gate) {
                *x = (*x * inv) * (1.0 / (1.0 + (-g).exp()));
            }
        }
        if attention.iter().any(|x| !x.is_finite()) {
            return Err(invalid("non-finite native GQA output"));
        }
        Ok(NativeScalarGqaOutput {
            relative_bias,
            attention,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::strata_native_index::attention_projection::KV;

    #[test]
    fn sink_mass_gate_and_cache_rejections_are_explicit() {
        let gqa = NativeScalarGqa {
            mode: NativeScalarKvMode::Local,
            weights: vec![0.0; REL_DIM * EXTENT],
        };
        let mut cache = NativeScalarFp16Kv::new(NativeScalarKvMode::Local, 2).unwrap();
        let mut other = NativeScalarFp16Kv::new(NativeScalarKvMode::Global, 2).unwrap();
        let q = [0.0; Q];
        let r = [0.0; HEADS * REL_DIM];
        let sink = [0.0; HEADS];
        let gate = [0.0; Q];
        let input = NativeScalarGqaInputs {
            query: &q,
            relative: &r,
            sink: &sink,
            gate: &gate,
        };
        let k = [1.0; KV];
        let v = [1.0; KV];
        assert!(gqa.eval(&cache, 0, input).is_err());
        cache.append(&k, &v).unwrap();
        other.append(&k, &v).unwrap();
        assert!(gqa.eval(&other, 0, input).is_err());
        assert!(
            gqa.eval(
                &cache,
                0,
                NativeScalarGqaInputs {
                    gate: &[f32::NAN; Q],
                    ..input
                }
            )
            .is_err()
        );
        assert!(
            gqa.eval(
                &cache,
                0,
                NativeScalarGqaInputs {
                    query: &[f32::MAX; Q],
                    ..input
                }
            )
            .is_err()
        );
        assert_eq!(cache.next_position(), 1);
        let first = gqa.eval(&cache, 0, input).unwrap();
        assert!(
            first
                .attention
                .iter()
                .all(|&x| x.to_bits() == 0.25_f32.to_bits())
        );
        assert!(first.relative_bias.iter().all(|&x| x.to_bits() == 0));
        cache.append(&k, &v).unwrap();
        assert!(gqa.eval(&cache, 0, input).is_err());
        let second = gqa.eval(&cache, 1, input).unwrap();
        assert!(
            second
                .attention
                .iter()
                .all(|&x| x.to_bits() == (1.0_f32 / 3.0).to_bits())
        );
    }
}
