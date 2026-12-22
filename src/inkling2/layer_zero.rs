//! Checked static physical Inkling layers and their causal state transaction.
//! The public first-layer diagnostic remains usable on its own. This prelude
//! stops before the first global/dynamic attention layer.
use super::{
    MoeOutput, PackedMoe, bad,
    swa::{HIDDEN, History, PendingSwa, StaticSwa, SwaOutput, dot, finite, read, rms},
};
use crate::{
    Backend, Result,
    gguf::{Index, Kind, Metadata, TensorSpan},
};
use half::bf16;
use std::io::{Read, Seek};

const DEPTH_RMS_EPS: f32 = 1e-6;
const STATIC_LAYERS: u32 = 5;

struct StaticLayer<'a> {
    attention: StaticSwa<'a>,
    experts: PackedMoe<'a>,
    attention_query: Option<&'a TensorSpan>,
    depth_query: &'a TensorSpan,
    mlp_norm: &'a TensorSpan,
    mlp_conv: &'a TensorSpan,
    eps: f32,
    history: History,
}

pub struct LayerOutput {
    pub attention: SwaOutput,
    /// Layer zero starts from the embedding without an attention depth query.
    pub attention_depth_weights: Option<[f32; 2]>,
    pub attention_residual: Vec<f32>,
    pub depth_weights: [f32; 2],
    pub mlp_input: Vec<f32>,
    pub experts: MoeOutput,
    pub post_mlp_convolution: Vec<f32>,
    pub hidden: Vec<f32>,
}

struct PendingLayer {
    attention: PendingSwa,
    attention_depth_weights: Option<[f32; 2]>,
    attention_residual: Vec<f32>,
    depth_weights: [f32; 2],
    mlp_input: Vec<f32>,
    experts: MoeOutput,
    post_mlp_convolution: Vec<f32>,
    hidden: Vec<f32>,
    lag: Vec<bf16>,
}

pub struct LayerZero<'a>(StaticLayer<'a>);

impl<'a> LayerZero<'a> {
    pub fn bind(index: &'a Index) -> Result<Self> {
        Ok(Self(StaticLayer::bind(index, 0)?))
    }
    pub fn position(&self) -> usize {
        self.0.attention.position()
    }
    pub fn step(
        &mut self,
        file: &mut (impl Read + Seek),
        backend: &dyn Backend,
        id: u32,
    ) -> Result<LayerOutput> {
        let staged = self.0.stage(file, backend, id, None)?;
        Ok(self.0.commit(staged))
    }
}

/// Exactly physical layers 0 through 4 in one stack. No global attention,
/// loop-visit or language-model endpoint is exposed by this type.
pub struct StaticPrelude<'a>(Vec<StaticLayer<'a>>);

impl<'a> StaticPrelude<'a> {
    pub fn bind(index: &'a Index) -> Result<Self> {
        Ok(Self(
            (0..STATIC_LAYERS)
                .map(|layer| StaticLayer::bind(index, layer))
                .collect::<Result<_>>()?,
        ))
    }
    pub fn position(&self) -> usize {
        self.0[0].attention.position()
    }
    pub fn step(
        &mut self,
        file: &mut (impl Read + Seek),
        backend: &dyn Backend,
        id: u32,
    ) -> Result<Vec<LayerOutput>> {
        let mut staged: Vec<PendingLayer> = Vec::with_capacity(STATIC_LAYERS as usize);
        for layer in &self.0 {
            let current = staged.last().map(|p| {
                // Before the next attention-residual group, the one older
                // bank entry is still the token's initial embedding.
                (
                    staged[0].attention.output.embedding.as_slice(),
                    p.hidden.as_slice(),
                )
            });
            staged.push(layer.stage(file, backend, id, current)?);
        }
        Ok(self
            .0
            .iter_mut()
            .zip(staged)
            .map(|(layer, p)| layer.commit(p))
            .collect())
    }
}

impl<'a> StaticLayer<'a> {
    fn bind(index: &'a Index, layer: u32) -> Result<Self> {
        let attention = StaticSwa::bind(index, layer)?;
        let experts = PackedMoe::bind(index, layer)?;
        let get = |suffix, shape: &[u64]| {
            let name = format!("blk.{layer}.{suffix}");
            match index.tensors.get(&name) {
                Some(t) if t.kind() == Kind::F32 && t.shape() == shape => Ok(t),
                _ => Err(bad(format_args!("invalid or missing {name}"))),
            }
        };
        let eps = match index
            .metadata
            .get("inkling2_loop.attention.layer_norm_rms_epsilon")
        {
            Some(Metadata::F32(x)) if *x > 0.0 && x.is_finite() => *x,
            _ => return Err(bad("invalid MLP RMS epsilon")),
        };
        if !matches!(
            index.metadata.get("inkling2_loop.attn_res.block_size"),
            Some(Metadata::U32(6))
        ) {
            return Err(bad("unsupported depth residual schedule"));
        }
        Ok(Self {
            attention,
            experts,
            eps,
            history: History::default(),
            attention_query: (layer != 0)
                .then(|| get("attn_res_query.weight", &[HIDDEN as u64]))
                .transpose()?,
            depth_query: get("ffn_res_query.weight", &[HIDDEN as u64])?,
            mlp_norm: get("ffn_norm.weight", &[HIDDEN as u64])?,
            mlp_conv: get("ffn_post_conv.weight", &[4, HIDDEN as u64])?,
        })
    }

    fn stage(
        &self,
        file: &mut (impl Read + Seek),
        backend: &dyn Backend,
        id: u32,
        prior: Option<(&[f32], &[f32])>,
    ) -> Result<PendingLayer> {
        let (attention, attention_depth_weights) = match (self.attention_query, prior) {
            (None, None) => (self.attention.stage(file, backend, id)?, None),
            (Some(query), Some((bank, prior))) => {
                let (depth_weights, mixed) = depth_mix(bank, prior, &read(query, file)?)?;
                let attention = self
                    .attention
                    .stage_mixed(file, backend, bank.to_vec(), mixed)?;
                (attention, Some(depth_weights))
            }
            _ => return Err(bad("static layer is out of depth order")),
        };
        let bank = &attention.output.embedding;
        let mut attention_residual = attention.output.post_convolution.clone();
        if let Some((_, previous)) = prior {
            for (x, &prev) in attention_residual.iter_mut().zip(previous) {
                *x += prev;
            }
        }
        finite(&attention_residual)?;
        let query = read(self.depth_query, file)?;
        let (depth_weights, mut mlp_input) = depth_mix(bank, &attention_residual, &query)?;
        rms(&mut mlp_input, Some(&read(self.mlp_norm, file)?), self.eps)?;
        let experts = self.experts.forward(file, backend, &mlp_input)?;
        let post_mlp_convolution = self
            .history
            .preview(&read(self.mlp_conv, file)?, &experts.values);
        finite(&post_mlp_convolution)?;
        let hidden: Vec<_> = attention_residual
            .iter()
            .zip(&post_mlp_convolution)
            .map(|(a, b)| a + b)
            .collect();
        finite(&hidden)?;
        let lag = History::stage(&experts.values)?;
        Ok(PendingLayer {
            attention,
            attention_depth_weights,
            attention_residual,
            depth_weights,
            mlp_input,
            experts,
            post_mlp_convolution,
            hidden,
            lag,
        })
    }

    fn commit(&mut self, p: PendingLayer) -> LayerOutput {
        let attention = self.attention.commit(p.attention);
        self.history.commit(p.lag);
        LayerOutput {
            attention,
            attention_depth_weights: p.attention_depth_weights,
            attention_residual: p.attention_residual,
            depth_weights: p.depth_weights,
            mlp_input: p.mlp_input,
            experts: p.experts,
            post_mlp_convolution: p.post_mlp_convolution,
            hidden: p.hidden,
        }
    }
}

fn depth_mix(earlier: &[f32], current: &[f32], query: &[f32]) -> Result<([f32; 2], Vec<f32>)> {
    let mut bank = earlier.to_vec();
    let mut head = current.to_vec();
    rms(&mut bank, None, DEPTH_RMS_EPS)?;
    rms(&mut head, None, DEPTH_RMS_EPS)?;
    let r = (HIDDEN as f32).sqrt().recip();
    let score = [r * dot(&bank, query), r * dot(&head, query)];
    finite(&score)?;
    let max = score[0].max(score[1]);
    let [a, b] = score.map(|v| (v - max).exp());
    let weights = [a / (a + b), b / (a + b)];
    let out: Vec<_> = bank
        .into_iter()
        .zip(head)
        .map(|(a, b)| weights[0] * a + weights[1] * b)
        .collect();
    finite(&out)?;
    Ok((weights, out))
}
