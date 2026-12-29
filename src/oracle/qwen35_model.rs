//! The weights of the trunk, read from the held artifact tensor by tensor.
//!
//! Every tensor is looked up by name and its shape is checked against the
//! numbers of the configuration before a byte of it is read. A tensor of a
//! type the oracle does not decode is refused by name. The prediction layer
//! that follows the trunk in the file is not read.

use std::collections::BTreeMap;

use crate::artifact::{DType, HeldArtifact, TensorView};
use crate::quant_codecs::f16_to_f32;

use super::config::Config;
use super::q6k::Matrix;

/// The weights of the model.
pub struct Model {
    pub config: Config,
    pub vocab: usize,
    /// `token_embd.weight`: one row per token.
    pub embedding: Matrix,
    /// `output.weight`, or `None` when the head is the embedding.
    pub output: Option<Matrix>,
    pub output_norm: Vec<f32>,
    pub layers: Vec<Layer>,
}

pub enum Layer {
    Attention(Attention),
    Recurrent(Recurrent),
}

/// A full-attention layer.
pub struct Attention {
    pub norm: Vec<f32>,
    pub post_norm: Vec<f32>,
    /// The fused projection, or the query, key and value projections.
    pub qkv: Option<Matrix>,
    pub q: Option<Matrix>,
    pub k: Option<Matrix>,
    pub v: Option<Matrix>,
    /// The bias of the projections, query, key and value in a row.
    pub bias: Option<Vec<f32>>,
    pub q_norm: Vec<f32>,
    pub k_norm: Vec<f32>,
    pub output: Matrix,
    pub gate: Matrix,
    pub up: Matrix,
    pub down: Matrix,
}

/// A linear-attention layer.
pub struct Recurrent {
    pub norm: Vec<f32>,
    pub post_norm: Vec<f32>,
    /// The mixed projection: the convolution input, then `z` when fused.
    pub mixed: Matrix,
    /// Whether `mixed` ends with the gate values.
    pub fused_z: bool,
    /// `attn_gate.weight`, the gate projection when it is not fused.
    pub gate_z: Option<Matrix>,
    /// One row per value head.
    pub beta: Matrix,
    pub alpha: Matrix,
    pub dt_bias: Vec<f32>,
    pub a: Vec<f32>,
    /// The convolution, one row of `conv_kernel` values per channel.
    pub conv: Vec<f32>,
    pub state_norm: Vec<f32>,
    pub output: Matrix,
    pub gate: Matrix,
    pub up: Matrix,
    pub down: Matrix,
}

impl Model {
    /// Read every tensor of the trunk.
    pub fn load(
        held: &HeldArtifact,
        config: Config,
        tensors: &[TensorView],
    ) -> Result<Self, String> {
        let tensors: BTreeMap<&str, &TensorView> = tensors
            .iter()
            .map(|tensor| (tensor.name.as_str(), tensor))
            .collect();
        let reader = Reader { held, tensors };
        let embd = config.embedding_length;
        let embedding = reader.matrix("token_embd.weight", None, Some(embd))?;
        let vocab = embedding.rows();
        let output = reader.optional_matrix("output.weight", Some(vocab), Some(embd))?;
        let trunk = config.trunk_layers();
        let mut layers = Vec::with_capacity(trunk);
        for layer in 0..trunk {
            layers.push(if config.recurrent[layer] {
                Layer::Recurrent(Recurrent::load(&reader, &config, layer)?)
            } else {
                Layer::Attention(Attention::load(&reader, &config, layer)?)
            });
        }
        Ok(Self {
            config,
            vocab,
            embedding,
            output,
            output_norm: reader.vector("output_norm.weight", embd)?,
            layers,
        })
    }

    /// The embedding row of `token`.
    pub fn embed(&self, token: u32) -> Result<Vec<f32>, String> {
        if token as usize >= self.vocab {
            return Err(format!(
                "token {token} is outside the vocabulary of {}",
                self.vocab
            ));
        }
        Ok(self
            .embedding
            .row_values(token as usize)
            .expect("the token is inside the matrix"))
    }

    /// The logits of a final hidden state, one per token.
    pub fn logits(&self, hidden: &[f32], threads: usize) -> Result<Vec<f32>, String> {
        let matrix = self.output.as_ref().unwrap_or(&self.embedding);
        let mut logits = vec![0.0_f32; matrix.rows()];
        matrix.times(hidden, &mut logits, threads)?;
        Ok(logits)
    }
}

/// The name of a tensor of one layer.
fn name(layer: usize, tensor: &str) -> String {
    format!("blk.{layer}.{tensor}")
}

impl Attention {
    fn load(reader: &Reader<'_>, config: &Config, layer: usize) -> Result<Self, String> {
        let embd = config.embedding_length;
        let head = config.head_dim_k();
        let q_rows = head * config.head_count * 2;
        let kv_rows = head * config.head_count_kv;
        let rows = q_rows + 2 * kv_rows;
        let (qkv, q, k, v, bias) = match reader.optional_matrix(
            &name(layer, "attn_qkv.weight"),
            Some(rows),
            Some(embd),
        )? {
            Some(qkv) => {
                let bias = reader.optional_vector(&name(layer, "attn_qkv.bias"), rows)?;
                (Some(qkv), None, None, None, bias)
            }
            None => {
                let (q, k, v) = (
                    reader.matrix(&name(layer, "attn_q.weight"), Some(q_rows), Some(embd))?,
                    reader.matrix(&name(layer, "attn_k.weight"), Some(kv_rows), Some(embd))?,
                    reader.matrix(&name(layer, "attn_v.weight"), Some(kv_rows), Some(embd))?,
                );
                let bias = match (
                    reader.optional_vector(&name(layer, "attn_q.bias"), q_rows)?,
                    reader.optional_vector(&name(layer, "attn_k.bias"), kv_rows)?,
                    reader.optional_vector(&name(layer, "attn_v.bias"), kv_rows)?,
                ) {
                    (Some(q), Some(k), Some(v)) => Some([q, k, v].concat()),
                    _ => None,
                };
                (None, Some(q), Some(k), Some(v), bias)
            }
        };
        Ok(Self {
            norm: reader.vector(&name(layer, "attn_norm.weight"), embd)?,
            post_norm: reader.vector(&name(layer, "post_attention_norm.weight"), embd)?,
            qkv,
            q,
            k,
            v,
            bias,
            q_norm: reader.vector(&name(layer, "attn_q_norm.weight"), head)?,
            k_norm: reader.vector(&name(layer, "attn_k_norm.weight"), head)?,
            output: reader.matrix(
                &name(layer, "attn_output.weight"),
                Some(embd),
                Some(head * config.head_count),
            )?,
            gate: reader.matrix(
                &name(layer, "ffn_gate.weight"),
                Some(config.feed_forward_length),
                Some(embd),
            )?,
            up: reader.matrix(
                &name(layer, "ffn_up.weight"),
                Some(config.feed_forward_length),
                Some(embd),
            )?,
            down: reader.matrix(
                &name(layer, "ffn_down.weight"),
                Some(embd),
                Some(config.feed_forward_length),
            )?,
        })
    }
}

impl Recurrent {
    fn load(reader: &Reader<'_>, config: &Config, layer: usize) -> Result<Self, String> {
        let embd = config.embedding_length;
        let heads = config.time_step_rank;
        let value_dim = config.value_dim();
        let (mixed, fused_z, gate_z) = match reader.optional_matrix(
            &name(layer, "attn_qkv_gate.weight"),
            Some(config.conv_dim() + value_dim),
            Some(embd),
        )? {
            Some(mixed) => (mixed, true, None),
            None => (
                reader.matrix(
                    &name(layer, "attn_qkv.weight"),
                    Some(config.conv_dim()),
                    Some(embd),
                )?,
                false,
                reader.optional_matrix(
                    &name(layer, "attn_gate.weight"),
                    Some(value_dim),
                    Some(embd),
                )?,
            ),
        };
        let (beta, alpha) = match reader.optional_matrix(
            &name(layer, "ssm_beta_alpha.weight"),
            Some(heads * 2),
            Some(embd),
        )? {
            Some(joint) => (joint.part(0, heads)?, joint.part(heads, heads)?),
            None => (
                reader.matrix(&name(layer, "ssm_beta.weight"), Some(heads), Some(embd))?,
                reader.matrix(&name(layer, "ssm_alpha.weight"), Some(heads), Some(embd))?,
            ),
        };
        let state = config.state_size;
        Ok(Self {
            norm: reader.vector(&name(layer, "attn_norm.weight"), embd)?,
            post_norm: reader.vector(&name(layer, "post_attention_norm.weight"), embd)?,
            mixed,
            fused_z,
            gate_z,
            beta,
            alpha,
            dt_bias: reader.vector(&name(layer, "ssm_dt.bias"), heads)?,
            a: reader.vector(&name(layer, "ssm_a"), heads)?,
            conv: conv_of(reader, config, layer)?,
            state_norm: reader.vector(&name(layer, "ssm_norm.weight"), state)?,
            output: reader.matrix(&name(layer, "ssm_out.weight"), Some(embd), Some(value_dim))?,
            gate: reader.matrix(
                &name(layer, "ffn_gate.weight"),
                Some(config.feed_forward_length),
                Some(embd),
            )?,
            up: reader.matrix(
                &name(layer, "ffn_up.weight"),
                Some(config.feed_forward_length),
                Some(embd),
            )?,
            down: reader.matrix(
                &name(layer, "ffn_down.weight"),
                Some(embd),
                Some(config.feed_forward_length),
            )?,
        })
    }
}

/// Reads tensors of the held artifact after checking their shape.
struct Reader<'a> {
    held: &'a HeldArtifact,
    tensors: BTreeMap<&'a str, &'a TensorView>,
}

impl Reader<'_> {
    fn optional_matrix(
        &self,
        name: &str,
        rows: Option<usize>,
        cols: Option<usize>,
    ) -> Result<Option<Matrix>, String> {
        self.tensors
            .get(name)
            .map(|view| self.matrix_of(name, view, rows, cols))
            .transpose()
    }

    fn matrix(
        &self,
        name: &str,
        rows: Option<usize>,
        cols: Option<usize>,
    ) -> Result<Matrix, String> {
        let view = self
            .tensors
            .get(name)
            .ok_or_else(|| format!("tensor {name} is absent"))?;
        self.matrix_of(name, view, rows, cols)
    }

    /// A two-dimensional tensor whose fastest dimension is its columns.
    fn matrix_of(
        &self,
        name: &str,
        view: &TensorView,
        rows: Option<usize>,
        cols: Option<usize>,
    ) -> Result<Matrix, String> {
        let shape = &view.shape;
        if shape.len() != 2 || cols.is_some_and(|cols| cols != shape[0] as usize) {
            return Err(shape_error(
                name,
                view,
                "two dimensions and the expected width",
            ));
        }
        let found = shape[1] as usize;
        if rows.is_some_and(|rows| rows != found) {
            return Err(shape_error(name, view, "the expected row count"));
        }
        self.decode(name, view, found, shape[0] as usize)
    }

    fn optional_vector(&self, name: &str, len: usize) -> Result<Option<Vec<f32>>, String> {
        self.tensors
            .get(name)
            .map(|view| self.vector_of(name, view, len))
            .transpose()
    }

    fn vector(&self, name: &str, len: usize) -> Result<Vec<f32>, String> {
        let view = self
            .tensors
            .get(name)
            .ok_or_else(|| format!("tensor {name} is absent"))?;
        self.vector_of(name, view, len)
    }

    /// A one-dimensional tensor, or a two-dimensional one with a single row.
    fn vector_of(&self, name: &str, view: &TensorView, len: usize) -> Result<Vec<f32>, String> {
        let shape = &view.shape;
        let (rows, cols) = match shape.as_slice() {
            [cols] => (1, *cols as usize),
            [cols, rows] if *rows == 1 => (1, *cols as usize),
            _ => (0, 0),
        };
        if cols != len || rows != 1 {
            return Err(shape_error(name, view, &format!("{len} values")));
        }
        let matrix = self.decode(name, view, rows, cols)?;
        matrix
            .row_values(0)
            .map_err(|failure| format!("tensor {name}: {failure}"))
    }

    /// Read the bytes of a tensor and decode them to a matrix.
    fn decode(
        &self,
        name: &str,
        view: &TensorView,
        rows: usize,
        cols: usize,
    ) -> Result<Matrix, String> {
        let span = usize::try_from(view.span).map_err(|_| format!("tensor {name} is too large"))?;
        let mut bytes = vec![0_u8; span];
        self.held
            .read_at(view.offset, &mut bytes)
            .map_err(|failure| format!("tensor {name}: {failure}"))?;
        match view.dtype {
            DType::Q6K => Matrix::q6k(rows, cols, bytes),
            DType::F32 => {
                let values = bytes
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|four| f32::from_le_bytes(*four))
                    .collect();
                Matrix::f32(rows, cols, values)
            }
            DType::F16 => {
                let values = bytes
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|two| f16_to_f32(u16::from_le_bytes(*two)))
                    .collect();
                Matrix::f32(rows, cols, values)
            }
            dtype => Err(format!(
                "tensor {name}: the type {} is not decoded by the oracle",
                dtype.label()
            )),
        }
    }
}

/// The convolution weights as plain values: the step reads them by channel.
fn conv_of(reader: &Reader<'_>, config: &Config, layer: usize) -> Result<Vec<f32>, String> {
    let matrix = reader.matrix(
        &name(layer, "ssm_conv1d.weight"),
        Some(config.conv_dim()),
        Some(config.conv_kernel),
    )?;
    matrix.values().map(<[f32]>::to_vec).ok_or_else(|| {
        format!(
            "tensor {}: the oracle reads F32 or F16",
            name(layer, "ssm_conv1d.weight")
        )
    })
}

fn shape_error(name: &str, view: &TensorView, expected: &str) -> String {
    format!(
        "tensor {name}: the shape {:?} is not {expected}",
        view.shape
    )
}
