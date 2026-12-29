// spec: product-core-06, product-core-07
//! Complete dense Qwen3.8 2B base decoder: 24 layers, never physical MTP block 24.
use std::io::{Read, Seek};

use crate::{
    Backend, Error, Result, Token,
    gguf::{Index, Metadata, TensorSpan},
    kv_cache::KvType,
    packed_operators::{
        AttentionSession, GatedDeltaSession, PreparedAttention, PreparedGatedDelta, Projection,
        ProjectionStorage, ProposedMixer, WeightSource, static_weights,
    },
};

pub(crate) const WIDTH: usize = 2048;
const FFN_WIDTH: usize = 6144;
pub(crate) const BASE_LAYERS: u32 = 24;
pub const QWEN35_VOCAB: u32 = 248_320;

struct DenseFfn<'a> {
    gate: Projection<'a>,
    up: Projection<'a>,
    down: Projection<'a>,
}

impl<'a> DenseFfn<'a> {
    fn prepare(
        index: &Index,
        layer: u32,
        source: &mut (impl Read + Seek),
        backend: &'a dyn Backend,
        storage: ProjectionStorage,
    ) -> Result<Self> {
        Ok(Self {
            gate: Projection::prepare(
                index,
                layer,
                "ffn_gate.weight",
                (WIDTH, FFN_WIDTH),
                source,
                backend,
                storage,
            )?,
            up: Projection::prepare(
                index,
                layer,
                "ffn_up.weight",
                (WIDTH, FFN_WIDTH),
                source,
                backend,
                storage,
            )?,
            down: Projection::prepare(
                index,
                layer,
                "ffn_down.weight",
                (FFN_WIDTH, WIDTH),
                source,
                backend,
                storage,
            )?,
        })
    }

    fn forward(&self, source: &mut (impl Read + Seek), input: &[f32]) -> Result<Vec<f32>> {
        let mut source: Option<&mut dyn WeightSource> = Some(source);
        let gate = self.gate.apply(input, &mut source)?;
        let up = self.up.apply(input, &mut source)?;
        let hidden: Vec<_> = gate
            .into_iter()
            .zip(up)
            .map(|(g, u)| g * (1.0 / (1.0 + (-g).exp())) * u)
            .collect();
        self.down.apply(&hidden, &mut source)
    }
}

pub struct PreparedDecoderBlock<'index, 'backend> {
    embedding: &'index TensorSpan,
    input_norm: Vec<f32>,
    pre_ffn_norm: Vec<f32>,
    epsilon: f32,
    mixer: Mixer<'backend>,
    ffn: DenseFfn<'backend>,
}

pub struct DecoderBlockSession<'session, 'index, 'backend> {
    block: &'session PreparedDecoderBlock<'index, 'backend>,
    mixer: MixerState<'session, 'backend>,
}

enum Mixer<'a> {
    Delta(PreparedGatedDelta<'a>),
    Attention(PreparedAttention<'a>),
}

enum MixerState<'session, 'backend> {
    Delta(GatedDeltaSession<'session, 'backend>),
    Attention(AttentionSession<'session, 'backend>),
}

struct ProposedBlock<'a> {
    output: BlockOutput,
    commit: Box<dyn FnOnce() + 'a>,
}

/// Intermediate values are request-owned diagnostics, never model-global state.
pub struct BlockOutput {
    pub normalized_input: Vec<f32>,
    pub core: Vec<f32>,
    pub pre_output: Vec<f32>,
    pub mixer: Vec<f32>,
    pub mixer_residual: Vec<f32>,
    pub normalized_pre_ffn: Vec<f32>,
    pub ffn: Vec<f32>,
    pub values: Vec<f32>,
}

impl<'index, 'backend> PreparedDecoderBlock<'index, 'backend> {
    pub fn prepare_first(
        index: &'index Index,
        source: &mut (impl Read + Seek),
        backend: &'backend dyn Backend,
    ) -> Result<Self> {
        Self::prepare(index, 0, source, backend, ProjectionStorage::Resident)
    }

    fn prepare(
        index: &'index Index,
        layer: u32,
        source: &mut (impl Read + Seek),
        backend: &'backend dyn Backend,
        storage: ProjectionStorage,
    ) -> Result<Self> {
        if layer >= BASE_LAYERS {
            return Err(Error::Request(
                "Qwen3.8 MTP block is outside the base graph",
            ));
        }
        let embedding = index
            .tensors
            .get("token_embd.weight")
            .filter(|t| t.shape() == [WIDTH as u64, u64::from(QWEN35_VOCAB)])
            .ok_or(Error::Shape("Qwen3.8 embedding shape is unsupported"))?;
        let epsilon = match index
            .metadata
            .get("qwen35.attention.layer_norm_rms_epsilon")
        {
            Some(Metadata::F32(x)) if x.is_finite() && *x > 0.0 => *x,
            _ => {
                return Err(Error::Shape(
                    "Qwen3.8 block requires a positive finite RMS epsilon",
                ));
            }
        };
        let mixer = if (layer + 1).is_multiple_of(4) {
            Mixer::Attention(PreparedAttention::prepare_with_storage(
                index, layer, source, backend, storage,
            )?)
        } else {
            Mixer::Delta(PreparedGatedDelta::prepare_with_storage(
                index, layer, source, backend, storage,
            )?)
        };
        let ffn = DenseFfn::prepare(index, layer, source, backend, storage)?;
        Ok(Self {
            embedding,
            input_norm: static_weights(index, layer, "attn_norm.weight", &[WIDTH as u64], source)?,
            pre_ffn_norm: static_weights(
                index,
                layer,
                "post_attention_norm.weight",
                &[WIDTH as u64],
                source,
            )?,
            epsilon,
            mixer,
            ffn,
        })
    }

    pub fn embed(&self, source: &mut (impl Read + Seek), token: Token) -> Result<Vec<f32>> {
        if token >= QWEN35_VOCAB {
            return Err(Error::Request("Qwen3.8 token outside packed vocabulary"));
        }
        Ok(self
            .embedding
            .read_rows(source, u64::from(token), 1)?
            .into_weights())
    }

    fn start_with_limit(
        &self,
        limit: usize,
        kv: KvType,
    ) -> Result<DecoderBlockSession<'_, 'index, 'backend>> {
        let mixer = match &self.mixer {
            Mixer::Delta(m) => MixerState::Delta(m.start()),
            Mixer::Attention(m) => MixerState::Attention(m.start(limit, kv)?),
        };
        Ok(DecoderBlockSession { block: self, mixer })
    }
}

impl DecoderBlockSession<'_, '_, '_> {
    pub fn len(&self) -> usize {
        match &self.mixer {
            MixerState::Delta(s) => s.len(),
            MixerState::Attention(s) => s.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn propose(
        &mut self,
        source: &mut (impl Read + Seek),
        input: &[f32],
    ) -> Result<ProposedBlock<'_>> {
        let block = self.block;
        let probe = std::env::var_os("PROBE_STEP").is_some();
        let t0 = std::time::Instant::now();
        let normalized_input = rms(input, &block.input_norm, block.epsilon)?;
        let t1 = std::time::Instant::now();
        let ProposedMixer {
            output: mixer,
            core,
            pre_output,
            commit,
        } = match &mut self.mixer {
            MixerState::Delta(s) => s.propose(&normalized_input, Some(source))?,
            MixerState::Attention(s) => s.propose(&normalized_input, Some(source))?,
        };
        let t2 = std::time::Instant::now();
        let mixer_residual = add(input, &mixer)?;
        let normalized_pre_ffn = rms(&mixer_residual, &block.pre_ffn_norm, block.epsilon)?;
        let t3 = std::time::Instant::now();
        let ffn = block.ffn.forward(source, &normalized_pre_ffn)?;
        if probe {
            PROBE_MIXER.fetch_add(
                (t2 - t1).as_micros() as u64,
                std::sync::atomic::Ordering::Relaxed,
            );
            PROBE_FFN.fetch_add(
                (t2.elapsed()).as_micros() as u64,
                std::sync::atomic::Ordering::Relaxed,
            );
            let _ = t0;
            let _ = t3;
        }
        let values = add(&mixer_residual, &ffn)?;
        Ok(ProposedBlock {
            output: BlockOutput {
                normalized_input,
                core,
                pre_output,
                mixer,
                mixer_residual,
                normalized_pre_ffn,
                ffn,
                values,
            },
            commit,
        })
    }
}

/// Immutable graph and static norms; every mutable buffer below belongs to a session.
pub struct PreparedBaseDecoder<'index, 'backend> {
    layers: Vec<PreparedDecoderBlock<'index, 'backend>>,
    final_norm: Vec<f32>,
    epsilon: f32,
    kv: KvType,
}

pub struct BaseDecoderSession<'session, 'index, 'backend> {
    layers: Vec<DecoderBlockSession<'session, 'index, 'backend>>,
    model: &'session PreparedBaseDecoder<'index, 'backend>,
    limit: usize,
}

pub struct BaseDecoderOutput {
    pub hidden: Vec<f32>,
    /// Request-owned layer diagnostics for the independently captured oracle.
    pub layers: Vec<BlockOutput>,
}

impl<'index, 'backend> PreparedBaseDecoder<'index, 'backend> {
    /// The caller authenticates that the index and source are the same artifact.
    /// Exactly base blocks 0..24 are bound; physical block 24 is never prepared.
    pub fn prepare_file_backed(
        index: &'index Index,
        source: &mut (impl Read + Seek),
        backend: &'backend dyn Backend,
        kv: KvType,
    ) -> Result<Self> {
        if index.architecture() != Some("qwen35") {
            return Err(Error::Shape("Qwen3.8 decoder requires qwen35 metadata"));
        }
        let epsilon = match index
            .metadata
            .get("qwen35.attention.layer_norm_rms_epsilon")
        {
            Some(Metadata::F32(x)) if x.is_finite() && *x > 0.0 => *x,
            _ => return Err(Error::Shape("Qwen3.8 decoder requires valid RMS epsilon")),
        };
        let final_norm = index
            .tensors
            .get("output_norm.weight")
            .filter(|t| t.shape() == [WIDTH as u64])
            .ok_or(Error::Shape("Qwen3.8 terminal norm missing or wrong shape"))?
            .read_rows(source, 0, 1)?
            .into_weights();
        let layers = (0..BASE_LAYERS)
            .map(|layer| {
                PreparedDecoderBlock::prepare(
                    index,
                    layer,
                    source,
                    backend,
                    ProjectionStorage::PackedOrFile,
                )
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Self {
            layers,
            final_norm,
            epsilon,
            kv,
        })
    }

    pub fn start(&self, limit: usize) -> Result<BaseDecoderSession<'_, 'index, 'backend>> {
        if !(1..=crate::packed_operators::MAX_TEXT_POSITIONS).contains(&limit) {
            return Err(Error::Request(
                "Qwen3.8 decoder context is outside the accepted range",
            ));
        }
        let layers = self
            .layers
            .iter()
            .map(|layer| layer.start_with_limit(limit, self.kv))
            .collect::<Result<Vec<_>>>()?;
        Ok(BaseDecoderSession {
            layers,
            model: self,
            limit,
        })
    }
}

impl BaseDecoderSession<'_, '_, '_> {
    pub fn len(&self) -> usize {
        self.layers[0].len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn positions(&self) -> Vec<usize> {
        self.layers.iter().map(DecoderBlockSession::len).collect()
    }

    pub fn recurrent_at(&self, layer: usize) -> Option<(&[f32], &[f32])> {
        match &self.layers.get(layer)?.mixer {
            MixerState::Delta(s) => Some((s.state(), s.history())),
            MixerState::Attention(_) => None,
        }
    }

    pub fn kv_at(&self, layer: usize, position: usize) -> Option<(Vec<f32>, Vec<f32>)> {
        match &self.layers.get(layer)?.mixer {
            MixerState::Attention(s) => s.kv_at(position),
            MixerState::Delta(_) => None,
        }
    }

    pub fn step_token(
        &mut self,
        source: &mut (impl Read + Seek),
        token: Token,
    ) -> Result<BaseDecoderOutput> {
        self.step_with(source, token, |_, output| Ok(output))
    }

    pub(crate) fn step_with<T, S: Read + Seek>(
        &mut self,
        source: &mut S,
        token: Token,
        finish: impl FnOnce(&mut S, BaseDecoderOutput) -> Result<T>,
    ) -> Result<T> {
        if self.len() >= self.limit {
            return Err(Error::Request("Qwen3.8 decoder context limit reached"));
        }
        let input = self.model.layers[0].embed(source, token)?;
        let mut layers = Vec::with_capacity(BASE_LAYERS as usize);
        let mut pending = Vec::with_capacity(BASE_LAYERS as usize);
        for layer in &mut self.layers {
            let current = layers
                .last()
                .map_or(input.as_slice(), |prior: &BlockOutput| {
                    prior.values.as_slice()
                });
            let ProposedBlock { output, commit } = layer.propose(source, current)?;
            layers.push(output);
            pending.push(commit);
        }
        let final_row = layers
            .last()
            .ok_or(Error::Shape("Qwen3.8 base decoder cannot be empty"))?;
        let hidden = rms(
            &final_row.values,
            &self.model.final_norm,
            self.model.epsilon,
        )?;
        let output = finish(source, BaseDecoderOutput { hidden, layers })?;
        for commit in pending {
            commit();
        }
        let steps = PROBE_STEPS.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
        if steps % 100 == 0 {
            let mixer = PROBE_MIXER.swap(0, std::sync::atomic::Ordering::Relaxed);
            let ffn = PROBE_FFN.swap(0, std::sync::atomic::Ordering::Relaxed);
            eprintln!("probe steps={steps} mixer_us={mixer} ffn_us={ffn}");
        }
        Ok(output)
    }
}

static PROBE_STEPS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static PROBE_MIXER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static PROBE_FFN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn add(a: &[f32], b: &[f32]) -> Result<Vec<f32>> {
    if a.len() != WIDTH || b.len() != WIDTH {
        return Err(Error::Shape("Qwen3.8 residual shape mismatch"));
    }
    let result: Vec<_> = a.iter().zip(b).map(|(x, y)| x + y).collect();
    if result.iter().any(|x| !x.is_finite()) {
        return Err(Error::InvalidLogits);
    }
    Ok(result)
}

fn rms(input: &[f32], gamma: &[f32], epsilon: f32) -> Result<Vec<f32>> {
    if input.len() != WIDTH || gamma.len() != WIDTH || input.iter().any(|x| !x.is_finite()) {
        return Err(Error::Request(
            "Qwen3.8 block expects a 2048-element finite hidden vector",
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decoder_admits_the_full_chat_context_at_session_start() {
        // Only exercise the start guard, without opening any weights.
        let decoder = PreparedBaseDecoder {
            layers: Vec::new(),
            final_norm: Vec::new(),
            epsilon: 1e-6,
            kv: KvType::Q4_0,
        };
        for limit in [1, 1024, 1025, 32_768] {
            assert_eq!(decoder.start(limit).unwrap().limit, limit);
        }
        for limit in [0, 32_769] {
            assert!(decoder.start(limit).is_err());
        }
    }
}
