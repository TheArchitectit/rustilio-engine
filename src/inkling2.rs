// spec: inkling2-packed-moe-02
//! Checked Inkling-2 Mini routed MLP transform from packed external GGUF weights.
//!
//! The caller supplies one already-normalized activation. This is not a full
//! layer, tokenizer, model session, or native Strata checkpoint implementation.
use crate::{
    Backend, Error, Result,
    gguf::{Index, Kind, MAX_ROW_ELEMENTS, Metadata, TensorSpan},
};
use std::io::{Read, Seek};

pub mod schedule;

fn bad(message: impl std::fmt::Display) -> Error {
    Error::Backend(format!("Inkling-2 MoE: {message}"))
}

pub struct PackedMoe<'a> {
    router: &'a TensorSpan,
    bias: &'a TensorSpan,
    gate_up: &'a TensorSpan,
    down: &'a TensorSpan,
    scales: Option<[&'a TensorSpan; 2]>,
    hidden: u32,
    inner: u32,
    experts: u32,
    k: usize,
    route_scale: f32,
    beta: f32,
    linear_beta: f32,
}

pub struct MoeOutput {
    pub logits: Vec<f32>,
    pub expert_ids: Vec<usize>,
    pub expert_weights: Vec<f32>,
    pub values: Vec<f32>,
}

impl<'a> PackedMoe<'a> {
    /// Bind one physical layer of the folded gate/up, scaled NVFP4 layout.
    pub fn bind(index: &'a Index, layer: u32) -> Result<Self> {
        Self::bind_layout(index, layer, Kind::Nvfp4)
    }

    fn bind_unscaled_q8_coda(index: &'a Index, layer: u32) -> Result<Self> {
        Self::bind_layout(index, layer, Kind::Q8_0)
    }

    fn bind_layout(index: &'a Index, layer: u32, expert_kind: Kind) -> Result<Self> {
        if index.architecture() != Some("inkling2_loop") {
            return Err(bad("expected an inkling2_loop GGUF"));
        }
        let u32_meta = |key: &str| match index.metadata.get(&format!("inkling2_loop.{key}")) {
            Some(Metadata::U32(v)) if *v > 0 => Ok(*v),
            _ => Err(bad(format_args!("invalid metadata {key}"))),
        };
        let f32_meta = |key: &str| match index.metadata.get(&format!("inkling2_loop.{key}")) {
            Some(Metadata::F32(v)) if v.is_finite() && *v > 0.0 => Ok(*v),
            _ => Err(bad(format_args!("invalid metadata {key}"))),
        };
        if layer >= u32_meta("block_count")? {
            return Err(bad("physical layer out of range"));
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
        let (h, f, e) = (u64::from(hidden), u64::from(inner), u64::from(experts));
        let scales = match expert_kind {
            Kind::Nvfp4 => Some([
                checked("ffn_gate_up_exps.scale", Kind::F32, &[e])?,
                checked("ffn_down_exps.scale", Kind::F32, &[e])?,
            ]),
            Kind::Q8_0 if (20..=23).contains(&layer) => {
                if ["ffn_gate_up_exps.scale", "ffn_down_exps.scale"]
                    .iter()
                    .any(|suffix| index.tensors.contains_key(&format!("blk.{layer}.{suffix}")))
                {
                    return Err(bad("unexpected scales on unscaled Q8_0 coda experts"));
                }
                None
            }
            _ => return Err(bad("unsupported expert layout")),
        };
        Ok(Self {
            hidden,
            inner,
            experts,
            k: k as usize,
            route_scale: f32_meta("expert_weights_scale")?,
            beta: f32_meta("activation.situ_beta")?,
            linear_beta: f32_meta("activation.situ_linear_beta")?,
            router: checked("ffn_gate_inp.weight", Kind::F32, &[h, e])?,
            bias: checked("exp_probs_b.bias", Kind::F32, &[e])?,
            gate_up: checked("ffn_gate_up_exps.weight", expert_kind, &[h, 2 * f, e])?,
            down: checked("ffn_down_exps.weight", expert_kind, &[f, h, e])?,
            scales,
        })
    }

    pub fn forward(
        &self,
        file: &mut (impl Read + Seek),
        backend: &dyn Backend,
        input: &[f32],
    ) -> Result<MoeOutput> {
        if input.len() != self.hidden as usize || input.iter().any(|v| !v.is_finite()) {
            return Err(bad("expected one finite normalized hidden vector"));
        }
        let logits = project(self.router, file, 0, self.experts, backend, input)?;
        let bias = self.bias.read_rows(file, 0, 1)?.into_weights();
        let selected = route(&logits, &bias, self.k, self.route_scale)?;
        let (expert_ids, expert_weights): (Vec<_>, Vec<_>) = selected.iter().copied().unzip();
        let scales = match self.scales {
            Some([gate_up, down]) => {
                let gu = gate_up.read_rows(file, 0, 1)?.into_weights();
                let dn = down.read_rows(file, 0, 1)?.into_weights();
                if gu.iter().chain(&dn).any(|&s| !s.is_finite() || s <= 0.0) {
                    return Err(bad("required expert scales must be positive and finite"));
                }
                Some([gu, dn])
            }
            None => None,
        };
        let mut scatter = selected;
        scatter.sort_unstable_by_key(|&(id, _)| id);
        let mut values = vec![0.0; input.len()];
        for (id, weight) in scatter {
            let (gu_scale, dn_scale) = scales
                .as_ref()
                .map_or((1.0, 1.0), |[gu, dn]| (gu[id], dn[id]));
            let width = u64::from(self.inner);
            let base = id as u64 * 2 * width;
            let gate = project(self.gate_up, file, base, self.inner, backend, input)?;
            let up = project(self.gate_up, file, base + width, self.inner, backend, input)?;
            let activated: Vec<_> = gate
                .into_iter()
                .zip(up)
                .map(|(g, u)| {
                    let (g, u) = (g * gu_scale, u * gu_scale);
                    self.beta
                        * (g / self.beta).tanh()
                        * sigmoid(g)
                        * (self.linear_beta * (u / self.linear_beta).tanh())
                })
                .collect();
            let first = id as u64 * u64::from(self.hidden);
            let output = project(self.down, file, first, self.hidden, backend, &activated)?;
            for (sum, value) in values.iter_mut().zip(output) {
                *sum += (value * dn_scale) * weight;
            }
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
}

fn sigmoid(x: f32) -> f32 {
    if x < 0.0 {
        let e = x.exp();
        e / (1.0 + e)
    } else {
        1.0 / (1.0 + (-x).exp())
    }
}

fn route(logits: &[f32], bias: &[f32], k: usize, scale: f32) -> Result<Vec<(usize, f32)>> {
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
    let out: Vec<_> = ids
        .into_iter()
        .map(|i| (i, probs[i] * (scale / (sum + 1e-20))))
        .collect();
    if out.iter().any(|&(_, p)| !p.is_finite()) {
        return Err(bad("invalid routing weights"));
    }
    Ok(out)
}

fn project(
    tensor: &TensorSpan,
    file: &mut (impl Read + Seek),
    first: u64,
    count: u32,
    backend: &dyn Backend,
    input: &[f32],
) -> Result<Vec<f32>> {
    if input.len() as u64 != tensor.shape()[0] || input.iter().any(|v| !v.is_finite()) {
        return Err(bad("invalid projection input"));
    }
    let chunk = (MAX_ROW_ELEMENTS / input.len()).max(1) as u32;
    let mut output = Vec::with_capacity(count as usize);
    for start in (0..count).step_by(chunk as usize) {
        let take = chunk.min(count - start);
        let rows = tensor.read_rows(file, first + u64::from(start), take)?;
        let values = rows.prepare(backend)?.apply(input)?;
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
    fn bias_changes_selection_not_mass_and_ties_prefer_lower_ids() {
        let r = route(&[0.0, 0.0, 2.0], &[1.0, 1.0, 0.0], 2, 8.0).unwrap();
        assert_eq!(r, [(0, 4.0), (1, 4.0)]);
        let r = route(&[0.0, 2.0, 4.0], &[1.0, 1.0, 0.0], 2, 8.0).unwrap();
        assert_eq!((r[0].0, r[1].0), (1, 0));
        assert!((r[1].1 / r[0].1 - 1.0 / sigmoid(2.0) * 0.5).abs() < 1e-5);
    }
}

pub mod coda_entry;
pub mod layer_zero;
pub mod output_head;
pub mod repeat_entry;
pub mod swa;
