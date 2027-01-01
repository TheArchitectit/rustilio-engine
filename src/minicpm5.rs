// spec: minicpm5-packed-moe-02
//! Checked MiniCPM5-15B-A2.5B routed MLP transform from packed external GGUF weights.
//!
//! The caller supplies one finite hidden vector. This is not a full layer,
//! tokenizer, model session or checkpoint implementation: it selects the
//! routed experts with the declared sigmoid gating and emits the summed routed
//! output plus the shared expert, scaled by `expert_weights_scale`.
use crate::{
    Backend, Error, Result,
    gguf::{Index, Kind, MAX_ROW_ELEMENTS, Metadata, TensorSpan},
};
use std::io::{Read, Seek};

fn bad(message: impl std::fmt::Display) -> Error {
    Error::Backend(format!("MiniCPM5 MoE: {message}"))
}

pub struct PackedMoe<'a> {
    router: &'a TensorSpan,
    bias: &'a TensorSpan,
    gate: &'a TensorSpan,
    up: &'a TensorSpan,
    down: &'a TensorSpan,
    shared_gate: &'a TensorSpan,
    shared_up: &'a TensorSpan,
    shared_down: &'a TensorSpan,
    hidden: u32,
    inner: u32,
    experts: u32,
    k: usize,
    scale: f32,
}

pub struct MoeOutput {
    pub logits: Vec<f32>,
    pub expert_ids: Vec<usize>,
    pub expert_weights: Vec<f32>,
    pub values: Vec<f32>,
}

/// Which arithmetic the transform reduces the stored expert spans with.
///
/// The two are deliberately not interchangeable. `F32` decodes every stored row
/// to F32 and reduces in F32; that is the reference path the pinned oracle is
/// compared on, so a comparison made on it is an F32 comparison. `Packed`
/// reduces the stored Q4_K and Q6_K rows with Q8_K activations, which is the
/// kernel a device backend retains: the weights keep their stored type and the
/// activations are quantized once per block. A backend that does not declare
/// the kernel for a stored type is refused by name rather than handed the other
/// arithmetic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arithmetic {
    F32,
    Packed,
}

impl<'a> PackedMoe<'a> {
    /// Bind one physical MoE layer of the separate gate/up/down expert layout.
    pub fn bind(index: &'a Index, layer: u32) -> Result<Self> {
        if index.architecture() != Some("minicpm5_moe") {
            return Err(bad("expected a minicpm5_moe GGUF"));
        }
        let u32_meta = |key: &str| match index.metadata.get(&format!("minicpm5_moe.{key}")) {
            Some(Metadata::U32(v)) if *v > 0 => Ok(*v),
            _ => Err(bad(format_args!("invalid metadata {key}"))),
        };
        let f32_meta = |key: &str| match index.metadata.get(&format!("minicpm5_moe.{key}")) {
            Some(Metadata::F32(v)) if v.is_finite() && *v > 0.0 => Ok(*v),
            _ => Err(bad(format_args!("invalid metadata {key}"))),
        };
        if layer >= u32_meta("block_count")? {
            return Err(bad("physical layer out of range"));
        }
        let dense = match index.metadata.get("minicpm5_moe.leading_dense_block_count") {
            Some(Metadata::U32(v)) => *v,
            _ => return Err(bad("invalid metadata leading_dense_block_count")),
        };
        if layer < dense {
            return Err(bad("layer is a dense block, not a routed MoE block"));
        }
        // The index surfaces GGML bools only as `Scalar`, so normalization
        // can be required as declared but not re-read; sigmoid gating plus a
        // declared normalized weight is the pack contract this binds.
        if !matches!(
            index.metadata.get("minicpm5_moe.expert_weights_norm"),
            Some(Metadata::Scalar)
        ) {
            return Err(bad("expert weights are not declared normalized"));
        }
        match index.metadata.get("minicpm5_moe.expert_gating_func") {
            Some(Metadata::U32(2)) => {}
            _ => return Err(bad("declared gating is not sigmoid (2)")),
        }
        let hidden = u32_meta("embedding_length")?;
        let inner = u32_meta("expert_feed_forward_length")?;
        let experts = u32_meta("expert_count")?;
        let k = u32_meta("expert_used_count")?;
        if hidden > 8192 || inner > 8192 || experts > 512 || k > experts || k > 16 {
            return Err(bad("dimensions exceed supported reference limits"));
        }
        let checked = |suffix: &str, kind: Kind, shape: &[u64]| {
            let name = format!("blk.{layer}.{suffix}");
            match index.tensors.get(&name) {
                Some(t) if t.kind() == kind && t.shape() == shape => Ok(t),
                _ => Err(bad(format_args!("invalid or missing {name}"))),
            }
        };
        // The publisher file stores the down-projections at one of two types,
        // in blocks across its layers: no single type describes the file. Read
        // each layer's type from its own tensor and refuse any other type by
        // name, before any tensor byte is read.
        let either = |suffix: &str, shape: &[u64]| match index
            .tensors
            .get(&format!("blk.{layer}.{suffix}"))
        {
            Some(t) if t.shape() == shape && (t.kind() == Kind::Q4K || t.kind() == Kind::Q6K) => {
                Ok(t)
            }
            Some(t) => Err(bad(format_args!(
                "invalid or missing blk.{layer}.{suffix}: {:?} {shape:?}, pinned Q4K or Q6K",
                t.kind()
            ))),
            None => Err(bad(format_args!("invalid or missing blk.{layer}.{suffix}"))),
        };
        let down = either(
            "ffn_down_exps.weight",
            &[u64::from(inner), u64::from(hidden), u64::from(experts)],
        )?;
        let shared_down = either(
            "ffn_down_shexp.weight",
            &[u64::from(inner), u64::from(hidden)],
        )?;
        let (h, f, e) = (u64::from(hidden), u64::from(inner), u64::from(experts));
        Ok(Self {
            hidden,
            inner,
            experts,
            k: k as usize,
            scale: f32_meta("expert_weights_scale")?,
            router: checked("ffn_gate_inp.weight", Kind::F32, &[h, e])?,
            bias: checked("exp_probs_b.bias", Kind::F32, &[e])?,
            gate: checked("ffn_gate_exps.weight", Kind::Q4K, &[h, f, e])?,
            up: checked("ffn_up_exps.weight", Kind::Q4K, &[h, f, e])?,
            down,
            shared_gate: checked("ffn_gate_shexp.weight", Kind::Q4K, &[h, f])?,
            shared_up: checked("ffn_up_shexp.weight", Kind::Q4K, &[h, f])?,
            shared_down,
        })
    }

    pub fn forward(
        &self,
        file: &mut (impl Read + Seek),
        backend: &dyn Backend,
        input: &[f32],
    ) -> Result<MoeOutput> {
        self.forward_with(file, backend, input, Arithmetic::F32)
    }

    /// The same transform over a declared arithmetic class.
    pub fn forward_with(
        &self,
        file: &mut (impl Read + Seek),
        backend: &dyn Backend,
        input: &[f32],
        arithmetic: Arithmetic,
    ) -> Result<MoeOutput> {
        if input.len() != self.hidden as usize || input.iter().any(|v| !v.is_finite()) {
            return Err(bad("expected one finite hidden vector"));
        }
        let logits = project(
            self.router,
            file,
            0,
            self.experts,
            backend,
            input,
            Arithmetic::F32,
        )?;
        let bias = self.bias.read_rows(file, 0, 1)?.into_weights();
        if bias.len() != self.experts as usize {
            return Err(bad("routing bias is not one value per expert"));
        }
        let selected = route(&logits, &bias, self.k)?;
        let (expert_ids, expert_weights): (Vec<_>, Vec<_>) = selected.iter().copied().unzip();
        let mut values = vec![0.0; input.len()];
        for &(id, weight) in &selected {
            let gate = self.expert_rows(self.gate, id, backend, file, input, arithmetic)?;
            let up = self.expert_rows(self.up, id, backend, file, input, arithmetic)?;
            let activated = silu_mul(&gate, &up);
            let span = id as u64 * u64::from(self.hidden);
            let output = project(
                self.down,
                file,
                span,
                self.hidden,
                backend,
                &activated,
                arithmetic,
            )?;
            for (sum, value) in values.iter_mut().zip(output) {
                *sum += value * weight;
            }
        }
        for value in values.iter_mut() {
            *value *= self.scale;
        }
        let gate = project(
            self.shared_gate,
            file,
            0,
            self.inner,
            backend,
            input,
            arithmetic,
        )?;
        let up = project(
            self.shared_up,
            file,
            0,
            self.inner,
            backend,
            input,
            arithmetic,
        )?;
        let activated = silu_mul(&gate, &up);
        let shared = project(
            self.shared_down,
            file,
            0,
            self.hidden,
            backend,
            &activated,
            arithmetic,
        )?;
        for (sum, value) in values.iter_mut().zip(shared) {
            *sum += value;
        }
        if values.iter().any(|v| !v.is_finite()) {
            return Err(bad("nonfinite routed output"));
        }
        Ok(MoeOutput {
            logits,
            expert_ids,
            expert_weights,
            values,
        })
    }

    /// One expert's gate or up projection: `inner` rows of `hidden` from the
    /// expert's contiguous span.
    fn expert_rows(
        &self,
        tensor: &TensorSpan,
        id: usize,
        backend: &dyn Backend,
        file: &mut (impl Read + Seek),
        input: &[f32],
        arithmetic: Arithmetic,
    ) -> Result<Vec<f32>> {
        let span = id as u64 * u64::from(self.inner);
        project(tensor, file, span, self.inner, backend, input, arithmetic)
    }
}

fn sigmoid(x: f32) -> f32 {
    if x < 0.0 {
        let e = x.exp();
        e / (1.0 + e)
    } else {
        1.0 / (1.0 + (-x).exp())
    }
}

/// `silu(gate) * up` for the same expert.
fn silu_mul(gate: &[f32], up: &[f32]) -> Vec<f32> {
    gate.iter()
        .zip(up)
        .map(|(&g, &u)| g * sigmoid(g) * u)
        .collect()
}

/// The bias selects the experts; the mixture weights are the raw sigmoids
/// normalized over the selection (the declared `expert_weights_norm`).
fn route(logits: &[f32], bias: &[f32], k: usize) -> Result<Vec<(usize, f32)>> {
    if logits.len() != bias.len() || k == 0 || k > logits.len() {
        return Err(bad("invalid routing dimensions"));
    }
    let probs: Vec<_> = logits.iter().copied().map(sigmoid).collect();
    let scores: Vec<_> = probs.iter().zip(bias).map(|(p, b)| p + b).collect();
    let mut ids: Vec<_> = (0..scores.len()).collect();
    ids.sort_unstable_by(|&a, &b| {
        if scores[a] == scores[b] {
            a.cmp(&b)
        } else {
            scores[b].total_cmp(&scores[a])
        }
    });
    ids.truncate(k);
    let sum = ids.iter().map(|&i| probs[i]).sum::<f32>();
    if !sum.is_finite() || sum <= 0.0 {
        return Err(bad("invalid routing mass"));
    }
    let out: Vec<_> = ids.into_iter().map(|i| (i, probs[i] / sum)).collect();
    if out.iter().any(|&(_, p)| !p.is_finite()) {
        return Err(bad("invalid routing weights"));
    }
    Ok(out)
}

pub(crate) fn project(
    tensor: &TensorSpan,
    file: &mut (impl Read + Seek),
    first: u64,
    count: u32,
    backend: &dyn Backend,
    input: &[f32],
    arithmetic: Arithmetic,
) -> Result<Vec<f32>> {
    if input.len() as u64 != tensor.shape()[0] || input.iter().any(|v| !v.is_finite()) {
        return Err(bad("invalid projection input"));
    }
    let chunk = (MAX_ROW_ELEMENTS / input.len()).max(1) as u32;
    let mut output = Vec::with_capacity(count as usize);
    for start in (0..count).step_by(chunk as usize) {
        let take = chunk.min(count - start);
        let values = match arithmetic {
            Arithmetic::F32 => {
                let rows = tensor.read_rows(file, first + u64::from(start), take)?;
                rows.prepare(backend)?.apply(input)?
            }
            // The stored rows stay at their type and the activations are
            // quantized to Q8_K once per call, the kernel a device backend
            // retains. A stored type the backend does not declare a kernel for
            // is refused with the tensor's own type, never decoded into the
            // other arithmetic.
            Arithmetic::Packed => match tensor.kind() {
                Kind::Q4K if backend.supports_q4k_q8k() => backend.matvec_q4k_q8k(
                    take,
                    input.len() as u32,
                    &tensor.read_packed_q4k_rows(file, first + u64::from(start), take)?,
                    input,
                )?,
                Kind::Q6K if backend.supports_q6k_q8k() => backend.matvec_q6k_q8k(
                    take,
                    input.len() as u32,
                    &tensor.read_packed_q6k_rows(file, first + u64::from(start), take)?,
                    input,
                )?,
                kind => {
                    return Err(bad(format_args!(
                        "backend has no {kind:?} x Q8_K projection for this stored type"
                    )));
                }
            },
        };
        if values.len() != take as usize || values.iter().any(|v| !v.is_finite()) {
            return Err(bad("backend returned invalid projection"));
        }
        output.extend(values);
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bias_selects_and_raw_sigmoids_weight() {
        // Bias 1.0 lifts ids 0 and 1 over the untouched 2.0 logit, and the
        // weights come from the raw sigmoids, not the scores.
        let r = route(&[0.0, 0.0, 2.0], &[1.0, 1.0, 0.0], 2).unwrap();
        let p = sigmoid(0.0);
        assert_eq!(r.iter().map(|r| r.0).collect::<Vec<_>>(), [0, 1]);
        assert!((r[0].1 - 0.5).abs() < 1e-6, "{r:?}");
        assert!((p - 0.5).abs() < 1e-6);
    }

    #[test]
    fn ties_prefer_lower_ids_and_weights_sum_to_one() {
        let r = route(&[0.0; 5], &[0.0; 5], 3).unwrap();
        assert_eq!(r.iter().map(|r| r.0).collect::<Vec<_>>(), [0, 1, 2]);
        let total: f32 = r.iter().map(|r| r.1).sum();
        assert!((total - 1.0).abs() < 1e-6);
    }

    #[test]
    fn silu_mul_matches_the_scalar_form() {
        let v = silu_mul(&[0.5, -1.5], &[2.0, 3.0]);
        for (&got, (&g, u)) in v.iter().zip([0.5f32, -1.5].iter().zip([2.0f32, 3.0])) {
            let want = g / (1.0 + (-g).exp()) * u;
            assert!((got - want).abs() < 1e-6);
        }
    }

    #[test]
    fn routing_rejects_bad_dimensions() {
        assert!(route(&[0.0; 3], &[0.0; 2], 1).is_err());
        assert!(route(&[0.0; 3], &[0.0; 3], 0).is_err());
        assert!(route(&[0.0; 3], &[0.0; 3], 4).is_err());
    }
}
