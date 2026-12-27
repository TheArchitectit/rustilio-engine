// spec: qwen36-gguf-foundation-02, qwen36-gguf-foundation-03
//! One CPU-reference MoE feed-forward slice for `qwen35moe` GGUFs.
//!
//! Input is a supplied hidden state after the upstream normalization boundary.
//! This is not a full model adapter, tokenizer, layer, session or generation path.
use crate::{
    Backend, Error, Result,
    gguf::{Index, Metadata, TensorSpan},
};
use std::io::{Read, Seek};

fn invalid(msg: &'static str) -> Error {
    Error::Shape(msg)
}

struct Expert<'a> {
    gate: &'a TensorSpan,
    up: &'a TensorSpan,
    down: &'a TensorSpan,
    ff: u32,
    hidden: u32,
}
impl Expert<'_> {
    fn forward(
        &self,
        file: &mut (impl Read + Seek),
        expert: u64,
        backend: &dyn Backend,
        h: &[f32],
    ) -> Result<Vec<f32>> {
        let ff_start = expert * u64::from(self.ff);
        let hidden_start = expert * u64::from(self.hidden);
        let gate = project(self.gate, file, ff_start, self.ff, backend, h)?;
        let up = project(self.up, file, ff_start, self.ff, backend, h)?;
        let hidden: Vec<_> = gate
            .into_iter()
            .zip(up)
            .map(|(g, v)| g * sigmoid(g) * v)
            .collect();
        project(self.down, file, hidden_start, self.hidden, backend, &hidden)
    }
}

/// Diagnostic output of one FFN. The residual connection is outside this slice.
pub struct MoeOutput {
    pub logits: Vec<f32>,
    pub expert_ids: Vec<usize>,
    pub expert_weights: Vec<f32>,
    pub shared_gate: f32,
    pub values: Vec<f32>,
}

pub struct BlockMoe<'a> {
    router: &'a TensorSpan,
    shared_router: &'a TensorSpan,
    routed: Expert<'a>,
    shared: Expert<'a>,
    hidden: u32,
    expert_count: u32,
    top_k: usize,
}

impl<'a> BlockMoe<'a> {
    pub fn bind(index: &'a Index, layer: u32) -> Result<Self> {
        if index.architecture() != Some("qwen35moe") {
            return Err(invalid("Qwen3.6 MoE expects a qwen35moe GGUF"));
        }
        let get_u32 = |key: &str| match index.metadata.get(key) {
            Some(Metadata::U32(v)) if *v > 0 => Ok(*v),
            _ => Err(Error::Backend(format!(
                "Qwen3.6 MoE missing or invalid metadata {key}"
            ))),
        };
        if layer >= get_u32("qwen35moe.block_count")? {
            return Err(invalid("Qwen3.6 MoE layer out of range"));
        }
        let h = get_u32("qwen35moe.embedding_length")?;
        let f = get_u32("qwen35moe.expert_feed_forward_length")?;
        let s = get_u32("qwen35moe.expert_shared_feed_forward_length")?;
        let e = get_u32("qwen35moe.expert_count")?;
        let k = get_u32("qwen35moe.expert_used_count")?;
        let bounded = |a: u32, b: u32| u64::from(a) * u64::from(b) <= 1_048_576;
        if e > 512 || k > e || k > 16 || !bounded(h, f) || !bounded(h, s) || !bounded(h, e) {
            return Err(invalid(
                "Qwen3.6 MoE dimensions exceed this reference slice's limits",
            ));
        }
        let tensor = |suffix, shape: &[u64]| -> Result<&TensorSpan> {
            let path = format!("blk.{layer}.{suffix}");
            let t = index
                .tensors
                .get(&path)
                .ok_or_else(|| Error::Backend(format!("Qwen3.6 MoE missing tensor {path}")))?;
            if t.shape() != shape {
                return Err(Error::Backend(format!(
                    "Qwen3.6 MoE mismatched shape for {path}"
                )));
            }
            Ok(t)
        };
        let (hu, fu, su, eu) = (u64::from(h), u64::from(f), u64::from(s), u64::from(e));
        let routed = Expert {
            gate: tensor("ffn_gate_exps.weight", &[hu, fu, eu])?,
            up: tensor("ffn_up_exps.weight", &[hu, fu, eu])?,
            down: tensor("ffn_down_exps.weight", &[fu, hu, eu])?,
            ff: f,
            hidden: h,
        };
        let shared = Expert {
            gate: tensor("ffn_gate_shexp.weight", &[hu, su])?,
            up: tensor("ffn_up_shexp.weight", &[hu, su])?,
            down: tensor("ffn_down_shexp.weight", &[su, hu])?,
            ff: s,
            hidden: h,
        };
        Ok(Self {
            router: tensor("ffn_gate_inp.weight", &[hu, eu])?,
            shared_router: tensor("ffn_gate_inp_shexp.weight", &[hu])?,
            routed,
            shared,
            hidden: h,
            expert_count: e,
            top_k: k as usize,
        })
    }

    pub fn forward(
        &self,
        file: &mut (impl Read + Seek),
        backend: &dyn Backend,
        input: &[f32],
    ) -> Result<MoeOutput> {
        if input.len() != self.hidden as usize || input.iter().any(|x| !x.is_finite()) {
            return Err(invalid("Qwen3.6 MoE input is not one finite hidden state"));
        }
        let logits = project(self.router, file, 0, self.expert_count, backend, input)?;
        let (expert_ids, expert_weights) = choose(&logits, self.top_k);
        let mut values = vec![0.0; input.len()];
        for (&id, &prob) in expert_ids.iter().zip(&expert_weights) {
            let out = self.routed.forward(file, id as u64, backend, input)?;
            for (y, x) in values.iter_mut().zip(out) {
                *y += prob * x;
            }
        }
        let shared_gate = sigmoid(project(self.shared_router, file, 0, 1, backend, input)?[0]);
        for (y, x) in values
            .iter_mut()
            .zip(self.shared.forward(file, 0, backend, input)?)
        {
            *y += shared_gate * x;
        }
        if values.iter().any(|x| !x.is_finite()) {
            return Err(Error::InvalidLogits);
        }
        Ok(MoeOutput {
            logits,
            expert_ids,
            expert_weights,
            shared_gate,
            values,
        })
    }
}

fn project(
    span: &TensorSpan,
    file: &mut (impl Read + Seek),
    first: u64,
    rows: u32,
    backend: &dyn Backend,
    input: &[f32],
) -> Result<Vec<f32>> {
    if input.len() as u64 != span.shape()[0] || input.iter().any(|x| !x.is_finite()) {
        return Err(invalid("Qwen3.6 projection received invalid hidden values"));
    }
    let matrix = span.read_rows(file, first, rows)?;
    let output = matrix.prepare(backend)?.apply(input)?;
    if output.len() != rows as usize || output.iter().any(|x| !x.is_finite()) {
        return Err(Error::InvalidLogits);
    }
    Ok(output)
}

fn sigmoid(x: f32) -> f32 {
    1.0 / (1.0 + (-x).exp())
}
fn choose(logits: &[f32], k: usize) -> (Vec<usize>, Vec<f32>) {
    let mut ids: Vec<_> = (0..logits.len()).collect();
    ids.sort_unstable_by(|&a, &b| {
        if logits[a] == logits[b] {
            a.cmp(&b)
        } else {
            logits[b].total_cmp(&logits[a])
        }
    });
    ids.truncate(k);
    // Top-k on finite logits has the same ranking as full softmax. Renormalizing
    // the chosen probabilities cancels the denominator for unselected experts.
    let max = logits[ids[0]];
    let mut weights: Vec<_> = ids.iter().map(|&i| (logits[i] - max).exp()).collect();
    let sum: f32 = weights.iter().sum();
    for p in &mut weights {
        *p /= sum;
    }
    (ids, weights)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn top_k_is_stable_and_normalizes_after_selection() {
        let (ids, weights) = choose(&[-1000.0f32, 1000.0, 1000.0, 0.0], 2);
        assert_eq!(ids, [1, 2]);
        assert_eq!(weights, [0.5, 0.5]);
        assert_eq!(choose(&[-0.0, 0.0, -1.0], 2).0, [0, 1]);
        assert_eq!(choose(&[0.0f32, -1.0], 1).1, [1.0]);
    }
}
