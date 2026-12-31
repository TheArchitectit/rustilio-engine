// spec: product-core-06, product-core-07
//! Complete dense Qwen3.8 2B base decoder: 24 layers, never physical MTP block 24.
use std::io::{Read, Seek};

use crate::{
    Backend, Error, Result, Token,
    gguf::{Index, Kind, Metadata, TensorSpan},
    kv_cache::KvType,
    packed_operators::{
        AttentionSession, GatedDeltaSession, PreparedAttention, PreparedGatedDelta, Projection,
        ProjectionStorage, ProposedMixer, WeightSource, static_weights,
    },
    residency::PlacementSet,
};

pub(crate) const WIDTH: usize = 2048;
const FFN_WIDTH: usize = 6144;
pub(crate) const BASE_LAYERS: u32 = 24;
pub const QWEN35_VOCAB: u32 = 248_320;
/// Positions per batched-prefill weight pass; bounds the per-layer activation
/// buffers while keeping each weight tile read once per chunk, not per token.
const PREFILL_CHUNK: usize = 512;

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
        storage: ProjectionStorage<'_>,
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

    /// Batched dense pass: the three FFN projections are reduced against each
    /// read weight tile for the whole block instead of one position at a time.
    fn forward_batch(
        &self,
        source: &mut (impl Read + Seek),
        inputs: &[&[f32]],
    ) -> Result<Vec<Vec<f32>>> {
        let mut source: Option<&mut dyn WeightSource> = Some(source);
        let gates = self.gate.apply_batch(inputs, &mut source)?;
        let ups = self.up.apply_batch(inputs, &mut source)?;
        let hidden: Vec<Vec<f32>> = gates
            .into_iter()
            .zip(ups)
            .map(|(gate, up)| {
                gate.into_iter()
                    .zip(up)
                    .map(|(g, u)| g * (1.0 / (1.0 + (-g).exp())) * u)
                    .collect()
            })
            .collect();
        let refs: Vec<&[f32]> = hidden.iter().map(|row| row.as_slice()).collect();
        self.down.apply_batch(&refs, &mut source)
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
        storage: ProjectionStorage<'_>,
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

    /// Per-request state this block's mixer owns.
    pub fn alloc_bytes(&self) -> usize {
        match &self.mixer {
            MixerState::Delta(s) => s.alloc_bytes(),
            MixerState::Attention(s) => s.alloc_bytes(),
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
        let normalized_input = rms(input, &block.input_norm, block.epsilon)?;
        let ProposedMixer {
            output: mixer,
            core,
            pre_output,
            commit,
        } = match &mut self.mixer {
            MixerState::Delta(s) => s.propose(&normalized_input, Some(source))?,
            MixerState::Attention(s) => s.propose(&normalized_input, Some(source))?,
        };
        let mixer_residual = add(input, &mixer)?;
        let normalized_pre_ffn = rms(&mixer_residual, &block.pre_ffn_norm, block.epsilon)?;
        let ffn = block.ffn.forward(source, &normalized_pre_ffn)?;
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

    /// Evaluate every supplied position through this block: one batched mixer
    /// pass, then one batched dense pass. The mixer state advances one position
    /// at a time, so the outputs equal the token-at-a-time path.
    pub fn prefill_batch(
        &mut self,
        source: &mut (impl Read + Seek),
        inputs: &[&[f32]],
    ) -> Result<Vec<Vec<f32>>> {
        let block = self.block;
        let mut normalized = Vec::with_capacity(inputs.len());
        for input in inputs {
            normalized.push(rms(input, &block.input_norm, block.epsilon)?);
        }
        let normed: Vec<&[f32]> = normalized.iter().map(|row| row.as_slice()).collect();
        let mixers = match &mut self.mixer {
            MixerState::Delta(session) => session.step_batch(&normed, Some(&mut *source))?,
            MixerState::Attention(session) => session.step_batch(&normed, Some(&mut *source))?,
        };
        let mut residuals = Vec::with_capacity(inputs.len());
        let mut pre_ffn = Vec::with_capacity(inputs.len());
        for (input, mixer) in inputs.iter().zip(&mixers) {
            let residual = add(input, mixer.as_slice())?;
            pre_ffn.push(rms(&residual, &block.pre_ffn_norm, block.epsilon)?);
            residuals.push(residual);
        }
        let normed_ffn: Vec<&[f32]> = pre_ffn.iter().map(|row| row.as_slice()).collect();
        let ffn = block.ffn.forward_batch(source, &normed_ffn)?;
        let mut outputs = Vec::with_capacity(inputs.len());
        for (residual, row) in residuals.into_iter().zip(ffn) {
            outputs.push(add(&residual, &row)?);
        }
        Ok(outputs)
    }
}

/// Immutable graph and static norms; every mutable buffer below belongs to a session.
pub struct PreparedBaseDecoder<'index, 'backend> {
    layers: Vec<PreparedDecoderBlock<'index, 'backend>>,
    final_norm: Vec<f32>,
    epsilon: f32,
    kv: KvType,
    backend: &'backend dyn Backend,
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

/// The weight bytes this index puts on the device once it is prepared on a
/// backend that retains packed Q6_K, read off the tensor table alone.
///
/// It is the sum of [`retainable_weights`], the set the placement derivation
/// fills to the declared budget, and a backend that answers `false` places
/// none of it.
pub fn device_weights_bytes(index: &Index, retains_packed_q6k: bool) -> u64 {
    if !retains_packed_q6k {
        return 0;
    }
    retainable_weights(index)
        .into_iter()
        .fold(0u64, |total, (_, bytes)| total.saturating_add(bytes))
}

/// The tensors a prepared base graph can keep on a device, one entry per Q6_K
/// tensor of base blocks `0..BASE_LAYERS` plus the tied head, in index order
/// with the tied head last. The placement fill applies its own order.
///
/// Outside the set, each for a reason: physical block 24 (the MTP block, never
/// prepared), the F32 tensors (`static_weights` reads norms, `ssm_conv1d`,
/// `ssm_a` and `ssm_dt.bias` into host vectors), and the KV cache (host-side
/// blocks, never uploaded). Per-call scratch is not a weight byte and is
/// declared separately by the plan.
pub fn retainable_weights(index: &Index) -> Vec<(&str, u64)> {
    let base_blocks = index.tensors.iter().filter_map(|(name, span)| {
        let layer: u32 = name.strip_prefix("blk.")?.split_once('.')?.0.parse().ok()?;
        (layer < BASE_LAYERS && span.kind() == Kind::Q6K).then_some((name.as_str(), span.nbytes()))
    });
    let tied_head = index
        .tensors
        .get("token_embd.weight")
        .filter(|span| span.kind() == Kind::Q6K)
        .map_or(Vec::new(), |span| {
            vec![("token_embd.weight", span.nbytes())]
        });
    base_blocks.chain(tied_head).collect()
}

/// The placement the prepared graph loads under: the retainable set filled to
/// `budget_bytes` widest first. A backend that cannot retain packed Q6_K keeps
/// no weight row, so its device budget is zero and every retainable tensor is
/// placed on the RAM tier: the run streams the whole artifact through the
/// indexed source instead of failing each projection with "not placed by the
/// declared set", which would name the wrong cause. Derived from the index
/// alone, before any weight byte is read, so the printed plan and the loader
/// read one declaration.
pub fn device_placement(
    index: &Index,
    retains_packed_q6k: bool,
    budget_bytes: Option<u64>,
) -> PlacementSet {
    let budget = match (retains_packed_q6k, budget_bytes) {
        (false, _) => 0,
        (true, Some(bytes)) => bytes,
        (true, None) => u64::MAX,
    };
    PlacementSet::admit_within(&retainable_weights(index), budget)
}

impl<'index, 'backend> PreparedBaseDecoder<'index, 'backend> {
    /// The caller authenticates that the index and source are the same artifact.
    /// Exactly base blocks 0..24 are bound; physical block 24 is never prepared.
    /// The placement is the one the caller derived, so every streamed tensor
    /// reads through the source the sessions already hold.
    pub fn prepare_file_backed_placed(
        index: &'index Index,
        source: &mut (impl Read + Seek),
        backend: &'backend dyn Backend,
        kv: KvType,
        placement: &PlacementSet,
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
                    ProjectionStorage::Placed(placement),
                )
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Self {
            layers,
            final_norm,
            epsilon,
            kv,
            backend,
        })
    }

    /// The caller authenticates that the index and source are the same artifact.
    /// Exactly base blocks 0..24 are bound; physical block 24 is never prepared.
    pub fn prepare_file_backed(
        index: &'index Index,
        source: &mut (impl Read + Seek),
        backend: &'backend dyn Backend,
        kv: KvType,
    ) -> Result<Self> {
        let placement = device_placement(
            index,
            backend.prepares_packed_q6k(),
            crate::residency::placement::declared_device_budget()
                .map_err(|error| Error::Backend(error.to_string()))?,
        );
        Self::prepare_file_backed_placed(index, source, backend, kv, &placement)
    }

    /// The backend the decoder streams its tiles through.
    pub fn backend(&self) -> &'backend dyn Backend {
        self.backend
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

impl<'index, 'backend> BaseDecoderSession<'_, 'index, 'backend> {
    pub fn len(&self) -> usize {
        self.layers[0].len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn positions(&self) -> Vec<usize> {
        self.layers.iter().map(DecoderBlockSession::len).collect()
    }

    /// Bytes of per-request state the whole session allocated, over every
    /// layer's mixer. The model weights are not in it: they were prepared once.
    pub fn alloc_bytes(&self) -> usize {
        self.layers
            .iter()
            .map(DecoderBlockSession::alloc_bytes)
            .sum()
    }

    /// The backend this decoder was prepared with, so a caller can read the
    /// counters around one request instead of the whole process.
    pub fn backend(&self) -> &'backend dyn Backend {
        self.model.backend()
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
        Ok(output)
    }

    /// Batched prompt prefill over the whole base graph: within each bounded
    /// chunk the layers are evaluated block-wise, so each streams its weights
    /// once per chunk instead of once per token, while the mixer state advances
    /// one position at a time across chunks so decode continues identically to
    /// the token-at-a-time path. Chunking bounds the per-layer activation
    /// buffers to `PREFILL_CHUNK` positions. Only the final hidden row is
    /// returned.
    pub fn prefill_batch(
        &mut self,
        source: &mut (impl Read + Seek),
        tokens: &[Token],
    ) -> Result<Vec<f32>> {
        if tokens.is_empty() {
            return Err(Error::Request("Qwen3.8 prefill requires a nonempty prompt"));
        }
        if self.len() + tokens.len() > self.limit {
            return Err(Error::Request("Qwen3.8 decoder context limit reached"));
        }
        let mut final_hidden = Vec::new();
        for chunk in tokens.chunks(PREFILL_CHUNK) {
            let mut hidden = Vec::with_capacity(chunk.len());
            for &token in chunk {
                hidden.push(self.model.layers[0].embed(&mut *source, token)?);
            }
            for layer in &mut self.layers {
                let rows: Vec<&[f32]> = hidden.iter().map(|row| row.as_slice()).collect();
                hidden = layer.prefill_batch(&mut *source, &rows)?;
            }
            final_hidden = hidden
                .pop()
                .ok_or(Error::Shape("Qwen3.8 base decoder cannot be empty"))?;
        }
        rms(&final_hidden, &self.model.final_norm, self.model.epsilon)
    }
}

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
            backend: &crate::Cpu,
        };
        for limit in [1, 1024, 1025, 32_768] {
            assert_eq!(decoder.start(limit).unwrap().limit, limit);
        }
        for limit in [0, 32_769] {
            assert!(decoder.start(limit).is_err());
        }
    }
}
