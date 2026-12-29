// spec: product-core-01
//! The `qwen35` family: a hybrid decoder of gated delta net blocks and
//! attention blocks with a next-token head.
//!
//! The executor runs the blocks in the order the external reference reads
//! them. For every token it takes the token's embedding row, runs each trunk
//! block, and keeps the hidden state of the last one. The logits are that
//! state, normalised by the output norm and projected through the output head
//! (or through the embedding itself, when the file has no head of its own).
//!
//! # What runs on a kernel
//!
//! The family reaches the model's arithmetic through what the prepared graph
//! exposes and nothing else:
//!
//! - every quantized matrix is projected by the graph's `q6k-q8k` operator,
//!   the Q6_K by Q8_K matvec, which quantizes its activation to Q8_K;
//! - every norm weight scales its input through the `dense-f32-vector`
//!   operator.
//!
//! # What this adapter computes itself
//!
//! No kernel provides the following, so they are plain code here over the
//! prepared tensors' bytes and the values a kernel returned:
//!
//! - the embedding row of one token (a Q6_K block decode of that row);
//! - the RMS norm before each norm weight (squares summed in `f64`);
//! - the residual additions and the element-wise sigmoid, SiLU, softplus and
//!   product;
//! - the depthwise convolution along the sequence, with its state;
//! - the L2 normalization of the delta net's query and key;
//! - the gated delta rule step over the recurrent state;
//! - the rotation of the attention query and key for a position;
//! - the causal attention: scores, softmax and the weighted values;
//! - the reading of the F32 vectors and of the convolution kernel.
//!
//! The element-wise functions follow the reference's formulas in `f32`. The
//! sums of the delta rule step and of the attention softmax accumulate in
//! `f64`.
//!
//! # What the family declares and does not execute
//!
//! The next-token head block (block 24 of the pinned file) is checked and is
//! not executed in this partition: its projection reads two embeddings, the
//! one of the token and the one of the hidden state of the step before. An
//! attention block is read through its separate `attn_q`, `attn_k` and
//! `attn_v` projections, the form the pinned file holds; a file that fuses
//! them into one `attn_qkv` projection is refused, by name.

use std::any::Any;

use crate::artifact::{ArtifactView, DType, MetaValue};
use crate::graph_state::admission::Term;
use crate::graph_state::capability::{BackendKind, Kernel, OperatorCapability, ShapeConstraint};
use crate::graph_state::family::{
    FamilyError, FamilyExecutor, FamilyFactory, FamilyId, FamilyTerms, RequestState, StepLengths,
};
use crate::graph_state::{GraphError, GraphPlan, GraphResult, PreparedGraph, StatePlan};
use crate::quant_codecs::f16_to_f32;
use crate::{ModelSpec, Token};

/// The factory of the `qwen35` family.
pub struct Qwen35Family;

/// The one factory instance the family registry hands out.
pub(crate) static FACTORY: Qwen35Family = Qwen35Family;

/// The projection of a dense `F32` matrix.
pub const DENSE_F32: OperatorCapability = OperatorCapability {
    name: "dense-f32",
    layouts: &[DType::F32],
    shapes: ShapeConstraint::Rank(2),
    backend: BackendKind::Cpu,
    kernel: Kernel::F32Matvec,
};

/// The projection of Q6_K rows against a Q8_K activation.
pub const Q6K_Q8K: OperatorCapability = OperatorCapability {
    name: "q6k-q8k",
    layouts: &[DType::Q6K],
    shapes: ShapeConstraint::Rank(2),
    backend: BackendKind::Cpu,
    kernel: Kernel::Q6KQ8KMatvec,
};

/// The element-wise scale by a dense `F32` vector: a norm weight.
pub const DENSE_F32_VECTOR: OperatorCapability = OperatorCapability {
    name: "dense-f32-vector",
    layouts: &[DType::F32],
    shapes: ShapeConstraint::Rank(1),
    backend: BackendKind::Cpu,
    kernel: Kernel::F32Vector,
};

const EMBEDDING: &str = "token_embd.weight";
const OUTPUT: &str = "output.weight";
const OUTPUT_NORM: &str = "output_norm.weight";

const QK: usize = 256;
const Q6K_BLOCK_BYTES: usize = 210;

// The metadata keys, as the architecture names them.
const EMBEDDING_LENGTH: &str = "qwen35.embedding_length";
const BLOCK_COUNT: &str = "qwen35.block_count";
const FEED_FORWARD_LENGTH: &str = "qwen35.feed_forward_length";
const HEAD_COUNT: &str = "qwen35.attention.head_count";
const HEAD_COUNT_KV: &str = "qwen35.attention.head_count_kv";
const KEY_LENGTH: &str = "qwen35.attention.key_length";
const RMS_EPSILON: &str = "qwen35.attention.layer_norm_rms_epsilon";
const ATTENTION_SCALE: &str = "qwen35.attention.scale";
const ROPE_DIMENSIONS: &str = "qwen35.rope.dimension_count";
const ROPE_FREQ_BASE: &str = "qwen35.rope.freq_base";
const CONV_KERNEL: &str = "qwen35.ssm.conv_kernel";
const INNER_SIZE: &str = "qwen35.ssm.inner_size";
const STATE_SIZE: &str = "qwen35.ssm.state_size";
const TIME_STEP_RANK: &str = "qwen35.ssm.time_step_rank";
const GROUP_COUNT: &str = "qwen35.ssm.group_count";

const COUNT: &str = "a positive whole number";
const REAL: &str = "a finite number";
const UNUSABLE: &str = "a value the family cannot run";
const ABSENT: &str = "absent";

// What each declared tensor has to be.
const REQUIRES_EMBEDDING: &str = "a Q6_K matrix with one row per vocabulary entry and the \
     embedding length as its faster dimension";
const REQUIRES_VOCABULARY: &str = "as many rows as the vocabulary of the plan";
const REQUIRES_BLOCKS: &str = "an embedding length that is a whole number of Q6_K blocks";
const REQUIRES_HIDDEN_VECTOR: &str = "an F32 vector of the embedding length";
const REQUIRES_FEED_FORWARD: &str = "a Q6_K matrix from the embedding length to the \
     feed-forward length";
const REQUIRES_FEED_FORWARD_DOWN: &str = "a Q6_K matrix from the feed-forward length to the \
     embedding length";
const REQUIRES_DELTA_PROJECTION: &str = "a Q6_K matrix from the embedding length to the delta \
     net's query, key and value channels";
const REQUIRES_DELTA_GATE: &str = "a Q6_K matrix from the embedding length to the delta net's \
     inner size";
const REQUIRES_DELTA_STEP: &str = "a Q6_K matrix from the embedding length to the time-step \
     rank";
const REQUIRES_RANK_VECTOR: &str = "an F32 vector of the time-step rank";
const REQUIRES_STATE_VECTOR: &str = "an F32 vector of the state size";
const REQUIRES_DELTA_CONV: &str = "an F32 matrix of the convolution kernel length over the \
     delta net's channels";
const REQUIRES_DELTA_OUT: &str = "a Q6_K matrix from the delta net's inner size to the \
     embedding length";
const REQUIRES_ATTENTION_PROJECTION: &str = "a Q6_K matrix from the embedding length to the \
     query and gate rows of the attention heads";
const REQUIRES_ATTENTION_KEY_OR_VALUE: &str =
    "a Q6_K matrix from the embedding length to the keys or the values of the attention block";
const REQUIRES_ATTENTION_NORM: &str = "an F32 vector of the attention head length";
const REQUIRES_ATTENTION_OUT: &str = "a Q6_K matrix from the attention heads to the \
     embedding length";
const REQUIRES_HEAD_PROJECTION: &str = "a Q6_K matrix from two embedding lengths to the \
     embedding length";

impl FamilyFactory for Qwen35Family {
    fn open(
        &self,
        plan: &GraphPlan,
        view: &ArtifactView,
    ) -> std::result::Result<Box<dyn FamilyExecutor>, FamilyError> {
        let dims = Dims::read(view)?;
        if dims.vocab != u64::from(plan.spec.vocab) {
            return Err(found(view, EMBEDDING, REQUIRES_VOCABULARY));
        }
        if dims.hidden % QK as u64 != 0 {
            return Err(found(view, EMBEDDING, REQUIRES_BLOCKS));
        }
        require(
            view,
            EMBEDDING,
            DType::Q6K,
            &[dims.hidden, dims.vocab],
            REQUIRES_EMBEDDING,
        )?;
        // A file without an output head scores through its embedding.
        let output = if view.tensor(OUTPUT).is_some() {
            require(
                view,
                OUTPUT,
                DType::Q6K,
                &[dims.hidden, dims.vocab],
                REQUIRES_EMBEDDING,
            )?;
            OUTPUT
        } else {
            EMBEDDING
        };
        require(
            view,
            OUTPUT_NORM,
            DType::F32,
            &[dims.hidden],
            REQUIRES_HIDDEN_VECTOR,
        )?;

        let kinds = block_kinds(view, dims.blocks)?;
        let mut delta_blocks = 0;
        let mut attention_blocks = 0;
        let mut trunk = Vec::with_capacity(kinds.len());
        for (block, kind) in kinds.iter().copied().enumerate() {
            match kind {
                BlockKind::Delta => {
                    trunk.push(check_delta_block(view, &dims, block, delta_blocks)?);
                    delta_blocks += 1;
                }
                BlockKind::Attention => {
                    trunk.push(check_attention_block(view, &dims, block, attention_blocks)?);
                    attention_blocks += 1;
                }
                BlockKind::Head => check_head_block(view, &dims, block)?,
            }
        }
        if trunk.is_empty() {
            return Err(metadata(
                BLOCK_COUNT,
                "no trunk block before the next-token head block",
                "at least one trunk block",
            ));
        }
        Ok(Box::new(Qwen35 {
            dims,
            trunk,
            output: output.to_owned(),
            delta_blocks,
            attention_blocks,
        }))
    }
}

/// The tensor refused with the facts the view holds for it.
fn found(view: &ArtifactView, name: &str, requires: &'static str) -> FamilyError {
    let Some(tensor) = view.tensor(name) else {
        return missing(name);
    };
    FamilyError::Tensor {
        family: FamilyId::Qwen35,
        tensor: name.to_owned(),
        dtype: tensor.dtype,
        shape: tensor.shape.clone(),
        requires,
    }
}

fn missing(name: &str) -> FamilyError {
    FamilyError::Missing {
        family: FamilyId::Qwen35,
        tensor: name.to_owned(),
    }
}

fn metadata(key: &str, found: &'static str, requires: &'static str) -> FamilyError {
    FamilyError::Metadata {
        family: FamilyId::Qwen35,
        key: key.to_owned(),
        found,
        requires,
    }
}

/// Refuse the graph unless `name` is stored as `dtype` with `shape`.
fn require(
    view: &ArtifactView,
    name: &str,
    dtype: DType,
    shape: &[u64],
    requires: &'static str,
) -> std::result::Result<(), FamilyError> {
    match view.tensor(name) {
        Some(tensor) if tensor.dtype == dtype && tensor.shape == shape => Ok(()),
        Some(_) => Err(found(view, name, requires)),
        None => Err(missing(name)),
    }
}

/// The role of one block of the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BlockKind {
    /// A gated delta net block.
    Delta,
    /// A full attention block.
    Attention,
    /// The next-token head block, after the trunk.
    Head,
}

/// The role of every block, read from the tensors the file holds for it. The
/// reference stores which layers are recurrent as a metadata array the
/// container reader does not expose, so the block's own tensors decide.
fn block_kinds(
    view: &ArtifactView,
    blocks: u64,
) -> std::result::Result<Vec<BlockKind>, FamilyError> {
    let mut kinds = Vec::with_capacity(usize::try_from(blocks).unwrap_or(usize::MAX));
    let mut head_seen = false;
    for block in 0..blocks {
        let holds = |suffix: &str| view.tensor(&format!("blk.{block}.{suffix}")).is_some();
        // The stored decay is what only a delta net block holds, and the
        // separate query projection is what only an attention block holds.
        let kind = if holds("nextn.eh_proj.weight") {
            BlockKind::Head
        } else if holds("ssm_a") {
            BlockKind::Delta
        } else if holds("attn_q.weight") {
            BlockKind::Attention
        } else {
            return Err(missing(&format!("blk.{block}.ssm_a")));
        };
        if head_seen && kind != BlockKind::Head {
            return Err(metadata(
                BLOCK_COUNT,
                "a trunk block after the next-token head block",
                "the trunk blocks first and the next-token head block last",
            ));
        }
        head_seen |= kind == BlockKind::Head;
        kinds.push(kind);
    }
    Ok(kinds)
}

/// The sizes and constants of one model, read from the file's metadata.
#[derive(Clone, Debug, PartialEq)]
struct Dims {
    /// Vocabulary entries: the rows of the embedding.
    vocab: u64,
    hidden: u64,
    n_ff: u64,
    heads: u64,
    kv_heads: u64,
    head_dim: u64,
    rope_dims: u64,
    freq_base: f32,
    eps: f32,
    /// The declared attention scale; zero stands for the derived one.
    scale: f32,
    conv: u64,
    inner: u64,
    state: u64,
    rank: u64,
    groups: u64,
    blocks: u64,
}

impl Dims {
    fn read(view: &ArtifactView) -> std::result::Result<Self, FamilyError> {
        let count = |key: &'static str, requires: &'static str| {
            let value = number(view, key, requires)?;
            if value == 0 {
                return Err(metadata(key, "zero", COUNT));
            }
            Ok(value)
        };
        let hidden = count(EMBEDDING_LENGTH, COUNT)?;
        let blocks = count(BLOCK_COUNT, COUNT)?;
        let n_ff = count(FEED_FORWARD_LENGTH, COUNT)?;
        let heads = count(HEAD_COUNT, COUNT)?;
        let kv_heads = optional_number(view, HEAD_COUNT_KV)?.unwrap_or(heads);
        // As the reference does: the head length is read when the file states
        // it and is the quotient of the hidden size otherwise.
        let head_dim = optional_number(view, KEY_LENGTH)?.unwrap_or(hidden / heads);
        let rope_dims = count(ROPE_DIMENSIONS, COUNT)?;
        let freq_base = real(view, ROPE_FREQ_BASE, REAL)?;
        let eps = real(view, RMS_EPSILON, REAL)?;
        let scale = optional_real(view, ATTENTION_SCALE)?.unwrap_or(0.0);
        let conv = count(CONV_KERNEL, COUNT)?;
        let inner = count(INNER_SIZE, COUNT)?;
        let state = count(STATE_SIZE, COUNT)?;
        let rank = count(TIME_STEP_RANK, COUNT)?;
        let groups = count(GROUP_COUNT, COUNT)?;

        let Some(embedding) = view.tensor(EMBEDDING) else {
            return Err(missing(EMBEDDING));
        };
        let [_, vocab] = embedding.shape.as_slice() else {
            return Err(found(view, EMBEDDING, REQUIRES_EMBEDDING));
        };

        let dims = Self {
            vocab: *vocab,
            hidden,
            n_ff,
            heads,
            kv_heads,
            head_dim,
            rope_dims,
            freq_base,
            eps,
            scale,
            conv,
            inner,
            state,
            rank,
            groups,
            blocks,
        };
        dims.check()?;
        Ok(dims)
    }

    /// Refuse sizes the reference's own assertions refuse, naming the key.
    fn check(&self) -> std::result::Result<(), FamilyError> {
        let unusable =
            |key: &'static str, requires: &'static str| metadata(key, UNUSABLE, requires);
        if !self.heads.is_multiple_of(self.kv_heads) {
            return Err(unusable(
                HEAD_COUNT,
                "a whole multiple of the key and value head count",
            ));
        }
        if self.rope_dims == 0
            || !self.rope_dims.is_multiple_of(2)
            || self.rope_dims > self.head_dim
        {
            return Err(unusable(
                ROPE_DIMENSIONS,
                "an even count no larger than the attention head length",
            ));
        }
        if !self.freq_base.is_finite() || !self.eps.is_finite() || !self.scale.is_finite() {
            return Err(unusable(RMS_EPSILON, "a finite number for every constant"));
        }
        // A kernel of one tap has no state to keep, and the reference refuses
        // it; two taps are the smallest the family runs.
        if self.conv < 2 {
            return Err(unusable(CONV_KERNEL, "a whole number of at least 2"));
        }
        if self.inner != self.rank * self.state {
            return Err(unusable(
                INNER_SIZE,
                "the product of the time-step rank and the state size",
            ));
        }
        Ok(())
    }

    /// The channels of the convolution: the query and key part, then the value.
    fn conv_channels(&self) -> usize {
        (2 * self.key() + self.inner) as usize
    }

    /// The key size of the delta net.
    fn key(&self) -> u64 {
        self.groups * self.state
    }

    /// The width of the key and value of one token of one attention block.
    fn kv_width(&self) -> usize {
        (self.kv_heads * self.head_dim) as usize
    }
}

/// A metadata value as a non-negative whole number.
fn number(
    view: &ArtifactView,
    key: &str,
    requires: &'static str,
) -> std::result::Result<u64, FamilyError> {
    match view.metadata.get(key) {
        None => Err(metadata(key, ABSENT, requires)),
        Some(MetaValue::Unsigned(value)) => Ok(*value),
        Some(MetaValue::Signed(value)) if *value >= 0 => Ok(*value as u64),
        Some(MetaValue::Float(value)) if is_count(*value) => Ok(*value as u64),
        Some(value) => Err(metadata(key, kind(value), requires)),
    }
}

fn is_count(value: f64) -> bool {
    value >= 0.0 && value.fract() == 0.0 && value <= f64::from(u32::MAX)
}

fn optional_number(
    view: &ArtifactView,
    key: &'static str,
) -> std::result::Result<Option<u64>, FamilyError> {
    match view.metadata.get(key) {
        None => Ok(None),
        Some(_) => number(view, key, COUNT).map(Some),
    }
}

/// A metadata value as a real number.
fn real(
    view: &ArtifactView,
    key: &str,
    requires: &'static str,
) -> std::result::Result<f32, FamilyError> {
    let value = match view.metadata.get(key) {
        None => Err(metadata(key, ABSENT, requires)),
        Some(MetaValue::Unsigned(value)) => Ok(*value as f64),
        Some(MetaValue::Signed(value)) => Ok(*value as f64),
        Some(MetaValue::Float(value)) => Ok(*value),
        Some(value) => Err(metadata(key, kind(value), requires)),
    }?;
    if !value.is_finite() {
        return Err(metadata(key, UNUSABLE, requires));
    }
    Ok(value as f32)
}

fn optional_real(
    view: &ArtifactView,
    key: &'static str,
) -> std::result::Result<Option<f32>, FamilyError> {
    match view.metadata.get(key) {
        None => Ok(None),
        Some(_) => real(view, key, REAL).map(Some),
    }
}

/// What a metadata value is stored as, for a refusal.
fn kind(value: &MetaValue) -> &'static str {
    match value {
        MetaValue::Text(_) => "text",
        MetaValue::Unsigned(_) => "an unsigned integer",
        MetaValue::Signed(_) => "a signed integer",
        MetaValue::Float(_) => "a float",
        MetaValue::Bool(_) => "a boolean",
        MetaValue::Array { .. } => "an array",
        MetaValue::Other { .. } => "a value of another type",
    }
}

/// One trunk block: the tensors it reads, by name.
struct Trunk {
    attn_norm: String,
    post_norm: String,
    ffn_gate: String,
    ffn_down: String,
    ffn_up: String,
    mixer: Mixer,
}

/// The mixer of one trunk block.
enum Mixer {
    Delta(Delta),
    Attention(Attention),
}

/// A gated delta net block's mixer tensors.
struct Delta {
    /// The index of this block among the delta net blocks: where its state is.
    slot: usize,
    qkv: String,
    gate: String,
    conv: String,
    decay: String,
    bias: String,
    alpha: String,
    beta: String,
    norm: String,
    out: String,
}

/// An attention block's mixer tensors.
struct Attention {
    /// The index of this block among the attention blocks: where its keys and
    /// values are.
    slot: usize,
    /// The queries and the gates of the heads, each head's query followed by
    /// its gate.
    query: String,
    key: String,
    value: String,
    q_norm: String,
    k_norm: String,
    out: String,
}

/// The name of one tensor of block `block`.
fn block_tensor(block: usize, suffix: &str) -> String {
    format!("blk.{block}.{suffix}")
}

/// The names of the tensors every trunk block reads, after they are checked.
fn shared_tensors(
    view: &ArtifactView,
    dims: &Dims,
    block: usize,
) -> std::result::Result<[String; 5], FamilyError> {
    let hidden = dims.hidden;
    let vector = |suffix: &'static str| -> std::result::Result<String, FamilyError> {
        let name = block_tensor(block, suffix);
        require(view, &name, DType::F32, &[hidden], REQUIRES_HIDDEN_VECTOR)?;
        Ok(name)
    };
    let matrix = |suffix: &'static str,
                  columns: u64,
                  requires: &'static str|
     -> std::result::Result<String, FamilyError> {
        let name = block_tensor(block, suffix);
        require(view, &name, DType::Q6K, &[hidden, columns], requires)?;
        Ok(name)
    };
    let attn_norm = vector("attn_norm.weight")?;
    let post_norm = vector("post_attention_norm.weight")?;
    let ffn_gate = matrix("ffn_gate.weight", dims.n_ff, REQUIRES_FEED_FORWARD)?;
    let ffn_up = matrix("ffn_up.weight", dims.n_ff, REQUIRES_FEED_FORWARD)?;
    let ffn_down = {
        let name = block_tensor(block, "ffn_down.weight");
        require(
            view,
            &name,
            DType::Q6K,
            &[dims.n_ff, hidden],
            REQUIRES_FEED_FORWARD_DOWN,
        )?;
        name
    };
    Ok([attn_norm, post_norm, ffn_gate, ffn_down, ffn_up])
}

fn check_delta_block(
    view: &ArtifactView,
    dims: &Dims,
    block: usize,
    slot: usize,
) -> std::result::Result<Trunk, FamilyError> {
    let hidden = dims.hidden;
    let [attn_norm, post_norm, ffn_gate, ffn_down, ffn_up] = shared_tensors(view, dims, block)?;
    let name = |suffix: &'static str| block_tensor(block, suffix);
    let qkv = name("attn_qkv.weight");
    require(
        view,
        &qkv,
        DType::Q6K,
        &[hidden, dims.conv_channels() as u64],
        REQUIRES_DELTA_PROJECTION,
    )?;
    let gate = name("attn_gate.weight");
    require(
        view,
        &gate,
        DType::Q6K,
        &[hidden, dims.inner],
        REQUIRES_DELTA_GATE,
    )?;
    let conv = name("ssm_conv1d.weight");
    require(
        view,
        &conv,
        DType::F32,
        &[dims.conv, dims.conv_channels() as u64],
        REQUIRES_DELTA_CONV,
    )?;
    let decay = name("ssm_a");
    require(view, &decay, DType::F32, &[dims.rank], REQUIRES_RANK_VECTOR)?;
    let bias = name("ssm_dt.bias");
    require(view, &bias, DType::F32, &[dims.rank], REQUIRES_RANK_VECTOR)?;
    let alpha = name("ssm_alpha.weight");
    require(
        view,
        &alpha,
        DType::Q6K,
        &[hidden, dims.rank],
        REQUIRES_DELTA_STEP,
    )?;
    let beta = name("ssm_beta.weight");
    require(
        view,
        &beta,
        DType::Q6K,
        &[hidden, dims.rank],
        REQUIRES_DELTA_STEP,
    )?;
    let norm = name("ssm_norm.weight");
    require(
        view,
        &norm,
        DType::F32,
        &[dims.state],
        REQUIRES_STATE_VECTOR,
    )?;
    let out = name("ssm_out.weight");
    require(
        view,
        &out,
        DType::Q6K,
        &[dims.inner, hidden],
        REQUIRES_DELTA_OUT,
    )?;
    Ok(Trunk {
        attn_norm,
        post_norm,
        ffn_gate,
        ffn_down,
        ffn_up,
        mixer: Mixer::Delta(Delta {
            slot,
            qkv,
            gate,
            conv,
            decay,
            bias,
            alpha,
            beta,
            norm,
            out,
        }),
    })
}

fn check_attention_block(
    view: &ArtifactView,
    dims: &Dims,
    block: usize,
    slot: usize,
) -> std::result::Result<Trunk, FamilyError> {
    let hidden = dims.hidden;
    let [attn_norm, post_norm, ffn_gate, ffn_down, ffn_up] = shared_tensors(view, dims, block)?;
    let name = |suffix: &'static str| block_tensor(block, suffix);
    let query = name("attn_q.weight");
    require(
        view,
        &query,
        DType::Q6K,
        &[hidden, 2 * dims.heads * dims.head_dim],
        REQUIRES_ATTENTION_PROJECTION,
    )?;
    let key = name("attn_k.weight");
    let key_length = dims.kv_heads * dims.head_dim;
    require(
        view,
        &key,
        DType::Q6K,
        &[hidden, key_length],
        REQUIRES_ATTENTION_KEY_OR_VALUE,
    )?;
    let value = name("attn_v.weight");
    require(
        view,
        &value,
        DType::Q6K,
        &[hidden, key_length],
        REQUIRES_ATTENTION_KEY_OR_VALUE,
    )?;
    let q_norm = name("attn_q_norm.weight");
    require(
        view,
        &q_norm,
        DType::F32,
        &[dims.head_dim],
        REQUIRES_ATTENTION_NORM,
    )?;
    let k_norm = name("attn_k_norm.weight");
    require(
        view,
        &k_norm,
        DType::F32,
        &[dims.head_dim],
        REQUIRES_ATTENTION_NORM,
    )?;
    let out = name("attn_output.weight");
    require(
        view,
        &out,
        DType::Q6K,
        &[dims.heads * dims.head_dim, hidden],
        REQUIRES_ATTENTION_OUT,
    )?;
    Ok(Trunk {
        attn_norm,
        post_norm,
        ffn_gate,
        ffn_down,
        ffn_up,
        mixer: Mixer::Attention(Attention {
            slot,
            query,
            key,
            value,
            q_norm,
            k_norm,
            out,
        }),
    })
}

/// Check the next-token head block. Its projection is the tensor that makes
/// the block a head block, so it is required; the family does not execute the
/// block in this partition.
fn check_head_block(
    view: &ArtifactView,
    dims: &Dims,
    block: usize,
) -> std::result::Result<(), FamilyError> {
    let projection = block_tensor(block, "nextn.eh_proj.weight");
    require(
        view,
        &projection,
        DType::Q6K,
        &[2 * dims.hidden, dims.hidden],
        REQUIRES_HEAD_PROJECTION,
    )
}

/// The executor of the `qwen35` family. It holds the sizes and the tensor
/// names of one prepared graph and no state of a request.
pub struct Qwen35 {
    dims: Dims,
    trunk: Vec<Trunk>,
    /// The tensor the logits are read from: the output head, or the
    /// embedding of a file that has no head.
    output: String,
    delta_blocks: usize,
    attention_blocks: usize,
}

/// The request state of the family.
struct Qwen35State {
    /// The admitted token capacity.
    capacity: u64,
    /// The tokens the state has consumed.
    consumed: usize,
    /// The hidden state of the last token consumed.
    hidden: Vec<f32>,
    /// Per delta net block, the last `conv - 1` inputs of every convolution
    /// channel, channel by channel, oldest first.
    conv: Vec<Vec<f32>>,
    /// Per delta net block and recurrent head, the state matrix stored
    /// transposed: element `j * state + i` is `S[i][j]`, so one row of the
    /// storage is one column of the state.
    recurrent: Vec<Vec<f32>>,
    /// Per attention block, the key of every held token, token by token.
    keys: Vec<Vec<f32>>,
    /// Per attention block, the value of every held token, token by token.
    values: Vec<Vec<f32>>,
}

impl RequestState for Qwen35State {
    fn bytes(&self) -> u64 {
        let floats = self.hidden.len()
            + self.conv.iter().map(Vec::len).sum::<usize>()
            + self.recurrent.iter().map(Vec::len).sum::<usize>()
            + self.keys.iter().map(Vec::len).sum::<usize>()
            + self.values.iter().map(Vec::len).sum::<usize>();
        (floats as u64).saturating_mul(std::mem::size_of::<f32>() as u64)
    }

    fn clear(&mut self) {
        self.consumed = 0;
        self.hidden.fill(0.0);
        for group in [
            &mut self.conv,
            &mut self.recurrent,
            &mut self.keys,
            &mut self.values,
        ] {
            for part in group.iter_mut() {
                part.fill(0.0);
            }
        }
        for part in &mut self.keys {
            part.clear();
        }
        for part in &mut self.values {
            part.clear();
        }
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl Qwen35State {
    fn new(dims: &Dims, delta_blocks: usize, attention_blocks: usize, capacity: u64) -> Self {
        let conv_len = dims.conv_channels() * (dims.conv as usize - 1);
        let recurrent_len = (dims.inner * dims.state) as usize;
        Self {
            capacity,
            consumed: 0,
            hidden: vec![0.0; dims.hidden as usize],
            conv: vec![vec![0.0; conv_len]; delta_blocks],
            recurrent: vec![vec![0.0; recurrent_len]; delta_blocks],
            // The keys and values grow with each token a session holds.
            keys: vec![Vec::new(); attention_blocks],
            values: vec![Vec::new(); attention_blocks],
        }
    }
}

impl FamilyExecutor for Qwen35 {
    fn family(&self) -> FamilyId {
        FamilyId::Qwen35
    }

    fn step_lengths(&self) -> StepLengths {
        let d = &self.dims;
        let widest = [d.hidden, d.inner, d.n_ff, d.heads * d.head_dim]
            .into_iter()
            .max()
            .unwrap_or(0);
        StepLengths {
            logits: self.dims.vocab as usize,
            activation: widest as usize,
        }
    }

    /// The request state this family needs at `kv_tokens`, and why:
    ///
    /// - `kv_bytes_per_token`: each of the attention blocks keeps the key and
    ///   the value of every held token in `F32`, two vectors of
    ///   `kv_heads * head_dim` values per block and token. The reference keeps
    ///   the same two vectors, in the same storage, for the same tokens; the
    ///   family stores them after the key's normalisation and rotation.
    /// - `recurrent_bytes`: each delta net block carries state that does not
    ///   change with the token count: the recurrent matrix of every head
    ///   (`inner * state` values) and the last `conv - 1` inputs of every
    ///   convolution channel, all in `F32`.
    /// - `sliding_window_bytes`: zero. Every attention block of this
    ///   architecture attends from the first held token; the family declares
    ///   no sliding window.
    /// - `engram_bytes`: zero. The architecture has no engram tables.
    /// - `nextn_bytes`: zero in this partition. The next-token head block is
    ///   not executed, so the family holds no state for it. When the block
    ///   runs it needs the hidden state of the step before, and this term
    ///   states that figure.
    fn state_terms(&self, _kv_tokens: u64) -> FamilyTerms {
        state_terms(&self.dims, self.delta_blocks, self.attention_blocks)
    }

    fn new_state(&self, kv_tokens: u64) -> Box<dyn RequestState> {
        Box::new(Qwen35State::new(
            &self.dims,
            self.delta_blocks,
            self.attention_blocks,
            kv_tokens,
        ))
    }

    fn evaluate(
        &self,
        graph: &PreparedGraph<'_>,
        tokens: &[Token],
        state: &mut dyn RequestState,
    ) -> GraphResult<Vec<f32>> {
        if tokens.is_empty() {
            return Err(GraphError::Session("no token to score".to_owned()));
        }
        let state = state
            .as_any_mut()
            .downcast_mut::<Qwen35State>()
            .ok_or_else(|| {
                GraphError::Session("the request state is not a qwen35 state".to_owned())
            })?;
        if tokens.len() as u64 > state.capacity {
            return Err(GraphError::Session(format!(
                "the token list holds more than the {} admitted kv tokens",
                state.capacity
            )));
        }
        if tokens.len() < state.consumed {
            return Err(GraphError::Session(format!(
                "the token list has {} tokens, fewer than the {} the request state has consumed",
                tokens.len(),
                state.consumed
            )));
        }
        for (position, &token) in tokens.iter().enumerate().skip(state.consumed) {
            self.token(graph, state, token, position)?;
        }
        state.consumed = tokens.len();
        let normed = graph.scale(OUTPUT_NORM, &rms_norm(&state.hidden, self.dims.eps))?;
        Ok(graph.project(&self.output, &normed)?)
    }
}

impl Qwen35 {
    /// Run one token through the trunk. The state's hidden vector becomes the
    /// output of the last trunk block.
    fn token(
        &self,
        graph: &PreparedGraph<'_>,
        state: &mut Qwen35State,
        token: Token,
        position: usize,
    ) -> GraphResult<()> {
        embedding_row(graph, self.dims.hidden as usize, token, &mut state.hidden)?;
        for block in &self.trunk {
            let input = self.normed(graph, &block.attn_norm, &state.hidden)?;
            let mixed = match &block.mixer {
                Mixer::Delta(delta) => self.delta_block(
                    graph,
                    delta,
                    &mut state.conv[delta.slot],
                    &mut state.recurrent[delta.slot],
                    &input,
                )?,
                Mixer::Attention(attention) => self.attention_block(
                    graph,
                    attention,
                    &mut state.keys[attention.slot],
                    &mut state.values[attention.slot],
                    &input,
                    position,
                )?,
            };
            add(&mut state.hidden, &mixed);
            let input = self.normed(graph, &block.post_norm, &state.hidden)?;
            let feed = self.feed_forward(graph, block, &input)?;
            add(&mut state.hidden, &feed);
        }
        Ok(())
    }

    /// The RMS norm of `input`, scaled by the norm weight `weight`.
    fn normed(
        &self,
        graph: &PreparedGraph<'_>,
        weight: &str,
        input: &[f32],
    ) -> GraphResult<Vec<f32>> {
        Ok(graph.scale(weight, &rms_norm(input, self.dims.eps))?)
    }

    /// The gated delta net of one block: its output projection.
    fn delta_block(
        &self,
        graph: &PreparedGraph<'_>,
        mixer: &Delta,
        conv: &mut [f32],
        recurrent: &mut [f32],
        input: &[f32],
    ) -> GraphResult<Vec<f32>> {
        let d = &self.dims;
        let state = d.state as usize;
        let rank = d.rank as usize;
        let groups = d.groups as usize;
        let key = d.key() as usize;
        let head_v = d.inner as usize / rank;
        let mut mixed = graph.project(&mixer.qkv, input)?;
        let gate = graph.project(&mixer.gate, input)?;
        let beta = graph.project(&mixer.beta, input)?;
        let alpha = graph.project(&mixer.alpha, input)?;
        let decay = f32s(graph, &mixer.decay)?;
        let bias = f32s(graph, &mixer.bias)?;
        let kernel = f32s(graph, &mixer.conv)?;

        // The decay of every recurrent head: the stored decay (negative) times
        // the softplus of the biased projection.
        let steps: Vec<f32> = alpha
            .iter()
            .zip(&decay)
            .zip(&bias)
            .map(|((&alpha, &decay), &bias)| softplus(alpha + bias) * decay)
            .collect();

        // The depthwise convolution along the sequence. The input of this
        // token follows the inputs the state holds, oldest first.
        convolve(&mut mixed, &kernel, d.conv as usize, conv);

        // The query and key of every key head, normalized to unit length.
        let mut query: Vec<f32> = mixed[..key].to_vec();
        let mut key_values: Vec<f32> = mixed[key..2 * key].to_vec();
        // The L2 norm is per key head: each `state`-long slice is normalized
        // on its own, as the reference's delta net does, never the whole
        // query projection at once.
        for head in query.chunks_exact_mut(state) {
            l2_normalize(head, d.eps);
        }
        for head in key_values.chunks_exact_mut(state) {
            l2_normalize(head, d.eps);
        }

        // The gated delta rule of every recurrent head, then the gated norm
        // of its output: the norm over one head, scaled by the norm weight
        // and multiplied by the SiLU of the head's gate.
        let mut out = vec![0.0; d.inner as usize];
        let mut gated = vec![0.0; d.inner as usize];
        for head in 0..rank {
            let key_head = (head % groups) * state;
            let values = &mut out[head * head_v..][..head_v];
            delta_step(
                &mut recurrent[head * state * state..][..state * state],
                &key_values[key_head..][..state],
                &mixed[2 * key + head * head_v..][..head_v],
                &query[key_head..][..state],
                values,
                steps[head],
                sigmoid(beta[head]),
            );
            let normed = graph.scale(&mixer.norm, &rms_norm(values, d.eps))?;
            let gate = &gate[head * head_v..][..head_v];
            for ((gated, normed), gate) in gated[head * head_v..][..head_v]
                .iter_mut()
                .zip(&normed)
                .zip(gate)
            {
                *gated = normed * silu(*gate);
            }
        }
        Ok(graph.project(&mixer.out, &gated)?)
    }

    /// Full attention over every token held, with the output projection.
    fn attention_block(
        &self,
        graph: &PreparedGraph<'_>,
        mixer: &Attention,
        keys: &mut Vec<f32>,
        values: &mut Vec<f32>,
        input: &[f32],
        position: usize,
    ) -> GraphResult<Vec<f32>> {
        let d = &self.dims;
        let head_dim = d.head_dim as usize;
        let heads = d.heads as usize;
        let kv_heads = d.kv_heads as usize;
        let kv_width = d.kv_width();
        let kq_scale = if d.scale != 0.0 {
            d.scale
        } else {
            1.0 / (head_dim as f32).sqrt()
        };
        // The query and the gate rows of one head follow each other; the key
        // and the value are projected on their own.
        let queries = graph.project(&mixer.query, input)?;
        let key = graph.project(&mixer.key, input)?;
        let value = graph.project(&mixer.value, input)?;

        // The key of this token, normalized and rotated, is kept with its
        // value.
        let held = keys.len() / kv_width;
        keys.resize((held + 1) * kv_width, 0.0);
        values.resize((held + 1) * kv_width, 0.0);
        for kv_head in 0..kv_heads {
            let at = kv_head * head_dim;
            let normed = graph.scale(&mixer.k_norm, &rms_norm(&key[at..at + head_dim], d.eps))?;
            let mut key: Vec<f32> = normed;
            rotate(&mut key, position, d.rope_dims as usize, d.freq_base);
            let slot = held * kv_width + kv_head * head_dim;
            keys[slot..slot + head_dim].copy_from_slice(&key);
        }
        values[held * kv_width..].copy_from_slice(&value[..kv_width]);

        // One query head at a time over every held token.
        let mut out = vec![0.0; heads * head_dim];
        for query_head in 0..heads {
            let at = query_head * 2 * head_dim;
            let normed =
                graph.scale(&mixer.q_norm, &rms_norm(&queries[at..at + head_dim], d.eps))?;
            let mut query: Vec<f32> = normed;
            rotate(&mut query, position, d.rope_dims as usize, d.freq_base);
            // The query heads are grouped: every `heads / kv_heads`
            // consecutive heads share one key and value head, as the
            // reference's grouped attention maps them, not round-robin.
            let kv_head = query_head / (heads / kv_heads);
            let scores: Vec<f32> = (0..=held)
                .map(|token| {
                    let slot = token * kv_width + kv_head * head_dim;
                    dot(&query, &keys[slot..slot + head_dim]) as f32 * kq_scale
                })
                .collect();
            let weights = softmax(&scores);
            let head_out = &mut out[query_head * head_dim..][..head_dim];
            for (token, &weight) in weights.iter().enumerate() {
                let slot = token * kv_width + kv_head * head_dim;
                for (o, &value) in head_out.iter_mut().zip(&values[slot..slot + head_dim]) {
                    *o += weight * value;
                }
            }
            // The gate of this head follows its query in the projection.
            let gate = &queries[at + head_dim..at + 2 * head_dim];
            for (o, &gate) in head_out.iter_mut().zip(gate) {
                *o *= sigmoid(gate);
            }
        }
        Ok(graph.project(&mixer.out, &out)?)
    }

    /// The feed-forward block: a gated SiLU product through the down matrix.
    fn feed_forward(
        &self,
        graph: &PreparedGraph<'_>,
        block: &Trunk,
        input: &[f32],
    ) -> GraphResult<Vec<f32>> {
        let gate = graph.project(&block.ffn_gate, input)?;
        let up = graph.project(&block.ffn_up, input)?;
        let gated: Vec<f32> = gate
            .iter()
            .zip(&up)
            .map(|(gate, up)| silu(*gate) * up)
            .collect();
        Ok(graph.project(&block.ffn_down, &gated)?)
    }
}

/// Declare the plan that runs this family on the artifact `view` describes:
/// the CPU backend, the three operators its tensors match, and the state
/// terms the family states for it. The read-ahead term and the safety margin
/// are the caller's to state: `Term::Unknown` when the contract gives no
/// figure, never an implicit zero. The graph has no sliding window, no engram
/// tables and, in this partition, no next-token head state; those three terms
/// are declared as zero.
///
/// This reads the metadata and the tensor directory of the view. It reads no
/// tensor byte.
pub fn plan(
    view: &ArtifactView,
    spec: ModelSpec,
    primary: impl Into<String>,
    kv_tokens: u64,
    read_ahead: Term,
    safety: Term,
) -> std::result::Result<GraphPlan, FamilyError> {
    let dims = Dims::read(view)?;
    let kinds = block_kinds(view, dims.blocks)?;
    let delta_blocks = kinds
        .iter()
        .filter(|kind| **kind == BlockKind::Delta)
        .count();
    let attention_blocks = kinds
        .iter()
        .filter(|kind| **kind == BlockKind::Attention)
        .count();
    let needs = state_terms(&dims, delta_blocks, attention_blocks);
    let widest = [
        dims.hidden,
        dims.inner,
        dims.n_ff,
        dims.heads * dims.head_dim,
    ]
    .into_iter()
    .max()
    .unwrap_or(0);
    let float = std::mem::size_of::<f32>() as u64;
    let state = StatePlan::declared(
        kv_tokens,
        needs.kv_bytes_per_token,
        needs.recurrent_bytes,
        widest * float,
        read_ahead,
        2 * dims.vocab * float,
    )
    .with_model_terms(Term::known(0), Term::known(0), Term::known(0), safety);
    Ok(GraphPlan {
        spec,
        primary: primary.into(),
        backend: BackendKind::Cpu,
        operators: vec![Q6K_Q8K, DENSE_F32, DENSE_F32_VECTOR],
        state,
        family: FamilyId::Qwen35,
    })
}

/// The request state terms of one model of this family.
fn state_terms(dims: &Dims, delta_blocks: usize, attention_blocks: usize) -> FamilyTerms {
    let float = std::mem::size_of::<f32>() as u64;
    let per_delta_block =
        (dims.inner * dims.state) as usize + dims.conv_channels() * (dims.conv as usize - 1);
    FamilyTerms {
        kv_bytes_per_token: (attention_blocks * 2 * dims.kv_width()) as u64 * float,
        recurrent_bytes: (delta_blocks * per_delta_block) as u64 * float,
        sliding_window_bytes: 0,
        engram_bytes: 0,
        nextn_bytes: 0,
    }
}

/// The embedding row of one token, decoded from its Q6_K blocks.
fn embedding_row(
    graph: &PreparedGraph<'_>,
    hidden: usize,
    token: Token,
    out: &mut [f32],
) -> GraphResult<()> {
    let Some(tensor) = graph.tensor(EMBEDDING) else {
        return Err(GraphError::Plan(format!("graph has no tensor {EMBEDDING}")));
    };
    let [_, rows] = tensor.shape() else {
        return Err(GraphError::Plan(format!(
            "tensor {EMBEDDING} is not a matrix"
        )));
    };
    if token as u64 >= *rows {
        return Err(GraphError::Session(format!(
            "token {token} has no row in the embedding of {rows} rows"
        )));
    }
    let bytes = tensor.bytes();
    let row_blocks = hidden / QK;
    let (blocks, _) = out.as_chunks_mut::<QK>();
    for (block, values) in blocks.iter_mut().enumerate() {
        let at = (token as usize * row_blocks + block) * Q6K_BLOCK_BYTES;
        let stored = bytes.get(at..at + Q6K_BLOCK_BYTES).ok_or_else(|| {
            GraphError::Backend(format!(
                "tensor {}: stored bytes end before row {token}",
                tensor.name()
            ))
        })?;
        q6k_block_values(stored, values);
    }
    Ok(())
}

/// The 256 values of one Q6_K block: a six-bit level, the scale of its group
/// of sixteen and the scale of the block.
fn q6k_block_values(block: &[u8], out: &mut [f32]) {
    let scale = f16_to_f32(u16::from_le_bytes([block[208], block[209]]));
    let mut levels = [0_u8; QK];
    for half in 0..2 {
        let ql = half * 64;
        let qh = 128 + half * 32;
        let y = half * 128;
        for l in 0..32 {
            let low = block[ql + l];
            let high = block[ql + l + 32];
            let high_bits = block[qh + l];
            levels[y + l] = (low & 0x0f) | ((high_bits & 3) << 4);
            levels[y + l + 32] = (high & 0x0f) | (((high_bits >> 2) & 3) << 4);
            levels[y + l + 64] = (low >> 4) | (((high_bits >> 4) & 3) << 4);
            levels[y + l + 96] = (high >> 4) | (((high_bits >> 6) & 3) << 4);
        }
    }
    // The sixteen group scales are signed: byte 190 as an `i8` is -66, not
    // +190. The group of value `index` is `index / 16`; for an index in a half
    // that is `2 * which + l / 16`, the same as the layout definition's
    // `pair + 2 * which`.
    for (index, (value, level)) in out.iter_mut().zip(levels).enumerate() {
        let group = f32::from(block[192 + index / 16] as i8);
        *value = (f32::from(level) - 32.0) * group * scale;
    }
}

/// The `f32` values of one stored F32 tensor.
fn f32s(graph: &PreparedGraph<'_>, name: &str) -> GraphResult<Vec<f32>> {
    let tensor = graph
        .tensor(name)
        .ok_or_else(|| GraphError::Plan(format!("graph has no tensor {name}")))?;
    let bytes = tensor.bytes();
    if bytes.len() % 4 != 0 {
        return Err(GraphError::Backend(format!(
            "tensor {}: stored F32 bytes are not whole elements",
            tensor.name()
        )));
    }
    Ok(bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|chunk| f32::from_le_bytes(*chunk))
        .collect())
}

/// The RMS norm of `input`: each value over the root of the mean of its
/// squares plus `eps`. The squares are summed in `f64`, as the reference does.
fn rms_norm(input: &[f32], eps: f32) -> Vec<f32> {
    let squares: f64 = input
        .iter()
        .map(|value| f64::from(*value) * f64::from(*value))
        .sum();
    let mean = squares / input.len() as f64;
    let scale = 1.0 / f32::sqrt(mean as f32 + eps);
    input.iter().map(|value| value * scale).collect()
}

/// Add `values` to `state`, value by value.
fn add(state: &mut [f32], values: &[f32]) {
    for (state, &value) in state.iter_mut().zip(values) {
        *state += value;
    }
}

/// `x / (1 + e^-x)`.
fn silu(x: f32) -> f32 {
    x / (1.0 + f32::exp(-x))
}

/// `1 / (1 + e^-x)`.
fn sigmoid(x: f32) -> f32 {
    1.0 / (1.0 + f32::exp(-x))
}

/// `log(1 + e^x)`.
fn softplus(x: f32) -> f32 {
    f32::ln(1.0 + f32::exp(x))
}

/// Scale `values` to unit length: by the root of the sum of squares plus
/// `eps / n`, and by the root of `n`, as the reference's delta net does.
fn l2_normalize(values: &mut [f32], eps: f32) {
    let squares: f64 = values
        .iter()
        .map(|value| f64::from(*value) * f64::from(*value))
        .sum();
    let norm = ((squares / values.len() as f64) as f32 + eps / values.len() as f32).sqrt()
        * (values.len() as f32).sqrt();
    for value in values.iter_mut() {
        *value /= norm;
    }
}

/// One step of the gated delta rule over one head's state.
///
/// `state` holds the matrix transposed, `state[j][i] = S[i][j]`, so a row of
/// the storage is a column of the state, as the reference stores it. The
/// state decays by `e^decay`, each column takes `beta` of the difference
/// between its value and what the key reads from it, the key writes that
/// difference back, and the query reads the updated state. The decay
/// applies to the whole matrix, so one decay per head.
fn delta_step(
    state: &mut [f32],
    key: &[f32],
    value: &[f32],
    query: &[f32],
    out: &mut [f32],
    decay: f32,
    beta: f32,
) {
    let n = value.len();
    let decay = f32::exp(decay);
    for entry in state.iter_mut() {
        *entry *= decay;
    }
    let mut delta = vec![0.0; n];
    for ((column, &value), delta) in state.chunks_exact(n).zip(value).zip(&mut delta) {
        *delta = (value - dot(column, key) as f32) * beta;
    }
    for (column, &delta) in state.chunks_exact_mut(n).zip(&delta) {
        for (entry, &key) in column.iter_mut().zip(key) {
            *entry += key * delta;
        }
    }
    let scale = 1.0 / (n as f32).sqrt();
    for (column, out) in state.chunks_exact(n).zip(out) {
        *out = dot(column, query) as f32 * scale;
    }
}

/// The rotation of one position over the first `dims` values: the pairs
/// (`i`, `i + dims / 2`) turn by the angle of their frequency at `position`.
fn rotate(values: &mut [f32], position: usize, dims: usize, freq_base: f32) {
    let theta_scale = freq_base.powf(-2.0 / dims as f32);
    let mut theta = position as f32;
    for pair in 0..dims / 2 {
        let (cos, sin) = (f32::cos(theta), f32::sin(theta));
        let (x0, x1) = (values[pair], values[pair + dims / 2]);
        values[pair] = x0 * cos - x1 * sin;
        values[pair + dims / 2] = x0 * sin + x1 * cos;
        theta *= theta_scale;
    }
}

/// The product of two vectors, summed in `f64`.
fn dot(left: &[f32], right: &[f32]) -> f64 {
    left.iter()
        .zip(right)
        .map(|(left, right)| f64::from(*left) * f64::from(*right))
        .sum()
}

/// The softmax of the scores of one query over the held tokens, summed in
/// `f64`.
fn softmax(scores: &[f32]) -> Vec<f32> {
    let largest = scores.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let weights: Vec<f64> = scores
        .iter()
        .map(|score| f64::from((*score - largest).exp()))
        .collect();
    let total: f64 = weights.iter().sum();
    weights
        .iter()
        .map(|weight| (weight / total) as f32)
        .collect()
}

/// The depthwise convolution of one token's input. `state` holds, for each
/// channel, the inputs before this one, oldest first; it keeps the last
/// `kernel_len - 1` of them once the token is through. The result is the SiLU
/// of the convolution, value by value.
fn convolve(values: &mut [f32], kernel: &[f32], kernel_len: usize, state: &mut [f32]) {
    let taps = kernel_len - 1;
    for (channel, (value, window)) in values
        .iter_mut()
        .zip(state.chunks_exact_mut(taps))
        .enumerate()
    {
        let weights = &kernel[channel * kernel_len..][..kernel_len];
        let mut sum = 0.0_f32;
        for (tap, &weight) in weights.iter().enumerate() {
            let input = if tap < taps { window[tap] } else { *value };
            sum += input * weight;
        }
        window.copy_within(1.., 0);
        if let Some(last) = window.last_mut() {
            *last = *value;
        }
        *value = silu(sum);
    }
}

#[cfg(test)]
mod tests {
    use super::{
        convolve, delta_step, dot, l2_normalize, q6k_block_values, rms_norm, rotate, sigmoid, silu,
        softmax, softplus,
    };

    fn close(actual: f32, expected: f64) -> bool {
        (f64::from(actual) - expected).abs() <= 1e-5 * expected.abs().max(1.0)
    }

    #[test]
    fn a_q6_k_block_decodes_to_its_levels_scales_and_block_scale() {
        // Levels 0, 32 and 63; group scales 1 and 2; block scale 1/16.
        let mut block = [0_u8; 210];
        let levels = [0_u8, 32, 63];
        let mut packed = [0_u8; 256];
        for (index, &level) in levels.iter().enumerate() {
            packed[index * 32] = level;
        }
        for l in 0..32 {
            for (half, offset) in [(0_usize, 0), (1, 64)] {
                let a = packed[offset + l];
                let b = packed[offset + l + 32];
                let c = packed[offset + l + 64];
                let d = packed[offset + l + 96];
                block[offset + l] = (a & 0x0f) | ((c & 0x0f) << 4);
                block[offset + l + 32] = (b & 0x0f) | ((d & 0x0f) << 4);
                block[128 + half * 32 + l] = ((a >> 4) & 3)
                    | (((b >> 4) & 3) << 2)
                    | (((c >> 4) & 3) << 4)
                    | (((d >> 4) & 3) << 6);
            }
        }
        block[192..208].fill(1);
        block[192] = 2;
        // f16(1/16) is 0x2c00.
        block[208..210].copy_from_slice(&0x2c00_u16.to_le_bytes());
        let mut values = [0.0_f32; 256];
        q6k_block_values(&block, &mut values);
        assert_eq!(values[0], (0.0 - 32.0) * 2.0 * 0.0625);
        assert_eq!(values[16], (0.0 - 32.0) * 1.0 * 0.0625);
        assert_eq!(values[32], (32.0 - 32.0) * 0.0625);
        assert_eq!(values[64], (63.0 - 32.0) * 0.0625);
        // Every other level is zero: the lowest value of the first group.
        assert_eq!(values[1], -4.0);
        assert_eq!(values[255], -2.0);
    }

    #[test]
    fn a_q6_k_block_reads_its_group_scales_as_signed() {
        // A block whose block scale is 1 (f16 0x3c00), all group scales are 1
        // except group 2, which is -1 (byte 0xff). Value 32 sits in group 2 and
        // is the only nonzero level: 0x0c in the low nibble with 3 in the high
        // bits, a six-bit code of 60, so a value of (60 - 32).
        let mut block = [0_u8; 210];
        block[32] = 0x0c;
        block[128] = 0x0c;
        block[192..208].fill(1);
        block[194] = 0xff;
        block[208..210].copy_from_slice(&0x3c00_u16.to_le_bytes());
        let mut values = [0.0_f32; 256];
        q6k_block_values(&block, &mut values);
        // Group 2's scale is negative, so its values flip sign against a zero
        // level's (0 - 32) and against the first group's positive scale.
        assert_eq!(values[32], -28.0);
        assert_eq!(values[33], 32.0);
        assert_eq!(values[0], -32.0);
        // Every value in group 2 takes the negative scale; all others the
        // positive one. A value read as unsigned would keep group 2 positive.
        for (index, value) in values.iter().enumerate() {
            let expected = match index {
                32 => -28.0,
                33..=47 => 32.0,
                _ => -32.0,
            };
            assert_eq!(*value, expected, "value {index}");
        }
    }

    #[test]
    fn the_rms_norm_divides_by_the_root_of_the_mean_square() {
        let normed = rms_norm(&[3.0, 4.0], 0.0);
        assert!(close(normed[0], 3.0 / 12.5_f64.sqrt()));
        assert!(close(normed[1], 4.0 / 12.5_f64.sqrt()));
        let normed = rms_norm(&[3.0, 4.0], 1.5);
        assert!(close(normed[0], 3.0 / 14.0_f64.sqrt()));
        assert!(close(normed[1], 4.0 / 14.0_f64.sqrt()));
    }

    #[test]
    fn the_element_wise_functions_match_the_hand_values() {
        assert_eq!(silu(0.0), 0.0);
        assert!(close(silu(1.0), 1.0 / (1.0 + std::f64::consts::E.recip())));
        assert_eq!(sigmoid(0.0), 0.5);
        assert!(close(sigmoid(2.0), 0.8807970779778823));
        assert!(close(softplus(0.0), std::f64::consts::LN_2));
        assert!(close(softplus(1.0), 1.3132616875182228));
    }

    #[test]
    fn the_l2_normalization_scales_a_vector_to_unit_length() {
        // The RMS norm of (3, 4) is (3, 4) over the root of 12.5; the root
        // of the count divides that once more, which leaves the length 5.
        let mut values = [3.0_f32, 4.0];
        l2_normalize(&mut values, 0.0);
        assert!(close(values[0], 3.0 / 5.0));
        assert!(close(values[1], 4.0 / 5.0));
        // With a nonzero epsilon the epsilon enters the mean per value: the
        // mean square of (3, 0) is 4.5 and the norm adds 0.25 over 2.
        let mut values = [3.0_f32, 0.0];
        l2_normalize(&mut values, 0.25);
        assert!(close(
            values[0],
            3.0 / ((4.5_f64 + 0.125).sqrt() * 2.0_f64.sqrt())
        ));
        assert_eq!(values[1], 0.0);
    }

    #[test]
    fn the_delta_rule_decays_writes_the_difference_and_reads_the_state() {
        // S = identity, k = (0.5, 0), v = (1, 2), q = (1, 0), e^decay = 1/2,
        // beta = 1/2.
        let mut state = vec![1.0, 0.0, 0.0, 1.0];
        let mut out = vec![0.0; 2];
        delta_step(
            &mut state,
            &[0.5, 0.0],
            &[1.0, 2.0],
            &[1.0, 0.0],
            &mut out,
            -std::f32::consts::LN_2,
            0.5,
        );
        assert!(close(state[0], 0.6875));
        assert!(close(state[1], 0.0));
        assert!(close(state[2], 0.5));
        assert!(close(state[3], 0.5));
        assert!(close(out[0], 0.6875 / 2.0_f64.sqrt()));
        assert!(close(out[1], 0.5 / 2.0_f64.sqrt()));
    }

    #[test]
    fn a_unit_key_writes_half_of_each_value_and_a_zero_key_writes_nothing() {
        // k = (1, 0), an empty state and no decay: every column takes beta
        // times its value at the key's entry, and q reads column 0.
        let mut state = vec![0.0; 4];
        let mut out = vec![0.0; 2];
        delta_step(
            &mut state,
            &[1.0, 0.0],
            &[3.0, 5.0],
            &[1.0, 0.0],
            &mut out,
            0.0,
            0.5,
        );
        assert_eq!(state, vec![1.5, 0.0, 2.5, 0.0]);
        assert!(close(out[0], 1.5 / 2.0_f64.sqrt()));
        assert!(close(out[1], 2.5 / 2.0_f64.sqrt()));

        // k = 0: the rule writes through the key, so nothing is written and
        // the query reads an empty state.
        let mut state = vec![0.0; 4];
        let mut out = vec![0.0; 2];
        delta_step(
            &mut state,
            &[0.0, 0.0],
            &[3.0, 5.0],
            &[1.0, 0.0],
            &mut out,
            0.0,
            0.5,
        );
        assert_eq!(state, vec![0.0; 4]);
        assert_eq!(out, vec![0.0; 2]);
    }

    #[test]
    fn the_rotation_turns_each_pair_by_its_frequency() {
        let mut values = [1.0_f32, 0.0, 0.0, 0.0];
        rotate(&mut values, 0, 4, 16.0);
        assert_eq!(values, [1.0, 0.0, 0.0, 0.0]);
        // The pairs are (0, 2) and (1, 3); the frequencies are the base to
        // the power of -2 * pair / 4 over the base: 1 and 1/4 for 16.
        rotate(&mut values, 1, 4, 16.0);
        assert!(close(values[0], 1.0_f64.cos()));
        assert!(close(values[2], 1.0_f64.sin()));
        assert!(close(values[1], 0.0));
        assert!(close(values[3], 0.0));
        let mut values = [0.0_f32, 1.0, 0.0, 0.0];
        rotate(&mut values, 1, 4, 16.0);
        assert!(close(values[1], (1.0_f64 / 4.0).cos()));
        assert!(close(values[3], (1.0_f64 / 4.0).sin()));
    }

    #[test]
    fn the_softmax_is_over_the_shifted_exponentials() {
        let weights = softmax(&[0.0, 2.0 * std::f32::consts::LN_2]);
        assert!(close(weights[0], 0.2));
        assert!(close(weights[1], 0.8));
        assert_eq!(dot(&[0.5, 0.5], &[4.0, 6.0]), 5.0);
    }

    #[test]
    fn the_convolution_reads_the_state_before_the_token_and_keeps_the_last_inputs() {
        let mut values = [3.0_f32, 0.0];
        let mut state = [1.0_f32, 2.0, 5.0, 6.0];
        let kernel = [0.5_f32, 1.0, 2.0, 1.0, 1.0, 1.0];
        convolve(&mut values, &kernel, 3, &mut state);
        // 1 * 0.5 + 2 * 1 + 3 * 2 = 8.5 and 5 + 6 + 0 = 11.
        assert!(close(values[0], 8.5 * sigmoid(8.5) as f64));
        assert!(close(values[1], 11.0 * sigmoid(11.0) as f64));
        assert_eq!(state, [2.0, 3.0, 6.0, 0.0]);
    }
}
