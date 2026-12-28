//! One token through the trunk, in scalar F32.
//!
//! The state that carries from one token to the next is kept here: for a
//! full-attention layer the key and the value of every position seen, for a
//! linear-attention layer the convolution input and the delta state.

use super::config::Config;
use super::ops::{delta_step, l2_norm, rms_norm, rope_cache, rotate, sigmoid, silu, softplus};
use super::q6k::Matrix;
use super::qwen35_model::{Attention, Layer, Model, Recurrent};

/// The state of one sequence.
#[derive(Clone, Debug, PartialEq)]
pub struct State {
    /// The number of tokens evaluated so far. The next token's position.
    pub position: u32,
    pub layers: Vec<LayerState>,
}

/// The state of one layer.
#[derive(Clone, Debug, PartialEq)]
pub enum LayerState {
    /// The key and the value of every position, each `[kv head][head dim]`.
    Attention { keys: Vec<f32>, values: Vec<f32> },
    /// The last `conv_kernel - 1` convolution inputs of every channel, and
    /// the delta state of every value head: one `state_size` by
    /// `state_size` matrix per head.
    Recurrent { conv: Vec<f32>, delta: Vec<f32> },
}

impl State {
    /// The state before the first token: empty caches and zero states.
    pub fn new(model: &Model) -> Self {
        let config = &model.config;
        let state = config.state_size;
        Self {
            position: 0,
            layers: model
                .layers
                .iter()
                .map(|layer| match layer {
                    Layer::Attention(_) => LayerState::Attention {
                        keys: Vec::new(),
                        values: Vec::new(),
                    },
                    Layer::Recurrent(_) => LayerState::Recurrent {
                        conv: vec![0.0; config.conv_dim() * (config.conv_kernel - 1)],
                        delta: vec![0.0; config.time_step_rank * state * state],
                    },
                })
                .collect(),
        }
    }
}

/// The sizes in one layer after a token was evaluated: the root mean square
/// of the residual stream before the layer, of the layer's own branch and of
/// its feed-forward block. A diagnostic of the oracle's own state; it changes
/// no arithmetic.
#[derive(Clone, Debug, PartialEq)]
pub struct LayerTrace {
    pub layer: usize,
    pub hidden: f32,
    pub branch: f32,
    pub feed_forward: f32,
}

/// The trace of one evaluated token: its embedding, the layers in order, and
/// the normed hidden state the head reads.
#[derive(Clone, Debug, PartialEq)]
pub struct Trace {
    pub token: u32,
    pub position: u32,
    pub embedding: f32,
    pub layers: Vec<LayerTrace>,
    pub normed: f32,
}

/// Evaluate `token` at the next position and return the logits that follow it.
pub fn step(
    model: &Model,
    state: &mut State,
    token: u32,
    threads: usize,
) -> Result<Vec<f32>, String> {
    step_traced(model, state, token, threads, None)
}

/// The same step, with the sizes of the state written to `trace` when asked.
pub fn step_traced(
    model: &Model,
    state: &mut State,
    token: u32,
    threads: usize,
    mut trace: Option<&mut Vec<Trace>>,
) -> Result<Vec<f32>, String> {
    let config = &model.config;
    if state.position as usize >= config.context_length {
        return Err(format!(
            "position {} is at the context length {}",
            state.position, config.context_length
        ));
    }
    if state.layers.len() != model.layers.len() {
        return Err("the state does not match the model".to_string());
    }
    let eps = config.rms_epsilon;
    let position = state.position;
    let mut hidden = model.embed(token)?;
    let mut layers = Vec::with_capacity(model.layers.len());
    let mut traced = Trace {
        token,
        position,
        embedding: root_mean_square(&hidden),
        layers: Vec::new(),
        normed: 0.0,
    };
    for (layer, layer_state) in model.layers.iter().zip(&mut state.layers) {
        let before = root_mean_square(&hidden);
        let attention = match (layer, &mut *layer_state) {
            (Layer::Attention(weights), LayerState::Attention { keys, values }) => {
                attention(weights, keys, values, &hidden, position, config, threads)?
            }
            (Layer::Recurrent(weights), LayerState::Recurrent { conv, delta }) => {
                recurrent(weights, conv, delta, &hidden, config, threads)?
            }
            _ => return Err("the state does not match the model".to_string()),
        };
        add(&mut hidden, &attention);
        let (norm, gate, up, down) = match layer {
            Layer::Attention(weights) => (
                &weights.post_norm,
                &weights.gate,
                &weights.up,
                &weights.down,
            ),
            Layer::Recurrent(weights) => (
                &weights.post_norm,
                &weights.gate,
                &weights.up,
                &weights.down,
            ),
        };
        let wide = feed_forward(norm, gate, up, down, &hidden, eps, threads)?;
        layers.push(LayerTrace {
            layer: layers.len(),
            hidden: before,
            branch: root_mean_square(&attention),
            feed_forward: root_mean_square(&wide),
        });
        add(&mut hidden, &wide);
    }
    state.position = position + 1;
    let normed = rms_norm(&hidden, &model.output_norm, eps);
    traced.normed = root_mean_square(&normed);
    traced.layers = layers;
    if let Some(trace) = trace.as_deref_mut() {
        trace.push(traced);
    }
    model.logits(&normed, threads)
}

/// The root mean square of the values.
fn root_mean_square(x: &[f32]) -> f32 {
    let mut sum = 0.0_f64;
    for &value in x {
        sum += f64::from(value) * f64::from(value);
    }
    (sum / x.len().max(1) as f64).sqrt() as f32
}

/// `x += y`.
fn add(x: &mut [f32], y: &[f32]) {
    for (value, &other) in x.iter_mut().zip(y) {
        *value += other;
    }
}

/// A sequential dot product in index order.
fn dot(a: &[f32], b: &[f32]) -> f32 {
    let mut sum = 0.0_f32;
    for (index, &value) in a.iter().enumerate() {
        sum += value * b[index];
    }
    sum
}

/// The feed-forward block of one layer: `down(silu(gate(n)) * up(n))`.
fn feed_forward(
    norm: &[f32],
    gate: &Matrix,
    up: &Matrix,
    down: &Matrix,
    x: &[f32],
    eps: f32,
    threads: usize,
) -> Result<Vec<f32>, String> {
    let normed = rms_norm(x, norm, eps);
    let wide = gate.rows();
    let mut gated = vec![0.0_f32; wide];
    let mut raised = vec![0.0_f32; wide];
    gate.times(&normed, &mut gated, threads)?;
    up.times(&normed, &mut raised, threads)?;
    for (value, &other) in gated.iter_mut().zip(&raised) {
        *value = silu(*value) * other;
    }
    let mut out = vec![0.0_f32; x.len()];
    down.times(&gated, &mut out, threads)?;
    Ok(out)
}

/// The attention block of one layer.
///
/// In order: the norm, the projections (and their bias), the key norm and the
/// rotary position, then for every query head the query norm and rotary
/// position, a softmax over every position seen so far, the sigmoid gate and
/// the output projection. The key and the value of this position are kept in
/// the cache.
///
/// The projection holds, per head, the query row and its gate row next to it;
/// the keys follow, then the values. A fused projection and separate ones
/// give the same rows.
fn attention(
    weights: &Attention,
    keys: &mut Vec<f32>,
    values: &mut Vec<f32>,
    x: &[f32],
    position: u32,
    config: &Config,
    threads: usize,
) -> Result<Vec<f32>, String> {
    let head = config.head_dim_k();
    let heads = config.head_count;
    let kv_heads = config.head_count_kv;
    let queries = 2 * head * heads;
    let kv_len = head * kv_heads;
    let rotary = config.rope_dimensions();
    let eps = config.rms_epsilon;
    let normed = rms_norm(x, &weights.norm, eps);
    let mut mixed = vec![0.0_f32; queries + 2 * kv_len];
    match (&weights.qkv, &weights.q, &weights.k, &weights.v) {
        (Some(qkv), _, _, _) => qkv.times(&normed, &mut mixed, threads)?,
        (None, Some(q), Some(k), Some(v)) => {
            q.times(&normed, &mut mixed[..queries], threads)?;
            k.times(&normed, &mut mixed[queries..queries + kv_len], threads)?;
            v.times(&normed, &mut mixed[queries + kv_len..], threads)?;
        }
        _ => return Err("an attention layer without its projections".to_string()),
    }
    if let Some(bias) = &weights.bias {
        add(&mut mixed, bias);
    }

    let cache = rope_cache(position, rotary, config.rope_freq_base);
    for kv in 0..kv_heads {
        let mut key = rms_norm(&mixed[queries + kv * head..][..head], &weights.k_norm, eps);
        rotate(&mut key, rotary, &cache);
        keys.extend(key);
    }
    values.extend_from_slice(&mixed[queries + kv_len..]);
    let mut out = vec![0.0_f32; head * heads];
    softmax_attention(weights, &mixed, keys, values, &cache, &mut out, config);
    let mut block = vec![0.0_f32; x.len()];
    weights.output.times(&out, &mut block, threads)?;
    Ok(block)
}

/// The query heads of one layer over every cached position: the gated
/// attention output per head, `heads * head` values.
fn softmax_attention(
    weights: &Attention,
    mixed: &[f32],
    keys: &[f32],
    values: &[f32],
    cache: &[(f32, f32)],
    out: &mut [f32],
    config: &Config,
) {
    let head = config.head_dim_k();
    let heads = config.head_count;
    let kv_heads = config.head_count_kv;
    let kv_len = head * kv_heads;
    let rotary = config.rope_dimensions();
    let eps = config.rms_epsilon;
    let positions = keys.len() / kv_len;
    let scale = config.attention_scale();
    for h in 0..heads {
        // The query row of the head, then its gate row.
        let own = &mixed[h * 2 * head..];
        let mut query = rms_norm(&own[..head], &weights.q_norm, eps);
        rotate(&mut query, rotary, cache);
        let kv = h / (heads / kv_heads);
        let mut scores = vec![0.0_f32; positions];
        for t in 0..positions {
            let key = &keys[(t * kv_heads + kv) * head..][..head];
            scores[t] = scale * dot(&query, key);
        }
        let top = scores.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let mut total = 0.0_f32;
        for score in scores.iter_mut() {
            *score = (*score - top).exp();
            total += *score;
        }
        let mut sums = vec![0.0_f32; head];
        for t in 0..positions {
            let weight = scores[t] / total;
            let value = &values[(t * kv_heads + kv) * head..][..head];
            for (sum, &other) in sums.iter_mut().zip(value) {
                *sum += weight * other;
            }
        }
        let gate = &own[head..][..head];
        for j in 0..head {
            out[h * head + j] = sums[j] * sigmoid(gate[j]);
        }
    }
}

/// The sigmoid beta and the decay of every value head.
struct Gate {
    beta: f32,
    decay: f32,
}

/// What one delta head needs besides its own inputs.
struct Delta<'a> {
    weights: &'a Recurrent,
    gates: &'a [Gate],
    /// The gate values of this token, one head of them per value head.
    z: &'a [f32],
    state: usize,
    groups: usize,
    key_dim: usize,
    eps: f32,
}

/// The linear-attention block of one layer.
///
/// In order: the norm, the projections, the causal convolution and silu, the
/// L2 norm of every key and query head, the gated delta rule, the gated norm
/// and the output projection.
fn recurrent(
    weights: &Recurrent,
    conv: &mut [f32],
    delta: &mut [f32],
    x: &[f32],
    config: &Config,
    threads: usize,
) -> Result<Vec<f32>, String> {
    let eps = config.rms_epsilon;
    let heads = config.time_step_rank;
    let conv_dim = config.conv_dim();
    let kernel = config.conv_kernel;
    let normed = rms_norm(x, &weights.norm, eps);
    let mut mixed = vec![0.0_f32; weights.mixed.rows()];
    weights.mixed.times(&normed, &mut mixed, threads)?;
    // A separate gate projection is read before the input is borrowed.
    let separate = match &weights.gate_z {
        Some(matrix) => {
            let mut z = vec![0.0_f32; matrix.rows()];
            matrix.times(&normed, &mut z, threads)?;
            Some(z)
        }
        None => None,
    };
    let input = &mixed[..conv_dim];
    let gate: &[f32] = match weights.fused_z {
        true => &mixed[conv_dim..],
        false => separate
            .as_deref()
            .ok_or_else(|| "a linear-attention layer without its gate".to_string())?,
    };
    let gates = project_gates(weights, &normed, threads)?;
    let mut conv_out = convolve(weights, conv, input, kernel);
    for value in conv_out.iter_mut() {
        *value = silu(*value);
    }
    let parts = Delta {
        weights,
        gates: &gates,
        z: gate,
        state: config.state_size,
        groups: config.group_count,
        key_dim: config.key_dim(),
        eps,
    };
    let mut out = vec![0.0_f32; config.value_dim()];
    let per_thread = heads.div_ceil(threads.max(1));
    delta_heads(&parts, &conv_out, delta, per_thread, &mut out);
    let mut block = vec![0.0_f32; x.len()];
    weights.output.times(&out, &mut block, threads)?;
    Ok(block)
}

/// The beta and the decay of every value head from the normed input.
fn project_gates(weights: &Recurrent, normed: &[f32], threads: usize) -> Result<Vec<Gate>, String> {
    let heads = weights.dt_bias.len();
    let mut beta = vec![0.0_f32; heads];
    let mut alpha = vec![0.0_f32; heads];
    weights.beta.times(normed, &mut beta, threads)?;
    weights.alpha.times(normed, &mut alpha, threads)?;
    let mut gates = Vec::with_capacity(heads);
    for h in 0..heads {
        // beta = sigmoid(w_beta x); decay = exp(-exp(A_log) softplus(w_alpha x + dt_bias)).
        let bias = alpha[h] + weights.dt_bias[h];
        gates.push(Gate {
            beta: sigmoid(beta[h]),
            decay: (softplus(bias) * weights.a[h]).exp(),
        });
    }
    Ok(gates)
}

/// The causal convolution of this token over the kept inputs, per channel.
/// The channel's kept inputs then move one step on.
fn convolve(weights: &Recurrent, conv: &mut [f32], input: &[f32], kernel: usize) -> Vec<f32> {
    let kept = kernel - 1;
    let mut out = Vec::with_capacity(input.len());
    for (c, &new) in input.iter().enumerate() {
        let kept_row = &mut conv[c * kept..][..kept];
        let taps = &weights.conv[c * kernel..][..kernel];
        let mut sum = 0.0_f32;
        for i in 0..kept {
            sum += kept_row[i] * taps[i];
        }
        out.push(sum + new * taps[kernel - 1]);
        if kept > 0 {
            kept_row.copy_within(1..kept, 0);
            kept_row[kept - 1] = new;
        }
    }
    out
}

/// The delta rule over every value head, `per_thread` heads on a thread.
fn delta_heads(
    parts: &Delta<'_>,
    conv_out: &[f32],
    delta: &mut [f32],
    per_thread: usize,
    out: &mut [f32],
) {
    let state = parts.state;
    let span = per_thread * state;
    std::thread::scope(|scope| {
        let heads = out.chunks_mut(span).zip(delta.chunks_mut(span * state));
        for (part, (out, delta)) in heads.enumerate() {
            let first = part * per_thread;
            if part == 0 {
                delta_range(parts, conv_out, first, out, delta);
            } else {
                scope.spawn(move || delta_range(parts, conv_out, first, out, delta));
            }
        }
    });
}

/// The delta rule over the heads `first..` of one thread's slice.
fn delta_range(
    parts: &Delta<'_>,
    conv_out: &[f32],
    first: usize,
    out: &mut [f32],
    delta: &mut [f32],
) {
    let state = parts.state;
    for (local, head_out) in out.chunks_mut(state).enumerate() {
        let h = first + local;
        let key_at = (h % parts.groups) * state;
        let query = l2_norm(&conv_out[key_at..][..state], parts.eps);
        let key = l2_norm(&conv_out[parts.key_dim + key_at..][..state], parts.eps);
        let value = &conv_out[2 * parts.key_dim + h * state..][..state];
        let head_delta = &mut delta[local * state * state..][..state * state];
        let values = delta_step(
            head_delta,
            &key,
            value,
            &query,
            parts.gates[h].beta,
            parts.gates[h].decay,
        );
        let normed = rms_norm(&values, &parts.weights.state_norm, parts.eps);
        let z = &parts.z[h * state..][..state];
        for j in 0..state {
            head_out[j] = normed[j] * silu(z[j]);
        }
    }
}
