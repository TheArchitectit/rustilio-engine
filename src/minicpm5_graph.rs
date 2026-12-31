// spec: minicpm5-packed-moe-03
//! Identity-gated CPU graph for the pinned MiniCPM5-15B-A2.5B publisher GGUF.
//!
//! One prepared graph covers all 28 blocks: gated self-attention on every
//! block, a dense FFN on block 0, routed-plus-shared MoE on blocks 1..28,
//! the terminal norm and the untied output head. Greedy decoding is the shared
//! runtime's deterministic rule. This is a bring-up reference surface: it makes
//! no throughput or quality claim.
use crate::{
    Backend, Error, Generation, ModelSession, ModelSpec, PreparedModel, Result, Runtime, Token,
    gguf::{Index, Metadata, TensorSpan},
    minicpm5::{PackedMoe, project},
    residency::{CacheStats, CachedReader, RangeCache},
};
use std::cell::RefCell;
use std::io::{Read, Seek};
use std::rc::Rc;

/// Bytes of the pinned publisher artifact (`MiniCPM5-15B-A2.5B-Q4_K_M.gguf`).
pub const PACK_BYTES: u64 = 9_115_883_936;
/// LFS SHA-256 of the pinned publisher artifact, from the PT-0022 evidence.
pub const PACK_SHA256: &str = "658e7b698a9ad0a7bd061b9a676a48c5c6acc0cf8bb98e327d6b3c8b306cf523";
/// Publisher repository commit the pack was pinned at (PT-0022 evidence).
pub const REPOSITORY_COMMIT: &str = "b88a7997e986940c7c55bb6f584ff73d2322ae66";
/// Vocabulary rows the pack declares (`tokenizer.ggml.tokens` length).
pub const VOCAB: u32 = 130_560;

const HIDDEN: usize = 2048;
const QUERY_WIDTH: usize = 4096;
const KV_WIDTH: usize = 256;
const HEAD_DIM: usize = 128;
const QUERY_HEADS: usize = 32;
const KV_HEADS: usize = 2;
const DENSE_WIDTH: usize = 8192;
const BASE_LAYERS: u32 = 28;
/// Positions the host f32 key/value session holds. The pack trains to 524288;
/// this bring-up reference bounds the cache so a CPU session stays modest.
pub const MAX_POSITIONS: usize = 16_384;

fn bad(message: impl std::fmt::Display) -> Error {
    Error::Backend(format!("MiniCPM5 graph: {message}"))
}

/// The measured identity of one publisher artifact: byte count and whole-file
/// SHA-256. A graph binds only after this record matches the pinned PT-0022 one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identity {
    pub bytes: u64,
    pub sha256: String,
}

impl Identity {
    /// Stream the artifact once and record its byte count and SHA-256. Nothing is
    /// read into memory beyond one chunk, so the 9.1 GB pack never has to fit.
    pub fn measure(path: &std::path::Path) -> Result<Self> {
        use sha2::{Digest, Sha256};
        let file = std::fs::File::open(path)
            .map_err(|e| bad(format_args!("cannot open the pinned pack: {e}")))?;
        let bytes = file
            .metadata()
            .map_err(|e| bad(format_args!("cannot stat the pinned pack: {e}")))?
            .len();
        let mut reader = std::io::BufReader::with_capacity(1 << 20, file);
        let mut hasher = Sha256::new();
        let mut chunk = vec![0u8; 1 << 20];
        loop {
            let read = reader
                .read(&mut chunk)
                .map_err(|e| bad(format_args!("cannot read the pinned pack: {e}")))?;
            if read == 0 {
                break;
            }
            hasher.update(&chunk[..read]);
        }
        let sha256 = format!("{:x}", hasher.finalize());
        Ok(Self { bytes, sha256 })
    }

    /// Refuse unless the measured identity is exactly the PT-0022 pin.
    pub fn require_pinned(self) -> Result<Self> {
        if self.bytes != PACK_BYTES {
            return Err(Error::Request(
                "MiniCPM5 pack byte count does not match the pinned publisher GGUF",
            ));
        }
        if self.sha256 != PACK_SHA256 {
            return Err(Error::Request(
                "MiniCPM5 pack SHA-256 does not match the pinned publisher GGUF",
            ));
        }
        Ok(self)
    }
}

/// Verify a pack path against the pinned identity before any graph binds.
pub fn verify_identity(path: &std::path::Path) -> Result<Identity> {
    Identity::measure(path)?.require_pinned()
}

struct Linear<'index, 'backend> {
    span: &'index TensorSpan,
    rows: u32,
    backend: &'backend dyn Backend,
}

impl Linear<'_, '_> {
    fn new<'s, 'b>(span: &'s TensorSpan, backend: &'b dyn Backend) -> Result<Linear<'s, 'b>> {
        let rows = u32::try_from(*span.shape().get(1).ok_or(Error::Shape(
            "MiniCPM5 projection tensor is not two dimensional",
        ))?)
        .map_err(|_| Error::Shape("MiniCPM5 projection row count overflows"))?;
        Ok(Linear {
            span,
            rows,
            backend,
        })
    }

    fn apply(&self, source: &mut (impl Read + Seek), input: &[f32]) -> Result<Vec<f32>> {
        project(self.span, source, 0, self.rows, self.backend, input)
    }
}

enum FeedForward<'index, 'backend> {
    Dense {
        gate: Linear<'index, 'backend>,
        up: Linear<'index, 'backend>,
        down: Linear<'index, 'backend>,
    },
    Moe(PackedMoe<'index>),
}

struct LayerGraph<'index, 'backend> {
    attn_norm: Vec<f32>,
    ffn_norm: Vec<f32>,
    query: Linear<'index, 'backend>,
    key: Linear<'index, 'backend>,
    value: Linear<'index, 'backend>,
    attention_gate: Linear<'index, 'backend>,
    output: Linear<'index, 'backend>,
    ffn: FeedForward<'index, 'backend>,
}

struct LayerCache {
    keys: Vec<f32>,
    values: Vec<f32>,
    len: usize,
}

impl LayerCache {
    fn new() -> Self {
        Self {
            keys: Vec::new(),
            values: Vec::new(),
            len: 0,
        }
    }
}

/// One prepared MiniCPM5 graph. Owns static norm rows and backend-bound
/// projections; every mutable key/value buffer belongs to a session.
pub struct PreparedMiniCpm5<'index, 'backend> {
    layers: Vec<LayerGraph<'index, 'backend>>,
    embedding: &'index TensorSpan,
    final_norm: Vec<f32>,
    head: &'index TensorSpan,
    epsilon: f32,
    rope_base: f32,
    spec: ModelSpec,
    artifact: std::path::PathBuf,
    /// The tiered cache every session source of this graph reads through, the
    /// same `RangeCache` type the Qwen paths report.
    cache: Rc<RefCell<RangeCache>>,
}

/// Open the pin through the shared tiered cache: one view per session, counted
/// in the same RAM/SSD counters as every other adapter.
pub fn cached_source(
    artifact: &std::path::Path,
    cache: &Rc<RefCell<RangeCache>>,
) -> Result<CachedReader<std::fs::File>> {
    let file = std::fs::File::open(artifact)
        .map_err(|e| bad(format_args!("cannot reopen the pinned pack: {e}")))?;
    CachedReader::new(file, Rc::clone(cache))
        .map_err(|e| bad(format_args!("cannot open the cached pack view: {e}")))
}

impl<'index, 'backend> PreparedMiniCpm5<'index, 'backend> {
    /// Bind the full graph from a checked index of the pinned pack. The caller
    /// authenticates the artifact through [`verify_identity`] first; this also
    /// cross-checks the declared architecture and byte count. Session reads use
    /// a private tiered cache sized from the environment; pass a cache to
    /// [`Self::prepare_with_cache`] to share one handle.
    pub fn prepare(
        index: &'index Index,
        artifact: &std::path::Path,
        source: &mut (impl Read + Seek),
        backend: &'backend dyn Backend,
        max_context: usize,
    ) -> Result<Self> {
        Self::prepare_with_cache(
            index,
            artifact,
            source,
            backend,
            max_context,
            Rc::new(RefCell::new(RangeCache::from_env())),
        )
    }

    /// Prepare against a caller-owned tiered cache. Two adapters handed the same
    /// `Rc` report one set of RAM/SSD counters.
    pub fn prepare_with_cache(
        index: &'index Index,
        artifact: &std::path::Path,
        source: &mut (impl Read + Seek),
        backend: &'backend dyn Backend,
        max_context: usize,
        cache: Rc<RefCell<RangeCache>>,
    ) -> Result<Self> {
        if index.architecture() != Some("minicpm5_moe") {
            return Err(Error::Shape(
                "MiniCPM5 graph requires minicpm5_moe metadata",
            ));
        }
        if index.logical_bytes() != PACK_BYTES {
            return Err(Error::Shape(
                "MiniCPM5 index byte count differs from the pinned publisher GGUF",
            ));
        }
        if !(1..=MAX_POSITIONS).contains(&max_context) {
            return Err(Error::Request(
                "MiniCPM5 graph context is outside the accepted range",
            ));
        }
        let block_count = match index.metadata.get("minicpm5_moe.block_count") {
            Some(Metadata::U32(v)) if *v == BASE_LAYERS => *v,
            _ => return Err(Error::Shape("MiniCPM5 graph requires its 28 blocks")),
        };
        let epsilon = match index
            .metadata
            .get("minicpm5_moe.attention.layer_norm_rms_epsilon")
        {
            Some(Metadata::F32(x)) if x.is_finite() && *x > 0.0 => *x,
            _ => return Err(Error::Shape("MiniCPM5 graph requires a valid RMS epsilon")),
        };
        let rope_base = match index.metadata.get("minicpm5_moe.rope.freq_base") {
            Some(Metadata::F32(x)) if x.is_finite() && *x > 1.0 => *x,
            _ => return Err(Error::Shape("MiniCPM5 graph requires a valid rope base")),
        };
        let eos = match index.metadata.get("tokenizer.ggml.eos_token_id") {
            Some(Metadata::U32(id)) if *id < VOCAB => *id,
            _ => return Err(Error::Shape("MiniCPM5 pack has no valid EOS")),
        };
        let embedding = tensor(index, "token_embd.weight", &[HIDDEN as u64, VOCAB as u64])?;
        let head = tensor(index, "output.weight", &[HIDDEN as u64, VOCAB as u64])?;
        let final_norm = norm(index, &mut *source, "output_norm.weight")?;
        let mut layers = Vec::with_capacity(BASE_LAYERS as usize);
        for layer in 0..block_count {
            layers.push(bind_layer(index, layer, &mut *source, backend)?);
        }
        Ok(Self {
            layers,
            embedding,
            final_norm,
            head,
            epsilon,
            rope_base,
            spec: ModelSpec {
                vocab: VOCAB,
                eos,
                max_context,
            },
            artifact: artifact.to_path_buf(),
            cache,
        })
    }

    pub fn spec(&self) -> ModelSpec {
        self.spec
    }

    /// Cumulative tiered-residency counters: hits, misses, bytes and occupancy.
    pub fn residency_stats(&self) -> CacheStats {
        self.cache.borrow().stats()
    }

    pub fn start_session(&self) -> Result<Session<'_, 'index, 'backend>> {
        let source = cached_source(&self.artifact, &self.cache)?;
        Ok(Session {
            model: self,
            source,
            caches: (0..self.layers.len()).map(|_| LayerCache::new()).collect(),
        })
    }

    /// Deterministic greedy tokens on a pinned prompt through the shared runtime.
    pub fn generate(&self, prompt: &[Token], max_new: usize) -> Result<Generation> {
        Runtime::generate_prepared(self, prompt, max_new)
    }
}

impl<'index, 'backend> PreparedModel for PreparedMiniCpm5<'index, 'backend> {
    fn spec(&self) -> ModelSpec {
        self.spec
    }

    fn start(&self) -> Result<Box<dyn ModelSession + '_>> {
        Ok(Box::new(self.start_session()?))
    }
}

pub struct Session<'session, 'index, 'backend> {
    model: &'session PreparedMiniCpm5<'index, 'backend>,
    source: CachedReader<std::fs::File>,
    caches: Vec<LayerCache>,
}

impl Session<'_, '_, '_> {
    pub fn len(&self) -> usize {
        self.caches.first().map_or(0, |c| c.len)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn step(&mut self, token: Token) -> Result<Vec<f32>> {
        if token >= VOCAB {
            return Err(Error::Request("MiniCPM5 token outside packed vocabulary"));
        }
        let model = self.model;
        let position = self.len();
        if position >= model.spec.max_context {
            return Err(Error::Request("MiniCPM5 context limit reached"));
        }
        let source = &mut self.source;
        let mut hidden = model
            .embedding
            .read_rows(source, u64::from(token), 1)?
            .into_weights();
        if hidden.len() != HIDDEN {
            return Err(Error::Shape("MiniCPM5 embedding row has the wrong width"));
        }
        let caches = &mut self.caches;
        for (layer, cache) in model.layers.iter().zip(caches.iter_mut()) {
            let attended = attention(
                layer,
                cache,
                source,
                position,
                model.rope_base,
                model.epsilon,
                &hidden,
            )?;
            let mut residual = add(&hidden, &attended)?;
            let ffn_input = rms(&residual, &layer.ffn_norm, model.epsilon)?;
            let ffn = match &layer.ffn {
                FeedForward::Dense { gate, up, down } => {
                    let g = gate.apply(&mut *source, &ffn_input)?;
                    let u = up.apply(&mut *source, &ffn_input)?;
                    let activated = silu_mul(&g, &u)?;
                    down.apply(&mut *source, &activated)?
                }
                FeedForward::Moe(moe) => {
                    let out = moe.forward(&mut *source, layer_backend(layer), &ffn_input)?;
                    out.values
                }
            };
            residual = add(&residual, &ffn)?;
            hidden = residual;
        }
        let terminal = rms(&hidden, &model.final_norm, model.epsilon)?;
        // The head projects all vocabulary rows; the shared runtime selects the
        // greedy id and applies EOS.
        project(
            model.head,
            source,
            0,
            VOCAB,
            model_backend(model),
            &terminal,
        )
    }
}

impl ModelSession for Session<'_, '_, '_> {
    fn prefill(&mut self, prompt: &[Token]) -> Result<Vec<f32>> {
        if !self.is_empty() || prompt.is_empty() || prompt.len() > self.model.spec.max_context {
            return Err(Error::Request("invalid MiniCPM5 prefill phase or shape"));
        }
        let (&last, prefix) = prompt
            .split_last()
            .ok_or(Error::Request("empty MiniCPM5 prompt"))?;
        for &id in prefix {
            self.step(id)?;
        }
        self.step(last)
    }

    fn decode(&mut self, token: Token) -> Result<Vec<f32>> {
        if self.is_empty() {
            return Err(Error::Request(
                "MiniCPM5 decode requires successful prefill",
            ));
        }
        self.step(token)
    }
}

fn layer_backend<'a>(layer: &'a LayerGraph<'_, '_>) -> &'a dyn Backend {
    layer.query.backend
}

fn model_backend<'a, 'i, 'b>(model: &'a PreparedMiniCpm5<'i, 'b>) -> &'a dyn Backend {
    model.layers[0].query.backend
}

fn bind_layer<'index, 'backend>(
    index: &'index Index,
    layer: u32,
    source: &mut (impl Read + Seek),
    backend: &'backend dyn Backend,
) -> Result<LayerGraph<'index, 'backend>> {
    let prefix = format!("blk.{layer}.");
    let query = Linear::new(
        tensor(
            index,
            &format!("{prefix}attn_q.weight"),
            &[HIDDEN as u64, QUERY_WIDTH as u64],
        )?,
        backend,
    )?;
    let key = Linear::new(
        tensor(
            index,
            &format!("{prefix}attn_k.weight"),
            &[HIDDEN as u64, KV_WIDTH as u64],
        )?,
        backend,
    )?;
    let value = Linear::new(
        tensor(
            index,
            &format!("{prefix}attn_v.weight"),
            &[HIDDEN as u64, KV_WIDTH as u64],
        )?,
        backend,
    )?;
    let attention_gate = Linear::new(
        tensor(
            index,
            &format!("{prefix}attn_gate.weight"),
            &[HIDDEN as u64, QUERY_WIDTH as u64],
        )?,
        backend,
    )?;
    let output = Linear::new(
        tensor(
            index,
            &format!("{prefix}attn_output.weight"),
            &[QUERY_WIDTH as u64, HIDDEN as u64],
        )?,
        backend,
    )?;
    let ffn = if layer == 0 {
        FeedForward::Dense {
            gate: Linear::new(
                tensor(
                    index,
                    &format!("{prefix}ffn_gate.weight"),
                    &[HIDDEN as u64, DENSE_WIDTH as u64],
                )?,
                backend,
            )?,
            up: Linear::new(
                tensor(
                    index,
                    &format!("{prefix}ffn_up.weight"),
                    &[HIDDEN as u64, DENSE_WIDTH as u64],
                )?,
                backend,
            )?,
            down: Linear::new(
                tensor(
                    index,
                    &format!("{prefix}ffn_down.weight"),
                    &[DENSE_WIDTH as u64, HIDDEN as u64],
                )?,
                backend,
            )?,
        }
    } else {
        FeedForward::Moe(PackedMoe::bind(index, layer)?)
    };
    Ok(LayerGraph {
        attn_norm: norm(index, &mut *source, &format!("{prefix}attn_norm.weight"))?,
        ffn_norm: norm(index, &mut *source, &format!("{prefix}ffn_norm.weight"))?,
        query,
        key,
        value,
        attention_gate,
        output,
        ffn,
    })
}

fn tensor<'a>(index: &'a Index, name: &str, shape: &[u64]) -> Result<&'a TensorSpan> {
    match index.tensors.get(name) {
        Some(t) if t.shape() == shape => Ok(t),
        _ => Err(bad(format_args!("missing or mis-shaped tensor {name}"))),
    }
}

fn norm(index: &Index, source: &mut (impl Read + Seek), name: &str) -> Result<Vec<f32>> {
    let span = match index.tensors.get(name) {
        Some(t) if t.shape() == [HIDDEN as u64] => t,
        _ => return Err(bad(format_args!("missing or mis-shaped norm {name}"))),
    };
    let values = span.read_rows(source, 0, 1)?.into_weights();
    if values.len() != HIDDEN || values.iter().any(|v| !v.is_finite()) {
        return Err(bad(format_args!("invalid norm rows in {name}")));
    }
    Ok(values)
}

fn attention(
    layer: &LayerGraph<'_, '_>,
    cache: &mut LayerCache,
    source: &mut (impl Read + Seek),
    position: usize,
    rope_base: f32,
    epsilon: f32,
    hidden: &[f32],
) -> Result<Vec<f32>> {
    let normalized = rms(hidden, &layer.attn_norm, epsilon)?;
    let mut query = layer.query.apply(&mut *source, &normalized)?;
    let mut key = layer.key.apply(&mut *source, &normalized)?;
    let value = layer.value.apply(&mut *source, &normalized)?;
    let gate = layer.attention_gate.apply(&mut *source, &normalized)?;
    if query.len() != QUERY_WIDTH
        || key.len() != KV_WIDTH
        || value.len() != KV_WIDTH
        || gate.len() != QUERY_WIDTH
    {
        return Err(Error::Shape("MiniCPM5 attention projection width mismatch"));
    }
    rope(&mut query, QUERY_HEADS, position, rope_base);
    rope(&mut key, KV_HEADS, position, rope_base);
    cache.keys.extend_from_slice(&key);
    cache.values.extend_from_slice(&value);
    cache.len += 1;
    let mut attended = vec![0.0f32; QUERY_WIDTH];
    let scale = 1.0 / (HEAD_DIM as f32).sqrt();
    for head in 0..QUERY_HEADS {
        let kv_head = head * KV_HEADS / QUERY_HEADS;
        let q = &query[head * HEAD_DIM..(head + 1) * HEAD_DIM];
        let mut scores = Vec::with_capacity(cache.len);
        for step in 0..cache.len {
            let base = step * KV_WIDTH + kv_head * HEAD_DIM;
            let k = &cache.keys[base..base + HEAD_DIM];
            scores.push(dot(q, k) * scale);
        }
        softmax(&mut scores);
        let out = &mut attended[head * HEAD_DIM..(head + 1) * HEAD_DIM];
        for (step, weight) in scores.iter().enumerate() {
            let base = step * KV_WIDTH + kv_head * HEAD_DIM;
            let v = &cache.values[base..base + HEAD_DIM];
            for d in 0..HEAD_DIM {
                out[d] += weight * v[d];
            }
        }
    }
    for (o, g) in attended.iter_mut().zip(&gate) {
        *o *= sigmoid(*g);
    }
    if attended.iter().any(|v| !v.is_finite()) {
        return Err(Error::InvalidLogits);
    }
    layer.output.apply(&mut *source, &attended)
}

fn rope(vector: &mut [f32], heads: usize, position: usize, base: f32) {
    for head in 0..heads {
        let start = head * HEAD_DIM;
        for pair in 0..HEAD_DIM / 2 {
            let exponent = 2.0 * pair as f64 / HEAD_DIM as f64;
            let freq = (base as f64).powf(-exponent);
            let angle = position as f64 * freq;
            let (sin, cos) = angle.sin_cos();
            let x0 = f64::from(vector[start + 2 * pair]);
            let x1 = f64::from(vector[start + 2 * pair + 1]);
            vector[start + 2 * pair] = (x0 * cos - x1 * sin) as f32;
            vector[start + 2 * pair + 1] = (x0 * sin + x1 * cos) as f32;
        }
    }
}

fn softmax(scores: &mut [f32]) {
    let max = scores.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let mut sum = 0.0f32;
    for score in scores.iter_mut() {
        let e = (*score - max).exp();
        *score = e;
        sum += e;
    }
    if sum > 0.0 {
        for score in scores.iter_mut() {
            *score /= sum;
        }
    }
}

fn silu_mul(gate: &[f32], up: &[f32]) -> Result<Vec<f32>> {
    if gate.len() != up.len() {
        return Err(Error::Shape("MiniCPM5 dense FFN width mismatch"));
    }
    Ok(gate
        .iter()
        .zip(up)
        .map(|(&g, &u)| g * sigmoid(g) * u)
        .collect())
}

fn sigmoid(x: f32) -> f32 {
    if x < 0.0 {
        let e = x.exp();
        e / (1.0 + e)
    } else {
        1.0 / (1.0 + (-x).exp())
    }
}

fn dot(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

fn add(a: &[f32], b: &[f32]) -> Result<Vec<f32>> {
    if a.len() != b.len() {
        return Err(Error::Shape("MiniCPM5 residual shape mismatch"));
    }
    let result: Vec<_> = a.iter().zip(b).map(|(x, y)| x + y).collect();
    if result.iter().any(|x| !x.is_finite()) {
        return Err(Error::InvalidLogits);
    }
    Ok(result)
}

fn rms(input: &[f32], weight: &[f32], epsilon: f32) -> Result<Vec<f32>> {
    if input.len() != HIDDEN || weight.len() != HIDDEN || input.iter().any(|x| !x.is_finite()) {
        return Err(Error::Shape("MiniCPM5 norm expects a finite 2048 row"));
    }
    let mean = input.iter().map(|v| v * v).sum::<f32>() / (HIDDEN as f32);
    if !mean.is_finite() {
        return Err(Error::InvalidLogits);
    }
    let scale = (mean + epsilon).sqrt().recip();
    let result: Vec<_> = input
        .iter()
        .zip(weight)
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
    fn identity_refuses_any_deviation_from_the_pin() {
        let pinned = Identity {
            bytes: PACK_BYTES,
            sha256: PACK_SHA256.to_string(),
        };
        assert!(pinned.clone().require_pinned().is_ok());
        let wrong_bytes = Identity {
            bytes: PACK_BYTES + 1,
            sha256: PACK_SHA256.to_string(),
        };
        assert!(wrong_bytes.require_pinned().is_err());
        let wrong_sha = Identity {
            bytes: PACK_BYTES,
            sha256: "00".repeat(32),
        };
        assert!(wrong_sha.require_pinned().is_err());
    }

    #[test]
    fn rope_rotates_in_norm_preserving_pairs() {
        let mut row = vec![0.0f32; HEAD_DIM];
        row[0] = 1.0;
        let before = dot(&row, &row);
        rope(&mut row, 1, 7, 5_000_000.0);
        let after = dot(&row, &row);
        assert!((before - after).abs() < 1e-4, "{before} {after}");
        // The pair rotates, so the second element is no longer zero.
        assert!(row[1].abs() > 1e-6);
    }

    #[test]
    fn softmax_is_a_distribution() {
        let mut scores = vec![1.0, 2.0, 3.0, -1.0];
        softmax(&mut scores);
        let total: f32 = scores.iter().sum();
        assert!((total - 1.0).abs() < 1e-6, "{total}");
        assert!(scores.iter().all(|&s| s >= 0.0 && s.is_finite()));
    }

    #[test]
    fn rms_scales_by_root_mean_square() {
        let weight = vec![1.0f32; HIDDEN];
        let row = vec![2.0f32; HIDDEN];
        let out = rms(&row, &weight, 0.0).unwrap();
        // rms of a constant row 2.0 is 2.0, so every element scales to 1.0.
        for value in out {
            assert!((value - 1.0).abs() < 1e-5, "{value}");
        }
    }

    #[test]
    fn rms_rejects_a_nonfinite_row() {
        let weight = vec![1.0f32; HIDDEN];
        let mut row = vec![1.0f32; HIDDEN];
        row[0] = f32::NAN;
        assert!(rms(&row, &weight, 1e-6).is_err());
    }
}
