//! Batched greedy decode over the pinned SmolLM2 CPU session.
//!
//! Several independent requests are carried through one forward pass. Rows may
//! have different prompt and context lengths: each row is left-padded to the
//! widest row, the attention mask hides padded columns from real queries, and
//! rotary positions count real tokens only, so padding never moves a token.
//!
//! The batched path is an output-equivalence experiment, not a new runtime
//! contract: for every row it must return the same token IDs, stop reason and
//! text as `Runtime::generate_prepared` on the same prompt and limit. Only
//! batching, memory and timing may differ.
use super::{Config, Layer, MAX_CONTEXT, SmolLm2, external};
use crate::{Error, Generation, ModelSpec, PreparedModel, Result, Stop, Token, greedy_id};
use candle_core::{Device, Tensor};
use candle_nn::Module;

const CPU: Device = Device::Cpu;

/// Widest batch this experiment supports. Wider groups only add padded work.
pub const MAX_BATCH: usize = 16;

/// What one batched run actually did. Reported next to the timing numbers so a
/// padded batch is never mistaken for a free one.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct BatchStats {
    /// Rows that needed a decode. A prompt already at the context limit is
    /// settled without any model work and is not part of the group.
    pub rows: usize,
    /// Padded prefill width; the widest prompt.
    pub columns: usize,
    /// Prefill plus one batched forward per decode step.
    pub steps: usize,
    /// Padding positions carried by the prefill, summed over rows.
    pub padded: usize,
    /// Bytes held by the batched KV cache when the run finished.
    pub kv_bytes: usize,
}

/// Rotary position per row and column. Leading padding is not a token, so a
/// real column is counted from the first real position; padding columns clamp
/// to zero and are never attended to by a real query.
fn positions(pad: &[usize], start: usize, n: usize, limit: usize) -> Vec<u32> {
    pad.iter()
        .flat_map(|&p| {
            (start..start + n).map(move |column| column.saturating_sub(p).min(limit - 1) as u32)
        })
        .collect()
}

/// Additive causal mask for a left-padded batch.
///
/// A real query sees its own padded prompt from its first real column onward. A
/// padding query has no real column to see, so it attends causally over the
/// padding instead: every row must keep one unmasked column or softmax turns
/// the whole row into NaN. Padding outputs are discarded and no real query can
/// attend to them.
fn mask(pad: &[usize], start: usize, n: usize, total: usize) -> Vec<f32> {
    pad.iter()
        .flat_map(|&p| {
            (start..start + n).flat_map(move |column| {
                (0..total).map(move |key| {
                    let visible = key <= column && (column < p || key >= p);
                    if visible { 0.0 } else { f32::NEG_INFINITY }
                })
            })
        })
        .collect()
}

/// Validate a group the way the shared runtime validates a single prompt, and
/// return the real width of each row.
fn widths(spec: ModelSpec, prompts: &[Vec<Token>]) -> Result<Vec<usize>> {
    if spec.eos >= spec.vocab || spec.max_context == 0 {
        return Err(Error::Request(
            "model has an invalid token or context specification",
        ));
    }
    if prompts.is_empty() || prompts.len() > MAX_BATCH {
        return Err(Error::Request(
            "batched decode needs between one and MAX_BATCH rows",
        ));
    }
    for prompt in prompts {
        if prompt.is_empty() || prompt.len() > spec.max_context {
            return Err(Error::Request(
                "prompt must fit the model's context and be nonempty",
            ));
        }
        if prompt.iter().any(|&token| token >= spec.vocab) {
            return Err(Error::Request(
                "prompt has a token outside the model vocabulary",
            ));
        }
    }
    Ok(prompts.iter().map(Vec::len).collect())
}

/// One batched group. The KV cache holds every row at the same padded width.
struct Batch<'a> {
    model: &'a SmolLm2,
    pad: Vec<usize>,
    kv: Vec<Option<(Tensor, Tensor)>>,
    columns: usize,
}

impl<'a> Batch<'a> {
    /// Left-pad the prompts, run one batched prefill and return the next-token
    /// logits of every row.
    fn start(
        model: &'a SmolLm2,
        prompts: &[Vec<Token>],
        widths: &[usize],
    ) -> Result<(Self, Vec<Vec<f32>>)> {
        let width = widths.iter().copied().max().unwrap_or(0);
        let pad: Vec<usize> = widths.iter().map(|w| width - w).collect();
        let mut tokens = Vec::with_capacity(prompts.len() * width);
        for (prompt, &leading) in prompts.iter().zip(&pad) {
            tokens.extend(std::iter::repeat_n(0, leading));
            tokens.extend_from_slice(prompt);
        }
        let mut batch = Self {
            model,
            pad,
            kv: (0..model.layers.len()).map(|_| None).collect(),
            columns: 0,
        };
        let logits = batch.forward(&tokens, width)?;
        Ok((batch, logits))
    }

    /// Advance every row by the one token supplied for it.
    fn step(&mut self, tokens: &[Token]) -> Result<Vec<Vec<f32>>> {
        self.forward(tokens, 1)
    }

    /// One batched causal forward over `n` new columns per row.
    fn forward(&mut self, tokens: &[Token], n: usize) -> Result<Vec<Vec<f32>>> {
        let model = self.model;
        let config = &model.config;
        let rows = self.pad.len();
        let start = self.columns;
        let total = start + n;
        let limit = MAX_CONTEXT.min(config.max_position_embeddings);
        let half = config.head() / 2;
        let index = positions(&self.pad, start, n, limit);
        let index =
            Tensor::from_vec(index, rows * n, &CPU).map_err(|e| external("batch index", e))?;
        let cos = model
            .cos
            .index_select(&index, 0)
            .and_then(|t| t.reshape((rows, n, half)))
            .map_err(|e| external("batch cos", e))?;
        let sin = model
            .sin
            .index_select(&index, 0)
            .and_then(|t| t.reshape((rows, n, half)))
            .map_err(|e| external("batch sin", e))?;
        // A single unpadded column needs no mask: every cached column is visible.
        let mask = if n == 1 && self.pad.iter().all(|&p| p == 0) {
            None
        } else {
            Some(
                Tensor::from_vec(mask(&self.pad, start, n, total), (rows, 1, n, total), &CPU)
                    .map_err(|e| external("batch mask", e))?,
            )
        };
        let mut x = model
            .embedding
            .forward(
                &Tensor::new(tokens, &CPU)
                    .and_then(|t| t.reshape((rows, n)))
                    .map_err(|e| external("batch tokens", e))?,
            )
            .map_err(|e| external("batch embed", e))?;
        for (layer, cache) in model.layers.iter().zip(&mut self.kv) {
            x = layer_forward(config, layer, &x, &cos, &sin, mask.as_ref(), cache)
                .map_err(|e| external("CPU batched forward", e))?;
        }
        self.columns = total;
        // Only the last column of each row can be the next prediction: rows are
        // left-padded, so their last column is always a real token.
        let normed = model
            .norm
            .forward(&x)
            .map_err(|e| external("batch norm", e))?;
        let last = normed
            .narrow(1, n - 1, 1)
            .map_err(|e| external("batch narrow", e))?;
        model
            .head
            .forward(&last)
            .and_then(|t| t.reshape((rows, config.vocab_size as usize)))
            .and_then(|t| t.to_vec2::<f32>())
            .map_err(|e| external("CPU batched logits", e))
    }

    fn kv_bytes(&self) -> usize {
        self.kv
            .iter()
            .flatten()
            .map(|(k, v)| {
                let bytes = |t: &Tensor| t.elem_count() * t.dtype().size_in_bytes();
                bytes(k) + bytes(v)
            })
            .sum()
    }
}

/// Batched form of `Layer::forward`: same arithmetic on `rows` independent rows.
fn layer_forward(
    c: &Config,
    layer: &Layer,
    x: &Tensor,
    cos: &Tensor,
    sin: &Tensor,
    mask: Option<&Tensor>,
    kv: &mut Option<(Tensor, Tensor)>,
) -> candle_core::Result<Tensor> {
    let rows = x.dim(0)?;
    let n = x.dim(1)?;
    let input = layer.pre.forward(x)?;
    let shape = |t: Tensor, heads: usize| {
        t.reshape((rows, n, heads, c.head()))?
            .transpose(1, 2)?
            .contiguous()
    };
    let rope = |t: Tensor| candle_nn::rotary_emb::rope(&t, cos, sin);
    let q = rope(shape(layer.q.forward(&input)?, c.num_attention_heads)?)?;
    let k = rope(shape(layer.k.forward(&input)?, c.num_key_value_heads)?)?;
    let v = shape(layer.v.forward(&input)?, c.num_key_value_heads)?;
    let (k, v) = match kv.take() {
        Some((prev_k, prev_v)) => (
            Tensor::cat(&[&prev_k, &k], 2)?,
            Tensor::cat(&[&prev_v, &v], 2)?,
        ),
        None => (k, v),
    };
    let repeat = |t: &Tensor| -> candle_core::Result<Tensor> {
        let length = t.dim(2)?;
        t.unsqueeze(2)?
            .broadcast_as((
                rows,
                c.num_key_value_heads,
                c.num_attention_heads / c.num_key_value_heads,
                length,
                c.head(),
            ))?
            .contiguous()?
            .reshape((rows, c.num_attention_heads, length, c.head()))
    };
    let scores = (q.matmul(&repeat(&k)?.t()?)? / (c.head() as f64).sqrt())?;
    let scores = if let Some(mask) = mask {
        scores.broadcast_add(mask)?
    } else {
        scores
    };
    let y = candle_nn::ops::softmax_last_dim(&scores)?
        .matmul(&repeat(&v)?)?
        .transpose(1, 2)?
        .contiguous()?
        .reshape((rows, n, c.hidden_size))?;
    let residual = (x + layer.o.forward(&y)?)?;
    let post = layer.post.forward(&residual)?;
    let ff = (candle_nn::ops::silu(&layer.gate.forward(&post)?)? * layer.up.forward(&post)?)?;
    let output = (&residual + layer.down.forward(&ff)?)?;
    *kv = Some((k, v));
    Ok(output)
}

impl SmolLm2 {
    /// Greedy decode of independent prompts in one batched forward pass per step.
    ///
    /// Every row keeps the shared runtime's token, context and stop rules, so a
    /// row's IDs, stop reason and text are identical to
    /// `Runtime::generate_prepared` for the same prompt and limit. A row that
    /// finishes early keeps receiving a filler token until the last row stops;
    /// those positions are advanced but discarded, which is the honest cost of a
    /// fixed-width batch and is visible in `BatchStats`.
    pub fn generate_batched(
        &self,
        prompts: &[Vec<Token>],
        max_new: usize,
    ) -> Result<(Vec<Generation>, BatchStats)> {
        let spec = self.spec();
        let widths = widths(spec, prompts)?;
        let rows = prompts.len();
        let mut out: Vec<Vec<Token>> = vec![Vec::new(); rows];
        let mut stops: Vec<Option<Stop>> = (0..rows).map(|_| None).collect();
        // The shared runtime settles these before any model work, so a row that
        // cannot decode is never put in the group.
        for (row, width) in widths.iter().enumerate() {
            if max_new == 0 {
                stops[row] = Some(Stop::TokenLimit);
            } else if *width == spec.max_context {
                stops[row] = Some(Stop::ContextLimit);
            }
        }
        let active: Vec<usize> = (0..rows).filter(|&row| stops[row].is_none()).collect();
        let mut stats = BatchStats {
            rows: active.len(),
            ..BatchStats::default()
        };
        if active.is_empty() {
            return Ok((finish(out, stops), stats));
        }
        let active_prompts: Vec<Vec<Token>> =
            active.iter().map(|&row| prompts[row].clone()).collect();
        let active_widths: Vec<usize> = active.iter().map(|&row| widths[row]).collect();
        let (mut batch, mut logits) = Batch::start(self, &active_prompts, &active_widths)?;
        let batch_rows = active.len();
        stats.columns = batch.columns;
        stats.padded = batch.columns * batch_rows - active_widths.iter().sum::<usize>();
        stats.steps = 1;
        let mut live: Vec<bool> = vec![true; batch_rows];
        for step in 0..max_new {
            for (row, &original) in active.iter().enumerate() {
                if live[row] && out[original].len() == spec.max_context - widths[original] {
                    stops[original] = Some(Stop::ContextLimit);
                    live[row] = false;
                }
            }
            if !live.iter().any(|&row| row) {
                break;
            }
            if step > 0 {
                let tokens: Vec<Token> = (0..batch_rows)
                    .map(|row| match out[active[row]].last() {
                        Some(&token) if live[row] => token,
                        _ => 0,
                    })
                    .collect();
                logits = batch.step(&tokens)?;
                stats.steps += 1;
            }
            for (row, &original) in active.iter().enumerate() {
                if !live[row] {
                    continue;
                }
                let best = greedy_id(&logits[row], spec.vocab)?;
                if best == spec.eos {
                    stops[original] = Some(Stop::Eos);
                    live[row] = false;
                    continue;
                }
                out[original].push(best);
            }
        }
        stats.kv_bytes = batch.kv_bytes();
        Ok((finish(out, stops), stats))
    }
}

fn finish(tokens: Vec<Vec<Token>>, stops: Vec<Option<Stop>>) -> Vec<Generation> {
    tokens
        .into_iter()
        .zip(stops)
        .map(|(tokens, stop)| Generation {
            tokens,
            stop: stop.unwrap_or(Stop::TokenLimit),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(max_context: usize) -> ModelSpec {
        ModelSpec {
            vocab: 8,
            eos: 7,
            max_context,
        }
    }

    #[test]
    fn positions_count_real_tokens_only() {
        // Row 0 is padded by two columns, row 1 is not padded.
        assert_eq!(positions(&[2, 0], 0, 3, 16), vec![0, 0, 0, 0, 1, 2]);
        // The next decode column continues each row's own length.
        assert_eq!(positions(&[2, 0], 3, 1, 16), vec![1, 3]);
        // A finished row past the context clamps instead of leaving the table.
        assert_eq!(positions(&[5], 10, 1, 6), vec![5]);
    }

    #[test]
    fn mask_hides_padding_and_the_future() {
        // Prefill, width 3, one row padded by two. The row's first real column
        // is 2, so it may only attend to itself.
        assert_eq!(
            mask(&[2], 0, 3, 3),
            vec![
                0.0,
                f32::NEG_INFINITY,
                f32::NEG_INFINITY,
                0.0,
                0.0,
                f32::NEG_INFINITY,
                f32::NEG_INFINITY,
                f32::NEG_INFINITY,
                0.0,
            ]
        );
        // Decode at column 3: the real token sees both prompt tokens.
        assert_eq!(
            mask(&[2], 3, 1, 4),
            vec![f32::NEG_INFINITY, f32::NEG_INFINITY, 0.0, 0.0]
        );
        // An unpadded row sees every cached column.
        assert_eq!(mask(&[0], 2, 1, 3), vec![0.0, 0.0, 0.0]);
    }

    #[test]
    fn every_row_keeps_one_visible_column() {
        // No row may be fully masked, or softmax would produce NaN.
        for pad in [vec![0], vec![0, 3], vec![4, 0, 2]] {
            let width = 5;
            for start in 0..width {
                let values = mask(&pad, start, 1, start + 1);
                for (row, &p) in pad.iter().enumerate() {
                    let slice = &values[row * (start + 1)..(row + 1) * (start + 1)];
                    assert!(
                        slice.contains(&0.0),
                        "row {row} pad {p} start {start} is fully masked"
                    );
                }
            }
        }
    }

    #[test]
    fn widths_apply_the_single_prompt_rules() {
        assert_eq!(
            widths(spec(4), &[vec![1], vec![1, 2, 3]]).unwrap(),
            vec![1, 3]
        );
        assert!(matches!(widths(spec(4), &[]), Err(Error::Request(_))));
        assert!(matches!(
            widths(spec(4), &vec![vec![1]; MAX_BATCH + 1]),
            Err(Error::Request(_))
        ));
        assert!(matches!(widths(spec(4), &[vec![]]), Err(Error::Request(_))));
        assert!(matches!(
            widths(spec(4), &[vec![1; 5]]),
            Err(Error::Request(_))
        ));
        assert!(matches!(
            widths(spec(4), &[vec![8]]),
            Err(Error::Request(_))
        ));
    }
}
