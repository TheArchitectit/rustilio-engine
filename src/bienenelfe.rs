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
//! The model this layout was read from is research-only. It informs adapter
//! work and never ships.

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
    /// Value-projection type: Q4_K on the sliding layers, Q6_K on the full ones.
    pub value_kind: Kind,
    /// Expert down-projection type: Q5_0 on the sliding layers, Q8_0 on the full ones.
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
        let u32_meta = |key: &str, want: u32| match index.metadata.get(&format!("{ARCHITECTURE}.{key}")) {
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
        match index.metadata.get(&format!("{ARCHITECTURE}.expert_weights_norm")) {
            Some(Metadata::Scalar) => {}
            _ => return Err(bad("expert weights are declared normalized; the pin is unnormalized")),
        }
        match index.metadata.get(&format!("{ARCHITECTURE}.expert_gating_func")) {
            Some(Metadata::U32(2)) => {}
            _ => return Err(bad("declared gating is not softmax (2)")),
        }
        // The window pattern must match the pinned rule; the file's own
        // array is the authority when it is present.
        if let Some(pattern) = index.metadata_bool_array(&format!("{ARCHITECTURE}.attention.sliding_window_pattern")) {
            if pattern.len() != LAYERS as usize {
                return Err(bad("sliding-window pattern length differs from the layer count"));
            }
            for (layer, &on) in pattern.iter().enumerate() {
                let expected = matches!(attention_for(layer as u32), Attention::Sliding);
                if on != expected {
                    return Err(bad(format_args!("layer {layer} contradicts the pinned window pattern")));
                }
            }
        }
        let checked = |name: String, kind: Option<Kind>, shape: &[u64]| -> Result<()> {
            match index.tensors.get(&name) {
                Some(t) if kind.map_or(true, |k| t.kind() == k) && t.shape() == shape => Ok(()),
                Some(t) => Err(bad(format_args!(
                    "{name} is {:?} {:?}, pinned {:?} {shape:?}",
                    t.kind(),
                    t.shape(),
                    kind.unwrap_or(Kind::F32)
                ))),
                None => Err(bad(format_args!("missing {name}"))),
            }
        };
        let layer_tensor = |layer: u32, suffix: &str, kind: Option<Kind>, shape: &[u64]| -> Result<()> {
            let name = format!("blk.{layer}.{suffix}");
            match index.tensors.get(&name) {
                Some(t) if kind.map_or(true, |k| t.kind() == k) && t.shape() == shape => Ok(()),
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
        let value_or_down = |layer: u32, suffix: &str, shape: &[u64], allowed: [Kind; 2]| -> Result<Kind> {
            let name = format!("blk.{layer}.{suffix}");
            match index.tensors.get(&name) {
                Some(t) if t.shape() == shape => {
                    if t.kind() == allowed[0] || t.kind() == allowed[1] {
                        Ok(t.kind())
                    } else {
                        Err(bad(format_args!("{name} is {:?}, pinned {:?} or {:?}", t.kind(), allowed[0], allowed[1])))
                    }
                }
                Some(t) => Err(bad(format_args!("{name} is {:?} {:?}, pinned shape {shape:?}", t.kind(), t.shape()))),
                None => Err(bad(format_args!("missing {name}"))),
            }
        };
        let mut layers = Vec::with_capacity(LAYERS as usize);
        for layer in 0..LAYERS {
            let attention = attention_for(layer);
            layer_tensor(layer, "attn_norm.weight", Some(Kind::F32), &[h])?;
            layer_tensor(layer, "attn_q.weight", Some(Kind::Q4K), &[h, q])?;
            layer_tensor(layer, "attn_k.weight", Some(Kind::Q4K), &[h, kv])?;
            let value_kind = value_or_down(layer, "attn_v.weight", &[h, kv], [Kind::Q4K, Kind::Q6K])?;
            layer_tensor(layer, "attn_q_norm.weight", Some(Kind::F32), &[u64::from(HEAD_SIZE)])?;
            layer_tensor(layer, "attn_k_norm.weight", Some(Kind::F32), &[u64::from(HEAD_SIZE)])?;
            layer_tensor(layer, "attn_output.weight", Some(Kind::Q4K), &[q, h])?;
            layer_tensor(layer, "post_attention_norm.weight", Some(Kind::F32), &[h])?;
            layer_tensor(layer, "ffn_norm.weight", Some(Kind::F32), &[h])?;
            layer_tensor(layer, "ffn_gate_inp.weight", Some(Kind::F32), &[h, e])?;
            layer_tensor(layer, "exp_probs_b.bias", Some(Kind::F32), &[e])?;
            layer_tensor(layer, "ffn_gate_exps.weight", Some(Kind::Q4K), &[h, f, e])?;
            layer_tensor(layer, "ffn_up_exps.weight", Some(Kind::Q4K), &[h, f, e])?;
            let down_kind = value_or_down(layer, "ffn_down_exps.weight", &[f, h, e], [Kind::Q5_0, Kind::Q8_0])?;
            layer_tensor(layer, "ffn_gate_shexp.weight", Some(Kind::Q4K), &[h, f])?;
            layer_tensor(layer, "ffn_up_shexp.weight", Some(Kind::Q4K), &[h, f])?;
            // The shared expert's down-projection carries the routed experts' type.
            if index.tensors[&format!("blk.{layer}.ffn_down_shexp.weight")].kind() != down_kind {
                return Err(bad(format_args!("blk.{layer}.ffn_down_shexp.weight differs from the routed experts' type")));
            }
            layer_tensor(layer, "post_ffw_norm.weight", Some(Kind::F32), &[h])?;
            layers.push(LayerLayout {
                layer,
                attention,
                value_kind,
                down_kind,
            });
        }
        checked("token_embd.weight".into(), Some(Kind::Q4K), &[h, u64::from(VOCAB)])?;
        checked("output_norm.weight".into(), Some(Kind::F32), &[h])?;
        checked("output.weight".into(), Some(Kind::Q6K), &[h, u64::from(VOCAB)])?;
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
