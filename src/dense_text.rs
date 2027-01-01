// spec: recover-packed-dense-08
//! Dense text adapter scaffold: pinned config, tokenizer boundary, head boundary.
//!
//! Queue item 36. The two dense targets (`docs/history/dense-targets.md`) are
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

    /// Base model revision (`docs/history/dense-targets.md`), pinned so a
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

mod adapter;
pub use adapter::*;

mod parse;
use parse::*;
