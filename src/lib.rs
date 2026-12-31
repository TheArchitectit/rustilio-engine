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
/// The `bienenelfe1` layout pin (Apache 2.0; research use under the end user's licence).
#[cfg(feature = "gguf")]
pub mod bienenelfe;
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
pub mod metrics;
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

pub use metrics::Counters;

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

    /// Cumulative device counters since this backend was created.
    ///
    /// Defaulted so no existing implementor changes: a backend that launches
    /// nothing reports the zero snapshot, which is the truth for it and not a
    /// missing value. Only the counted device backend answers anything else
    /// (`counter_build=on`); with the counters compiled out this stays zero.
    fn counters(&self) -> Counters {
        Counters::default()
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

    /// What this request's session construction cost. Defaulted, so every
    /// existing session (including the full-prefix test oracle) answers "no
    /// per-request state" rather than a guessed figure.
    fn session_facts(&self) -> SessionFacts {
        SessionFacts::default()
    }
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

#[derive(Debug)]
pub struct Generation {
    /// Generated tokens only. EOS is not included.
    pub tokens: Vec<Token>,
    pub stop: Stop,
    /// Prompt processing only: prefill start to logits returned. `None` when
    /// the request never prefilled (zero budget or a full context).
    pub prefill_ms: Option<u64>,
    /// Model-side total, session already open to last token. This is not the
    /// wire total and neither renames the other.
    pub total_ms: u64,
    /// Per-request session construction facts, recorded before the first
    /// prompt token is processed.
    pub session: SessionFacts,
}

/// Which prompt-prefill entry point a session runs.
///
/// The served surface reaches prefill at exactly one call,
/// `ModelSession::prefill` inside `generate_with`, so this value and nothing
/// else decides the path a served row took. It is resolved once per session and
/// carried on [`SessionFacts`], so the delegation that executes it and the row's
/// `path` key are the same value and cannot disagree.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PrefillArm {
    /// `prefill_batched`: the product path and the only arm a release build has.
    #[default]
    Batched,
    /// `prefill_reference`: the retained token-at-a-time path. It is compiled
    /// into a measurement build only (`served-reference-path`), never selected
    /// at run time in a build without it.
    Reference,
}

impl PrefillArm {
    /// The variable a `served-reference-path` build reads, once per session.
    /// Absent means [`Self::Batched`]; present without the feature is refused,
    /// not ignored.
    pub const ENV: &'static str = "RUSTILIO_SERVED_PREFILL";

    pub fn name(self) -> &'static str {
        match self {
            Self::Batched => "batched",
            Self::Reference => "reference",
        }
    }

    /// Resolve one session's arm from the variable's value, if the process set
    /// it. Pure, so the contract is testable without touching the environment.
    ///
    /// Fail-closed in both directions: a build without the feature refuses the
    /// variable whatever it says (the control arm does not exist there, so it
    /// cannot be reached by an environment variable), and a value outside the
    /// two names is refused rather than defaulted.
    pub fn resolve(value: Option<&str>) -> Result<Self> {
        let Some(value) = value else {
            return Ok(Self::Batched);
        };
        if !cfg!(feature = "served-reference-path") {
            return Err(Error::Request(
                "RUSTILIO_SERVED_PREFILL is set, but this build was compiled without the \
                 served-reference-path feature: the control arm does not exist here",
            ));
        }
        match value {
            "batched" => Ok(Self::Batched),
            "reference" => Ok(Self::Reference),
            _ => Err(Error::Request(
                "RUSTILIO_SERVED_PREFILL must be `batched` or `reference`",
            )),
        }
    }
}

/// What one request's own session allocated and how long opening it took.
///
/// This is per-request state (KV rows and recurrent state), never model
/// weights, and it is measured before the first prompt token so it can sit in
/// preparation instead of prompt processing. Zero is a true value for a
/// session that owns nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SessionFacts {
    /// Bytes the session allocated for this request.
    pub alloc_bytes: u64,
    /// Opening this request's own source handle.
    pub source_open_us: u64,
    /// Building the decoder session itself, after the source was opened.
    pub init_us: u64,
    /// Which prefill entry point this request's session selected, or `None` for
    /// a session that never selected one (the full-prefix oracle, the
    /// speculative paths). The row prints `-` for `None` rather than claiming
    /// the product path it did not run.
    pub arm: Option<PrefillArm>,
}

impl SessionFacts {
    /// Source open plus session construction: the part of preparation that the
    /// lazy session keeps out of the phase machine's own window.
    pub fn construction_us(&self) -> u64 {
        self.source_open_us + self.init_us
    }

    pub fn construction_ms(&self) -> f64 {
        self.construction_us() as f64 / 1e3
    }
}

/// The identity of a generation is what it produced: the tokens and the stop
/// reason. The interval observations are never part of equality, so a parity
/// control compares generations without a wall clock entering the assertion.
impl PartialEq for Generation {
    fn eq(&self, other: &Self) -> bool {
        self.tokens == other.tokens && self.stop == other.stop
    }
}

impl Eq for Generation {}

impl Generation {
    /// A generation whose session was not opened through `Runtime`: the    /// speculative and batch paths carry no per-request construction facts, so
    /// the interval keys stay absent instead of being filled with a guess.
    pub fn plain(tokens: Vec<Token>, stop: Stop) -> Self {
        Self {
            tokens,
            stop,
            prefill_ms: None,
            total_ms: 0,
            session: SessionFacts::default(),
        }
    }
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
            prefill_ms: None,
            total_ms: 0,
            session: SessionFacts::default(),
        });
    }
    if prompt.len() == spec.max_context {
        return Ok(Generation {
            tokens,
            stop: Stop::ContextLimit,
            prefill_ms: None,
            total_ms: 0,
            session: SessionFacts::default(),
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
                    prefill_ms: None,
                    total_ms: 0,
                    session: SessionFacts::default(),
                };
            }
            let logits = if step == 0 {
                let prefill_started = std::time::Instant::now();
                let logits = session.prefill(prompt)?;
                prefill_ms = Some(prefill_started.elapsed().as_millis() as u64);
                logits
            } else {
                session.decode(tokens[step - 1])?
            };
            let best = greedy_id(&logits, spec.vocab)?;
            if best == spec.eos || additional_stops.contains(&best) {
                break 'generation Generation {
                    tokens,
                    stop: Stop::Eos,
                    prefill_ms: None,
                    total_ms: 0,
                    session: SessionFacts::default(),
                };
            }
            tokens.push(best);
            observe(best)?;
        }
        Generation {
            tokens,
            stop: Stop::TokenLimit,
            prefill_ms: None,
            total_ms: 0,
            session: SessionFacts::default(),
        }
    };
    // Plumbed, not scraped: the intervals travel on the value the caller
    // already holds. `prefill_ms` is prompt processing only; the session facts
    // are the construction that happened before it.
    let mut outcome = outcome;
    outcome.prefill_ms = prefill_ms;
    outcome.total_ms = started.elapsed().as_millis() as u64;
    outcome.session = session.session_facts();
    eprintln!(
        "inference: prompt_tokens={} generated_tokens={} prefill_ms={} total_ms={}",
        prompt.len(),
        outcome.tokens.len(),
        prefill_ms.unwrap_or(0),
        outcome.total_ms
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
