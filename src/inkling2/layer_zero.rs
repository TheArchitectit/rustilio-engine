//! One complete packed Inkling-2 Mini physical layer, with joint causal state.
//! No scheduler, model logits, loop controllers, or generation interface.
use super::{
    MoeOutput, PackedMoe, bad,
    swa::{HIDDEN, History, SwaLayer0, SwaOutput, dot, finite, read, rms},
};
use crate::{
    Backend, Result,
    gguf::{Index, Kind, Metadata, TensorSpan},
};
use std::io::{Read, Seek};

const DEPTH_RMS_EPS: f32 = 1e-6;

pub struct LayerZero<'a> {
    attention: SwaLayer0<'a>,
    experts: PackedMoe<'a>,
    depth_query: &'a TensorSpan,
    mlp_norm: &'a TensorSpan,
    mlp_conv: &'a TensorSpan,
    eps: f32,
    history: History,
}

pub struct LayerOutput {
    pub attention: SwaOutput,
    pub depth_weights: [f32; 2],
    pub mlp_input: Vec<f32>,
    pub experts: MoeOutput,
    pub post_mlp_convolution: Vec<f32>,
    pub hidden: Vec<f32>,
}

impl<'a> LayerZero<'a> {
    pub fn bind(index: &'a Index) -> Result<Self> {
        let attention = SwaLayer0::bind(index)?;
        let experts = PackedMoe::bind(index, 0)?;
        let get = |name, shape: &[u64]| match index.tensors.get(name) {
            Some(t) if t.kind() == Kind::F32 && t.shape() == shape => Ok(t),
            _ => Err(bad(format_args!("invalid or missing {name}"))),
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
            depth_query: get("blk.0.ffn_res_query.weight", &[HIDDEN as u64])?,
            mlp_norm: get("blk.0.ffn_norm.weight", &[HIDDEN as u64])?,
            mlp_conv: get("blk.0.ffn_post_conv.weight", &[4, HIDDEN as u64])?,
        })
    }

    pub fn position(&self) -> usize {
        self.attention.position()
    }

    pub fn step(
        &mut self,
        file: &mut (impl Read + Seek),
        backend: &dyn Backend,
        id: u32,
    ) -> Result<LayerOutput> {
        let attention = self.attention.stage(file, backend, id)?;
        let previous = &attention.output.embedding;
        let current = &attention.output.post_convolution;
        let query = read(self.depth_query, file)?;
        let (depth_weights, mut mlp_input) = depth_mix(previous, current, &query)?;
        rms(&mut mlp_input, Some(&read(self.mlp_norm, file)?), self.eps)?;
        let experts = self.experts.forward(file, backend, &mlp_input)?;
        let post_mlp_convolution = self
            .history
            .preview(&read(self.mlp_conv, file)?, &experts.values);
        finite(&post_mlp_convolution)?;
        let hidden: Vec<_> = current
            .iter()
            .zip(&post_mlp_convolution)
            .map(|(a, b)| a + b)
            .collect();
        finite(&hidden)?;
        let lag = History::stage(&experts.values)?;
        let attention = self.attention.commit(attention);
        self.history.commit(lag);
        Ok(LayerOutput {
            attention,
            depth_weights,
            mlp_input,
            experts,
            post_mlp_convolution,
            hidden,
        })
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
