// spec: recover-packed-dense-01
use super::*;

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
