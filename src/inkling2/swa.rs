// spec: inkling2-first-swa-01, inkling2-first-swa-02
//! Packed Inkling-2 Mini static sliding and bounded global prelude and core attention.
//!
//! No model/session interface: a successful step returns the attention branch,
//! before the MLP or depth residual mix. State belongs to this bound adapter.
use super::{bad, sigmoid};
use crate::{
    Backend, Matrix, Result,
    gguf::{Index, Kind, MAX_ROW_ELEMENTS, Metadata, TensorSpan},
};
use half::{bf16, f16};
use std::{
    collections::VecDeque,
    io::{Read, Seek},
};

pub(super) const HIDDEN: usize = 2304;
const HEAD: usize = 128;
const QUERY_HEADS: usize = 24;
const KV_HEADS: usize = 8;
const REL: usize = 16;
const Q: usize = QUERY_HEADS * HEAD;
const KV: usize = KV_HEADS * HEAD;
const WINDOW: usize = 1024;
const MAX_POSITION: usize = 1_048_576;
const GLOBAL_REFERENCE_LIMIT: usize = 16_384;
const VOCAB: usize = 200_058;
const VOCAB_PAD: usize = 201_024;

#[derive(Default)]
struct CausalState {
    keys: VecDeque<Vec<f16>>,
    values: VecDeque<Vec<f16>>,
    k_conv: History,
    v_conv: History,
    o_conv: History,
    pos: usize,
}

#[derive(Default)]
pub(super) struct History(VecDeque<Vec<bf16>>);
impl History {
    pub(super) fn preview(&self, coefficients: &[f32], x: &[f32]) -> Vec<f32> {
        x.iter()
            .enumerate()
            .map(|(c, &current)| {
                let w = &coefficients[c * 4..c * 4 + 4];
                let earlier = self.0.iter().zip(&w[3 - self.0.len()..3]);
                (earlier.fold(0.0, |sum, (row, &weight)| sum + row[c].to_f32() * weight)
                    + current * w[3]
                    + current)
                    / 5.0f32.sqrt()
            })
            .collect()
    }
    fn preview_dynamic(&self, static_taps: &[f32], x: &[f32], dynamic: &[f32]) -> Vec<f32> {
        x.iter()
            .enumerate()
            .map(|(c, &current)| {
                let sw = &static_taps[c * 4..c * 4 + 4];
                let head = c / HEAD;
                let dw = &dynamic[head * 4..head * 4 + 4];
                let start = 3 - self.0.len();
                let mut value = current * sw[3];
                for (j, row) in self.0.iter().enumerate() {
                    value += row[c].to_f32() * sw[start + j];
                }
                value += current * dw[0];
                for (j, row) in self.0.iter().rev().enumerate() {
                    value += row[c].to_f32() * dw[j + 1];
                }
                (current + value) / 3.0
            })
            .collect()
    }
    pub(super) fn stage(input: &[f32]) -> Result<Vec<bf16>> {
        let row: Vec<_> = input.iter().copied().map(bf16::from_f32).collect();
        if row.iter().any(|x| !x.is_finite()) {
            return Err(bad("nonfinite BF16 short-conv state"));
        }
        Ok(row)
    }
    pub(super) fn commit(&mut self, row: Vec<bf16>) {
        if self.0.len() == 3 {
            self.0.pop_front();
        }
        self.0.push_back(row);
    }
}

struct Weights<'a> {
    embedding: &'a TensorSpan,
    emb_norm: &'a TensorSpan,
    q: &'a TensorSpan,
    k: &'a TensorSpan,
    v: &'a TensorSpan,
    rel: &'a TensorSpan,
    sink: &'a TensorSpan,
    gate: &'a TensorSpan,
    out: &'a TensorSpan,
    q_clip: &'a TensorSpan,
    rel_clip: &'a TensorSpan,
    rel_bias: &'a TensorSpan,
    k_conv: &'a TensorSpan,
    v_conv: &'a TensorSpan,
    o_conv: &'a TensorSpan,
}

enum AttentionInputs<'a> {
    Static(&'a TensorSpan),
    Global {
        norm: [&'a TensorSpan; 3],
        dynamic: [&'a TensorSpan; 2],
        floor: u32,
        alpha: f32,
    },
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Scope {
    Sliding,
    Global,
}

pub(super) struct PackedAttention<'a> {
    w: Weights<'a>,
    inputs: AttentionInputs<'a>,
    state: CausalState,
    eps: f32,
    qk_threshold: f32,
    rel_threshold: f32,
}

pub struct SwaOutput {
    pub embedding: Vec<f32>,
    pub dynamic_kv_taps: Option<[Vec<f32>; 2]>,
    pub key_before_short_conv: Vec<f32>,
    pub key_after_short_conv: Vec<f32>,
    pub value_before_short_conv: Vec<f32>,
    pub value_after_short_conv: Vec<f32>,
    pub gated_attention: Vec<f32>,
    pub projected: Vec<f32>,
    pub post_convolution: Vec<f32>,
}

pub(super) struct PendingSwa {
    pub(super) output: SwaOutput,
    key: Vec<f16>,
    value: Vec<f16>,
    lag_k: Vec<bf16>,
    lag_v: Vec<bf16>,
    lag_o: Vec<bf16>,
}

pub struct SwaLayer0<'a>(PackedAttention<'a>);

impl<'a> SwaLayer0<'a> {
    pub fn bind(index: &'a Index) -> Result<Self> {
        Ok(Self(PackedAttention::bind(index, 0)?))
    }
    pub fn position(&self) -> usize {
        self.0.position()
    }
    pub fn step(
        &mut self,
        file: &mut (impl Read + Seek),
        backend: &dyn Backend,
        id: u32,
    ) -> Result<SwaOutput> {
        let staged = self.0.stage(file, backend, id)?;
        Ok(self.0.commit(staged))
    }
}

impl<'a> PackedAttention<'a> {
    pub(super) fn bind(index: &'a Index, layer: u32) -> Result<Self> {
        if layer > 17 {
            return Err(bad("attention is only bound through the first core pass"));
        }
        Self::bind_for_layer(index, layer)
    }

    pub(super) fn bind_coda_entry(index: &'a Index) -> Result<Self> {
        Self::bind_for_layer(index, 18)
    }

    pub(super) fn bind_coda_next(index: &'a Index) -> Result<Self> {
        Self::bind_for_layer(index, 19)
    }

    // The pinned Mini profile uses static attention at layers 20 through 22
    // and global attention at 23, without reinterpreting another file's pattern.
    pub(super) fn bind_coda_q8(index: &'a Index, layer: u32) -> Result<Self> {
        if !(20..=23).contains(&layer) {
            return Err(bad("unsupported unscaled coda attention visit"));
        }
        Self::bind_for_layer(index, layer)
    }

    fn bind_for_layer(index: &'a Index, layer: u32) -> Result<Self> {
        if index.architecture() != Some("inkling2_loop") {
            return Err(bad("prelude attention expects an inkling2_loop GGUF"));
        }
        for (name, expected) in [
            ("embedding_length", HIDDEN),
            ("attention.key_length", HEAD),
            ("attention.value_length", HEAD),
            ("attention.relative_length", REL),
            ("attention.relative_extent", WINDOW),
            ("attention.sliding_window", WINDOW),
            ("shortconv.l_cache", 4),
            ("vocab_size", VOCAB_PAD),
            ("vocab_size_unpadded", VOCAB),
            ("context_length", MAX_POSITION),
        ] {
            if index.metadata.get(&format!("inkling2_loop.{name}"))
                != Some(&Metadata::U32(expected as u32))
            {
                return Err(bad(format_args!("unsupported prelude attention {name}")));
            }
        }
        let scalar = |name| match index.metadata.get(&format!("inkling2_loop.{name}")) {
            Some(Metadata::F32(x)) if x.is_finite() && *x > 0.0 => Ok(*x),
            _ => Err(bad(format_args!("missing or invalid {name}"))),
        };
        let checked = |name: &str, kind, shape: &[usize]| {
            let dims: Vec<_> = shape.iter().map(|&n| n as u64).collect();
            match index.tensors.get(name) {
                Some(t) if t.shape() == dims && t.kind() == kind => Ok(t),
                _ => Err(bad(format_args!("invalid or missing {name}"))),
            }
        };
        let layer_name = |suffix| format!("blk.{layer}.{suffix}");
        let bind_layer = |suffix, kind, dims: &[usize]| checked(&layer_name(suffix), kind, dims);
        let f = Kind::F32;
        let q8 = Kind::Q8_0;
        // This is the packed-branch layout with raw four-tap coefficients,
        // combined gate/up and a single shared attention input norm.
        let expert_kind = if (20..=23).contains(&layer) {
            Kind::Q8_0
        } else {
            Kind::Nvfp4
        };
        let _ = bind_layer("ffn_gate_up_exps.weight", expert_kind, &[HIDDEN, 2304, 128])?;
        let inputs = if matches!(layer, 5 | 11 | 17 | 23) {
            let floor = match index
                .metadata
                .get("inkling2_loop.attention.log_scale_floor")
            {
                Some(Metadata::U32(v)) if *v > 0 => *v,
                _ => return Err(bad("missing global log position scale floor")),
            };
            if index.tensors.contains_key(&layer_name("attn_norm.weight")) {
                return Err(bad("mixed static and global attention tensor layouts"));
            }
            AttentionInputs::Global {
                norm: [
                    bind_layer("attn_q_inp_norm.weight", f, &[HIDDEN])?,
                    bind_layer("attn_k_inp_norm.weight", f, &[HIDDEN])?,
                    bind_layer("attn_v_inp_norm.weight", f, &[HIDDEN])?,
                ],
                dynamic: [
                    bind_layer(
                        "attn_k_conv_proj.weight",
                        Kind::Bf16,
                        &[HIDDEN, KV_HEADS * 4],
                    )?,
                    bind_layer(
                        "attn_v_conv_proj.weight",
                        Kind::Bf16,
                        &[HIDDEN, KV_HEADS * 4],
                    )?,
                ],
                floor,
                alpha: scalar("attention.log_scale_alpha")?,
            }
        } else {
            if index
                .tensors
                .contains_key(&layer_name("attn_k_conv_proj.weight"))
                || index
                    .tensors
                    .contains_key(&layer_name("attn_q_inp_norm.weight"))
            {
                return Err(bad(
                    "physical layer is not the supported static attention layout",
                ));
            }
            AttentionInputs::Static(bind_layer("attn_norm.weight", f, &[HIDDEN])?)
        };
        Ok(Self {
            state: CausalState::default(),
            inputs,
            eps: scalar("attention.layer_norm_rms_epsilon")?,
            qk_threshold: scalar("attention.qk_clip")?,
            rel_threshold: scalar("attention.relative_clip")?,
            w: Weights {
                embedding: checked("token_embd.weight", q8, &[HIDDEN, VOCAB_PAD])?,
                emb_norm: checked("token_embd_norm.weight", f, &[HIDDEN])?,
                q: bind_layer("attn_q.weight", q8, &[HIDDEN, Q])?,
                k: bind_layer("attn_k.weight", q8, &[HIDDEN, KV])?,
                v: bind_layer("attn_v.weight", q8, &[HIDDEN, KV])?,
                rel: bind_layer("attn_rel.weight", q8, &[HIDDEN, QUERY_HEADS * REL])?,
                sink: bind_layer("attn_sink_proj.weight", Kind::Bf16, &[HIDDEN, QUERY_HEADS])?,
                gate: bind_layer("attn_gate.weight", q8, &[HIDDEN, Q])?,
                out: bind_layer("attn_output.weight", q8, &[Q, HIDDEN])?,
                q_clip: bind_layer("attn_q_clip.weight", f, &[HEAD, QUERY_HEADS])?,
                rel_clip: bind_layer("attn_rel_clip.weight", f, &[REL, QUERY_HEADS])?,
                rel_bias: bind_layer("attn_rel_bias.weight", f, &[REL, WINDOW])?,
                k_conv: bind_layer("attn_k_conv.weight", f, &[4, KV])?,
                v_conv: bind_layer("attn_v_conv.weight", f, &[4, KV])?,
                o_conv: bind_layer("attn_post_conv.weight", f, &[4, HIDDEN])?,
            },
        })
    }

    pub fn position(&self) -> usize {
        self.state.pos
    }

    pub(super) fn stage(
        &self,
        file: &mut (impl Read + Seek),
        backend: &dyn Backend,
        id: u32,
    ) -> Result<PendingSwa> {
        if id as usize >= VOCAB || self.state.pos >= MAX_POSITION {
            return Err(bad(
                "token ID or position outside the static attention profile",
            ));
        }
        let w = &self.w;
        let mut embedding = w
            .embedding
            .read_rows(file, u64::from(id), 1)?
            .into_weights();
        round_bf16(&mut embedding)?;
        rms(&mut embedding, Some(&read(w.emb_norm, file)?), self.eps)?;
        self.stage_mixed(file, backend, embedding.clone(), embedding, None)
    }

    pub(super) fn stage_mixed(
        &self,
        file: &mut (impl Read + Seek),
        backend: &dyn Backend,
        embedding: Vec<f32>,
        mut hidden: Vec<f32>,
        kv_input: Option<[Vec<f32>; 2]>,
    ) -> Result<PendingSwa> {
        let scope = self.scope();
        let limit = if scope == Scope::Global {
            GLOBAL_REFERENCE_LIMIT
        } else {
            MAX_POSITION
        };
        if self.state.pos >= limit || hidden.len() != HIDDEN || embedding.len() != HIDDEN {
            return Err(bad(
                "invalid position or hidden vector for prelude attention",
            ));
        }
        let w = &self.w;
        let mut separate;
        let (input_k, input_v, taps, tau) = match (&self.inputs, kv_input) {
            (AttentionInputs::Static(norm), None) => {
                rms(&mut hidden, Some(&read(norm, file)?), self.eps)?;
                (&hidden[..], &hidden[..], None, 1.0)
            }
            (
                AttentionInputs::Global {
                    norm,
                    dynamic,
                    floor,
                    alpha,
                },
                Some(kv),
            ) => {
                separate = kv;
                if separate.iter().any(|x| x.len() != HIDDEN) {
                    return Err(bad("invalid global K/V input width"));
                }
                rms(&mut hidden, Some(&read(norm[0], file)?), self.eps)?;
                for (input, weights) in separate.iter_mut().zip(&norm[1..]) {
                    rms(input, Some(&read(weights, file)?), self.eps)?;
                }
                let taps = [
                    dense(dynamic[0], file, backend, &separate[0])?,
                    dense(dynamic[1], file, backend, &separate[1])?,
                ];
                (
                    &separate[0][..],
                    &separate[1][..],
                    Some(taps),
                    global_tau(self.state.pos, *floor, *alpha),
                )
            }
            _ => return Err(bad("wrong prelude attention input layout")),
        };
        let k = dense(w.k, file, backend, input_k)?;
        let v = dense(w.v, file, backend, input_v)?;
        let kc = read(w.k_conv, file)?;
        let vc = read(w.v_conv, file)?;
        let (key_after_short_conv, value_after_short_conv) = if let Some(t) = &taps {
            (
                self.state.k_conv.preview_dynamic(&kc, &k, &t[0]),
                self.state.v_conv.preview_dynamic(&vc, &v, &t[1]),
            )
        } else {
            (
                self.state.k_conv.preview(&kc, &k),
                self.state.v_conv.preview(&vc, &v),
            )
        };
        let mut clipped_k = key_after_short_conv.clone();
        let mut normed_v = value_after_short_conv.clone();
        clip_heads(&mut clipped_k, None, HEAD, self.qk_threshold)?;
        for c in normed_v.as_chunks_mut::<HEAD>().0 {
            rms(c, None, self.eps)?;
        }
        let cache_k = cache_row(&clipped_k)?;
        let cache_v = cache_row(&normed_v)?;
        let mut q = dense(w.q, file, backend, &hidden)?;
        let mut rel = dense(w.rel, file, backend, &hidden)?;
        clip_heads(
            &mut q,
            Some(&read(w.q_clip, file)?),
            HEAD,
            self.qk_threshold,
        )?;
        clip_heads(
            &mut rel,
            Some(&read(w.rel_clip, file)?),
            REL,
            self.rel_threshold,
        )?;
        if scope == Scope::Global {
            for v in q.iter_mut().chain(&mut rel) {
                *v *= tau;
            }
        }
        let sinks = dense(w.sink, file, backend, &hidden)?;
        let gates = dense(w.gate, file, backend, &hidden)?;
        let rel_bias = read(w.rel_bias, file)?;
        let gated_attention = weighted_attention(
            &self.state,
            scope,
            &q,
            &rel,
            &rel_bias,
            &sinks,
            &gates,
            &cache_k,
            &cache_v,
        )?;
        let projected = dense(w.out, file, backend, &gated_attention)?;
        let post_convolution = self
            .state
            .o_conv
            .preview(&read(w.o_conv, file)?, &projected);
        finite(&post_convolution)?;
        let (lag_k, lag_v, lag_o) = (
            History::stage(&k)?,
            History::stage(&v)?,
            History::stage(&projected)?,
        );
        Ok(PendingSwa {
            output: SwaOutput {
                embedding,
                dynamic_kv_taps: taps,
                key_before_short_conv: k,
                key_after_short_conv,
                value_before_short_conv: v,
                value_after_short_conv,
                gated_attention,
                projected,
                post_convolution,
            },
            key: cache_k,
            value: cache_v,
            lag_k,
            lag_v,
            lag_o,
        })
    }

    fn scope(&self) -> Scope {
        match self.inputs {
            AttentionInputs::Static(_) => Scope::Sliding,
            AttentionInputs::Global { .. } => Scope::Global,
        }
    }

    pub(super) fn commit(&mut self, p: PendingSwa) -> SwaOutput {
        let scope = self.scope();
        let s = &mut self.state;
        if scope == Scope::Sliding && s.keys.len() == WINDOW {
            s.keys.pop_front();
            s.values.pop_front();
        }
        s.keys.push_back(p.key);
        s.values.push_back(p.value);
        s.k_conv.commit(p.lag_k);
        s.v_conv.commit(p.lag_v);
        s.o_conv.commit(p.lag_o);
        s.pos += 1;
        p.output
    }
}

pub(super) fn read(t: &TensorSpan, f: &mut (impl Read + Seek)) -> Result<Vec<f32>> {
    Ok(t.read_rows(f, 0, t.rows() as u32)?.into_weights())
}

pub(super) fn dense(
    t: &TensorSpan,
    file: &mut (impl Read + Seek),
    backend: &dyn Backend,
    input: &[f32],
) -> Result<Vec<f32>> {
    finite(input)?;
    let max_rows = (MAX_ROW_ELEMENTS / input.len()).max(1);
    let rows = t.rows() as usize;
    let mut output = Vec::with_capacity(rows);
    for start in (0..rows).step_by(max_rows) {
        let take = (rows - start).min(max_rows);
        let mut array = t.read_rows(file, start as u64, take as u32)?.into_weights();
        if t.kind() == Kind::Q8_0 {
            round_bf16(&mut array)?;
        }
        let matrix = Matrix::new(take as u32, input.len() as u32, &array)?;
        let v = backend.prepare_matvec(matrix)?.apply(input)?;
        if v.len() != take {
            return Err(bad("wrong backend projection rows"));
        }
        finite(&v)?;
        output.extend(v);
    }
    Ok(output)
}

pub(super) fn finite(x: &[f32]) -> Result<()> {
    if x.iter().any(|v| !v.is_finite()) {
        return Err(bad("nonfinite attention values"));
    }
    Ok(())
}
fn round_bf16(x: &mut [f32]) -> Result<()> {
    for v in &mut *x {
        *v = bf16::from_f32(*v).to_f32();
    }
    finite(x)
}
fn cache_row(x: &[f32]) -> Result<Vec<f16>> {
    let out: Vec<_> = x.iter().copied().map(f16::from_f32).collect();
    if out.iter().any(|v| !v.is_finite()) {
        return Err(bad("nonfinite FP16 K/V state"));
    }
    Ok(out)
}
pub(super) fn dot(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}
pub(super) fn rms(x: &mut [f32], weights: Option<&[f32]>, eps: f32) -> Result<()> {
    let mean2 = dot(x, x) / x.len() as f32;
    if !mean2.is_finite() {
        return Err(bad("nonfinite RMS energy"));
    }
    let r = (mean2 + eps).sqrt().recip();
    for (i, v) in x.iter_mut().enumerate() {
        *v *= r * weights.map_or(1.0, |w| w[i]);
    }
    finite(x)
}
fn clip_heads(x: &mut [f32], weights: Option<&[f32]>, size: usize, max: f32) -> Result<()> {
    for (h, v) in x.chunks_exact_mut(size).enumerate() {
        if let Some(w) = weights {
            for (i, x) in v.iter_mut().enumerate() {
                *x *= w[h * size + i];
            }
        }
        let l2 = dot(v, v).sqrt();
        if !l2.is_finite() {
            return Err(bad("nonfinite clipped attention norm"));
        }
        let scale = (max / (l2 + 1e-6)).min(1.0);
        for x in v {
            *x *= scale;
        }
    }
    Ok(())
}

fn global_tau(position: usize, floor: u32, alpha: f32) -> f32 {
    1.0 + alpha * (((position + 1) as f32) / floor as f32).max(1.0).ln()
}

#[allow(clippy::too_many_arguments)]
fn weighted_attention(
    s: &CausalState,
    scope: Scope,
    q: &[f32],
    rel: &[f32],
    rel_table: &[f32],
    sinks: &[f32],
    gates: &[f32],
    k_new: &[f16],
    v_new: &[f16],
) -> Result<Vec<f32>> {
    let skip = usize::from(scope == Scope::Sliding && s.keys.len() == WINDOW);
    let count = s.keys.len() - skip + 1;
    let keys = s.keys.iter().skip(skip).map(Vec::as_slice).chain([k_new]);
    let values = s.values.iter().skip(skip).map(Vec::as_slice).chain([v_new]);
    let pairs: Vec<_> = keys.zip(values).collect();
    let mut out = vec![0.0; Q];
    let scale = (HEAD as f32).sqrt().recip();
    for (h, o) in out.as_chunks_mut::<HEAD>().0.iter_mut().enumerate() {
        let q_h = &q[h * HEAD..(h + 1) * HEAD];
        let r_h = &rel[h * REL..(h + 1) * REL];
        let kv_h = h / (QUERY_HEADS / KV_HEADS);
        let k_offset = kv_h * HEAD;
        let mut scores = Vec::with_capacity(count);
        for (pos, (k, _)) in pairs.iter().enumerate() {
            let lag = count - 1 - pos;
            let dot_qk: f32 = q_h
                .iter()
                .zip(&k[k_offset..k_offset + HEAD])
                .map(|(q, k)| q * k.to_f32())
                .sum();
            let relative = if lag < WINDOW {
                dot(r_h, &rel_table[lag * REL..(lag + 1) * REL])
            } else {
                0.0
            };
            scores.push(dot_qk * scale + relative);
        }
        finite(&scores)?;
        let pivot = scores.iter().copied().fold(sinks[h], f32::max);
        let mut denom = (sinks[h] - pivot).exp();
        for (&score, (_, v)) in scores.iter().zip(&pairs) {
            let weight = (score - pivot).exp();
            denom += weight;
            for (acc, x) in o.iter_mut().zip(&v[k_offset..k_offset + HEAD]) {
                *acc += weight * x.to_f32();
            }
        }
        for (j, acc) in o.iter_mut().enumerate() {
            *acc *= sigmoid(gates[h * HEAD + j]) / denom;
        }
    }
    finite(&out)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_synthetic_window_drops_the_oldest_position_before_new_attention() {
        let zero = vec![f16::ZERO; KV];
        let new = vec![f16::from_f32(2.0); KV];
        let mut state = CausalState {
            keys: std::iter::repeat_n(zero.clone(), WINDOW).collect(),
            values: std::iter::repeat_n(zero.clone(), WINDOW).collect(),
            ..CausalState::default()
        };
        state.values[0].fill(f16::from_f32(900.0));
        let q = vec![0.0; Q];
        let rel = vec![0.0; QUERY_HEADS * REL];
        let table = vec![0.0; WINDOW * REL];
        let result = weighted_attention(
            &state,
            Scope::Sliding,
            &q,
            &rel,
            &table,
            &[0.0; QUERY_HEADS],
            &q,
            &zero,
            &new,
        )
        .unwrap();
        let expected = 1.0 / (WINDOW + 1) as f32;
        assert!(result.iter().all(|&x| (x - expected).abs() < 1e-8));
    }
    #[test]
    fn global_history_keeps_keys_beyond_relative_extent_with_zero_bias() {
        let zero = vec![f16::ZERO; KV];
        let mut state = CausalState {
            keys: std::iter::repeat_n(zero.clone(), WINDOW).collect(),
            values: std::iter::repeat_n(zero.clone(), WINDOW).collect(),
            ..CausalState::default()
        };
        state.values[0].fill(f16::from_f32(900.0));
        let q = vec![0.0; Q];
        let rel = vec![1.0; QUERY_HEADS * REL];
        let mut table = vec![0.0; WINDOW * REL];
        for row in table.as_chunks_mut::<REL>().0 {
            row[0] = 2.0;
        }
        let got = weighted_attention(
            &state,
            Scope::Global,
            &q,
            &rel,
            &table,
            &[0.0; QUERY_HEADS],
            &q,
            &zero,
            &zero,
        )
        .unwrap();
        let expected = 450.0 / (2.0 + WINDOW as f32 * 2.0f32.exp());
        assert!(got.iter().all(|&v| (v - expected).abs() < 1e-6));
        assert_eq!(global_tau(8191, 8192, 0.1), 1.0);
        assert!((global_tau(16383, 8192, 0.1) - (1.0 + 0.1 * 2.0_f32.ln())).abs() < 1e-7);
    }
}
