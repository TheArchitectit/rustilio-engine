// spec: product-core-06, product-core-07
//! Stateful mixer components for the Qwen3.8 2B packed `qwen35` layout.
//!
//! Single-model module under a model-neutral name — known debt against the
//! naming rule in `CONTRIBUTING.md`: its content belongs to the Qwen3.8 2B
//! adapter (`packed_decoder`, `packed_generate`, `qwen35_head`) and it moves
//! to the model's adapter naming when next touched. The Qwen3.6 adapter keeps
//! its own copies in `qwen36_operators` and does not use this module.
//!
//! Projections are backend-selected; CPU is the test oracle, never a product
//! serving fallback. The input is one normalized request-owned hidden state.
//!
//! The input is a supplied normalized hidden state, not a full token or decoder layer.
use std::io::{Read, Seek};

use crate::{
    Backend, Error, PreparedMatvec, Result,
    gguf::{Index, Metadata, TensorSpan},
    graph_state::admission::Tier,
    kv_cache::{KvType, Q4Kv},
    metrics::{self, OpKind, OpLabel},
    residency::PlacementSet,
};

const HIDDEN: usize = 2048;
const KEY_HEADS: usize = 16;
const VALUE_HEADS: usize = 16;
const LINEAR_DIM: usize = 128;
const VALUE_WIDTH: usize = VALUE_HEADS * LINEAR_DIM;
const KEY_WIDTH: usize = KEY_HEADS * LINEAR_DIM;
const CONV_WIDTH: usize = KEY_WIDTH * 2 + VALUE_WIDTH;
const TAPS: usize = 4;
const QUERY_HEADS: usize = 8;
const KV_HEADS: usize = 2;
const ATTENTION_DIM: usize = 256;
const QUERY_WIDTH: usize = QUERY_HEADS * ATTENTION_DIM;
const KV_WIDTH: usize = KV_HEADS * ATTENTION_DIM;
const ROTARY_DIM: usize = 64;
/// The most positions the local mixer and attention cache hold; the session
/// context is bounded by it.
pub(crate) const MAX_TEXT_POSITIONS: usize = 32_768;
pub(crate) const TILE_ROWS: usize = 128;

#[derive(Clone, Copy)]
pub(crate) enum ProjectionStorage<'p> {
    Resident,
    /// Keep the tensor's packed rows on the device exactly where the declared
    /// placement puts it there, and stream every other tensor through the
    /// indexed source. A tensor the set says nothing about is refused.
    Placed(&'p PlacementSet),
}
pub(crate) trait WeightSource: Read + Seek {}
impl<T: Read + Seek> WeightSource for T {}

fn model_error(message: impl std::fmt::Display) -> Error {
    Error::Backend(format!("Qwen3.8 mixer: {message}"))
}

struct Layout {
    epsilon: f32,
    rope_base: f32,
}
impl Layout {
    fn bind(index: &Index) -> Result<Self> {
        if index.architecture() != Some("qwen35") {
            return Err(model_error("expected a qwen35 GGUF"));
        }
        for (key, expected) in [
            ("qwen35.block_count", 25),
            ("qwen35.context_length", 262144),
            ("qwen35.embedding_length", HIDDEN),
            ("qwen35.feed_forward_length", 6144),
            ("qwen35.nextn_predict_layers", 1),
            ("qwen35.full_attention_interval", 4),
            ("qwen35.attention.head_count", QUERY_HEADS),
            ("qwen35.attention.head_count_kv", KV_HEADS),
            ("qwen35.attention.key_length", ATTENTION_DIM),
            ("qwen35.attention.value_length", ATTENTION_DIM),
            ("qwen35.ssm.group_count", KEY_HEADS),
            ("qwen35.ssm.time_step_rank", VALUE_HEADS),
            ("qwen35.ssm.state_size", LINEAR_DIM),
            ("qwen35.ssm.inner_size", VALUE_WIDTH),
            ("qwen35.ssm.conv_kernel", TAPS),
            ("qwen35.rope.dimension_count", ROTARY_DIM),
        ] {
            if index.metadata.get(key) != Some(&Metadata::U32(expected as u32)) {
                return Err(model_error(format_args!(
                    "unsupported shape metadata {key}"
                )));
            }
        }
        let f32_value = |key| match index.metadata.get(key) {
            Some(Metadata::F32(x)) if x.is_finite() && *x > 0.0 => Ok(*x),
            _ => Err(model_error(format_args!("invalid metadata {key}"))),
        };
        Ok(Self {
            epsilon: f32_value("qwen35.attention.layer_norm_rms_epsilon")?,
            rope_base: f32_value("qwen35.rope.freq_base")?,
        })
    }
}

fn tensor_name(layer: u32, suffix: &str) -> String {
    format!("blk.{layer}.{suffix}")
}

fn tensor<'a>(index: &'a Index, layer: u32, suffix: &str, shape: &[u64]) -> Result<&'a TensorSpan> {
    let name = tensor_name(layer, suffix);
    match index.tensors.get(&name) {
        Some(t) if t.shape() == shape => Ok(t),
        _ => Err(model_error(format_args!(
            "missing tensor or wrong shape: {name}"
        ))),
    }
}

enum ProjectionWeights<'a> {
    Resident(Vec<(usize, Box<dyn PreparedMatvec + 'a>)>),
    FileBacked(TensorSpan, &'a dyn Backend),
    Packed(Box<dyn PreparedMatvec + 'a>),
}

pub(crate) struct Projection<'a> {
    weights: ProjectionWeights<'a>,
    cols: usize,
    rows: usize,
    /// The backend this projection was bound to, kept so an operator row can
    /// take its counter delta without the caller threading it back in.
    backend: &'a dyn Backend,
    /// `blk.<layer>.<suffix>`, the operator key of the row.
    label: OpLabel,
}
impl<'a> Projection<'a> {
    pub(crate) fn prepare(
        index: &Index,
        layer: u32,
        suffix: &'static str,
        shape: (usize, usize),
        file: &mut (impl Read + Seek),
        backend: &'a dyn Backend,
        storage: ProjectionStorage<'_>,
    ) -> Result<Self> {
        let (cols, rows) = shape;
        let t = tensor(index, layer, suffix, &[cols as u64, rows as u64])?;
        let weights = match storage {
            ProjectionStorage::Resident => {
                let mut tiles = Vec::new();
                for start in (0..rows).step_by(TILE_ROWS) {
                    let count = TILE_ROWS.min(rows - start);
                    let decoded = t.read_rows(file, start as u64, count as u32)?;
                    let handle = decoded.prepare(backend)?;
                    if handle.shape() != (count as u32, cols as u32) {
                        return Err(model_error("backend returned a different prepared shape"));
                    }
                    tiles.push((count, handle));
                }
                ProjectionWeights::Resident(tiles)
            }
            ProjectionStorage::Placed(placement) => {
                let name = tensor_name(layer, suffix);
                match placement.tier_required(&name).map_err(model_error)? {
                    Tier::Gpu => {
                        // A device-placeable tensor is a packed Q6_K one: any
                        // other kind would substitute a layout or precision the
                        // declared set did not admit.
                        if t.kind() != crate::gguf::Kind::Q6K || !backend.prepares_packed_q6k() {
                            return Err(model_error(format_args!(
                                "{name} is placed on the device but the backend cannot retain its packed Q6_K rows"
                            )));
                        }
                        // The span reader bounds one call's element count, so
                        // the whole matrix is read tile by tile and uploaded
                        // once.
                        let mut packed = Vec::with_capacity(rows * (cols / 256) * 210);
                        for start in (0..rows).step_by(TILE_ROWS) {
                            let count = TILE_ROWS.min(rows - start);
                            packed.extend_from_slice(&t.read_packed_q6k_rows(
                                file,
                                start as u64,
                                count as u32,
                            )?);
                        }
                        match backend.prepare_packed(rows as u32, cols as u32, &packed)? {
                            Some(handle) if handle.shape() == (rows as u32, cols as u32) => {
                                ProjectionWeights::Packed(handle)
                            }
                            Some(_) => {
                                return Err(model_error(
                                    "backend returned a different prepared shape",
                                ));
                            }
                            None => {
                                return Err(model_error(
                                    "backend did not retain promised Q6_K weights",
                                ));
                            }
                        }
                    }
                    // Every other declared tier streams the tensor through the
                    // indexed source, one tile at a time. The streamed arm runs
                    // the same Q6_K x Q8_K kernel the device arm retains, so the
                    // tier a tensor lands on never selects its arithmetic. A
                    // backend that would retain the packed rows but cannot
                    // stream them under that kernel would decode to F32 here and
                    // change the rows, so the tensor is refused by name instead
                    // of being streamed differently.
                    tier @ (Tier::Ram | Tier::Ssd) => {
                        if t.kind() == crate::gguf::Kind::Q6K
                            && backend.prepares_packed_q6k()
                            && !backend.supports_q6k_q8k()
                        {
                            return Err(model_error(format_args!(
                                "{name} is placed on the {} tier but the backend keeps packed Q6_K and cannot stream it through the retained arm's Q6_K x Q8_K kernel, so streaming it would change its rows",
                                tier.label(),
                            )));
                        }
                        ProjectionWeights::FileBacked(t.clone(), backend)
                    }
                }
            }
        };
        Ok(Self {
            weights,
            cols,
            rows,
            backend,
            label: OpLabel::layer(layer, suffix),
        })
    }
    /// The operator row's shape keys, in the order the row prints them.
    fn op_shape(&self) -> (u32, u32) {
        (self.rows as u32, self.cols as u32)
    }

    pub(crate) fn apply(
        &self,
        x: &[f32],
        source: &mut Option<&mut dyn WeightSource>,
    ) -> Result<Vec<f32>> {
        validate(x, self.cols)?;
        let mut result = Vec::with_capacity(self.rows);
        let mut append = |count: usize, piece: Vec<f32>| {
            if piece.len() != count || piece.iter().any(|v| !v.is_finite()) {
                return Err(Error::InvalidLogits);
            }
            result.extend(piece);
            Ok(())
        };
        match &self.weights {
            ProjectionWeights::Resident(tiles) => {
                let _op = metrics::guard(
                    self.backend,
                    self.label,
                    OpKind::Resident,
                    self.op_shape(),
                    0,
                );
                for (count, tile) in tiles {
                    append(*count, tile.apply(x)?)?;
                }
            }
            ProjectionWeights::Packed(handle) => {
                let _op =
                    metrics::guard(self.backend, self.label, OpKind::Packed, self.op_shape(), 0);
                append(handle.shape().0 as usize, handle.apply(x)?)?
            }
            ProjectionWeights::FileBacked(span, backend) => {
                let file = source.as_deref_mut().ok_or(Error::Request(
                    "file-backed Qwen3.8 projection requires its indexed source",
                ))?;
                // The retained and streamed arms run one kernel for the same
                // weight kind: a packed Q6_K tile is reduced with Q6_K x Q8_K
                // whatever tier it is read from, so placement cannot change the
                // rows. Only a genuinely F32 weight decodes before its matvec.
                let packed_q6k =
                    span.kind() == crate::gguf::Kind::Q6K && backend.supports_q6k_q8k();
                let step = if packed_q6k {
                    (crate::gguf::MAX_ROW_ELEMENTS / self.cols.max(1)).max(1)
                } else {
                    TILE_ROWS
                };
                for start in (0..self.rows).step_by(step) {
                    let count = step.min(self.rows - start);
                    if packed_q6k {
                        let packed = span.read_packed_q6k_rows(file, start as u64, count as u32)?;
                        let _op = metrics::guard(
                            self.backend,
                            self.label,
                            OpKind::Q6K,
                            (count as u32, self.cols as u32),
                            packed.len() as u64,
                        );
                        append(
                            count,
                            backend.matvec_q6k_q8k(count as u32, self.cols as u32, &packed, x)?,
                        )?;
                        continue;
                    }
                    let decoded = span.read_rows(file, start as u64, count as u32)?;
                    let _op = metrics::guard(
                        self.backend,
                        self.label,
                        OpKind::F32,
                        (count as u32, self.cols as u32),
                        span.row_bytes() * count as u64,
                    );
                    // Direct CPU projection consumes the checked tile and leaves
                    // no prepared backend copy or retained projection weights.
                    append(count, decoded.matvec(*backend, x)?)?;
                }
            }
        }
        Ok(result)
    }

    /// One projection pass for a block of positions. Every weight tile is read
    /// once and reduced against each input vector, so prompt prefill streams the
    /// artifact a batch at a time instead of once per token. The per-position
    /// arithmetic is the same dot products in the same order as [`Self::apply`].
    pub(crate) fn apply_batch(
        &self,
        xs: &[&[f32]],
        source: &mut Option<&mut dyn WeightSource>,
    ) -> Result<Vec<Vec<f32>>> {
        for x in xs {
            validate(x, self.cols)?;
        }
        let mut result: Vec<Vec<f32>> = (0..xs.len())
            .map(|_| Vec::with_capacity(self.rows))
            .collect();
        let mut append = |index: usize, count: usize, piece: Vec<f32>| -> Result<()> {
            if piece.len() != count || piece.iter().any(|v| !v.is_finite()) {
                return Err(Error::InvalidLogits);
            }
            result[index].extend(piece);
            Ok(())
        };
        match &self.weights {
            ProjectionWeights::Resident(tiles) => {
                let _op = metrics::guard(
                    self.backend,
                    self.label,
                    OpKind::Resident,
                    self.op_shape(),
                    0,
                );
                for (count, tile) in tiles {
                    for (index, x) in xs.iter().enumerate() {
                        append(index, *count, tile.apply(x)?)?;
                    }
                }
            }
            ProjectionWeights::Packed(handle) => {
                let _op =
                    metrics::guard(self.backend, self.label, OpKind::Packed, self.op_shape(), 0);
                let count = handle.shape().0 as usize;
                for (index, x) in xs.iter().enumerate() {
                    append(index, count, handle.apply(x)?)?;
                }
            }
            ProjectionWeights::FileBacked(span, backend) => {
                let file = source.as_deref_mut().ok_or(Error::Request(
                    "file-backed Qwen3.8 projection requires its indexed source",
                ))?;
                let packed_q6k =
                    span.kind() == crate::gguf::Kind::Q6K && backend.supports_q6k_q8k();
                let step = if packed_q6k {
                    (crate::gguf::MAX_ROW_ELEMENTS / self.cols.max(1)).max(1)
                } else {
                    TILE_ROWS
                };
                for start in (0..self.rows).step_by(step) {
                    let count = step.min(self.rows - start);
                    if packed_q6k {
                        let packed = span.read_packed_q6k_rows(file, start as u64, count as u32)?;
                        let _op = metrics::guard(
                            self.backend,
                            self.label,
                            OpKind::Q6K,
                            (count as u32, self.cols as u32),
                            packed.len() as u64,
                        );
                        let pieces = backend.matvec_q6k_q8k_batch(
                            count as u32,
                            self.cols as u32,
                            &packed,
                            xs,
                        )?;
                        for (index, piece) in pieces.into_iter().enumerate() {
                            append(index, count, piece)?;
                        }
                        continue;
                    }
                    let decoded = span.read_rows(file, start as u64, count as u32)?;
                    let _op = metrics::guard(
                        self.backend,
                        self.label,
                        OpKind::F32,
                        (count as u32, self.cols as u32),
                        span.row_bytes() * count as u64,
                    );
                    let pieces = decoded.matvec_batch(*backend, xs)?;
                    for (index, piece) in pieces.into_iter().enumerate() {
                        append(index, count, piece)?;
                    }
                }
            }
        }
        Ok(result)
    }
}

fn validate(x: &[f32], count: usize) -> Result<()> {
    if x.len() != count || x.iter().any(|v| !v.is_finite()) {
        return Err(Error::Request(
            "Qwen3.8 mixer expects the declared finite vector",
        ));
    }
    Ok(())
}

fn sigmoid(x: f32) -> f32 {
    1.0 / (1.0 + (-x).exp())
}
fn silu(x: f32) -> f32 {
    x * sigmoid(x)
}
fn softplus(x: f32) -> f32 {
    x.max(0.0) + (-x.abs()).exp().ln_1p()
}
fn sum_sq(x: &[f32]) -> f32 {
    x.iter().map(|v| v * v).sum()
}
fn dot(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

pub(crate) fn static_weights(
    index: &Index,
    layer: u32,
    suffix: &str,
    shape: &[u64],
    file: &mut (impl Read + Seek),
) -> Result<Vec<f32>> {
    let span = tensor(index, layer, suffix, shape)?;
    Ok(span.read_rows(file, 0, span.rows() as u32)?.into_weights())
}

// Carries a fully computed mixer output and uncommitted state. It borrows the
// exact destination until it is either committed or dropped.
pub(crate) struct ProposedMixer<'a> {
    pub(crate) output: Vec<f32>,
    pub(crate) core: Vec<f32>,
    pub(crate) pre_output: Vec<f32>,
    pub(crate) commit: Box<dyn FnOnce() + 'a>,
}

pub struct PreparedGatedDelta<'a> {
    qkv: Projection<'a>,
    gate: Projection<'a>,
    alpha: Projection<'a>,
    beta: Projection<'a>,
    out: Projection<'a>,
    dt: Vec<f32>,
    a: Vec<f32>,
    conv: Vec<f32>,
    gamma: Vec<f32>,
    epsilon: f32,
}
pub struct GatedDeltaSession<'a, 'b> {
    model: &'a PreparedGatedDelta<'b>,
    // Three previous raw convolution projections, oldest frame first.
    history: Vec<f32>,
    // Layout: value-head, key dimension, value dimension.
    state: Vec<f32>,
    accepted: usize,
}
impl<'a> PreparedGatedDelta<'a> {
    pub fn prepare(
        index: &Index,
        layer: u32,
        file: &mut (impl Read + Seek),
        backend: &'a dyn Backend,
    ) -> Result<Self> {
        Self::prepare_with_storage(index, layer, file, backend, ProjectionStorage::Resident)
    }

    /// Prepare one mixer under a declared placement: the set's device tensors
    /// are retained packed and every other tensor streams through the indexed
    /// source at step time. A tensor the set does not place is refused.
    pub fn prepare_placed(
        index: &Index,
        layer: u32,
        file: &mut (impl Read + Seek),
        backend: &'a dyn Backend,
        placement: &PlacementSet,
    ) -> Result<Self> {
        Self::prepare_with_storage(
            index,
            layer,
            file,
            backend,
            ProjectionStorage::Placed(placement),
        )
    }

    pub(crate) fn prepare_with_storage(
        index: &Index,
        layer: u32,
        file: &mut (impl Read + Seek),
        backend: &'a dyn Backend,
        storage: ProjectionStorage<'_>,
    ) -> Result<Self> {
        let layout = Layout::bind(index)?;
        if layer >= 24 || (layer + 1).is_multiple_of(4) {
            return Err(Error::Request(
                "requested layer is not a supported recurrent text layer",
            ));
        }
        let a = static_weights(index, layer, "ssm_a", &[VALUE_HEADS as u64], file)?;
        if a.iter().any(|&x| x > 0.0) {
            return Err(model_error(
                "decay weights must be nonpositive in packed GGUF",
            ));
        }
        Ok(Self {
            qkv: Projection::prepare(
                index,
                layer,
                "attn_qkv.weight",
                (HIDDEN, CONV_WIDTH),
                file,
                backend,
                storage,
            )?,
            gate: Projection::prepare(
                index,
                layer,
                "attn_gate.weight",
                (HIDDEN, VALUE_WIDTH),
                file,
                backend,
                storage,
            )?,
            alpha: Projection::prepare(
                index,
                layer,
                "ssm_alpha.weight",
                (HIDDEN, VALUE_HEADS),
                file,
                backend,
                storage,
            )?,
            beta: Projection::prepare(
                index,
                layer,
                "ssm_beta.weight",
                (HIDDEN, VALUE_HEADS),
                file,
                backend,
                storage,
            )?,
            out: Projection::prepare(
                index,
                layer,
                "ssm_out.weight",
                (VALUE_WIDTH, HIDDEN),
                file,
                backend,
                storage,
            )?,
            dt: static_weights(index, layer, "ssm_dt.bias", &[VALUE_HEADS as u64], file)?,
            conv: static_weights(
                index,
                layer,
                "ssm_conv1d.weight",
                &[TAPS as u64, CONV_WIDTH as u64],
                file,
            )?,
            gamma: static_weights(index, layer, "ssm_norm.weight", &[LINEAR_DIM as u64], file)?,
            a,
            epsilon: layout.epsilon,
        })
    }

    pub fn start(&self) -> GatedDeltaSession<'_, 'a> {
        GatedDeltaSession {
            model: self,
            history: vec![0.0; (TAPS - 1) * CONV_WIDTH],
            state: vec![0.0; VALUE_HEADS * LINEAR_DIM * LINEAR_DIM],
            accepted: 0,
        }
    }
}
impl GatedDeltaSession<'_, '_> {
    pub fn len(&self) -> usize {
        self.accepted
    }
    /// Per-request state this session owns: the recurrent state and the
    /// convolution history, both allocated when the session was built.
    pub fn alloc_bytes(&self) -> usize {
        (self.state.capacity() + self.history.capacity()) * std::mem::size_of::<f32>()
    }
    pub fn is_empty(&self) -> bool {
        self.accepted == 0
    }
    pub fn state(&self) -> &[f32] {
        &self.state
    }
    pub fn history(&self) -> &[f32] {
        &self.history
    }

    /// Resident-only step. A projection outside the declared device set streams,
    /// and this entry point supplies no source, so a streamed projection fails
    /// here by design; [`Self::step_with`] carries the indexed source.
    pub fn step(&mut self, input: &[f32]) -> Result<Vec<f32>> {
        let ProposedMixer { output, commit, .. } = self.propose(input, None)?;
        commit();
        Ok(output)
    }

    /// The streaming form of [`Self::step`]: one position with the indexed
    /// source available, so a projection outside the declared device set reads
    /// through the tiers instead of failing. [`Self::step`] is the resident-only
    /// entry point and refuses a streamed projection.
    pub fn step_with(
        &mut self,
        source: &mut (impl Read + Seek),
        input: &[f32],
    ) -> Result<Vec<f32>> {
        let ProposedMixer { output, commit, .. } = self.propose(input, Some(source))?;
        commit();
        Ok(output)
    }

    /// Batched prefill step: every projection for the whole block is reduced
    /// against already-read weight tiles, while the recurrent state advances one
    /// position at a time in prompt order, so the outputs equal the
    /// token-at-a-time path position by position.
    pub(crate) fn step_batch(
        &mut self,
        inputs: &[&[f32]],
        mut source: Option<&mut dyn WeightSource>,
    ) -> Result<Vec<Vec<f32>>> {
        let m = self.model;
        for input in inputs {
            validate(input, HIDDEN)?;
        }
        if self.accepted + inputs.len() > MAX_TEXT_POSITIONS {
            return Err(Error::Request("Qwen3.8 local mixer position limit reached"));
        }
        let raws = m.qkv.apply_batch(inputs, &mut source)?;
        let zs = m.gate.apply_batch(inputs, &mut source)?;
        let alphas = m.alpha.apply_batch(inputs, &mut source)?;
        let betas = m.beta.apply_batch(inputs, &mut source)?;
        let mut projecteds = Vec::with_capacity(inputs.len());
        for (raw, (z, (alpha, beta))) in raws
            .into_iter()
            .zip(zs.into_iter().zip(alphas.into_iter().zip(betas)))
        {
            let mut mixed = Vec::with_capacity(CONV_WIDTH);
            for (channel, weights) in m.conv.as_chunks::<TAPS>().0.iter().enumerate() {
                let mut conv = 0.0;
                for (history, weight) in
                    self.history.as_chunks::<CONV_WIDTH>().0.iter().zip(weights)
                {
                    conv += history[channel] * weight;
                }
                mixed.push(silu(conv + raw[channel] * weights[TAPS - 1]));
            }
            let (qk, values) = mixed.split_at_mut(KEY_WIDTH * 2);
            for head in qk.as_chunks_mut::<LINEAR_DIM>().0 {
                let r = (sum_sq(head) + m.epsilon).sqrt().recip();
                for value in head {
                    *value *= r;
                }
            }
            let mut next = self.state.clone();
            let mut projected = vec![0.0; VALUE_WIDTH];
            let q_scale = (LINEAR_DIM as f32).sqrt().recip();
            for vh in 0..VALUE_HEADS {
                let kh = (vh % KEY_HEADS) * LINEAR_DIM;
                let q = &qk[kh..kh + LINEAR_DIM];
                let k = &qk[KEY_WIDTH + kh..KEY_WIDTH + kh + LINEAR_DIM];
                let v_off = vh * LINEAR_DIM;
                let g = (softplus(alpha[vh] + m.dt[vh]) * m.a[vh]).exp();
                let b = sigmoid(beta[vh]);
                let y = &mut projected[v_off..v_off + LINEAR_DIM];
                let base = vh * LINEAR_DIM * LINEAR_DIM;
                let tile = &mut next[base..base + LINEAR_DIM * LINEAR_DIM];
                let mut correction = [0.0; LINEAR_DIM];
                for (r, &kr) in tile.as_chunks_mut::<LINEAR_DIM>().0.iter_mut().zip(k) {
                    for (j, s) in r.iter_mut().enumerate() {
                        *s *= g;
                        correction[j] += *s * kr;
                    }
                }
                for j in 0..LINEAR_DIM {
                    correction[j] = (values[v_off + j] - correction[j]) * b;
                }
                for ((r, &kr), &qr) in tile
                    .as_chunks_mut::<LINEAR_DIM>()
                    .0
                    .iter_mut()
                    .zip(k)
                    .zip(q)
                {
                    for (j, s) in r.iter_mut().enumerate() {
                        *s += kr * correction[j];
                        y[j] += *s * (qr * q_scale);
                    }
                }
                let norm = (sum_sq(y) / (LINEAR_DIM as f32) + m.epsilon).sqrt().recip();
                for j in 0..LINEAR_DIM {
                    y[j] *= norm * m.gamma[j] * silu(z[v_off + j]);
                }
            }
            validate(&next, self.state.len())?;
            projecteds.push(projected);
            self.history.rotate_left(CONV_WIDTH);
            self.history[(TAPS - 2) * CONV_WIDTH..].copy_from_slice(&raw);
            self.state = next;
            self.accepted += 1;
        }
        let refs: Vec<&[f32]> = projecteds.iter().map(|row| row.as_slice()).collect();
        m.out.apply_batch(&refs, &mut source)
    }

    pub(crate) fn propose(
        &mut self,
        input: &[f32],
        mut source: Option<&mut dyn WeightSource>,
    ) -> Result<ProposedMixer<'_>> {
        validate(input, HIDDEN)?;
        if self.accepted >= MAX_TEXT_POSITIONS {
            return Err(Error::Request("Qwen3.8 local mixer position limit reached"));
        }
        let m = self.model;
        let raw = m.qkv.apply(input, &mut source)?;
        let z = m.gate.apply(input, &mut source)?;
        let alpha = m.alpha.apply(input, &mut source)?;
        let beta = m.beta.apply(input, &mut source)?;
        let mut mixed = Vec::with_capacity(CONV_WIDTH);
        for (i, weights) in m.conv.as_chunks::<TAPS>().0.iter().enumerate() {
            let mut v = 0.0;
            for (history, weight) in self.history.as_chunks::<CONV_WIDTH>().0.iter().zip(weights) {
                v += history[i] * weight;
            }
            mixed.push(silu(v + raw[i] * weights[TAPS - 1]));
        }
        let (qk, values) = mixed.split_at_mut(KEY_WIDTH * 2);
        for head in qk.as_chunks_mut::<LINEAR_DIM>().0 {
            let r = (sum_sq(head) + m.epsilon).sqrt().recip();
            for v in head {
                *v *= r;
            }
        }
        let mut next = self.state.clone();
        let mut projected = vec![0.0; VALUE_WIDTH];
        let mut core = vec![0.0; VALUE_WIDTH];
        let q_scale = (LINEAR_DIM as f32).sqrt().recip();
        for vh in 0..VALUE_HEADS {
            // Packed GGUF V heads are tiled, unlike the original HF grouped order.
            let kh = (vh % KEY_HEADS) * LINEAR_DIM;
            let q = &qk[kh..kh + LINEAR_DIM];
            let k = &qk[KEY_WIDTH + kh..KEY_WIDTH + kh + LINEAR_DIM];
            let v_off = vh * LINEAR_DIM;
            let g = (softplus(alpha[vh] + m.dt[vh]) * m.a[vh]).exp();
            let b = sigmoid(beta[vh]);
            let y = &mut projected[v_off..v_off + LINEAR_DIM];
            let base = vh * LINEAR_DIM * LINEAR_DIM;
            let tile = &mut next[base..base + LINEAR_DIM * LINEAR_DIM];
            let mut correction = [0.0; LINEAR_DIM];
            for (r, &kr) in tile.as_chunks_mut::<LINEAR_DIM>().0.iter_mut().zip(k) {
                for (j, s) in r.iter_mut().enumerate() {
                    *s *= g;
                    correction[j] += *s * kr;
                }
            }
            for j in 0..LINEAR_DIM {
                correction[j] = (values[v_off + j] - correction[j]) * b;
            }
            for ((r, &kr), &qr) in tile
                .as_chunks_mut::<LINEAR_DIM>()
                .0
                .iter_mut()
                .zip(k)
                .zip(q)
            {
                for (j, s) in r.iter_mut().enumerate() {
                    *s += kr * correction[j];
                    y[j] += *s * (qr * q_scale);
                }
            }
            core[v_off..v_off + LINEAR_DIM].copy_from_slice(y);
            let norm = (sum_sq(y) / (LINEAR_DIM as f32) + m.epsilon).sqrt().recip();
            for j in 0..LINEAR_DIM {
                y[j] *= norm * m.gamma[j] * silu(z[v_off + j]);
            }
        }
        validate(&next, self.state.len())?;
        let output = m.out.apply(&projected, &mut source)?;
        let commit = Box::new(move || {
            self.history.rotate_left(CONV_WIDTH);
            self.history[(TAPS - 2) * CONV_WIDTH..].copy_from_slice(&raw);
            self.state = next;
            self.accepted += 1;
        });
        Ok(ProposedMixer {
            output,
            core,
            pre_output: projected,
            commit,
        })
    }
}

pub struct PreparedAttention<'a> {
    query_gate: Projection<'a>,
    key: Projection<'a>,
    value: Projection<'a>,
    out: Projection<'a>,
    q_norm: Vec<f32>,
    k_norm: Vec<f32>,
    epsilon: f32,
    frequencies: [f32; ROTARY_DIM / 2],
}
pub struct AttentionSession<'a, 'b> {
    model: &'a PreparedAttention<'b>,
    cache: Vec<Q4Kv>,
    limit: usize,
    kv: KvType,
}
impl<'a> PreparedAttention<'a> {
    pub fn prepare(
        index: &Index,
        layer: u32,
        file: &mut (impl Read + Seek),
        backend: &'a dyn Backend,
    ) -> Result<Self> {
        Self::prepare_with_storage(index, layer, file, backend, ProjectionStorage::Resident)
    }

    pub(crate) fn prepare_with_storage(
        index: &Index,
        layer: u32,
        file: &mut (impl Read + Seek),
        backend: &'a dyn Backend,
        storage: ProjectionStorage<'_>,
    ) -> Result<Self> {
        let l = Layout::bind(index)?;
        if layer >= 24 || !(layer + 1).is_multiple_of(4) {
            return Err(Error::Request(
                "requested layer is not a supported full-attention text layer",
            ));
        }
        Ok(Self {
            query_gate: Projection::prepare(
                index,
                layer,
                "attn_q.weight",
                (HIDDEN, QUERY_WIDTH * 2),
                file,
                backend,
                storage,
            )?,
            key: Projection::prepare(
                index,
                layer,
                "attn_k.weight",
                (HIDDEN, KV_WIDTH),
                file,
                backend,
                storage,
            )?,
            value: Projection::prepare(
                index,
                layer,
                "attn_v.weight",
                (HIDDEN, KV_WIDTH),
                file,
                backend,
                storage,
            )?,
            out: Projection::prepare(
                index,
                layer,
                "attn_output.weight",
                (QUERY_WIDTH, HIDDEN),
                file,
                backend,
                storage,
            )?,
            q_norm: static_weights(
                index,
                layer,
                "attn_q_norm.weight",
                &[ATTENTION_DIM as u64],
                file,
            )?,
            k_norm: static_weights(
                index,
                layer,
                "attn_k_norm.weight",
                &[ATTENTION_DIM as u64],
                file,
            )?,
            epsilon: l.epsilon,
            frequencies: std::array::from_fn(|i| {
                l.rope_base.powf(-((2 * i) as f32) / (ROTARY_DIM as f32))
            }),
        })
    }
    pub fn start(&self, limit: usize, kv: KvType) -> Result<AttentionSession<'_, 'a>> {
        if !(1..=MAX_TEXT_POSITIONS).contains(&limit) {
            return Err(Error::Request(
                "Qwen3.8 attention context is outside the accepted range",
            ));
        }
        Ok(AttentionSession {
            model: self,
            cache: Vec::new(),
            limit,
            kv,
        })
    }
}
impl AttentionSession<'_, '_> {
    pub fn len(&self) -> usize {
        self.cache.len()
    }
    /// Per-request state this session owns: the quantized KV rows appended as
    /// the prompt is processed.
    pub fn alloc_bytes(&self) -> usize {
        self.cache.capacity() * std::mem::size_of::<Q4Kv>()
    }
    pub fn is_empty(&self) -> bool {
        self.cache.is_empty()
    }
    pub fn kv_at(&self, pos: usize) -> Option<(Vec<f32>, Vec<f32>)> {
        self.cache.get(pos).map(Q4Kv::dequantize)
    }
    /// Resident-only step. A projection outside the declared device set streams,
    /// and this entry point supplies no source, so a streamed projection fails
    /// here by design; the prefill paths and `GatedDeltaSession::step_with`
    /// carry the source. The attention mixer has no streaming single-position
    /// entry point yet.
    pub fn step(&mut self, input: &[f32]) -> Result<Vec<f32>> {
        let ProposedMixer { output, commit, .. } = self.propose(input, None)?;
        commit();
        Ok(output)
    }
    /// Batched prefill step: the query, key and value projections for the whole
    /// block are reduced against already-read weight tiles, while positions are
    /// appended to the cache in prompt order so attention is causal and the
    /// outputs equal the token-at-a-time path position by position.
    pub(crate) fn step_batch(
        &mut self,
        inputs: &[&[f32]],
        mut source: Option<&mut dyn WeightSource>,
    ) -> Result<Vec<Vec<f32>>> {
        let m = self.model;
        for input in inputs {
            validate(input, HIDDEN)?;
        }
        if self.cache.len() + inputs.len() > self.limit {
            return Err(Error::Request("Qwen3.8 attention context limit reached"));
        }
        let wqs = m.query_gate.apply_batch(inputs, &mut source)?;
        let ks = m.key.apply_batch(inputs, &mut source)?;
        let vs = m.value.apply_batch(inputs, &mut source)?;
        let mut combineds = Vec::with_capacity(inputs.len());
        for ((mut wq, mut k), v) in wqs.into_iter().zip(ks).zip(vs) {
            let p = self.cache.len() as f32;
            for head in k.as_chunks_mut::<ATTENTION_DIM>().0 {
                normalize_rotate(head, &m.k_norm, m.epsilon, &m.frequencies, p);
            }
            let quantized = Q4Kv::quantize(self.kv, &k, &v)?;
            let mut combined = vec![0.0; QUERY_WIDTH];
            for (h, head) in wq
                .as_chunks_mut::<{ ATTENTION_DIM * 2 }>()
                .0
                .iter_mut()
                .enumerate()
            {
                let (q, gate) = head.split_at_mut(ATTENTION_DIM);
                normalize_rotate(q, &m.q_norm, m.epsilon, &m.frequencies, p);
                let span = h / (QUERY_HEADS / KV_HEADS) * ATTENTION_DIM;
                let scale = (ATTENTION_DIM as f32).sqrt().recip();
                let mut scores: Vec<f32> = self
                    .cache
                    .iter()
                    .map(|kv| kv.key_dot(span, q) * scale)
                    .collect();
                scores.push(dot(q, &k[span..span + ATTENTION_DIM]) * scale);
                validate(&scores, self.cache.len() + 1)?;
                let max = scores.iter().copied().fold(f32::NEG_INFINITY, f32::max);
                for x in &mut scores {
                    *x = (*x - max).exp();
                }
                let sum: f32 = scores.iter().sum();
                let result_h = &mut combined[h * ATTENTION_DIM..(h + 1) * ATTENTION_DIM];
                for (kv, &w) in self.cache.iter().zip(&scores) {
                    kv.value_add(span, w / sum, result_h);
                }
                for (y, &x) in result_h.iter_mut().zip(&v[span..span + ATTENTION_DIM]) {
                    *y += (scores[self.cache.len()] / sum) * x;
                }
                for (y, &g) in result_h.iter_mut().zip(gate.iter()) {
                    *y *= sigmoid(g);
                }
            }
            self.cache.push(quantized);
            combineds.push(combined);
        }
        let refs: Vec<&[f32]> = combineds.iter().map(|row| row.as_slice()).collect();
        m.out.apply_batch(&refs, &mut source)
    }

    pub(crate) fn propose(
        &mut self,
        input: &[f32],
        mut source: Option<&mut dyn WeightSource>,
    ) -> Result<ProposedMixer<'_>> {
        validate(input, HIDDEN)?;
        if self.cache.len() == self.limit {
            return Err(Error::Request("Qwen3.8 attention context limit reached"));
        }
        let m = self.model;
        let mut wq = m.query_gate.apply(input, &mut source)?;
        let mut k = m.key.apply(input, &mut source)?;
        let v = m.value.apply(input, &mut source)?;
        let p = self.cache.len() as f32;
        for head in k.as_chunks_mut::<ATTENTION_DIM>().0 {
            normalize_rotate(head, &m.k_norm, m.epsilon, &m.frequencies, p);
        }
        let quantized = Q4Kv::quantize(self.kv, &k, &v)?;
        let mut combined = vec![0.0; QUERY_WIDTH];
        for (h, head) in wq
            .as_chunks_mut::<{ ATTENTION_DIM * 2 }>()
            .0
            .iter_mut()
            .enumerate()
        {
            let (q, gate) = head.split_at_mut(ATTENTION_DIM);
            normalize_rotate(q, &m.q_norm, m.epsilon, &m.frequencies, p);
            let span = h / (QUERY_HEADS / KV_HEADS) * ATTENTION_DIM;
            let scale = (ATTENTION_DIM as f32).sqrt().recip();
            let mut scores: Vec<f32> = self
                .cache
                .iter()
                .map(|kv| kv.key_dot(span, q) * scale)
                .collect();
            scores.push(dot(q, &k[span..span + ATTENTION_DIM]) * scale);
            validate(&scores, self.cache.len() + 1)?;
            let max = scores.iter().copied().fold(f32::NEG_INFINITY, f32::max);
            for x in &mut scores {
                *x = (*x - max).exp();
            }
            let sum: f32 = scores.iter().sum();
            let result_h = &mut combined[h * ATTENTION_DIM..(h + 1) * ATTENTION_DIM];
            for (kv, &w) in self.cache.iter().zip(&scores) {
                kv.value_add(span, w / sum, result_h);
            }
            for (y, &x) in result_h.iter_mut().zip(&v[span..span + ATTENTION_DIM]) {
                *y += (scores[self.cache.len()] / sum) * x;
            }
            for (y, &g) in result_h.iter_mut().zip(gate.iter()) {
                *y *= sigmoid(g);
            }
        }
        let output = m.out.apply(&combined, &mut source)?;
        let commit = Box::new(move || self.cache.push(quantized));
        Ok(ProposedMixer {
            output,
            core: combined.clone(),
            pre_output: combined,
            commit,
        })
    }
}

fn normalize_rotate(
    head: &mut [f32],
    gamma: &[f32],
    eps: f32,
    frequencies: &[f32; ROTARY_DIM / 2],
    p: f32,
) {
    let norm = (sum_sq(head) / (head.len() as f32) + eps).sqrt().recip();
    for (x, &g) in head.iter_mut().zip(gamma) {
        *x *= norm * g;
    }
    // On the text-only path all three position axes are equal. Rotate only
    // the initial 64 dimensions, pairing the two halves of that section.
    for (i, &frequency) in frequencies.iter().enumerate() {
        let (s, c) = (p * frequency).sin_cos();
        let j = i + ROTARY_DIM / 2;
        let a = head[i];
        let b = head[j];
        head[i] = a * c - b * s;
        head[j] = a * s + b * c;
    }
}
