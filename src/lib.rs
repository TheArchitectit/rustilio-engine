// spec: qwen36-packed-text-chat-03
//! Shared greedy token runtime and a small FP32 backend contract.

pub mod async_ring;
pub mod bank_ceiling;
#[cfg(feature = "cuda")]
pub mod cuda;
#[cfg(all(feature = "cuda", target_os = "linux"))]
mod cuda_soname;
#[cfg(all(feature = "cuda", not(target_os = "linux")))]
compile_error!(
    "unsupported pairing: the `cuda` feature is supported only on target_os = \"linux\"; \
     `cuda_soname` and `nvrtc_compat` depend on glibc loader symbols (RTLD_NEXT, dlsym, dladdr)"
);
#[cfg(unix)]
pub mod artifact;
pub mod dense_text;
pub mod driver;
pub mod ffn_shard;
pub mod fixtures;
#[cfg(feature = "gguf")]
pub mod gguf;
#[cfg(unix)]
pub mod graph_state;
#[cfg(feature = "gguf")]
pub mod inkling2;
#[cfg(feature = "inkling2-tokenizer")]
pub mod inkling2_text_chat;
#[cfg(feature = "inkling2-tokenizer")]
pub mod inkling2_text_output;
#[cfg(feature = "inkling2-tokenizer")]
pub mod inkling2_tokenizer;
#[cfg(feature = "gguf")]
pub mod kv_cache;
#[cfg(feature = "local-chat-api")]
pub mod local_chat_api;
#[cfg(feature = "gguf")]
pub mod minicpm5;
#[cfg(feature = "local-chat-api")]
pub mod minicpm5_chat;
#[cfg(feature = "gguf")]
pub mod minicpm5_graph;
#[cfg(all(feature = "cuda", target_os = "linux"))]
mod nvrtc_compat;
pub mod oracle;
#[cfg(feature = "gguf")]
pub mod packed_decoder;
#[cfg(feature = "qwen-tokenizer")]
pub mod packed_generate;
pub mod pipeline;
pub mod quant_codecs;
#[cfg(feature = "gguf")]
pub mod qwen35_head;
#[cfg(feature = "gguf")]
pub use kv_cache::KvType;
#[cfg(feature = "qwen-tokenizer")]
pub mod chat_template;
#[cfg(feature = "gguf")]
pub mod packed_operators;
#[cfg(feature = "gguf")]
pub mod qwen36;
#[cfg(feature = "gguf")]
pub mod qwen36_block;
#[cfg(feature = "qwen-tokenizer")]
pub mod qwen36_generate;
#[cfg(feature = "gguf")]
pub mod qwen36_head;
#[cfg(feature = "gguf")]
pub mod qwen36_memory;
#[cfg(feature = "gguf")]
pub mod qwen36_operators;
#[cfg(feature = "qwen-tokenizer")]
pub mod qwen_chat;
#[cfg(feature = "qwen-tokenizer")]
pub mod qwen_tokenizer;
#[cfg(feature = "gguf")]
pub mod qwen_vocab;
pub mod residency;
pub mod shard_manifest;
#[cfg(feature = "smollm2")]
pub mod smollm2;
#[cfg(feature = "strata-native-index")]
pub mod strata_native_index;
#[cfg(feature = "local-chat-api")]
mod verified_pack;

use pipeline::{Pipeline, PreparedPipeline};

#[derive(Debug)]
pub enum Error {
    Shape(&'static str),
    Request(&'static str),
    InvalidLogits,
    Backend(String),
    Driver(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Shape(msg) => write!(out, "invalid shape: {msg}"),
            Self::Request(msg) => write!(out, "invalid request: {msg}"),
            Self::InvalidLogits => write!(out, "model returned invalid logits"),
            Self::Backend(msg) => write!(out, "{msg}"),
            Self::Driver(msg) => write!(out, "{msg}"),
        }
    }
}
impl std::error::Error for Error {}
pub type Result<T> = std::result::Result<T, Error>;

#[derive(Clone, Copy)]
pub struct Matrix<'a> {
    rows: u32,
    cols: u32,
    data: &'a [f32],
}

impl<'a> Matrix<'a> {
    pub fn new(rows: u32, cols: u32, data: &'a [f32]) -> Result<Self> {
        if rows == 0 || cols == 0 {
            return Err(Error::Shape("dimensions must be nonzero"));
        }
        // This also caps the grid and ensures a u32 kernel index cannot wrap.
        if rows > i32::MAX as u32 {
            return Err(Error::Shape("too many rows"));
        }
        if (rows as usize).checked_mul(cols as usize) != Some(data.len()) {
            return Err(Error::Shape("weight length must equal rows times columns"));
        }
        Ok(Self { rows, cols, data })
    }
    pub fn rows(self) -> u32 {
        self.rows
    }
    pub fn cols(self) -> u32 {
        self.cols
    }
    pub fn data(self) -> &'a [f32] {
        self.data
    }
    pub fn check_input(self, input: &[f32]) -> Result<()> {
        if input.len() != self.cols as usize {
            return Err(Error::Shape("input length must equal columns"));
        }
        Ok(())
    }
}

pub trait Backend {
    fn matvec(&self, weights: Matrix<'_>, input: &[f32]) -> Result<Vec<f32>>;

    /// Apply one weight matrix to several input vectors. A backend that
    /// uploads weights overrides this to transfer them once for the whole
    /// batch; the default reuses `matvec`.
    fn matvec_batch(&self, weights: Matrix<'_>, inputs: &[&[f32]]) -> Result<Vec<Vec<f32>>> {
        inputs.iter().map(|x| self.matvec(weights, x)).collect()
    }

    /// Whether this backend can consume GGML Q6_K rows with Q8_K activations.
    /// Unsupported backends retain their explicit FP32 projection path.
    fn supports_q6k_q8k(&self) -> bool {
        false
    }

    /// Whether preparation can retain Q6_K weights, distinct from per-call support.
    fn prepares_packed_q6k(&self) -> bool {
        false
    }

    fn matvec_q6k_q8k(
        &self,
        rows: u32,
        cols: u32,
        packed: &[u8],
        input: &[f32],
    ) -> Result<Vec<f32>> {
        let _ = (rows, cols, packed, input);
        Err(Error::Backend(
            "backend has no Q6_K x Q8_K projection".into(),
        ))
    }

    /// Batched Q6_K x Q8_K projection; same one-upload contract as
    /// `matvec_batch` for backends that transfer weights.
    fn matvec_q6k_q8k_batch(
        &self,
        rows: u32,
        cols: u32,
        packed: &[u8],
        inputs: &[&[f32]],
    ) -> Result<Vec<Vec<f32>>> {
        inputs
            .iter()
            .map(|x| self.matvec_q6k_q8k(rows, cols, packed, x))
            .collect()
    }

    /// Whether this backend scales an input element-wise by a stored `F32`
    /// vector, the form a norm weight takes. A backend without it is refused
    /// when the graph is prepared.
    fn supports_f32_vector(&self) -> bool {
        false
    }

    /// Scale `input` element-wise by a stored `F32` vector of the same length.
    /// Unsupported backends keep their explicit refusal.
    fn scale_f32_vector(&self, vector: &[f32], input: &[f32]) -> Result<Vec<f32>> {
        let _ = (vector, input);
        Err(Error::Backend("backend has no F32 vector kernel".into()))
    }

    /// The category of execution unit this backend provides. Declared operator
    /// capabilities are matched against this answer; the default keeps every
    /// existing implementor compiling unchanged.
    #[cfg(unix)]
    fn kind(&self) -> graph_state::BackendKind {
        graph_state::BackendKind::Host
    }

    /// Bind a checked pipeline to this backend. Native device backends can
    /// keep activation values across all its steps without host round trips.
    fn prepare_pipeline<'a>(
        &'a self,
        plan: Pipeline<'_>,
    ) -> Result<Box<dyn PreparedPipeline + 'a>> {
        pipeline::prepare_host(self, plan)
    }

    /// Upload packed Q6_K rows once and reduce against them on the backend.
    /// The default keeps the host streaming path.
    fn prepare_packed<'a>(
        &'a self,
        rows: u32,
        cols: u32,
        packed: &[u8],
    ) -> Result<Option<Box<dyn PreparedMatvec + 'a>>> {
        let _ = (rows, cols, packed);
        Ok(None)
    }

    /// Bind validated weights to this backend. The default owns a host copy;
    /// device backends can upload once and retain their native allocation.
    fn prepare_matvec<'a>(&'a self, weights: Matrix<'_>) -> Result<Box<dyn PreparedMatvec + 'a>> {
        Ok(Box::new(HostWeights {
            backend: self,
            rows: weights.rows(),
            cols: weights.cols(),
            data: weights.data().to_vec(),
        }))
    }
}

/// An immutable, backend-bound FP32 projection. Callers cannot feed it a
/// different device or context. Input vectors and output remain host values.
pub trait PreparedMatvec {
    fn shape(&self) -> (u32, u32);
    fn apply(&self, input: &[f32]) -> Result<Vec<f32>>;
}

struct HostWeights<'a, B: Backend + ?Sized> {
    backend: &'a B,
    rows: u32,
    cols: u32,
    data: Vec<f32>,
}

impl<B: Backend + ?Sized> PreparedMatvec for HostWeights<'_, B> {
    fn shape(&self) -> (u32, u32) {
        (self.rows, self.cols)
    }

    fn apply(&self, input: &[f32]) -> Result<Vec<f32>> {
        let weights = Matrix::new(self.rows, self.cols, &self.data)?;
        weights.check_input(input)?;
        self.backend.matvec(weights, input)
    }
}

#[derive(Default, Clone, Copy)]
pub struct Cpu;
impl Backend for Cpu {
    fn matvec(&self, weights: Matrix<'_>, input: &[f32]) -> Result<Vec<f32>> {
        weights.check_input(input)?;
        Ok(weights
            .data()
            .chunks_exact(weights.cols() as usize)
            .map(|row| row.iter().zip(input).fold(0.0, |sum, (w, x)| sum + w * x))
            .collect())
    }

    #[cfg(unix)]
    fn kind(&self) -> graph_state::BackendKind {
        graph_state::BackendKind::Cpu
    }

    fn supports_f32_vector(&self) -> bool {
        true
    }

    fn scale_f32_vector(&self, vector: &[f32], input: &[f32]) -> Result<Vec<f32>> {
        if input.is_empty() {
            return Err(Error::Shape("vector must be nonzero"));
        }
        if vector.len() != input.len() {
            return Err(Error::Shape("vector length must equal input length"));
        }
        Ok(input
            .iter()
            .zip(vector)
            .map(|(value, weight)| value * weight)
            .collect())
    }

    #[cfg(feature = "gguf")]
    fn supports_q6k_q8k(&self) -> bool {
        true
    }

    #[cfg(feature = "gguf")]
    fn matvec_q6k_q8k(
        &self,
        rows: u32,
        cols: u32,
        packed: &[u8],
        input: &[f32],
    ) -> Result<Vec<f32>> {
        gguf::matvec_q6k_q8k(rows, cols, packed, input)
    }
}

pub type Token = u32;

#[derive(Clone, Copy, Debug)]
pub struct ModelSpec {
    pub vocab: u32,
    pub eos: Token,
    pub max_context: usize,
}

pub trait Model {
    fn spec(&self) -> ModelSpec;
    /// Return one finite score per token for the next position from a full prefix.
    fn logits(&self, backend: &dyn Backend, context: &[Token]) -> Result<Vec<f32>>;

    /// Start independent request state. The default is a full-prefix adapter for
    /// small/reference models. Native sessions can keep incremental state instead.
    fn start<'a>(&'a self, backend: &'a dyn Backend) -> Result<Box<dyn ModelSession + 'a>> {
        Ok(Box::new(FullPrefix {
            model: self,
            backend,
            context: Vec::new(),
        }))
    }
}

/// A model with weights already bound to its backend. Its request state can
/// borrow the reusable weights but cannot outlive them.
pub trait PreparedModel {
    fn spec(&self) -> ModelSpec;
    fn start(&self) -> Result<Box<dyn ModelSession + '_>>;
}

/// Model-owned state for one request. The runtime calls `prefill` once with a
/// validated prompt, then calls `decode` with each accepted token only if it
/// needs another prediction. EOS is never passed to `decode`.
pub trait ModelSession {
    fn prefill(&mut self, prompt: &[Token]) -> Result<Vec<f32>>;
    fn decode(&mut self, token: Token) -> Result<Vec<f32>>;
}

struct FullPrefix<'a, M: Model + ?Sized> {
    model: &'a M,
    backend: &'a dyn Backend,
    context: Vec<Token>,
}

impl<M: Model + ?Sized> ModelSession for FullPrefix<'_, M> {
    fn prefill(&mut self, prompt: &[Token]) -> Result<Vec<f32>> {
        self.context.clear();
        self.context.extend_from_slice(prompt);
        self.model.logits(self.backend, &self.context)
    }

    fn decode(&mut self, token: Token) -> Result<Vec<f32>> {
        self.context.push(token);
        self.model.logits(self.backend, &self.context)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    Eos,
    TokenLimit,
    ContextLimit,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Generation {
    /// Generated tokens only. EOS is not included.
    pub tokens: Vec<Token>,
    pub stop: Stop,
}

pub struct Runtime<'a> {
    backend: &'a dyn Backend,
}
impl<'a> Runtime<'a> {
    pub fn new(backend: &'a dyn Backend) -> Self {
        Self { backend }
    }

    pub fn generate(
        &self,
        model: &dyn Model,
        prompt: &[Token],
        max_new: usize,
    ) -> Result<Generation> {
        generate_with(
            model.spec(),
            prompt,
            max_new,
            &[],
            || model.start(self.backend),
            |_| Ok(()),
        )
    }

    /// Use the same request loop with a model whose backend is already bound.
    pub fn generate_prepared(
        model: &dyn PreparedModel,
        prompt: &[Token],
        max_new: usize,
    ) -> Result<Generation> {
        Self::generate_prepared_with_stops(model, prompt, max_new, &[])
    }
    /// Add request-scoped end IDs without changing a model's primary EOS.
    pub fn generate_prepared_with_stops(
        model: &dyn PreparedModel,
        prompt: &[Token],
        max_new: usize,
        additional_stops: &[Token],
    ) -> Result<Generation> {
        Self::generate_prepared_observed(model, prompt, max_new, additional_stops, |_| Ok(()))
    }

    /// Calls `observe` after each accepted non-stop token, before the next decode.
    /// An observer error aborts the request without any further model work.
    pub fn generate_prepared_observed<E: From<Error>>(
        model: &dyn PreparedModel,
        prompt: &[Token],
        max_new: usize,
        additional_stops: &[Token],
        observe: impl FnMut(Token) -> std::result::Result<(), E>,
    ) -> std::result::Result<Generation, E> {
        generate_with(
            model.spec(),
            prompt,
            max_new,
            additional_stops,
            || model.start(),
            observe,
        )
    }
}

fn generate_with<'a, E: From<Error>>(
    spec: ModelSpec,
    prompt: &[Token],
    max_new: usize,
    additional_stops: &[Token],
    open: impl FnOnce() -> Result<Box<dyn ModelSession + 'a>>,
    mut observe: impl FnMut(Token) -> std::result::Result<(), E>,
) -> std::result::Result<Generation, E> {
    if spec.eos >= spec.vocab || spec.max_context == 0 {
        return Err(Error::Request("model has an invalid token or context specification").into());
    }
    if additional_stops.iter().any(|&token| token >= spec.vocab) {
        return Err(Error::Request("stop token outside the model vocabulary").into());
    }
    if prompt.is_empty() || prompt.len() > spec.max_context {
        return Err(Error::Request("prompt must fit the model's context and be nonempty").into());
    }
    if prompt.iter().any(|&token| token >= spec.vocab) {
        return Err(Error::Request("prompt has a token outside the model vocabulary").into());
    }
    let mut tokens = Vec::new();
    if max_new == 0 {
        return Ok(Generation {
            tokens,
            stop: Stop::TokenLimit,
        });
    }
    if prompt.len() == spec.max_context {
        return Ok(Generation {
            tokens,
            stop: Stop::ContextLimit,
        });
    }
    let mut session = open()?;
    let started = std::time::Instant::now();
    let mut prefill_ms = None;
    let outcome = 'generation: {
        for step in 0..max_new {
            if tokens.len() == spec.max_context - prompt.len() {
                break 'generation Generation {
                    tokens,
                    stop: Stop::ContextLimit,
                };
            }
            let logits = if step == 0 {
                let prefill_started = std::time::Instant::now();
                let logits = session.prefill(prompt)?;
                prefill_ms = Some(prefill_started.elapsed().as_millis());
                logits
            } else {
                session.decode(tokens[step - 1])?
            };
            let best = greedy_id(&logits, spec.vocab)?;
            if best == spec.eos || additional_stops.contains(&best) {
                break 'generation Generation {
                    tokens,
                    stop: Stop::Eos,
                };
            }
            tokens.push(best);
            observe(best)?;
        }
        Generation {
            tokens,
            stop: Stop::TokenLimit,
        }
    };
    eprintln!(
        "inference: prompt_tokens={} generated_tokens={} prefill_ms={} total_ms={}",
        prompt.len(),
        outcome.tokens.len(),
        prefill_ms.unwrap_or(0),
        started.elapsed().as_millis()
    );
    Ok(outcome)
}

/// Check the complete vocabulary and use the same deterministic greedy rule
/// in model generation and diagnostic forward sessions.
pub fn greedy_id(logits: &[f32], vocab: u32) -> Result<Token> {
    if vocab == 0 || logits.len() != vocab as usize || logits.iter().any(|x| !x.is_finite()) {
        return Err(Error::InvalidLogits);
    }
    let mut best = 0;
    // Keep the lowest token ID on ties, including signed zero.
    for index in 1..logits.len() {
        if logits[index] > logits[best] {
            best = index;
        }
    }
    Ok(best as Token)
}

/// Compare finite FP32 values against the CPU oracle using an absolute + relative bound.
pub fn check_parity(reference: &[f32], actual: &[f32], atol: f32, rtol: f32) -> Result<f32> {
    if !atol.is_finite() || !rtol.is_finite() || atol < 0.0 || rtol < 0.0 {
        return Err(Error::Request(
            "parity tolerances must be finite and nonnegative",
        ));
    }
    if reference.len() != actual.len() || reference.is_empty() {
        return Err(Error::Shape(
            "parity requires nonempty vectors of equal length",
        ));
    }
    let mut max_delta = 0.0_f64;
    for (index, (&expected, &value)) in reference.iter().zip(actual).enumerate() {
        let delta = (f64::from(expected) - f64::from(value)).abs();
        let bound = f64::from(atol) + f64::from(rtol) * f64::from(expected).abs();
        if !expected.is_finite() || !value.is_finite() || delta > bound {
            return Err(Error::Backend(format!(
                "parity failed at index {index}: CPU {expected}, backend {value}, tolerance {bound}"
            )));
        }
        max_delta = max_delta.max(delta);
    }
    Ok(max_delta as f32)
}
