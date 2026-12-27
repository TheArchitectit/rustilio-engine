// spec: inkling2-first-core-global-01, inkling2-first-core-static-01, inkling2-first-core-visit-01, inkling2-first-pass-completion-01, inkling2-global-prelude-01, inkling2-layer-zero-01, inkling2-layer-zero-02, inkling2-second-core-block-boundary-01, inkling2-static-prelude-01, inkling2-static-prelude-02
//! Checked physical Inkling prelude layers and their causal state transaction.
//! The first layer, static segment, isolated global layer, and complete prelude
//! can be tested together without entering the loop or creating a model session.
use super::{
    MoeOutput, PackedMoe, bad,
    swa::{HIDDEN, History, PackedAttention, PendingSwa, SwaOutput, dot, finite, read, rms},
};
use crate::{
    Backend, Result,
    gguf::{Index, Kind, Metadata, TensorSpan},
};
use half::bf16;
use std::io::{Read, Seek};

const DEPTH_RMS_EPS: f32 = 1e-6;
const STATIC_LAYERS: u32 = 5;

struct PreludeLayer<'a> {
    layer: u32,
    attention: PackedAttention<'a>,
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
    pub core_attention_depth_weights: Option<[f32; 3]>,
    pub second_block_attention_depth_weights: Option<[f32; 4]>,
    pub global_attention_depth_weights: Option<[[f32; 2]; 3]>,
    pub core_global_attention_depth_weights: Option<[[f32; 3]; 3]>,
    pub second_block_global_attention_depth_weights: Option<[[f32; 4]; 3]>,
    pub attention_residual: Vec<f32>,
    pub depth_weights: Vec<f32>,
    pub mlp_input: Vec<f32>,
    pub experts: MoeOutput,
    pub post_mlp_convolution: Vec<f32>,
    pub hidden: Vec<f32>,
}

struct PendingLayer {
    attention: PendingSwa,
    attention_depth_weights: Option<[f32; 2]>,
    core_attention_depth_weights: Option<[f32; 3]>,
    second_block_attention_depth_weights: Option<[f32; 4]>,
    global_attention_depth_weights: Option<[[f32; 2]; 3]>,
    core_global_attention_depth_weights: Option<[[f32; 3]; 3]>,
    second_block_global_attention_depth_weights: Option<[[f32; 4]; 3]>,
    attention_residual: Vec<f32>,
    depth_weights: Vec<f32>,
    mlp_input: Vec<f32>,
    experts: MoeOutput,
    post_mlp_convolution: Vec<f32>,
    hidden: Vec<f32>,
    lag: Vec<bf16>,
}

#[derive(Clone, Copy)]
struct Prior<'a> {
    embedding: &'a [f32],
    prelude: Option<&'a [f32]>,
    first_block: Option<&'a [f32]>,
    current: &'a [f32],
}

pub struct LayerZero<'a>(PreludeLayer<'a>);

impl<'a> LayerZero<'a> {
    pub fn bind(index: &'a Index) -> Result<Self> {
        Ok(Self(PreludeLayer::bind(index, 0)?))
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
pub struct StaticPrelude<'a>(Vec<PreludeLayer<'a>>);

impl<'a> StaticPrelude<'a> {
    pub fn bind(index: &'a Index) -> Result<Self> {
        Ok(Self(
            (0..STATIC_LAYERS)
                .map(|layer| PreludeLayer::bind(index, layer))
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
        stage_stack(&mut self.0, file, backend, id)
    }
}

/// Six physical layers before the first loop visit. The global reference cache
/// enforces a bounded local diagnostic limit rather than a whole-model context.
pub struct Prelude<'a>(Vec<PreludeLayer<'a>>);
impl<'a> Prelude<'a> {
    pub fn bind(index: &'a Index) -> Result<Self> {
        Ok(Self(
            (0..=STATIC_LAYERS)
                .map(|layer| PreludeLayer::bind(index, layer))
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
        stage_stack(&mut self.0, file, backend, id)
    }
}

/// Isolated physical global layer five. The caller supplies the embedding
/// and the output of physical layer four; this does not mint model logits.
pub struct GlobalLayer5<'a>(PreludeLayer<'a>);
impl<'a> GlobalLayer5<'a> {
    pub fn bind(index: &'a Index) -> Result<Self> {
        Ok(Self(PreludeLayer::bind(index, 5)?))
    }
    pub fn position(&self) -> usize {
        self.0.attention.position()
    }
    pub fn step(
        &mut self,
        file: &mut (impl Read + Seek),
        backend: &dyn Backend,
        embedding: &[f32],
        layer_four: &[f32],
    ) -> Result<LayerOutput> {
        if embedding.len() != HIDDEN || layer_four.len() != HIDDEN {
            return Err(bad("wrong global layer input shape"));
        }
        finite(embedding)?;
        finite(layer_four)?;
        let pending = self.0.stage(
            file,
            backend,
            0,
            Some(Prior {
                embedding,
                prelude: None,
                first_block: None,
                current: layer_four,
            }),
        )?;
        Ok(self.0.commit(pending))
    }
}

/// Six prelude layers and the first visit of physical layer six. This
/// type has no path to repeat a visit or apply cross-pass controllers.
pub struct FirstCoreVisit<'a>(Vec<PreludeLayer<'a>>);
impl<'a> FirstCoreVisit<'a> {
    pub fn bind(index: &'a Index) -> Result<Self> {
        Ok(Self(bind_first_core(index, 6)?))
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
        stage_stack(&mut self.0, file, backend, id)
    }
}

/// The first eleven physical layers: the prelude and all five static
/// visits before the first global visit of the loop core. First pass only.
pub struct FirstCoreStaticSegment<'a>(Vec<PreludeLayer<'a>>);
impl<'a> FirstCoreStaticSegment<'a> {
    pub fn bind(index: &'a Index) -> Result<Self> {
        Ok(Self(bind_first_core(index, 10)?))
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
        stage_stack(&mut self.0, file, backend, id)
    }
}

/// Bounded traversal through the first global core visit at physical layer 11.
/// It has no path to a repeat pass or cross-pass controller.
pub struct FirstCoreGlobalSegment<'a>(Vec<PreludeLayer<'a>>);
impl<'a> FirstCoreGlobalSegment<'a> {
    pub fn bind(index: &'a Index) -> Result<Self> {
        Ok(Self(bind_first_core(index, 11)?))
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
        stage_stack(&mut self.0, file, backend, id)
    }
}

/// Isolated first-pass core visit. The caller provides the independently
/// computed embedding, saved prelude output, and incoming layer-ten state.
pub struct GlobalLayer11<'a>(PreludeLayer<'a>);
impl<'a> GlobalLayer11<'a> {
    pub fn bind(index: &'a Index) -> Result<Self> {
        Ok(Self(PreludeLayer::bind(index, 11)?))
    }
    pub fn step(
        &mut self,
        file: &mut (impl Read + Seek),
        backend: &dyn Backend,
        embedding: &[f32],
        prelude: &[f32],
        layer_ten: &[f32],
    ) -> Result<LayerOutput> {
        for state in [embedding, prelude, layer_ten] {
            if state.len() != HIDDEN {
                return Err(bad("wrong global core layer input shape"));
            }
            finite(state)?;
        }
        let pending = self.0.stage(
            file,
            backend,
            0,
            Some(Prior {
                embedding,
                prelude: Some(prelude),
                first_block: None,
                current: layer_ten,
            }),
        )?;
        Ok(self.0.commit(pending))
    }
}

/// Bounded first-pass execution through physical layer 16, including the
/// second core depth-bank boundary and its following static visits.
pub struct SecondCoreStaticSegment<'a>(Vec<PreludeLayer<'a>>);
impl<'a> SecondCoreStaticSegment<'a> {
    pub fn bind(index: &'a Index) -> Result<Self> {
        Ok(Self(bind_first_core(index, 16)?))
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
        stage_stack(&mut self.0, file, backend, id)
    }
}

/// All eighteen visits of the prelude and first core pass. No repeat
/// pass, coda, vocabulary head, or generation is available here.
pub struct FirstCorePass<'a>(Vec<PreludeLayer<'a>>);
impl<'a> FirstCorePass<'a> {
    pub fn bind(index: &'a Index) -> Result<Self> {
        Ok(Self(bind_first_core(index, 17)?))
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
        stage_stack(&mut self.0, file, backend, id)
    }
}

/// Isolated layer 17 with externally supplied first-pass depth inputs.
pub struct GlobalLayer17<'a>(PreludeLayer<'a>);
impl<'a> GlobalLayer17<'a> {
    pub fn bind(index: &'a Index) -> Result<Self> {
        Ok(Self(PreludeLayer::bind(index, 17)?))
    }
    pub fn step(
        &mut self,
        file: &mut (impl Read + Seek),
        backend: &dyn Backend,
        [embedding, prelude, first_block, current]: [&[f32]; 4],
    ) -> Result<LayerOutput> {
        for state in [embedding, prelude, first_block, current] {
            if state.len() != HIDDEN {
                return Err(bad("wrong final global core layer input shape"));
            }
            finite(state)?;
        }
        let pending = self.0.stage(
            file,
            backend,
            0,
            Some(Prior {
                embedding,
                prelude: Some(prelude),
                first_block: Some(first_block),
                current,
            }),
        )?;
        Ok(self.0.commit(pending))
    }
}

fn bind_first_core(index: &Index, end: u32) -> Result<Vec<PreludeLayer<'_>>> {
    for (key, value) in [
        ("loop.start", 6),
        ("loop.end", 18),
        ("loop.count", 3),
        ("block_count", 24),
    ] {
        if index.metadata.get(&format!("inkling2_loop.{key}")) != Some(&Metadata::U32(value)) {
            return Err(bad("unsupported first core visit schedule"));
        }
    }
    (0..=end)
        .map(|layer| PreludeLayer::bind(index, layer))
        .collect()
}

fn stage_stack(
    layers: &mut [PreludeLayer<'_>],
    file: &mut (impl Read + Seek),
    backend: &dyn Backend,
    id: u32,
) -> Result<Vec<LayerOutput>> {
    let mut staged: Vec<PendingLayer> = Vec::with_capacity(layers.len());
    for layer in &*layers {
        let prior = staged.last().map(|p| Prior {
            embedding: &staged[0].attention.output.embedding,
            prelude: (staged.len() >= 7).then(|| staged[5].hidden.as_slice()),
            first_block: (staged.len() >= 12).then(|| staged[11].hidden.as_slice()),
            current: &p.hidden,
        });
        staged.push(layer.stage(file, backend, id, prior)?);
    }
    Ok(layers
        .iter_mut()
        .zip(staged)
        .map(|(layer, p)| layer.commit(p))
        .collect())
}

impl<'a> PreludeLayer<'a> {
    fn bind(index: &'a Index, layer: u32) -> Result<Self> {
        let attention = PackedAttention::bind(index, layer)?;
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
            layer,
            attention,
            experts,
            eps,
            history: History::default(),
            attention_query: match layer {
                0 => None,
                5 | 11 | 17 => Some(get("attn_res_query.weight", &[HIDDEN as u64, 3])?),
                _ => Some(get("attn_res_query.weight", &[HIDDEN as u64])?),
            },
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
        prior: Option<Prior<'_>>,
    ) -> Result<PendingLayer> {
        let (
            attention,
            attention_depth_weights,
            core_attention_depth_weights,
            second_block_attention_depth_weights,
            global_attention_depth_weights,
            core_global_attention_depth_weights,
            second_block_global_attention_depth_weights,
        ) = match (self.attention_query, prior) {
            (None, None) => (
                self.attention.stage(file, backend, id)?,
                None,
                None,
                None,
                None,
                None,
                None,
            ),
            (
                Some(query),
                Some(Prior {
                    embedding: bank,
                    prelude,
                    first_block,
                    current,
                }),
            ) => {
                let queries = read(query, file)?;
                if queries.len() == HIDDEN * 3 {
                    let [q, k, v] = queries.as_chunks::<HIDDEN>().0 else {
                        return Err(bad("wrong global depth query layout"));
                    };
                    let (qi, ki, vi, prelude_mix, core_mix, second_mix) = if self.layer == 17 {
                        let saved = prelude.ok_or_else(|| {
                            bad("global core visit needs the saved prelude bank entry")
                        })?;
                        let block = first_block
                            .ok_or_else(|| bad("global core visit needs the saved first block"))?;
                        let inputs = [bank, saved, block, current];
                        let (wq, qi) = depth_mix_many(inputs, q)?;
                        let (wk, ki) = depth_mix_many(inputs, k)?;
                        let (wv, vi) = depth_mix_many(inputs, v)?;
                        (qi, ki, vi, None, None, Some([wq, wk, wv]))
                    } else if self.layer == 11 {
                        let saved = prelude.ok_or_else(|| {
                            bad("global core visit needs the saved prelude bank entry")
                        })?;
                        let (wq, qi) = depth_mix_many([bank, saved, current], q)?;
                        let (wk, ki) = depth_mix_many([bank, saved, current], k)?;
                        let (wv, vi) = depth_mix_many([bank, saved, current], v)?;
                        (qi, ki, vi, None, Some([wq, wk, wv]), None)
                    } else {
                        let (wq, qi) = depth_mix(bank, current, q)?;
                        let (wk, ki) = depth_mix(bank, current, k)?;
                        let (wv, vi) = depth_mix(bank, current, v)?;
                        (qi, ki, vi, Some([wq, wk, wv]), None, None)
                    };
                    let attention = self.attention.stage_mixed(
                        file,
                        backend,
                        bank.to_vec(),
                        qi,
                        Some([ki, vi]),
                    )?;
                    (
                        attention,
                        None,
                        None,
                        None,
                        prelude_mix,
                        core_mix,
                        second_mix,
                    )
                } else if self.layer >= 13 {
                    let saved_prelude = prelude.ok_or_else(|| {
                        bad("static core visit needs the saved prelude bank entry")
                    })?;
                    let saved_block = first_block
                        .ok_or_else(|| bad("static core visit needs the saved first block"))?;
                    let (weights, mixed) =
                        depth_mix_many([bank, saved_prelude, saved_block, current], &queries)?;
                    let attention =
                        self.attention
                            .stage_mixed(file, backend, bank.to_vec(), mixed, None)?;
                    (attention, None, None, Some(weights), None, None, None)
                } else if self.layer > 6 {
                    let older = prelude.ok_or_else(|| {
                        bad("static core visit needs the saved prelude bank entry")
                    })?;
                    let (weights, mixed) = depth_mix_many([bank, older, current], &queries)?;
                    let attention =
                        self.attention
                            .stage_mixed(file, backend, bank.to_vec(), mixed, None)?;
                    (attention, None, Some(weights), None, None, None, None)
                } else {
                    let (depth_weights, mixed) = depth_mix(bank, current, &queries)?;
                    let attention =
                        self.attention
                            .stage_mixed(file, backend, bank.to_vec(), mixed, None)?;
                    (attention, Some(depth_weights), None, None, None, None, None)
                }
            }
            _ => return Err(bad("prelude layer is out of depth order")),
        };
        let bank = &attention.output.embedding;
        let mut attention_residual = attention.output.post_convolution.clone();
        if !matches!(self.layer, 6 | 12)
            && let Some(p) = prior
        {
            for (x, &prev) in attention_residual.iter_mut().zip(p.current) {
                *x += prev;
            }
        }
        finite(&attention_residual)?;
        let query = read(self.depth_query, file)?;
        let (depth_weights, mut mlp_input) = if self.layer >= 12 {
            let p = prior.ok_or_else(|| bad("second core block needs the earlier depth bank"))?;
            let prelude = p
                .prelude
                .ok_or_else(|| bad("core visit lacks prelude bank entry"))?;
            let saved = p
                .first_block
                .ok_or_else(|| bad("core visit lacks first-block bank entry"))?;
            let (w, out) = depth_mix_many([bank, prelude, saved, &attention_residual], &query)?;
            (w.to_vec(), out)
        } else if self.layer >= 6 {
            let p = prior.ok_or_else(|| bad("core visit needs the earlier depth bank"))?;
            let prelude = if self.layer == 6 {
                p.current
            } else {
                p.prelude
                    .ok_or_else(|| bad("core visit lacks prelude bank entry"))?
            };
            let (w, out) = depth_mix_many([bank, prelude, &attention_residual], &query)?;
            (w.to_vec(), out)
        } else {
            let (w, out) = depth_mix(bank, &attention_residual, &query)?;
            (w.to_vec(), out)
        };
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
            core_attention_depth_weights,
            second_block_attention_depth_weights,
            global_attention_depth_weights,
            core_global_attention_depth_weights,
            second_block_global_attention_depth_weights,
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
            core_attention_depth_weights: p.core_attention_depth_weights,
            second_block_attention_depth_weights: p.second_block_attention_depth_weights,
            global_attention_depth_weights: p.global_attention_depth_weights,
            core_global_attention_depth_weights: p.core_global_attention_depth_weights,
            second_block_global_attention_depth_weights: p
                .second_block_global_attention_depth_weights,
            attention_residual: p.attention_residual,
            depth_weights: p.depth_weights,
            mlp_input: p.mlp_input,
            experts: p.experts,
            post_mlp_convolution: p.post_mlp_convolution,
            hidden: p.hidden,
        }
    }
}

pub(super) fn depth_mix(
    earlier: &[f32],
    current: &[f32],
    query: &[f32],
) -> Result<([f32; 2], Vec<f32>)> {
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

fn depth_mix_many<const N: usize>(
    states: [&[f32]; N],
    query: &[f32],
) -> Result<([f32; N], Vec<f32>)> {
    let mut bank = states.map(<[f32]>::to_vec);
    let mut scores = [0.0; N];
    let scale = (HIDDEN as f32).sqrt().recip();
    for (s, state) in scores.iter_mut().zip(&mut bank) {
        rms(state, None, DEPTH_RMS_EPS)?;
        *s = scale * dot(state, query);
    }
    finite(&scores)?;
    let peak = scores.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let weights = scores.map(|v| (v - peak).exp());
    let total = weights.iter().sum::<f32>();
    let weights = weights.map(|v| v / total);
    let mut out = vec![0.0; HIDDEN];
    for (w, state) in weights.iter().zip(bank) {
        for (y, x) in out.iter_mut().zip(state) {
            *y += w * x;
        }
    }
    finite(&out)?;
    Ok((weights, out))
}
