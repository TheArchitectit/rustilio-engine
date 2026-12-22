//! Complete block 0 of the pinned packed Qwen3.6 text layout, not a model adapter.
use std::io::{Read, Seek};

use crate::{
    Backend, Error, Result, Token,
    gguf::{Index, Metadata, TensorSpan},
    qwen36::{BlockMoe, MoeOutput},
    qwen36_operators::{GatedDeltaSession, PreparedGatedDelta, static_weights},
};

const WIDTH: usize = 2048;
const INPUT_VOCAB: u64 = 248_320;

pub struct PreparedDecoderBlock<'index, 'backend> {
    embedding: &'index TensorSpan,
    input_norm: Vec<f32>,
    pre_moe_norm: Vec<f32>,
    epsilon: f32,
    mixer: PreparedGatedDelta<'backend>,
    moe: BlockMoe<'index>,
    backend: &'backend dyn Backend,
}

pub struct DecoderBlockSession<'session, 'index, 'backend> {
    block: &'session PreparedDecoderBlock<'index, 'backend>,
    mixer: GatedDeltaSession<'session, 'backend>,
}

/// Diagnostic stage outputs for numerical acceptance, not model logits.
pub struct BlockOutput {
    pub normalized_input: Vec<f32>,
    pub mixer: Vec<f32>,
    pub mixer_residual: Vec<f32>,
    pub normalized_pre_moe: Vec<f32>,
    pub moe: MoeOutput,
    pub values: Vec<f32>,
}

impl<'index, 'backend> PreparedDecoderBlock<'index, 'backend> {
    pub fn prepare_first(
        index: &'index Index,
        file: &mut (impl Read + Seek),
        backend: &'backend dyn Backend,
    ) -> Result<Self> {
        let embedding = index
            .tensors
            .get("token_embd.weight")
            .filter(|t| t.shape() == [WIDTH as u64, INPUT_VOCAB])
            .ok_or(Error::Shape(
                "Qwen3.6 first-block embedding shape is unsupported",
            ))?;
        let key = "qwen35moe.attention.layer_norm_rms_epsilon";
        let epsilon = match index.metadata.get(key) {
            Some(Metadata::F32(x)) if x.is_finite() && *x > 0.0 => *x,
            _ => {
                return Err(Error::Shape(
                    "Qwen3.6 block requires a positive finite RMS epsilon",
                ));
            }
        };
        // Binding validates both block layouts before accepting input.
        let moe = BlockMoe::bind(index, 0)?;
        let mixer = PreparedGatedDelta::prepare(index, 0, file, backend)?;
        let input_norm = static_weights(index, 0, "attn_norm.weight", &[WIDTH as u64], file)?;
        let pre_moe_norm = static_weights(
            index,
            0,
            "post_attention_norm.weight",
            &[WIDTH as u64],
            file,
        )?;
        Ok(Self {
            embedding,
            input_norm,
            pre_moe_norm,
            epsilon,
            mixer,
            moe,
            backend,
        })
    }

    pub fn embed(&self, file: &mut (impl Read + Seek), token: Token) -> Result<Vec<f32>> {
        if u64::from(token) >= INPUT_VOCAB {
            return Err(Error::Request(
                "Qwen3.6 token outside packed embedding vocabulary",
            ));
        }
        Ok(self
            .embedding
            .read_rows(file, u64::from(token), 1)?
            .into_weights())
    }

    pub fn start(&self) -> DecoderBlockSession<'_, 'index, 'backend> {
        DecoderBlockSession {
            block: self,
            mixer: self.mixer.start(),
        }
    }
}

impl DecoderBlockSession<'_, '_, '_> {
    pub fn len(&self) -> usize {
        self.mixer.len()
    }
    pub fn is_empty(&self) -> bool {
        self.mixer.is_empty()
    }
    pub fn recurrent_state(&self) -> &[f32] {
        self.mixer.state()
    }
    pub fn convolution_history(&self) -> &[f32] {
        self.mixer.history()
    }

    pub fn step_token(
        &mut self,
        file: &mut (impl Read + Seek),
        token: Token,
    ) -> Result<BlockOutput> {
        let input = self.block.embed(file, token)?;
        self.step(file, &input)
    }

    pub fn step(&mut self, file: &mut (impl Read + Seek), input: &[f32]) -> Result<BlockOutput> {
        let block = self.block;
        let normalized_input = rms(input, &block.input_norm, block.epsilon)?;
        let (mixer, mixer_residual, normalized_pre_moe, moe, values) =
            self.mixer.step_with(&normalized_input, |mixer| {
                let mixer_residual = add(input, &mixer)?;
                let normalized_pre_moe = rms(&mixer_residual, &block.pre_moe_norm, block.epsilon)?;
                let moe = block
                    .moe
                    .forward(file, block.backend, &normalized_pre_moe)?;
                let values = add(&mixer_residual, &moe.values)?;
                Ok((mixer, mixer_residual, normalized_pre_moe, moe, values))
            })?;
        Ok(BlockOutput {
            normalized_input,
            mixer,
            mixer_residual,
            normalized_pre_moe,
            moe,
            values,
        })
    }
}

fn add(a: &[f32], b: &[f32]) -> Result<Vec<f32>> {
    if a.len() != WIDTH || b.len() != WIDTH {
        return Err(Error::Shape("Qwen3.6 residual shape mismatch"));
    }
    let r: Vec<_> = a.iter().zip(b).map(|(x, y)| x + y).collect();
    if r.iter().any(|x| !x.is_finite()) {
        return Err(Error::InvalidLogits);
    }
    Ok(r)
}

fn rms(input: &[f32], gamma: &[f32], epsilon: f32) -> Result<Vec<f32>> {
    if input.len() != WIDTH || input.iter().any(|x| !x.is_finite()) {
        return Err(Error::Request(
            "Qwen3.6 block expects a 2048-element finite hidden vector",
        ));
    }
    let mean = input.iter().map(|v| v * v).sum::<f32>() / (WIDTH as f32);
    if !mean.is_finite() {
        return Err(Error::InvalidLogits);
    }
    let scale = (mean + epsilon).sqrt().recip();
    let result: Vec<_> = input
        .iter()
        .zip(gamma)
        .map(|(x, g)| x * scale * g)
        .collect();
    if result.iter().any(|x| !x.is_finite()) {
        return Err(Error::InvalidLogits);
    }
    Ok(result)
}
