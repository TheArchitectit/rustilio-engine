//! Dense text adapter scaffold: pinned config, tokenizer boundary, head boundary.
//!
//! Queue item 36. The two dense targets (`docs/research/dense-targets.md`) are
//! dense SwiGLU text trunks with an untied output head. This module is the
//! scaffold between raw text and the first logits, and it is deliberately made
//! of boundaries rather than of a model: nothing here opens a pack, reads a
//! tokenizer artifact, allocates a head matrix, or touches a device.
//!
//! Three pieces, each with one owner:
//!
//! - [`Config`] is an *assertion*, not free-form text. It parses a closed text
//!   block whose every value must equal the pinned table for the target it
//!   names, so a config that says "Glimmer, hidden 5120" is refused rather than
//!   believed. The table itself comes from [`Target`], which carries the exact
//!   published revisions, layer split, attention widths and vocabulary of
//!   Muse-Glimmer 1.5 30B and Qwen3.8-27B.
//! - [`Tokenizer`] is the text→token boundary. It refuses a codec that adds
//!   specials on its own, a codec whose inventory is wider than the model
//!   vocabulary, any id outside the vocabulary, an empty prompt, and a prompt
//!   longer than the caller's context limit. Chat templates and automatic
//!   specials belong *above* this boundary; this layer is raw text only.
//! - [`Head`] is the token→logit boundary. It requires exactly one finite
//!   terminal hidden row of the config's width, and a projection whose shape is
//!   exactly `hidden × vocab`; it never applies a softmax or a temperature, and
//!   its tie-break is [`crate::greedy_id`], i.e. the lowest token id, so this
//!   boundary cannot disagree with the rest of the runtime about equal scores.
//!
//! [`Adapter`] is the only place all three meet, and it derives the head shape
//! from the config, so a tokenizer and a head cannot end up with different
//! vocabulary widths behind the adapter's back.
//!
//! Two contract values are deliberately *not* pinned here because the metadata
//! item that this scaffold follows did not establish them: the end-of-sequence
//! id and the tokenizer artifact bytes/hash. Both are caller-supplied or
//! `NOT_RUN` rather than invented; see the item 36 run log.

use crate::{Backend, Cpu, Error, Matrix, Result, Token, greedy_id};

/// First line of every config block.
pub const HEADER: &str = "rustilio-dense-config v1";
/// Largest config text accepted, so a hostile file cannot be parsed unbounded.
pub const MAX_BYTES: usize = 1 << 14;

fn invalid(description: &str) -> Error {
    Error::Backend(format!("dense config: {description}"))
}

fn tokenizer_error(description: &str) -> Error {
    Error::Backend(format!("dense tokenizer: {description}"))
}

fn head_error(description: &str) -> Error {
    Error::Backend(format!("dense head: {description}"))
}

/// The two dense targets this scaffold knows. A config cannot name any other
/// target, and cannot name one of these without matching its pinned table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Glimmer,
    Qwen,
}

/// What the non-full-attention layers are. Glimmer interleaves sliding-window
/// attention with full attention; Qwen3.8 replaces those layers with Gated
/// DeltaNet linear attention and has no window at all, so the two targets must
/// not be described by one field with one meaning.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalAttention {
    SlidingWindow,
    GatedDeltaNet,
}

impl LocalAttention {
    pub fn name(self) -> &'static str {
        match self {
            Self::SlidingWindow => "sliding-window",
            Self::GatedDeltaNet => "gated-deltanet",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        [Self::SlidingWindow, Self::GatedDeltaNet]
            .into_iter()
            .find(|value| value.name() == name)
    }

    /// The window in tokens, or `None` when the layer kind has no window.
    pub fn window(self) -> Option<usize> {
        match self {
            Self::SlidingWindow => Some(2_048),
            Self::GatedDeltaNet => None,
        }
    }
}

impl Target {
    pub const ALL: [Self; 2] = [Self::Glimmer, Self::Qwen];

    /// Stable identifier used in the config text and in every run log.
    pub fn name(self) -> &'static str {
        match self {
            Self::Glimmer => "muse-glimmer-1.5-30b",
            Self::Qwen => "qwen3.8-27b",
        }
    }

    /// Exact, case-sensitive lookup.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|target| target.name() == name)
    }

    /// Base model revision (`docs/research/dense-targets.md`), pinned so a
    /// later reload of "the same" name cannot silently change generations.
    pub fn revision(self) -> &'static str {
        match self {
            Self::Glimmer => "4bc2b4050e6e7ea0d989131dbe55d7eb5b1a72aa",
            Self::Qwen => "37561816e66b5b9153b1b64c10968c18c1e6f4a0",
        }
    }

    /// Architecture string the packs declare.
    pub fn architecture(self) -> &'static str {
        match self {
            Self::Glimmer => "muse-glimmer",
            Self::Qwen => "qwen3_5",
        }
    }

    pub fn layers(self) -> usize {
        match self {
            Self::Glimmer => 52,
            Self::Qwen => 64,
        }
    }

    pub fn hidden(self) -> usize {
        match self {
            Self::Glimmer => 6_656,
            Self::Qwen => 5_120,
        }
    }

    pub fn intermediate(self) -> usize {
        match self {
            Self::Glimmer => 19_968,
            Self::Qwen => 17_408,
        }
    }

    pub fn heads(self) -> usize {
        match self {
            Self::Glimmer => 32,
            Self::Qwen => 24,
        }
    }

    pub fn kv_heads(self) -> usize {
        match self {
            Self::Glimmer => 2,
            Self::Qwen => 4,
        }
    }

    pub fn head_dim(self) -> usize {
        match self {
            Self::Glimmer => 128,
            Self::Qwen => 256,
        }
    }

    pub fn local_attention(self) -> LocalAttention {
        match self {
            Self::Glimmer => LocalAttention::SlidingWindow,
            Self::Qwen => LocalAttention::GatedDeltaNet,
        }
    }

    pub fn full_layers(self) -> usize {
        match self {
            Self::Glimmer => 13,
            Self::Qwen => 16,
        }
    }

    /// Untied output head, rows = vocabulary.
    pub fn vocab(self) -> usize {
        match self {
            Self::Glimmer => 202_048,
            Self::Qwen => 248_320,
        }
    }

    pub fn license(self) -> &'static str {
        "Apache-2.0"
    }

    /// The pinned config for this target, with every value asserted.
    pub fn config(self) -> Config {
        Config {
            target: self,
            revision: self.revision().to_string(),
            architecture: self.architecture().to_string(),
            layers: self.layers(),
            hidden: self.hidden(),
            intermediate: self.intermediate(),
            heads: self.heads(),
            kv_heads: self.kv_heads(),
            head_dim: self.head_dim(),
            local_attention: self.local_attention(),
            window: self.local_attention().window().unwrap_or(0),
            full_layers: self.full_layers(),
            vocab: self.vocab(),
            license: self.license().to_string(),
        }
    }
}

/// A parsed config whose values equal the pinned table for its target.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    target: Target,
    revision: String,
    architecture: String,
    layers: usize,
    hidden: usize,
    intermediate: usize,
    heads: usize,
    kv_heads: usize,
    head_dim: usize,
    local_attention: LocalAttention,
    window: usize,
    full_layers: usize,
    vocab: usize,
    license: String,
}

impl Config {
    /// Parse and validate a config block. Every failure is an error; nothing is
    /// defaulted, repaired or accepted on a coincidental shape.
    pub fn parse(text: &str) -> Result<Self> {
        if text.len() > MAX_BYTES {
            return Err(invalid("text exceeds the config size limit"));
        }
        if text.contains('\0') {
            return Err(invalid("config contains a NUL byte"));
        }
        if text.bytes().any(|byte| byte < 0x20 && byte != b'\n') {
            return Err(invalid(
                "config contains a control character; lines are LF-terminated ASCII",
            ));
        }
        let body = text.strip_suffix('\n').unwrap_or(text);
        if body.is_empty() {
            return Err(invalid("config is empty"));
        }
        let mut lines = body.split('\n');
        let header = lines.next().expect("nonempty body");
        if header != HEADER {
            return Err(invalid("first line must be `rustilio-dense-config v1`"));
        }

        let target_text = parse_scalar(lines.next(), "target")?;
        let target = Target::from_name(target_text)
            .ok_or_else(|| invalid(&format!("unknown target `{target_text}`")))?;
        let revision = parse_scalar(lines.next(), "revision")?;
        if !is_pinned_revision(revision) {
            return Err(invalid(
                "revision must be 40 lowercase hex characters of a pinned base model",
            ));
        }
        let architecture = parse_scalar(lines.next(), "architecture")?;
        let layers = parse_dimension(lines.next(), "layers")?;
        let hidden = parse_dimension(lines.next(), "hidden")?;
        let intermediate = parse_dimension(lines.next(), "intermediate")?;
        let heads = parse_dimension(lines.next(), "heads")?;
        let kv_heads = parse_dimension(lines.next(), "kv-heads")?;
        let head_dim = parse_dimension(lines.next(), "head-dim")?;
        let local_text = parse_scalar(lines.next(), "local-attention")?;
        let local_attention = LocalAttention::from_name(local_text).ok_or_else(|| {
            invalid(&format!(
                "unknown local-attention `{local_text}`: `sliding-window` and `gated-deltanet` are the pinned kinds"
            ))
        })?;
        let window_text = parse_scalar(lines.next(), "window")?;
        let window = parse_count(window_text).ok_or_else(|| {
            invalid(&format!(
                "`window` must be canonical decimal: `{window_text}`"
            ))
        })?;
        let full_layers = parse_dimension(lines.next(), "full-layers")?;
        let vocab = parse_dimension(lines.next(), "vocab")?;
        let head = parse_scalar(lines.next(), "head")?;
        if head != "untied" {
            return Err(invalid(
                "head must be `untied`: both dense targets have a separate output matrix, and this scaffold does not alias the embedding",
            ));
        }
        let license = parse_scalar(lines.next(), "license")?;
        if let Some(line) = lines.next() {
            return Err(invalid(&format!(
                "unexpected line after `license`: `{line}`"
            )));
        }

        let config = Self {
            target,
            revision: revision.to_string(),
            architecture: architecture.to_string(),
            layers,
            hidden,
            intermediate,
            heads,
            kv_heads,
            head_dim,
            local_attention,
            window,
            full_layers,
            vocab,
            license: license.to_string(),
        };
        config.check_pinned()?;
        Ok(config)
    }

    /// Every field against the pinned table of the declared target.
    pub fn check_pinned(&self) -> Result<()> {
        let target = self.target;
        let compare = |field: &str, declared: &str, pinned: &str| -> Result<()> {
            if declared == pinned {
                Ok(())
            } else {
                Err(invalid(&format!(
                    "{field} `{declared}` is not {}'s pinned `{pinned}`",
                    target.name()
                )))
            }
        };
        compare("revision", &self.revision, target.revision())?;
        compare("architecture", &self.architecture, target.architecture())?;
        compare("license", &self.license, target.license())?;
        compare(
            "local-attention",
            self.local_attention.name(),
            target.local_attention().name(),
        )?;
        let numeric = [
            ("layers", self.layers, target.layers()),
            ("hidden", self.hidden, target.hidden()),
            ("intermediate", self.intermediate, target.intermediate()),
            ("heads", self.heads, target.heads()),
            ("kv-heads", self.kv_heads, target.kv_heads()),
            ("head-dim", self.head_dim, target.head_dim()),
            ("full-layers", self.full_layers, target.full_layers()),
            ("vocab", self.vocab, target.vocab()),
            (
                "window",
                self.window,
                target.local_attention().window().unwrap_or(0),
            ),
        ];
        for (field, declared, pinned) in numeric {
            if declared != pinned {
                return Err(invalid(&format!(
                    "{field} {declared} is not {}'s pinned {pinned}",
                    target.name()
                )));
            }
        }
        // The split has to describe the whole stack, not part of it.
        if self.full_layers == 0 || self.full_layers >= self.layers {
            return Err(invalid(
                "full-layers must be nonzero and smaller than layers",
            ));
        }
        Ok(())
    }

    pub fn target(&self) -> Target {
        self.target
    }
    pub fn revision(&self) -> &str {
        &self.revision
    }
    pub fn architecture(&self) -> &str {
        &self.architecture
    }
    pub fn layers(&self) -> usize {
        self.layers
    }
    pub fn hidden(&self) -> usize {
        self.hidden
    }
    pub fn intermediate(&self) -> usize {
        self.intermediate
    }
    pub fn heads(&self) -> usize {
        self.heads
    }
    pub fn kv_heads(&self) -> usize {
        self.kv_heads
    }
    pub fn head_dim(&self) -> usize {
        self.head_dim
    }
    pub fn local_attention(&self) -> LocalAttention {
        self.local_attention
    }
    pub fn window(&self) -> usize {
        self.window
    }
    pub fn full_layers(&self) -> usize {
        self.full_layers
    }
    /// Layers that are not full attention: `layers - full_layers`.
    pub fn local_layers(&self) -> usize {
        self.layers - self.full_layers
    }
    pub fn vocab(&self) -> usize {
        self.vocab
    }
    pub fn license(&self) -> &str {
        &self.license
    }

    /// Canonical text. Parsing it back is the identity.
    pub fn to_text(&self) -> String {
        let mut text = String::new();
        text.push_str(HEADER);
        text.push('\n');
        text.push_str(&format!("target {}\n", self.target.name()));
        text.push_str(&format!("revision {}\n", self.revision));
        text.push_str(&format!("architecture {}\n", self.architecture));
        text.push_str(&format!("layers {}\n", self.layers));
        text.push_str(&format!("hidden {}\n", self.hidden));
        text.push_str(&format!("intermediate {}\n", self.intermediate));
        text.push_str(&format!("heads {}\n", self.heads));
        text.push_str(&format!("kv-heads {}\n", self.kv_heads));
        text.push_str(&format!("head-dim {}\n", self.head_dim));
        text.push_str(&format!(
            "local-attention {}\n",
            self.local_attention.name()
        ));
        text.push_str(&format!("window {}\n", self.window));
        text.push_str(&format!("full-layers {}\n", self.full_layers));
        text.push_str(&format!("vocab {}\n", self.vocab));
        text.push_str("head untied\n");
        text.push_str(&format!("license {}\n", self.license));
        text
    }
}

/// The text→token side of the adapter. A loader implements this over a real
/// tokenizer artifact; the scaffold only states and enforces the contract.
pub trait TextCodec {
    /// Rows the codec can produce. For the pinned Qwen tokenizer this is the
    /// 248,070-id raw inventory, which is narrower than the 248,320 model
    /// vocabulary because reserved output rows need no text token.
    fn vocab_len(&self) -> u32;

    /// Specials this codec inserts without being asked. The raw text contract
    /// requires this to be empty: a template layer above the adapter adds
    /// specials, the adapter itself never does.
    fn auto_specials(&self) -> &[Token];

    /// Raw encode: no chat template, no added specials.
    fn encode_raw(&self, text: &str) -> Result<Vec<Token>>;

    /// Raw decode, without cleanup or special-token stripping.
    fn decode(&self, ids: &[Token]) -> Result<String>;
}

/// A codec bound to a config's vocabulary width.
pub struct Tokenizer<'a> {
    codec: &'a dyn TextCodec,
    vocab: usize,
}

impl<'a> Tokenizer<'a> {
    /// Bind a codec to a config. The codec inventory may be narrower than the
    /// model vocabulary (reserved rows) but never wider.
    pub fn bind(config: &Config, codec: &'a dyn TextCodec) -> Result<Self> {
        if config.vocab() == 0 {
            return Err(invalid("vocabulary width must be nonzero"));
        }
        if !codec.auto_specials().is_empty() {
            return Err(tokenizer_error(
                "codec adds specials on its own; the raw text contract requires an empty auto-special set",
            ));
        }
        let inventory = codec.vocab_len();
        if inventory == 0 {
            return Err(tokenizer_error("codec declares an empty inventory"));
        }
        if inventory as usize > config.vocab() {
            return Err(tokenizer_error(&format!(
                "codec inventory {inventory} is wider than the model vocabulary {}",
                config.vocab()
            )));
        }
        Ok(Self {
            codec,
            vocab: config.vocab(),
        })
    }

    /// Model vocabulary width this boundary enforces.
    pub fn vocab(&self) -> usize {
        self.vocab
    }

    /// Raw text to prompt tokens, within a caller-supplied context limit.
    ///
    /// The limit is the caller's because neither pinned metadata item
    /// establishes a context length; the boundary only refuses a prompt that
    /// cannot fit.
    pub fn prompt(&self, text: &str, max_context: usize) -> Result<Vec<Token>> {
        if text.is_empty() {
            return Err(Error::Request("prompt text must be nonempty"));
        }
        if max_context == 0 {
            return Err(Error::Request("context limit must be nonzero"));
        }
        let tokens = self.codec.encode_raw(text)?;
        if tokens.is_empty() {
            return Err(tokenizer_error(
                "raw encode produced no ids for nonempty text",
            ));
        }
        self.check_ids(&tokens)?;
        if tokens.len() > max_context {
            return Err(Error::Request(
                "prompt does not fit the caller's context limit",
            ));
        }
        Ok(tokens)
    }

    /// Raw token ids back to text. Reserved output rows have no text token and
    /// are refused by the codec rather than dropped.
    pub fn decode(&self, ids: &[Token]) -> Result<String> {
        self.check_ids(ids)?;
        self.codec.decode(ids)
    }

    /// Every id must address a row of the model's vocabulary, because the same
    /// width bounds the head's logit vector.
    fn check_ids(&self, ids: &[Token]) -> Result<()> {
        if let Some(id) = ids.iter().find(|id| **id as usize >= self.vocab) {
            return Err(tokenizer_error(&format!(
                "id {id} is outside the model vocabulary of {}",
                self.vocab
            )));
        }
        Ok(())
    }
}

/// The `hidden × vocab` shape of the untied output head.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeadShape {
    hidden: usize,
    vocab: usize,
}

impl HeadShape {
    pub fn new(hidden: usize, vocab: usize) -> Result<Self> {
        if hidden == 0 || vocab == 0 {
            return Err(Error::Shape("head dimensions must be nonzero"));
        }
        if hidden > i32::MAX as usize || vocab > i32::MAX as usize {
            return Err(Error::Shape(
                "head dimension exceeds the engine's index limit",
            ));
        }
        Ok(Self { hidden, vocab })
    }

    /// The shape a config demands. Untied only: a tied head would have to reuse
    /// embedding rows, and this scaffold refuses to imply that aliasing.
    pub fn of(config: &Config) -> Result<Self> {
        Self::new(config.hidden(), config.vocab())
    }

    pub fn hidden(self) -> usize {
        self.hidden
    }
    pub fn vocab(self) -> usize {
        self.vocab
    }
}

/// The terminal projection: one hidden row in, one score per vocabulary row
/// out. A real loader reads packed rows from a source (as the Qwen3.6 head
/// does); a host implementation over a caller-supplied matrix is provided as
/// [`MatrixHead`]. The scaffold needs neither weights nor a device.
pub trait HeadProjection {
    /// `(hidden, vocab)` the projection will actually produce.
    fn shape(&self) -> (usize, usize);
    fn project(&self, hidden: &[f32]) -> Result<Vec<f32>>;
}

/// A checked host projection over caller-owned weights, `[vocab, hidden]`
/// row-major. Every value is finite at bind time, so a NaN row cannot hide a
/// broken pack behind a plausible-looking logit.
#[derive(Clone, Copy)]
pub struct MatrixHead<'a> {
    weights: Matrix<'a>,
}

impl<'a> MatrixHead<'a> {
    /// `weights` rows are vocabulary entries, columns are hidden values.
    pub fn bind(weights: Matrix<'a>) -> Result<Self> {
        if weights.data().iter().any(|value| !value.is_finite()) {
            return Err(head_error("weights must all be finite"));
        }
        Ok(Self { weights })
    }

    pub fn weights(&self) -> Matrix<'a> {
        self.weights
    }
}

impl HeadProjection for MatrixHead<'_> {
    fn shape(&self) -> (usize, usize) {
        (self.weights.cols() as usize, self.weights.rows() as usize)
    }

    fn project(&self, hidden: &[f32]) -> Result<Vec<f32>> {
        Cpu.matvec(self.weights, hidden)
    }
}

/// A projection bound to one exact head shape.
pub struct Head<P: HeadProjection> {
    shape: HeadShape,
    projection: P,
}

impl<P: HeadProjection> Head<P> {
    /// Bind a projection whose shape must equal `shape` exactly, in both
    /// directions: a head with the wrong vocabulary width or the wrong hidden
    /// width is refused, never reshaped.
    pub fn bind(shape: HeadShape, projection: P) -> Result<Self> {
        let (hidden, vocab) = projection.shape();
        if hidden != shape.hidden() || vocab != shape.vocab() {
            return Err(head_error(&format!(
                "projection is {hidden}x{vocab}, the config demands {}x{}",
                shape.hidden(),
                shape.vocab()
            )));
        }
        Ok(Self { shape, projection })
    }

    pub fn shape(&self) -> HeadShape {
        self.shape
    }

    /// One terminal hidden row to one score per vocabulary row.
    ///
    /// Exactly one row of exactly the hidden width, all finite. The output must
    /// be exactly `vocab` wide and all finite; anything else is
    /// [`Error::InvalidLogits`], the same error the runtime uses.
    pub fn logits(&self, hidden: &[f32]) -> Result<Vec<f32>> {
        if hidden.len() != self.shape.hidden() || hidden.iter().any(|value| !value.is_finite()) {
            return Err(Error::Request(
                "head requires one finite terminal hidden row of the configured width",
            ));
        }
        let logits = self.projection.project(hidden)?;
        if logits.len() != self.shape.vocab() || logits.iter().any(|value| !value.is_finite()) {
            return Err(Error::InvalidLogits);
        }
        Ok(logits)
    }

    /// The lowest-scoring-index rule is [`crate::greedy_id`], so this boundary
    /// cannot disagree with the runtime on a tie.
    pub fn greedy(&self, logits: &[f32]) -> Result<Token> {
        greedy_id(logits, self.shape.vocab() as u32)
    }

    /// An end id has to be a row of the same vocabulary the head scores. The id
    /// itself is the caller's, because no pinned metadata item establishes it.
    pub fn check_eos(&self, eos: Token) -> Result<()> {
        if eos as usize >= self.shape.vocab() {
            return Err(Error::Request(
                "end-of-sequence id is outside the model vocabulary",
            ));
        }
        Ok(())
    }
}

/// The one place config, tokenizer and head meet.
///
/// The head shape is derived from the config, so the vocabulary width that
/// bounds token ids is the same width that bounds the logit vector. There is no
/// setter that could make them disagree afterwards.
pub struct Adapter<'a, P: HeadProjection> {
    config: Config,
    tokenizer: Tokenizer<'a>,
    head: Head<P>,
}

impl<'a, P: HeadProjection> Adapter<'a, P> {
    pub fn bind(config: Config, codec: &'a dyn TextCodec, projection: P) -> Result<Self> {
        config.check_pinned()?;
        let tokenizer = Tokenizer::bind(&config, codec)?;
        let head = Head::bind(HeadShape::of(&config)?, projection)?;
        Ok(Self {
            config,
            tokenizer,
            head,
        })
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    pub fn tokenizer(&self) -> &Tokenizer<'a> {
        &self.tokenizer
    }

    pub fn head(&self) -> &Head<P> {
        &self.head
    }

    pub fn prompt(&self, text: &str, max_context: usize) -> Result<Vec<Token>> {
        self.tokenizer.prompt(text, max_context)
    }

    /// One scored position. The caller supplies the decoder's terminal hidden
    /// row; this scaffold deliberately stops here and runs no trunk.
    pub fn logits(&self, hidden: &[f32]) -> Result<Vec<f32>> {
        self.head.logits(hidden)
    }
}

fn parse_scalar<'a>(line: Option<&'a str>, key: &str) -> Result<&'a str> {
    let line = line.ok_or_else(|| invalid(&format!("missing `{key}` line")))?;
    let mut fields = line.split(' ');
    let name = fields.next().expect("split yields one field");
    let value = fields.next();
    if fields.next().is_some() {
        return Err(invalid(&format!(
            "`{key}` line must have exactly two fields"
        )));
    }
    if name != key {
        return Err(invalid(&format!("expected `{key}` but found `{name}`")));
    }
    let value = value.ok_or_else(|| invalid(&format!("`{key}` line has no value")))?;
    if value.is_empty() {
        return Err(invalid(&format!("`{key}` line has an empty value")));
    }
    Ok(value)
}

fn parse_dimension(line: Option<&str>, key: &str) -> Result<usize> {
    let value = parse_scalar(line, key)?;
    let parsed = parse_count(value).ok_or_else(|| {
        invalid(&format!(
            "`{key}` must be canonical decimal digits: `{value}`"
        ))
    })?;
    if parsed == 0 {
        return Err(invalid(&format!("`{key}` must be nonzero")));
    }
    if parsed > i32::MAX as usize {
        return Err(invalid(&format!(
            "`{key}` exceeds the engine's index limit"
        )));
    }
    Ok(parsed)
}

/// Canonical unsigned decimal: digits only, no sign, no separator, no leading
/// zero, so `to_text` and `parse` are exact inverses.
fn parse_count(value: &str) -> Option<usize> {
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    if value.len() > 1 && value.starts_with('0') {
        return None;
    }
    value.parse().ok()
}

fn is_pinned_revision(value: &str) -> bool {
    value.len() == 40
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}
