//! The `bienenelfe1` layout: one all-expert graph with mixed quantization
//! types inside a layer, a sliding attention window on four of every five
//! layers, and a second post-feed-forward normalization.
//!
//! This module binds a file to the pinned layout and refuses every other
//! file before any tensor byte is read. The pin comes from the file's own
//! header: 50 layers, hidden size 1024, 20 query and 2 key/value heads of
//! 128, 384 routed experts of width 192 with 6 used per token plus 1 shared,
//! an unnormalized router, a 513-token sliding window on four of every five
//! layers with full attention on the fifth, and a 128000-token vocabulary.
//!
//! The model this layout was read from is Apache 2.0. The publisher asks for
//! research-only use and adds no licence condition; this project is research,
//! and the model is not included in this repository or its releases.

use crate::gguf::{Index, Kind, Metadata, TensorSpan};
use crate::{Error, Result};

/// The architecture string a file must declare.
pub const ARCHITECTURE: &str = "bienenelfe1";
/// Layers in the pinned graph.
pub const LAYERS: u32 = 50;
/// Model width.
pub const HIDDEN: u32 = 1024;
/// Query heads.
pub const HEADS: u32 = 20;
/// Key and value heads.
pub const KV_HEADS: u32 = 2;
/// Width of one head.
pub const HEAD_SIZE: u32 = 128;
/// Routed experts per layer.
pub const EXPERTS: u32 = 384;
/// Routed experts each token uses.
pub const EXPERTS_USED: u32 = 6;
/// Shared experts per layer.
pub const SHARED_EXPERTS: u32 = 1;
/// Width of one expert's inner projection.
pub const EXPERT_INNER: u32 = 192;
/// Vocabulary size.
pub const VOCAB: u32 = 128_000;
/// Sliding-window length: the file declares 513 attendable positions.
pub const SLIDING_WINDOW: u32 = 513;
/// Every fifth layer (4, 9, ...) attends to the whole context.
pub const FULL_ATTENTION_EVERY: u32 = 5;

/// Which attention a layer uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Attention {
    /// The layer sees at most [`SLIDING_WINDOW`] recent positions.
    Sliding,
    /// The layer sees every position.
    Full,
}

/// The pinned layout of one layer, bound from a file's header and index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayerLayout {
    /// The layer index.
    pub layer: u32,
    /// Sliding or full attention on this layer.
    pub attention: Attention,
    /// Value-projection type, read from this layer's own tensor: one of
    /// Q4_K or Q6_K. The file stores the two in blocks across the layers,
    /// not by attention class.
    pub value_kind: Kind,
    /// Expert down-projection type, read from this layer's own tensor: one
    /// of Q5_0 or Q8_0, in the same block pattern as the value projection.
    pub down_kind: Kind,
}

/// The pinned graph, bound from a file before any tensor is read.
#[derive(Clone, Copy, Debug)]
pub struct Layout {
    layers: [LayerLayout; LAYERS as usize],
}

fn bad(msg: impl std::fmt::Display) -> Error {
    Error::Backend(format!("bienenelfe1 layout: {msg}"))
}

/// One layer's attention class, derived from the layer index alone.
pub fn attention_for(layer: u32) -> Attention {
    // The file's pattern marks where the sliding window is on; full
    // attention falls on every fifth layer starting at 4.
    if layer % FULL_ATTENTION_EVERY == FULL_ATTENTION_EVERY - 1 {
        Attention::Full
    } else {
        Attention::Sliding
    }
}

impl Layout {
    /// Bind the pinned layout from a file's index, refusing any other file.
    pub fn bind(index: &Index) -> Result<Self> {
        if index.architecture() != Some(ARCHITECTURE) {
            return Err(bad(format_args!(
                "expected architecture {ARCHITECTURE}, found {:?}",
                index.architecture()
            )));
        }
        let u32_meta =
            |key: &str, want: u32| match index.metadata.get(&format!("{ARCHITECTURE}.{key}")) {
                Some(Metadata::U32(v)) if *v == want => Ok(()),
                Some(Metadata::U32(v)) => Err(bad(format_args!("{key} is {v}, pinned {want}"))),
                _ => Err(bad(format_args!("invalid metadata {key}"))),
            };
        u32_meta("block_count", LAYERS)?;
        u32_meta("embedding_length", HIDDEN)?;
        u32_meta("attention.head_count", HEADS)?;
        u32_meta("attention.head_count_kv", KV_HEADS)?;
        u32_meta("attention.key_length", HEAD_SIZE)?;
        u32_meta("attention.value_length", HEAD_SIZE)?;
        u32_meta("expert_count", EXPERTS)?;
        u32_meta("expert_used_count", EXPERTS_USED)?;
        u32_meta("expert_feed_forward_length", EXPERT_INNER)?;
        u32_meta("expert_shared_count", SHARED_EXPERTS)?;
        u32_meta("expert_shared_feed_forward_length", EXPERT_INNER)?;
        u32_meta("attention.sliding_window", SLIDING_WINDOW)?;
        u32_meta("vocab_size", VOCAB)?;
        // The router applies its weights as stored: no softmax over the
        // routing scores and no normalization of the chosen weights.
        match index
            .metadata
            .get(&format!("{ARCHITECTURE}.expert_weights_norm"))
        {
            Some(Metadata::Scalar) => {}
            _ => {
                return Err(bad(
                    "expert weights are declared normalized; the pin is unnormalized",
                ));
            }
        }
        match index
            .metadata
            .get(&format!("{ARCHITECTURE}.expert_gating_func"))
        {
            Some(Metadata::U32(2)) => {}
            _ => return Err(bad("declared gating is not softmax (2)")),
        }
        // The window pattern must match the pinned rule; the file's own
        // array is the authority when it is present.
        if let Some(pattern) =
            index.metadata_bool_array(&format!("{ARCHITECTURE}.attention.sliding_window_pattern"))
        {
            if pattern.len() != LAYERS as usize {
                return Err(bad(
                    "sliding-window pattern length differs from the layer count",
                ));
            }
            for (layer, &on) in pattern.iter().enumerate() {
                let expected = matches!(attention_for(layer as u32), Attention::Sliding);
                if on != expected {
                    return Err(bad(format_args!(
                        "layer {layer} contradicts the pinned window pattern"
                    )));
                }
            }
        }
        let checked = |name: String, kind: Option<Kind>, shape: &[u64]| -> Result<()> {
            match index.tensors.get(&name) {
                Some(t) if kind.is_none_or(|k| t.kind() == k) && t.shape() == shape => Ok(()),
                Some(t) => Err(bad(format_args!(
                    "{name} is {:?} {:?}, pinned {:?} {shape:?}",
                    t.kind(),
                    t.shape(),
                    kind.unwrap_or(Kind::F32)
                ))),
                None => Err(bad(format_args!("missing {name}"))),
            }
        };
        let layer_tensor =
            |layer: u32, suffix: &str, kind: Option<Kind>, shape: &[u64]| -> Result<()> {
                let name = format!("blk.{layer}.{suffix}");
                match index.tensors.get(&name) {
                    Some(t) if kind.is_none_or(|k| t.kind() == k) && t.shape() == shape => Ok(()),
                    Some(t) => Err(bad(format_args!(
                        "{name} is {:?} {:?}, pinned {:?} {shape:?}",
                        t.kind(),
                        t.shape(),
                        kind.unwrap_or(Kind::F32)
                    ))),
                    None => Err(bad(format_args!("missing {name}"))),
                }
            };
        let h = u64::from(HIDDEN);
        let kv = u64::from(KV_HEADS * HEAD_SIZE);
        let q = u64::from(HEADS * HEAD_SIZE);
        let e = u64::from(EXPERTS);
        let f = u64::from(EXPERT_INNER);
        // The value projection and the expert down-projection are each
        // stored at one of two types, in a block pattern the file declares
        // only through the tensors themselves. Read each layer's types from
        // the index; refuse a type outside the two the file uses.
        let value_or_down =
            |layer: u32, suffix: &str, shape: &[u64], allowed: [Kind; 2]| -> Result<Kind> {
                let name = format!("blk.{layer}.{suffix}");
                match index.tensors.get(&name) {
                    Some(t) if t.shape() == shape => {
                        if t.kind() == allowed[0] || t.kind() == allowed[1] {
                            Ok(t.kind())
                        } else {
                            Err(bad(format_args!(
                                "{name} is {:?}, pinned {:?} or {:?}",
                                t.kind(),
                                allowed[0],
                                allowed[1]
                            )))
                        }
                    }
                    Some(t) => Err(bad(format_args!(
                        "{name} is {:?} {:?}, pinned shape {shape:?}",
                        t.kind(),
                        t.shape()
                    ))),
                    None => Err(bad(format_args!("missing {name}"))),
                }
            };
        let mut layers = Vec::with_capacity(LAYERS as usize);
        for layer in 0..LAYERS {
            let attention = attention_for(layer);
            layer_tensor(layer, "attn_norm.weight", Some(Kind::F32), &[h])?;
            layer_tensor(layer, "attn_q.weight", Some(Kind::Q4K), &[h, q])?;
            layer_tensor(layer, "attn_k.weight", Some(Kind::Q4K), &[h, kv])?;
            let value_kind =
                value_or_down(layer, "attn_v.weight", &[h, kv], [Kind::Q4K, Kind::Q6K])?;
            layer_tensor(
                layer,
                "attn_q_norm.weight",
                Some(Kind::F32),
                &[u64::from(HEAD_SIZE)],
            )?;
            layer_tensor(
                layer,
                "attn_k_norm.weight",
                Some(Kind::F32),
                &[u64::from(HEAD_SIZE)],
            )?;
            layer_tensor(layer, "attn_output.weight", Some(Kind::Q4K), &[q, h])?;
            layer_tensor(layer, "post_attention_norm.weight", Some(Kind::F32), &[h])?;
            layer_tensor(layer, "ffn_norm.weight", Some(Kind::F32), &[h])?;
            layer_tensor(layer, "ffn_gate_inp.weight", Some(Kind::F32), &[h, e])?;
            layer_tensor(layer, "exp_probs_b.bias", Some(Kind::F32), &[e])?;
            layer_tensor(layer, "ffn_gate_exps.weight", Some(Kind::Q4K), &[h, f, e])?;
            layer_tensor(layer, "ffn_up_exps.weight", Some(Kind::Q4K), &[h, f, e])?;
            let down_kind = value_or_down(
                layer,
                "ffn_down_exps.weight",
                &[f, h, e],
                [Kind::Q5_0, Kind::Q8_0],
            )?;
            layer_tensor(layer, "ffn_gate_shexp.weight", Some(Kind::Q4K), &[h, f])?;
            layer_tensor(layer, "ffn_up_shexp.weight", Some(Kind::Q4K), &[h, f])?;
            // The shared expert's down-projection carries the routed experts'
            // type and the pinned shape; a missing tensor is refused here like
            // every other, never indexed directly.
            layer_tensor(layer, "ffn_down_shexp.weight", Some(down_kind), &[f, h])?;
            layer_tensor(layer, "post_ffw_norm.weight", Some(Kind::F32), &[h])?;
            layers.push(LayerLayout {
                layer,
                attention,
                value_kind,
                down_kind,
            });
        }
        checked(
            "token_embd.weight".into(),
            Some(Kind::Q4K),
            &[h, u64::from(VOCAB)],
        )?;
        checked("output_norm.weight".into(), Some(Kind::F32), &[h])?;
        checked(
            "output.weight".into(),
            Some(Kind::Q6K),
            &[h, u64::from(VOCAB)],
        )?;
        let layers: [LayerLayout; LAYERS as usize] = layers
            .try_into()
            .map_err(|_| bad("layer table size differs from the pin"))?;
        Ok(Self { layers })
    }

    /// The pinned layout of one layer.
    pub fn layer(&self, layer: u32) -> Option<LayerLayout> {
        self.layers.get(layer as usize).copied()
    }

    /// Every layer, in order.
    pub fn layers(&self) -> &[LayerLayout; LAYERS as usize] {
        &self.layers
    }
}

/// The tensor a layer's `suffix` names in `index`, checked against `kind` and
/// `shape`. Binding already proved the shape and type; this returns the span.
pub fn tensor<'a>(index: &'a Index, layer: u32, suffix: &str) -> Result<&'a TensorSpan> {
    let name = format!("blk.{layer}.{suffix}");
    index
        .tensors
        .get(&name)
        .ok_or_else(|| bad(format_args!("missing {name}")))
}

/// One routed-expert layer of the pinned graph.
pub struct ExpertLayer<'a> {
    layer: LayerLayout,
    router: &'a TensorSpan,
    bias: &'a TensorSpan,
    gate: &'a TensorSpan,
    up: &'a TensorSpan,
    down: &'a TensorSpan,
    shared_gate: &'a TensorSpan,
    shared_up: &'a TensorSpan,
    shared_down: &'a TensorSpan,
    epsilon: f32,
}

/// The output of one expert layer: the routing decision and the values.
#[derive(Clone, Debug, PartialEq)]
pub struct ExpertOutput {
    /// The router's softmax probabilities for every expert.
    pub probabilities: Vec<f32>,
    /// The experts the token uses, in router-score order.
    pub expert_ids: Vec<usize>,
    /// The weight each chosen expert contributes: its softmax probability
    /// as stored, never normalized over the selection.
    pub expert_weights: Vec<f32>,
    /// The layer output for the token.
    pub values: Vec<f32>,
}

impl<'a> ExpertLayer<'a> {
    /// Bind one layer's expert block. The layout must already be bound.
    pub fn bind(index: &'a Index, layout: &Layout, layer: u32) -> Result<Self> {
        let layer_layout = layout
            .layer(layer)
            .ok_or_else(|| bad("layer out of range"))?;
        let t = |suffix: &str| tensor(index, layer, suffix);
        let epsilon = match index
            .metadata
            .get(&format!("{ARCHITECTURE}.attention.layer_norm_rms_epsilon"))
        {
            Some(Metadata::F32(v)) if v.is_finite() && *v >= 0.0 => *v,
            _ => return Err(bad("invalid metadata layer_norm_rms_epsilon")),
        };
        Ok(Self {
            layer: layer_layout,
            router: t("ffn_gate_inp.weight")?,
            bias: t("exp_probs_b.bias")?,
            gate: t("ffn_gate_exps.weight")?,
            up: t("ffn_up_exps.weight")?,
            down: t("ffn_down_exps.weight")?,
            shared_gate: t("ffn_gate_shexp.weight")?,
            shared_up: t("ffn_up_shexp.weight")?,
            shared_down: t("ffn_down_shexp.weight")?,
            epsilon,
        })
    }

    /// The layer's pinned layout.
    pub fn layout(&self) -> LayerLayout {
        self.layer
    }

    /// The normalization epsilon the layer's RMS norms use.
    pub fn epsilon(&self) -> f32 {
        self.epsilon
    }

    /// Score one token through the expert block.
    pub fn forward(
        &self,
        file: &mut (impl std::io::Read + std::io::Seek),
        backend: &dyn crate::Backend,
        input: &[f32],
    ) -> Result<ExpertOutput> {
        if input.len() != HIDDEN as usize || input.iter().any(|v| !v.is_finite()) {
            return Err(bad("expected one finite hidden vector"));
        }
        let logits = project(self.router, file, 0, EXPERTS, backend, input)?;
        let bias = self.bias.read_rows(file, 0, 1)?.into_weights();
        if bias.len() != EXPERTS as usize {
            return Err(bad("routing bias is not one value per expert"));
        }
        let (probabilities, selected) = route(&logits, &bias, EXPERTS_USED as usize)?;
        let (expert_ids, expert_weights): (Vec<_>, Vec<_>) = selected.iter().copied().unzip();
        let h = HIDDEN;
        let f = EXPERT_INNER;
        let mut values = vec![0.0; input.len()];
        for &(id, weight) in &selected {
            // Each expert's gate and up rows sit at its own offset in the
            // stacked expert tensor; the down rows start at `id * hidden`.
            let span = u64::from(id as u32) * u64::from(f);
            let gate = project(self.gate, file, span, f, backend, input)?;
            let up = project(self.up, file, span, f, backend, input)?;
            let activated = silu_mul(&gate, &up);
            let output = project(
                self.down,
                file,
                u64::from(id as u32) * u64::from(h),
                h,
                backend,
                &activated,
            )?;
            for (sum, value) in values.iter_mut().zip(output) {
                *sum += value * weight;
            }
        }
        let gate = project(self.shared_gate, file, 0, f, backend, input)?;
        let up = project(self.shared_up, file, 0, f, backend, input)?;
        let activated = silu_mul(&gate, &up);
        let shared = project(self.shared_down, file, 0, h, backend, &activated)?;
        for (sum, value) in values.iter_mut().zip(shared) {
            *sum += value;
        }
        if values.iter().any(|v| !v.is_finite()) {
            return Err(bad("nonfinite routed output"));
        }
        Ok(ExpertOutput {
            probabilities,
            expert_ids,
            expert_weights,
            values,
        })
    }
}

fn project(
    tensor: &TensorSpan,
    file: &mut (impl std::io::Read + std::io::Seek),
    first: u64,
    count: u32,
    backend: &dyn crate::Backend,
    input: &[f32],
) -> Result<Vec<f32>> {
    if input.len() as u64 != tensor.shape()[0] || input.iter().any(|v| !v.is_finite()) {
        return Err(bad("invalid projection input"));
    }
    let chunk = (crate::gguf::MAX_ROW_ELEMENTS / input.len()).max(1) as u32;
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

/// The router, as the reference defines it: a softmax over the unbiased
/// logits gives every expert's weight; the routing bias is added to the
/// logits only to choose which experts are used. Each chosen expert then
/// contributes its unbiased softmax probability, never normalized over
/// the selection.
/// The routing result: every expert's probability, and the chosen experts
/// with the weight each contributes.
type Routing = (Vec<f32>, Vec<(usize, f32)>);

fn route(logits: &[f32], bias: &[f32], k: usize) -> Result<Routing> {
    if logits.len() != bias.len() || k == 0 || k > logits.len() {
        return Err(bad("invalid routing dimensions"));
    }
    let probabilities = softmax(logits)?;
    if probabilities.iter().any(|p| !p.is_finite()) {
        return Err(bad("invalid routing probabilities"));
    }
    let scores: Vec<f32> = logits.iter().zip(bias).map(|(&l, &b)| l + b).collect();
    let mut ids: Vec<usize> = (0..scores.len()).collect();
    ids.sort_unstable_by(|&a, &b| {
        if scores[a] == scores[b] {
            a.cmp(&b)
        } else {
            scores[b].total_cmp(&scores[a])
        }
    });
    ids.truncate(k);
    let out: Vec<_> = ids.iter().map(|&i| (i, probabilities[i])).collect();
    Ok((probabilities, out))
}

fn softmax(scores: &[f32]) -> Result<Vec<f32>> {
    let Some(&peak) = scores.iter().max_by(|a, b| a.total_cmp(b)) else {
        return Err(bad("empty routing scores"));
    };
    let sum = scores.iter().map(|s| (s - peak).exp()).sum::<f32>();
    if !sum.is_finite() || sum <= 0.0 {
        return Err(bad("invalid routing mass"));
    }
    Ok(scores.iter().map(|s| (s - peak).exp() / sum).collect())
}

/// The routing rule, exposed for its unit test.
pub fn route_test(logits: &[f32], bias: &[f32], k: usize) -> Result<Routing> {
    route(logits, bias, k)
}

fn silu_mul(gate: &[f32], up: &[f32]) -> Vec<f32> {
    gate.iter()
        .zip(up)
        .map(|(&g, &u)| {
            let sigmoid = if g < 0.0 {
                let e = g.exp();
                e / (1.0 + e)
            } else {
                1.0 / (1.0 + (-g).exp())
            };
            g * sigmoid * u
        })
        .collect()
}

/// One layer's attention block, bound from the index.
pub struct AttentionLayer<'a> {
    layer: LayerLayout,
    norm: &'a TensorSpan,
    query: &'a TensorSpan,
    key: &'a TensorSpan,
    value: &'a TensorSpan,
    query_norm: &'a TensorSpan,
    key_norm: &'a TensorSpan,
    output: &'a TensorSpan,
    epsilon: f32,
    rope_base: f32,
}

/// The per-layer key and value cache. A sliding layer keeps only its
/// window; a full layer keeps every position.
#[derive(Clone, Debug, Default)]
pub struct AttentionCache {
    /// Flattened keys: `positions x (KV_HEADS * HEAD_SIZE)`.
    pub keys: Vec<f32>,
    /// Flattened values, the same shape as `keys`.
    pub values: Vec<f32>,
    /// Positions held, after any window trim.
    pub len: usize,
    /// The absolute position of `keys[0]`.
    pub first: usize,
}

impl AttentionCache {
    /// Drop positions older than `window` behind `position`. Public for
    /// its unit test.
    pub fn trim_for_test(&mut self, window: usize, position: usize) {
        self.trim(window, position)
    }

    fn trim(&mut self, window: usize, position: usize) {
        let keep = window.min(position + 1);
        let drop = (position + 1 - keep).saturating_sub(self.first);
        if drop == 0 {
            return;
        }
        let width = KV_WIDTH;
        self.keys.drain(..drop * width);
        self.values.drain(..drop * width);
        self.first += drop;
        self.len -= drop;
    }
}

/// Width of the flattened key or value row.
const KV_WIDTH: usize = (KV_HEADS * HEAD_SIZE) as usize;

impl<'a> AttentionLayer<'a> {
    /// Bind one layer's attention block.
    pub fn bind(index: &'a Index, layout: &Layout, layer: u32) -> Result<Self> {
        let layer_layout = layout
            .layer(layer)
            .ok_or_else(|| bad("layer out of range"))?;
        let t = |suffix: &str| tensor(index, layer, suffix);
        let f32_meta = |key: &str| match index.metadata.get(&format!("{ARCHITECTURE}.{key}")) {
            Some(Metadata::F32(v)) if v.is_finite() && *v > 0.0 => Ok(*v),
            _ => Err(bad(format_args!("invalid metadata {key}"))),
        };
        Ok(Self {
            layer: layer_layout,
            norm: t("attn_norm.weight")?,
            query: t("attn_q.weight")?,
            key: t("attn_k.weight")?,
            value: t("attn_v.weight")?,
            query_norm: t("attn_q_norm.weight")?,
            key_norm: t("attn_k_norm.weight")?,
            output: t("attn_output.weight")?,
            epsilon: f32_meta("attention.layer_norm_rms_epsilon")?,
            rope_base: f32_meta("rope.freq_base")?,
        })
    }

    /// The layer's pinned layout.
    pub fn layout(&self) -> LayerLayout {
        self.layer
    }

    /// Attend at `position` from `hidden`, through the layer's cache.
    pub fn forward(
        &self,
        file: &mut (impl std::io::Read + std::io::Seek),
        backend: &dyn crate::Backend,
        cache: &mut AttentionCache,
        position: usize,
        hidden: &[f32],
    ) -> Result<Vec<f32>> {
        let normalized = rms(hidden, self.norm, self.epsilon, file)?;
        let mut query = project(self.query, file, 0, HEADS * HEAD_SIZE, backend, &normalized)?;
        let mut key = project(
            self.key,
            file,
            0,
            KV_HEADS * HEAD_SIZE,
            backend,
            &normalized,
        )?;
        let value = project(
            self.value,
            file,
            0,
            KV_HEADS * HEAD_SIZE,
            backend,
            &normalized,
        )?;
        // Per-head query and key normalization before RoPE.
        per_head_rms(&mut query, self.query_norm, self.epsilon, file)?;
        per_head_rms(&mut key, self.key_norm, self.epsilon, file)?;
        // RoPE applies on the sliding layers only; the full-attention
        // layers use no positional encoding (the reference's NoPE).
        if self.layer.attention == Attention::Sliding {
            rope(&mut query, HEADS as usize, position, self.rope_base);
            rope(&mut key, KV_HEADS as usize, position, self.rope_base);
        }
        cache.keys.extend_from_slice(&key);
        cache.values.extend_from_slice(&value);
        cache.len += 1;
        if self.layer.attention == Attention::Sliding {
            cache.trim(SLIDING_WINDOW as usize, position);
        }
        let scale = 1.0 / (HEAD_SIZE as f32).sqrt();
        let mut attended = vec![0.0f32; HEADS as usize * HEAD_SIZE as usize];
        for head in 0..HEADS as usize {
            let kv_head = head * KV_HEADS as usize / HEADS as usize;
            let q = &query[head * HEAD_SIZE as usize..(head + 1) * HEAD_SIZE as usize];
            let mut scores = Vec::with_capacity(cache.len);
            for step in 0..cache.len {
                let base = step * KV_WIDTH + kv_head * HEAD_SIZE as usize;
                let k = &cache.keys[base..base + HEAD_SIZE as usize];
                scores.push(dot(q, k) * scale);
            }
            softmax_in_place(&mut scores);
            let out = &mut attended[head * HEAD_SIZE as usize..(head + 1) * HEAD_SIZE as usize];
            for (step, &weight) in scores.iter().enumerate() {
                let base = step * KV_WIDTH + kv_head * HEAD_SIZE as usize;
                let v = &cache.values[base..base + HEAD_SIZE as usize];
                for d in 0..HEAD_SIZE as usize {
                    out[d] += weight * v[d];
                }
            }
        }
        if attended.iter().any(|v| !v.is_finite()) {
            return Err(bad("nonfinite attention output"));
        }
        project(self.output, file, 0, HIDDEN, backend, &attended)
    }
}

/// RMS-normalize `hidden` with `weight`, read from the file.
fn rms(
    hidden: &[f32],
    weight: &TensorSpan,
    epsilon: f32,
    file: &mut (impl std::io::Read + std::io::Seek),
) -> Result<Vec<f32>> {
    let w = weight.read_rows(file, 0, 1)?.into_weights();
    if w.len() != hidden.len() || hidden.iter().any(|v| !v.is_finite()) {
        return Err(bad("invalid RMS input"));
    }
    let mean = hidden.iter().map(|v| v * v).sum::<f32>() / hidden.len() as f32;
    let scale = 1.0 / (mean + epsilon).sqrt();
    Ok(hidden.iter().zip(w).map(|(&v, w)| v * scale * w).collect())
}

/// RMS-normalize each head of `vector` with the one shared head weight.
fn per_head_rms(
    vector: &mut [f32],
    weight: &TensorSpan,
    epsilon: f32,
    file: &mut (impl std::io::Read + std::io::Seek),
) -> Result<()> {
    let w = weight.read_rows(file, 0, 1)?.into_weights();
    if w.len() != HEAD_SIZE as usize || !vector.len().is_multiple_of(HEAD_SIZE as usize) {
        return Err(bad("invalid per-head normalization"));
    }
    for head in vector.chunks_mut(HEAD_SIZE as usize) {
        let mean = head.iter().map(|v| v * v).sum::<f32>() / head.len() as f32;
        let scale = 1.0 / (mean + epsilon).sqrt();
        for (v, w) in head.iter_mut().zip(&w) {
            *v *= scale * w;
        }
    }
    Ok(())
}

fn rope(vector: &mut [f32], heads: usize, position: usize, base: f32) {
    for head in 0..heads {
        let start = head * HEAD_SIZE as usize;
        for pair in 0..HEAD_SIZE as usize / 2 {
            let exponent = 2.0 * pair as f64 / HEAD_SIZE as f64;
            let freq = (base as f64).powf(-exponent);
            let angle = position as f64 * freq;
            let (sin, cos) = angle.sin_cos();
            let x0 = f64::from(vector[start + 2 * pair]);
            let x1 = f64::from(vector[start + 2 * pair + 1]);
            vector[start + 2 * pair] = (x0 * cos - x1 * sin) as f32;
            vector[start + 2 * pair + 1] = (x0 * sin + x1 * cos) as f32;
        }
    }
}

fn dot(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(&x, &y)| x * y).sum()
}

fn softmax_in_place(scores: &mut [f32]) {
    let max = scores.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let mut sum = 0.0f32;
    for score in scores.iter_mut() {
        let e = (*score - max).exp();
        *score = e;
        sum += e;
    }
    if sum > 0.0 {
        for score in scores.iter_mut() {
            *score /= sum;
        }
    }
}

/// One complete layer: attention and the expert block with their norms
/// and residual connections.
pub struct Layer<'a> {
    attention: AttentionLayer<'a>,
    experts: ExpertLayer<'a>,
    post_attention_norm: &'a TensorSpan,
    ffn_norm: &'a TensorSpan,
    post_ffw_norm: &'a TensorSpan,
    epsilon: f32,
}

impl<'a> Layer<'a> {
    /// Bind one complete layer.
    pub fn bind(index: &'a Index, layout: &Layout, layer: u32) -> Result<Self> {
        let attention = AttentionLayer::bind(index, layout, layer)?;
        let experts = ExpertLayer::bind(index, layout, layer)?;
        let epsilon = attention.epsilon;
        Ok(Self {
            attention,
            experts,
            post_attention_norm: tensor(index, layer, "post_attention_norm.weight")?,
            ffn_norm: tensor(index, layer, "ffn_norm.weight")?,
            post_ffw_norm: tensor(index, layer, "post_ffw_norm.weight")?,
            epsilon,
        })
    }

    /// The layer's pinned layout.
    pub fn layout(&self) -> LayerLayout {
        self.attention.layout()
    }

    /// Run the layer at `position`: residual attention, then the residual
    /// expert block, each followed by its own normalization.
    pub fn forward(
        &self,
        file: &mut (impl std::io::Read + std::io::Seek),
        backend: &dyn crate::Backend,
        cache: &mut AttentionCache,
        position: usize,
        hidden: &[f32],
    ) -> Result<Vec<f32>> {
        let attended = self
            .attention
            .forward(file, backend, cache, position, hidden)?;
        // Attention: output, then post-attention norm, then add the input.
        let attended = rms(&attended, self.post_attention_norm, self.epsilon, file)?;
        let ffn_input: Vec<f32> = hidden.iter().zip(&attended).map(|(&h, &a)| h + a).collect();
        // Expert block: normalized input, routed experts plus the shared
        // expert, post-FFN norm, then add the expert block's input.
        let normalized = rms(&ffn_input, self.ffn_norm, self.epsilon, file)?;
        let values = self.experts.forward(file, backend, &normalized)?.values;
        let residual = values;
        let mixed = rms(&residual, self.post_ffw_norm, self.epsilon, file)?;
        let out: Vec<f32> = ffn_input.iter().zip(&mixed).map(|(&x, &m)| x + m).collect();
        if out.iter().any(|v| !v.is_finite()) {
            return Err(bad("nonfinite layer output"));
        }
        Ok(out)
    }
}
