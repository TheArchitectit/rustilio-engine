// spec: qwen36-decoder-block-01, qwen36-file-backed-01, qwen36-four-block-stack-01, qwen36-streamed-base-01
//! Complete block 0 and verified four-layer prefix of the pinned packed Qwen3.6 text layout.
use std::io::{Read, Seek};

use crate::{
    Backend, Cpu, Error, Result, Token,
    gguf::{Index, Metadata, TensorSpan},
    qwen36::{BlockMoe, MoeOutput},
    qwen36_operators::{
        AttentionSession, GatedDeltaSession, PreparedAttention, PreparedGatedDelta,
        ProjectionStorage, ProposedMixer, static_weights,
    },
};

const WIDTH: usize = 2048;
const INPUT_VOCAB: u64 = 248_320;

pub struct PreparedDecoderBlock<'index, 'backend> {
    embedding: &'index TensorSpan,
    input_norm: Vec<f32>,
    pre_moe_norm: Vec<f32>,
    epsilon: f32,
    mixer: Mixer<'backend>,
    moe: BlockMoe<'index>,
    backend: &'backend dyn Backend,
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
        Self::prepare(index, 0, file, backend, ProjectionStorage::Resident)
    }

    fn prepare(
        index: &'index Index,
        layer: u32,
        file: &mut (impl Read + Seek),
        backend: &'backend dyn Backend,
        storage: ProjectionStorage,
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
        let moe = BlockMoe::bind(index, layer)?;
        let mixer = if (layer + 1).is_multiple_of(4) {
            Mixer::Attention(PreparedAttention::prepare_with_storage(
                index, layer, file, backend, storage,
            )?)
        } else {
            Mixer::Delta(PreparedGatedDelta::prepare_with_storage(
                index, layer, file, backend, storage,
            )?)
        };
        let input_norm = static_weights(index, layer, "attn_norm.weight", &[WIDTH as u64], file)?;
        let pre_moe_norm = static_weights(
            index,
            layer,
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
        // Public block preparation is recurrent block 0. Both implementations
        // also accept the fixed valid cap used here.
        self.start_with_limit(1024)
            .expect("fixed valid Qwen3.6 cache limit")
    }

    fn start_with_limit(&self, limit: usize) -> Result<DecoderBlockSession<'_, 'index, 'backend>> {
        let mixer = match &self.mixer {
            Mixer::Delta(m) => MixerState::Delta(m.start()),
            Mixer::Attention(m) => MixerState::Attention(m.start(limit)?),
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
    pub fn recurrent_state(&self) -> &[f32] {
        match &self.mixer {
            MixerState::Delta(s) => s.state(),
            MixerState::Attention(_) => &[],
        }
    }
    pub fn convolution_history(&self) -> &[f32] {
        match &self.mixer {
            MixerState::Delta(s) => s.history(),
            MixerState::Attention(_) => &[],
        }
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
        let ProposedBlock { output, commit } = self.propose(file, input)?;
        commit();
        Ok(output)
    }

    fn propose(
        &mut self,
        file: &mut (impl Read + Seek),
        input: &[f32],
    ) -> Result<ProposedBlock<'_>> {
        let block = self.block;
        let normalized_input = rms(input, &block.input_norm, block.epsilon)?;
        let ProposedMixer {
            output: mixer,
            commit,
        } = match &mut self.mixer {
            MixerState::Delta(s) => s.propose(&normalized_input, Some(file))?,
            MixerState::Attention(s) => s.propose(&normalized_input, Some(file))?,
        };
        let mixer_residual = add(input, &mixer)?;
        let normalized_pre_moe = rms(&mixer_residual, &block.pre_moe_norm, block.epsilon)?;
        let moe = block
            .moe
            .forward(file, block.backend, &normalized_pre_moe)?;
        let values = add(&mixer_residual, &moe.values)?;
        Ok(ProposedBlock {
            output: BlockOutput {
                normalized_input,
                mixer,
                mixer_residual,
                normalized_pre_moe,
                moe,
                values,
            },
            commit,
        })
    }
}

/// First four complete blocks only: three recurrent layers, then full attention.
pub struct PreparedDecoderStack<'i, 'b> {
    blocks: [PreparedDecoderBlock<'i, 'b>; 4],
}

pub struct DecoderStackSession<'s, 'i, 'b> {
    blocks: [DecoderBlockSession<'s, 'i, 'b>; 4],
    limit: usize,
}

impl<'i, 'b> PreparedDecoderStack<'i, 'b> {
    pub fn prepare(
        index: &'i Index,
        file: &mut (impl Read + Seek),
        backend: &'b dyn Backend,
    ) -> Result<Self> {
        Self::prepare_mode(index, file, backend, ProjectionStorage::Resident)
    }
    fn prepare_mode(
        index: &'i Index,
        file: &mut (impl Read + Seek),
        backend: &'b dyn Backend,
        storage: ProjectionStorage,
    ) -> Result<Self> {
        Ok(Self {
            blocks: [
                PreparedDecoderBlock::prepare(index, 0, file, backend, storage)?,
                PreparedDecoderBlock::prepare(index, 1, file, backend, storage)?,
                PreparedDecoderBlock::prepare(index, 2, file, backend, storage)?,
                PreparedDecoderBlock::prepare(index, 3, file, backend, storage)?,
            ],
        })
    }
    pub fn start(&self, limit: usize) -> Result<DecoderStackSession<'_, 'i, 'b>> {
        let [a, b, c, d] = &self.blocks;
        // Check the cap before constructing three large recurrent session buffers.
        let d = d.start_with_limit(limit)?;
        Ok(DecoderStackSession {
            blocks: [
                a.start_with_limit(limit)?,
                b.start_with_limit(limit)?,
                c.start_with_limit(limit)?,
                d,
            ],
            limit,
        })
    }
}

impl<'i> PreparedDecoderStack<'i, 'static> {
    /// The supplied seekable source for preparation and stepping must be the
    /// same checked packed object used to produce this index. Only small
    /// per-layer static weights are read during this preparation.
    pub fn prepare_file_backed_cpu(
        index: &'i Index,
        file: &mut (impl Read + Seek),
    ) -> Result<Self> {
        Self::prepare_mode(index, file, &Cpu, ProjectionStorage::FileBacked)
    }
}

impl DecoderStackSession<'_, '_, '_> {
    pub fn len(&self) -> usize {
        self.blocks[0].len()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn positions(&self) -> [usize; 4] {
        std::array::from_fn(|i| self.blocks[i].len())
    }

    pub fn recurrent_at(&self, layer: usize) -> Option<(&[f32], &[f32])> {
        match &self.blocks.get(layer)?.mixer {
            MixerState::Delta(s) => Some((s.state(), s.history())),
            MixerState::Attention(_) => None,
        }
    }
    pub fn kv_at(&self, position: usize) -> Option<(&[f32], &[f32])> {
        match &self.blocks[3].mixer {
            MixerState::Attention(s) => s.kv_at(position),
            MixerState::Delta(_) => None,
        }
    }

    pub fn step_token(
        &mut self,
        file: &mut (impl Read + Seek),
        token: Token,
    ) -> Result<[BlockOutput; 4]> {
        if self.len() >= self.limit {
            return Err(Error::Request("Qwen3.6 prefix context limit reached"));
        }
        let input = self.blocks[0].block.embed(file, token)?;
        let [a, b, c, d] = &mut self.blocks;
        let p0 = a.propose(file, &input)?;
        let p1 = b.propose(file, &p0.output.values)?;
        let p2 = c.propose(file, &p1.output.values)?;
        let p3 = d.propose(file, &p2.output.values)?;
        // Nothing was written to any session before this point. These are
        // private, non-fallible state installs, each bound to its own session.
        Ok([p0, p1, p2, p3].map(|ProposedBlock { output, commit }| {
            commit();
            output
        }))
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

/// Full 40-layer base decoder only. Output is final normalized hidden state,
/// before the language-model head. Large weights stay in the indexed file.
pub struct PreparedBaseDecoder<'i> {
    layers: Vec<PreparedDecoderBlock<'i, 'static>>,
    final_norm: Vec<f32>,
    epsilon: f32,
}

pub struct BaseDecoderSession<'s, 'i> {
    layers: Vec<DecoderBlockSession<'s, 'i, 'static>>,
    model: &'s PreparedBaseDecoder<'i>,
    limit: usize,
}

pub struct BaseDecoderOutput {
    pub layers: Vec<BlockOutput>,
    pub hidden: Vec<f32>,
}

impl<'i> PreparedBaseDecoder<'i> {
    /// Index and subsequent reads must refer to the same packed object; the
    /// caller is responsible for source identity. The GGUF MTP layer is not read.
    pub fn prepare_file_backed_cpu(
        index: &'i Index,
        source: &mut (impl Read + Seek),
    ) -> Result<Self> {
        let plan = crate::qwen36_memory::inspect(index)?;
        let epsilon = match index
            .metadata
            .get("qwen35moe.attention.layer_norm_rms_epsilon")
        {
            Some(Metadata::F32(x)) if x.is_finite() && *x > 0.0 => *x,
            _ => {
                return Err(Error::Shape(
                    "Qwen3.6 base decoder requires valid RMS epsilon",
                ));
            }
        };
        let final_norm = index
            .tensors
            .get("output_norm.weight")
            .filter(|t| t.shape() == [WIDTH as u64])
            .ok_or(Error::Shape(
                "Qwen3.6 terminal RMS norm missing or wrong shape",
            ))?
            .read_rows(source, 0, 1)?
            .into_weights();
        let layers = (0..plan.all_base_dense_mixers.layers)
            .map(|l| {
                PreparedDecoderBlock::prepare(index, l, source, &Cpu, ProjectionStorage::FileBacked)
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Self {
            layers,
            final_norm,
            epsilon,
        })
    }

    /// Bounded reference path, not the checkpoint's maximum context length.
    pub fn start(&self, limit: usize) -> Result<BaseDecoderSession<'_, 'i>> {
        if !(1..=1024).contains(&limit) {
            return Err(Error::Request(
                "Qwen3.6 base decoder context must be 1 to 1024",
            ));
        }
        let layers = self
            .layers
            .iter()
            .map(|layer| layer.start_with_limit(limit))
            .collect::<Result<Vec<_>>>()?;
        Ok(BaseDecoderSession {
            layers,
            model: self,
            limit,
        })
    }
}

impl BaseDecoderSession<'_, '_> {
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
    pub fn kv_at(&self, layer: usize, position: usize) -> Option<(&[f32], &[f32])> {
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
            return Err(Error::Request("Qwen3.6 base decoder context limit reached"));
        }
        let input = self.model.layers[0].embed(source, token)?;
        let count = self.layers.len();
        let mut layers: Vec<BlockOutput> = Vec::with_capacity(count);
        let mut pending = Vec::with_capacity(count);
        for layer in &mut self.layers {
            let current = layers
                .last()
                .map_or(input.as_slice(), |prior| prior.values.as_slice());
            let ProposedBlock { output, commit } = layer.propose(source, current)?;
            layers.push(output);
            pending.push(commit);
        }
        let final_row = layers
            .last()
            .ok_or(Error::Shape("Qwen3.6 base decoder cannot be empty"))?;
        let hidden = rms(
            &final_row.values,
            &self.model.final_norm,
            self.model.epsilon,
        )?;
        let output = finish(source, BaseDecoderOutput { layers, hidden })?;
        // Pending closures hold private destinations. Dropping them on an
        // earlier error untouched is the rollback; none commits before RMS.
        for f in pending {
            f();
        }
        Ok(output)
    }
}
