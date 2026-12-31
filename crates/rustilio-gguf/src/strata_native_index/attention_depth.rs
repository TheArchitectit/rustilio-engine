//! Native scalar depth-residual mixing for one physical-layer input boundary.

use std::io::{Read, Seek};

use crate::Result;

use super::attention_projection::{LAYERS, NativeAttentionInputs};
use super::expert_rows::SCALAR_HIDDEN as H;
use super::loop_controller::{CORE_END, CORE_START};
use super::mlp_boundary::rms_unweighted;
use super::routed_experts::scalar_dense_dot;
use super::{Kind, NativeTensorReader, invalid};

// The tagged 48-visit text schedule starts a residual block at L0 and L18
// once each, and at L6 and L12 three times each.
const MAX_SAVED_BLOCKS: usize = 8;

/// Native depth mix before any attention controller or input RMS.
#[derive(Debug)]
pub enum NativeScalarAttentionDepth {
    SharedLocal(Vec<f32>),
    Split {
        query: Vec<f32>,
        key: Vec<f32>,
        value: Vec<f32>,
    },
}

impl NativeScalarAttentionDepth {
    /// Borrow these vectors for the original attention input layout. Apply any
    /// caller-managed loop controller first on visits which require one.
    pub fn as_inputs(&self) -> NativeAttentionInputs<'_> {
        match self {
            Self::SharedLocal(x) => NativeAttentionInputs::SharedLocal(x),
            Self::Split { query, key, value } => NativeAttentionInputs::Split { query, key, value },
        }
    }
}

/// Four controller messages from the previous core pass, in tagged order.
#[derive(Debug)]
pub struct NativeScalarCoreMessages {
    pub attention: Vec<f32>,
    pub key: Vec<f32>,
    pub value: Vec<f32>,
    pub mlp: Vec<f32>,
}

impl<R: Read + Seek> NativeTensorReader<R> {
    /// Mix the caller's saved blocks (oldest first) and current residual before
    /// attention. Physical layer zero bypasses mixing and reads no queries.
    pub fn native_scalar_attention_depth(
        &mut self,
        layer: usize,
        blocks: &[&[f32]],
        current: &[f32],
    ) -> Result<NativeScalarAttentionDepth> {
        let local = self.native_depth_profile(layer)?;
        if layer == 0 {
            if !blocks.is_empty() || !valid_hidden(current) || !local {
                return Err(invalid("invalid native layer-zero attention residual"));
            }
            return Ok(NativeScalarAttentionDepth::SharedLocal(current.to_vec()));
        }
        let name = format!("model.llm.attn_res.attn_queries.{}", layer - 1);
        let mut mixed = self.mix_native_depth(&name, if local { 1 } else { 3 }, blocks, current)?;
        if local {
            Ok(NativeScalarAttentionDepth::SharedLocal(mixed.remove(0)))
        } else {
            let [query, key, value]: [Vec<f32>; 3] =
                mixed.try_into().expect("exactly three queries");
            Ok(NativeScalarAttentionDepth::Split { query, key, value })
        }
    }

    /// Mix the caller's saved blocks and current residual before the MLP
    /// controller and RMS. The caller owns all visit and block bookkeeping.
    pub fn native_scalar_mlp_depth(
        &mut self,
        layer: usize,
        blocks: &[&[f32]],
        current: &[f32],
    ) -> Result<Vec<f32>> {
        self.native_depth_profile(layer)?;
        let name = format!("model.llm.attn_res.mlp_queries.{layer}");
        Ok(self.mix_native_depth(&name, 1, blocks, current)?.remove(0))
    }

    /// Mix the previous core pass's single retained interior block and final
    /// residual into the four later-pass controller inputs. The caller owns
    /// the pass boundary, block capture and choosing when to use the messages.
    pub fn native_scalar_core_messages(
        &mut self,
        layer: usize,
        prior_block: &[f32],
        prior_output: &[f32],
    ) -> Result<NativeScalarCoreMessages> {
        self.native_depth_profile(layer)?;
        if !self.index.scalar_controller_profile || !(CORE_START..CORE_END).contains(&layer) {
            return Err(invalid(
                "unsupported native cross-pass message profile or layer",
            ));
        }
        if !valid_hidden(prior_block) || !valid_hidden(prior_output) {
            return Err(invalid("invalid native cross-pass bank vector"));
        }
        const Q: &str = "model.llm.middle_cycle_cross_pass_queries";
        const KV: &str = "model.llm.middle_cycle_cross_pass_kv_queries";
        const QUERY_ROWS: usize = 2 * (CORE_END - CORE_START);
        let shape = [QUERY_ROWS as u64, H as u64];
        if [Q, KV]
            .iter()
            .any(|name| !self.is_exact_f32_tensor(name, &shape, QUERY_ROWS * H))
        {
            return Err(invalid("invalid native cross-pass query tensor"));
        }
        let states = [rms_unweighted(prior_block)?, rms_unweighted(prior_output)?];
        let start = (2 * (layer - CORE_START) * H) as u64;
        let q = self.read_fp32(Q, start, 2 * H)?;
        let kv = self.read_fp32(KV, start, 2 * H)?;
        if q.iter().chain(&kv).any(|v| !v.is_finite()) {
            return Err(invalid("non-finite native cross-pass query weight"));
        }
        Ok(NativeScalarCoreMessages {
            attention: mix_query(&q[..H], &states)?,
            key: mix_query(&kv[..H], &states)?,
            value: mix_query(&kv[H..], &states)?,
            mlp: mix_query(&q[H..], &states)?,
        })
    }

    /// Mix the four surviving saved blocks and the final residual immediately
    /// before the output norm. The native text head applies that norm itself.
    pub fn native_scalar_pre_head_depth(
        &mut self,
        blocks: &[&[f32]],
        current: &[f32],
    ) -> Result<Vec<f32>> {
        self.native_depth_profile(LAYERS - 1)?;
        if !self.index.scalar_controller_profile || blocks.len() != 4 {
            return Err(invalid(
                "unsupported native output depth profile or block count",
            ));
        }
        Ok(self
            .mix_native_depth("model.llm.attn_res.output_query", 1, blocks, current)?
            .remove(0))
    }

    fn native_depth_profile(&self, layer: usize) -> Result<bool> {
        if !matches!(
            self.index.kind,
            Kind::Text {
                physical_layers: LAYERS,
                ..
            }
        ) || layer >= LAYERS
            || !self.index.scalar_attention_tail_profile
        {
            return Err(invalid(
                "unsupported native depth residual profile or layer",
            ));
        }
        Ok(self
            .index
            .scalar_attention_profile
            .as_ref()
            .ok_or_else(|| invalid("unsupported native attention profile"))?
            .is_local(layer))
    }

    fn mix_native_depth(
        &mut self,
        name: &str,
        count: usize,
        blocks: &[&[f32]],
        current: &[f32],
    ) -> Result<Vec<Vec<f32>>> {
        if !(1..=MAX_SAVED_BLOCKS).contains(&blocks.len())
            || !valid_hidden(current)
            || blocks.iter().any(|x| !valid_hidden(x))
        {
            return Err(invalid(
                "invalid native depth residual input or block count",
            ));
        }
        let shape = [count as u64, H as u64];
        let shape = if count == 1 { &shape[1..] } else { &shape[..] };
        if !self.is_exact_f32_tensor(name, shape, count * H) {
            return Err(invalid("invalid native depth residual query tensor"));
        }
        let states = blocks
            .iter()
            .copied()
            .chain(std::iter::once(current))
            .map(rms_unweighted)
            .collect::<Result<Vec<_>>>()?;
        let queries = self.read_fp32(name, 0, count * H)?;
        if queries.iter().any(|v| !v.is_finite()) {
            return Err(invalid("non-finite native depth residual query weight"));
        }
        queries
            .as_chunks::<H>()
            .0
            .iter()
            .map(|q| mix_query(q, &states))
            .collect()
    }
}

fn valid_hidden(x: &[f32]) -> bool {
    x.len() == H && x.iter().all(|v| v.is_finite())
}

fn mix_query(query: &[f32], states: &[Vec<f32>]) -> Result<Vec<f32>> {
    let scale = 1.0 / (H as f32).sqrt();
    let mut max = -1e30_f32;
    let mut scores = Vec::with_capacity(states.len());
    for s in states {
        let score = scalar_dense_dot(s, query) * scale;
        if !score.is_finite() {
            return Err(invalid("non-finite native depth residual score"));
        }
        if score > max {
            max = score;
        }
        scores.push(score);
    }
    let mut sum = 0.0;
    for score in &mut scores {
        *score = (*score - max).exp();
        sum += *score;
    }
    if !sum.is_finite() || sum <= 0.0 {
        return Err(invalid("invalid native depth residual normalization"));
    }
    let inv = 1.0 / sum;
    let mut output = vec![0.0; H];
    for (s, score) in states.iter().zip(scores) {
        let w = score * inv;
        for (out, x) in output.iter_mut().zip(s) {
            *out += w * x;
        }
    }
    if output.iter().any(|x| !x.is_finite()) {
        return Err(invalid("non-finite native depth residual output"));
    }
    Ok(output)
}
