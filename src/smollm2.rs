// spec: smollm2-cpu-01, smollm2-cpu-02
//! Local CPU bring-up for one pinned Llama-layout checkpoint. No network, no GPU fallback.
mod batch;
mod speculative;

use crate::{
    Error, Generation, ModelSession, ModelSpec, PreparedModel, Result, Runtime, Token, bank_ceiling,
};
use candle_core::{DType, Device, IndexOp, Tensor};
use candle_nn::{
    Embedding, Linear, Module, RmsNorm, VarBuilder, embedding, linear_no_bias, rms_norm,
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{fs::File, io::Read, path::Path};
use tokenizers::Tokenizer;

pub use batch::{BatchStats, MAX_BATCH};
pub use speculative::{DraftSource, PromptLookup, SpecStats};

pub const MODEL_ID: &str = "HuggingFaceTB/SmolLM2-135M-Instruct";
pub const REVISION: &str = "12fd25f77366fa6b3b4b768ec3050bf629380bac";
/// Guard quadratic prefill memory in this baseline implementation, independent of checkpoint limit.
pub const MAX_CONTEXT: usize = 1024;
const CPU: Device = Device::Cpu;
type TensorResult<T> = candle_core::Result<T>;

fn external(label: &str, err: impl std::fmt::Display) -> Error {
    Error::Backend(format!("SmolLM2 {label}: {err}"))
}

fn tap_error(err: Error) -> candle_core::Error {
    candle_core::Error::Msg(format!("bank ceiling: {err}"))
}

fn asset(dir: &Path, name: &str, len: usize, digest: &str) -> Result<Vec<u8>> {
    let io_error = |e| external(name, e);
    let file = File::open(dir.join(name)).map_err(io_error)?;
    let meta = file.metadata().map_err(io_error)?;
    if !meta.is_file() || meta.len() != len as u64 {
        return Err(external(name, "expected a regular file of the pinned size"));
    }
    let mut bytes = Vec::with_capacity(len);
    file.take(len as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(io_error)?;
    if bytes.len() != len || format!("{:x}", Sha256::digest(&bytes)) != digest {
        return Err(external(name, "does not match the pinned SHA-256"));
    }
    Ok(bytes)
}

#[derive(Deserialize)]
struct Config {
    hidden_size: usize,
    intermediate_size: usize,
    vocab_size: u32,
    eos_token_id: u32,
    num_hidden_layers: usize,
    num_attention_heads: usize,
    num_key_value_heads: usize,
    max_position_embeddings: usize,
    rope_theta: f32,
    rms_norm_eps: f64,
}
impl Config {
    fn head(&self) -> usize {
        self.hidden_size / self.num_attention_heads
    }
}

pub struct SmolLm2 {
    config: Config,
    tokenizer: Tokenizer,
    embedding: Embedding,
    layers: Vec<Layer>,
    norm: RmsNorm,
    head: Linear,
    cos: Tensor,
    sin: Tensor,
}

impl SmolLm2 {
    /// Reads only exact checkpoint bytes. The digest pins the architecture options as well as data.
    pub fn load(dir: &Path) -> Result<Self> {
        let cfg = asset(
            dir,
            "config.json",
            861,
            "8eb740e8bbe4cff95ea7b4588d17a2432deb16e8075bc5828ff7ba9be94d982a",
        )?;
        let config: Config = serde_json::from_slice(&cfg).map_err(|e| external("config", e))?;
        let tokenizer = Tokenizer::from_bytes(asset(
            dir,
            "tokenizer.json",
            2_104_556,
            "9ca9acddb6525a194ec8ac7a87f24fbba7232a9a15ffa1af0c1224fcd888e47c",
        )?)
        .map_err(|e| external("tokenizer", e))?;
        if tokenizer.get_vocab_size(true) != config.vocab_size as usize
            || tokenizer.token_to_id("<|im_end|>") != Some(config.eos_token_id)
        {
            return Err(external(
                "tokenizer",
                "vocabulary or EOS does not match the checkpoint",
            ));
        }
        let weights = asset(
            dir,
            "model.safetensors",
            269_060_552,
            "5af571cbf074e6d21a03528d2330792e532ca608f24ac70a143f6b369968ab8c",
        )?;
        Self::prepare(config, tokenizer, weights).map_err(|e| external("prepare CPU weights", e))
    }

    fn prepare(config: Config, tokenizer: Tokenizer, weights: Vec<u8>) -> TensorResult<Self> {
        let vb = VarBuilder::from_buffered_safetensors(weights, DType::F32, &CPU)?.pp("model");
        let embedding = embedding(
            config.vocab_size as usize,
            config.hidden_size,
            vb.pp("embed_tokens"),
        )?;
        let head = Linear::new(embedding.embeddings().clone(), None);
        let norm = rms_norm(config.hidden_size, config.rms_norm_eps, vb.pp("norm"))?;
        let layers = (0..config.num_hidden_layers)
            .map(|n| Layer::load(&config, vb.pp(format!("layers.{n}"))))
            .collect::<TensorResult<Vec<_>>>()?;
        let positions = config.max_position_embeddings.min(MAX_CONTEXT);
        let inv: Vec<_> = (0..config.head())
            .step_by(2)
            .map(|i| config.rope_theta.powf(-(i as f32 / config.head() as f32)))
            .collect();
        let source: Vec<_> = (0..positions)
            .flat_map(|p| inv.iter().map(move |&f| p as f32 * f))
            .collect();
        let angles = Tensor::from_vec(source, (positions, inv.len()), &CPU)?;
        let (cos, sin) = (angles.cos()?, angles.sin()?);
        Ok(Self {
            config,
            tokenizer,
            embedding,
            layers,
            norm,
            head,
            cos,
            sin,
        })
    }

    /// Raw completion: no BOS, chat template, or automatic special-token insertion.
    pub fn encode(&self, input: &str) -> Result<Vec<Token>> {
        self.tokenizer
            .encode(input, false)
            .map(|p| p.get_ids().to_vec())
            .map_err(|e| external("encode", e))
    }

    pub fn decode(&self, tokens: &[Token]) -> Result<String> {
        self.tokenizer
            .decode(tokens, true)
            .map_err(|e| external("detokenize", e))
    }

    pub fn complete(&self, input: &str, max_new: usize) -> Result<(String, Generation)> {
        let output = Runtime::generate_prepared(self, &self.encode(input)?, max_new)?;
        Ok((self.decode(&output.tokens)?, output))
    }

    /// Measure the FFN per-bank ceiling on real activations from this checkpoint.
    ///
    /// Each supplied prompt is prefilled as its own session and the final prompt
    /// position is observed, so the sample is a real residual row and a real
    /// post-activation FFN row fed by the real `ffn_down` weights. At most
    /// [`bank_ceiling::MAX_POSITIONS`] prompts are sampled; the caller decides
    /// the budget and bank quantum.
    pub fn bank_ceiling(
        &self,
        prompts: &[String],
        config: bank_ceiling::Config,
    ) -> Result<bank_ceiling::Report> {
        if prompts.is_empty() {
            return Err(Error::Request(
                "bank-ceiling harness needs at least one prompt",
            ));
        }
        let mut observer = bank_ceiling::Observer::new(
            config,
            self.layers.len(),
            self.config.intermediate_size,
            self.config.hidden_size,
        )?;
        for prompt in prompts.iter().take(bank_ceiling::MAX_POSITIONS) {
            let tokens = self.encode(prompt)?;
            if tokens.is_empty() {
                return Err(Error::Request("bank-ceiling prompt encoded to no tokens"));
            }
            if tokens.len() > MAX_CONTEXT {
                return Err(Error::Request(
                    "bank-ceiling prompt exceeds the context guard",
                ));
            }
            let mut session = Session {
                model: self,
                kv: vec![None; self.layers.len()],
                used: 0,
                failed: false,
            };
            session
                .hidden_tapped(&tokens, Some(&mut observer))
                .map_err(|e| external("bank-ceiling forward", e))?;
        }
        observer.finish()
    }
}

impl PreparedModel for SmolLm2 {
    fn spec(&self) -> ModelSpec {
        ModelSpec {
            vocab: self.config.vocab_size,
            eos: self.config.eos_token_id,
            max_context: MAX_CONTEXT.min(self.config.max_position_embeddings),
        }
    }
    fn start(&self) -> Result<Box<dyn ModelSession + '_>> {
        Ok(Box::new(Session {
            model: self,
            kv: vec![None; self.layers.len()],
            used: 0,
            failed: false,
        }))
    }
}

struct Session<'a> {
    model: &'a SmolLm2,
    kv: Vec<Option<(Tensor, Tensor)>>,
    used: usize,
    failed: bool,
}
impl ModelSession for Session<'_> {
    fn prefill(&mut self, prompt: &[Token]) -> Result<Vec<f32>> {
        if self.used != 0 {
            return Err(Error::Request("SmolLM2 session already prefilled"));
        }
        self.forward(prompt)
    }
    fn decode(&mut self, token: Token) -> Result<Vec<f32>> {
        if self.used == 0 {
            return Err(Error::Request("SmolLM2 decode requires prefill"));
        }
        self.forward(&[token])
    }
}
impl Session<'_> {
    fn validate(&self, inputs: &[Token]) -> Result<()> {
        let spec = self.model.spec();
        if self.failed
            || inputs.is_empty()
            || inputs.len() > spec.max_context - self.used
            || inputs.iter().any(|&t| t >= spec.vocab)
        {
            return Err(Error::Request(
                "invalid SmolLM2 session state, context or token",
            ));
        }
        Ok(())
    }

    fn forward(&mut self, inputs: &[Token]) -> Result<Vec<f32>> {
        self.validate(inputs)?;
        // A tensor error can leave only some layer caches advanced; fail that session closed.
        self.failed = true;
        let logits = self.eval(inputs).map_err(|e| external("CPU forward", e))?;
        self.used += inputs.len();
        self.failed = false;
        Ok(logits)
    }

    fn eval(&mut self, inputs: &[Token]) -> TensorResult<Vec<f32>> {
        let m = self.model;
        let n = inputs.len();
        let x = self.hidden(inputs)?;
        let last = m.norm.forward(&x)?.i((0, n - 1, ..))?;
        m.head.forward(&last.unsqueeze(0)?)?.squeeze(0)?.to_vec1()
    }

    /// Advance the KV cache by `inputs` and return the hidden state at every
    /// new position. Logits are applied by the caller: one row for a decode
    /// step, every row for speculative block verification.
    fn hidden(&mut self, inputs: &[Token]) -> TensorResult<Tensor> {
        self.hidden_tapped(inputs, None)
    }

    /// Advance the KV cache and optionally tap every layer's FFN for the
    /// bank-ceiling harness.
    fn hidden_tapped(
        &mut self,
        inputs: &[Token],
        mut tap: Option<&mut bank_ceiling::Observer>,
    ) -> TensorResult<Tensor> {
        let m = self.model;
        let n = inputs.len();
        let total = self.used + n;
        let cos = m.cos.narrow(0, self.used, n)?;
        let sin = m.sin.narrow(0, self.used, n)?;
        let mask = if n == 1 {
            None
        } else {
            let data: Vec<f32> = (0..n)
                .flat_map(|row| {
                    (0..total).map(move |col| {
                        if col <= total - n + row {
                            0.0
                        } else {
                            f32::NEG_INFINITY
                        }
                    })
                })
                .collect();
            Some(Tensor::from_vec(data, (n, total), &CPU)?)
        };
        let mut x = m
            .embedding
            .forward(&Tensor::new(inputs, &CPU)?.unsqueeze(0)?)?;
        for (index, (layer, cache)) in m.layers.iter().zip(&mut self.kv).enumerate() {
            if let Some(observer) = tap.as_mut() {
                observer.begin_layer(index).map_err(tap_error)?;
            }
            x = layer.forward(
                &m.config,
                &x,
                &cos,
                &sin,
                mask.as_ref(),
                cache,
                tap.as_deref_mut(),
            )?;
        }
        Ok(x)
    }
}

struct Layer {
    pre: RmsNorm,
    post: RmsNorm,
    q: Linear,
    k: Linear,
    v: Linear,
    o: Linear,
    gate: Linear,
    up: Linear,
    down: Linear,
}
impl Layer {
    fn load(c: &Config, w: VarBuilder<'_>) -> TensorResult<Self> {
        let h = c.hidden_size;
        let kdim = c.num_key_value_heads * c.head();
        let att = w.pp("self_attn");
        let mlp = w.pp("mlp");
        Ok(Self {
            pre: rms_norm(h, c.rms_norm_eps, w.pp("input_layernorm"))?,
            post: rms_norm(h, c.rms_norm_eps, w.pp("post_attention_layernorm"))?,
            q: linear_no_bias(h, h, att.pp("q_proj"))?,
            k: linear_no_bias(h, kdim, att.pp("k_proj"))?,
            v: linear_no_bias(h, kdim, att.pp("v_proj"))?,
            o: linear_no_bias(h, h, att.pp("o_proj"))?,
            gate: linear_no_bias(h, c.intermediate_size, mlp.pp("gate_proj"))?,
            up: linear_no_bias(h, c.intermediate_size, mlp.pp("up_proj"))?,
            down: linear_no_bias(c.intermediate_size, h, mlp.pp("down_proj"))?,
        })
    }
    #[allow(clippy::too_many_arguments)]
    fn forward(
        &self,
        c: &Config,
        x: &Tensor,
        cos: &Tensor,
        sin: &Tensor,
        mask: Option<&Tensor>,
        kv: &mut Option<(Tensor, Tensor)>,
        tap: Option<&mut bank_ceiling::Observer>,
    ) -> TensorResult<Tensor> {
        let n = x.dim(1)?;
        let input = self.pre.forward(x)?;
        let shape = |t: Tensor, heads| {
            t.reshape((1, n, heads, c.head()))?
                .transpose(1, 2)?
                .contiguous()
        };
        let rope = |t: Tensor| candle_nn::rotary_emb::rope(&t, cos, sin);
        let q = rope(shape(self.q.forward(&input)?, c.num_attention_heads)?)?;
        let mut k = rope(shape(self.k.forward(&input)?, c.num_key_value_heads)?)?;
        let mut v = shape(self.v.forward(&input)?, c.num_key_value_heads)?;
        if let Some((prev_k, prev_v)) = kv.as_ref() {
            k = Tensor::cat(&[prev_k, &k], 2)?;
            v = Tensor::cat(&[prev_v, &v], 2)?;
        }
        let repeat = |t: &Tensor| -> TensorResult<Tensor> {
            let length = t.dim(2)?;
            t.unsqueeze(2)?
                .broadcast_as((
                    1,
                    c.num_key_value_heads,
                    c.num_attention_heads / c.num_key_value_heads,
                    length,
                    c.head(),
                ))?
                .contiguous()?
                .reshape((1, c.num_attention_heads, length, c.head()))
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
            .reshape((1, n, c.hidden_size))?;
        let residual = (x + self.o.forward(&y)?)?;
        let post = self.post.forward(&residual)?;
        let ff = (candle_nn::ops::silu(&self.gate.forward(&post)?)? * self.up.forward(&post)?)?;
        if let Some(observer) = tap {
            let residual_rows = residual.squeeze(0)?.to_vec2::<f32>()?;
            let activation_rows = ff.squeeze(0)?.to_vec2::<f32>()?;
            let down_rows = self.down.weight().to_vec2::<f32>()?;
            observer
                .observe_last(&residual_rows, &activation_rows, &down_rows)
                .map_err(tap_error)?;
        }
        let output = (&residual + self.down.forward(&ff)?)?;
        *kv = Some((k, v));
        Ok(output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn asset_gate_checks_bytes_after_the_size_gate() {
        let workspace = tempfile::tempdir().unwrap();
        let path = workspace.path().join("test.txt");
        std::fs::write(&path, b"abc").unwrap();
        let digest = format!("{:x}", Sha256::digest(b"abc"));
        assert_eq!(
            asset(workspace.path(), "test.txt", 3, &digest).unwrap(),
            b"abc"
        );
        assert!(
            asset(workspace.path(), "test.txt", 4, &digest)
                .unwrap_err()
                .to_string()
                .contains("pinned size")
        );
        std::fs::write(path, b"xyz").unwrap();
        assert!(
            asset(workspace.path(), "test.txt", 3, &digest)
                .unwrap_err()
                .to_string()
                .contains("pinned SHA-256")
        );
    }
}
