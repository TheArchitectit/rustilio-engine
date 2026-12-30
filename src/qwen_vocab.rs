//! The Qwen3 family vocabulary shared by the Qwen3.6 and Qwen3.8 2B adapters.
//!
//! Family module (naming rule: code shared by several models of one family
//! carries the family name and lists the models it serves). Both adapters bind
//! the same pinned Qwen-family tokenizer artifact and project the same 248,320
//! output rows, so the row map and the artifact identity live here and not in
//! either adapter or in the model-neutral serving layer.
//!
//! Served models: the Qwen3.6 35B-A3B adapter ([`crate::qwen36_head`],
//! [`crate::qwen36_generate`]) and the Qwen3.8 2B adapter
//! ([`crate::packed_decoder`], [`crate::packed_generate`], [`crate::qwen35_head`]).

/// The output rows both adapters project: content rows, protocol/control
/// rows and the reserved output rows that have no raw-tokenizer entry.
pub const QWEN_VOCAB: u32 = 248_320;

/// The rows the pinned raw tokenizer artifact holds an entry for. Anything
/// above this is a reserved output row that no raw encode can produce.
pub(crate) const TOKENIZER_VOCAB: u32 = 248_070;

/// The exact size of the pinned official Qwen-family tokenizer artifact.
pub(crate) const TOKENIZER_BYTES: u64 = 12_807_982;
/// The SHA-256 of the pinned official Qwen-family tokenizer artifact.
pub(crate) const TOKENIZER_SHA: &str =
    "5f9e4d4901a92b997e463c1f46055088b6cca5ca61a6522d1b9f64c4bb81cb42";

/// Model output rows the answer-only contract may surface as assistant text.
/// Anything outside this range — protocol/reasoning control rows
/// ([`CONTROL_IDS`]) or reserved output rows without raw-tokenizer entries —
/// is never content and must fail closed.
pub(crate) const TEXT_IDS: std::ops::Range<u32> = 0..248044;
/// Protocol/reasoning control rows. Never assistant content on any surface.
pub(crate) const CONTROL_IDS: std::ops::RangeInclusive<u32> = 248044..=248069;

/// The chat turn-end protocol row (`<|im_end|>`). Every Qwen chat pack
/// declares it in `tokenizer.ggml.eos_token_id`, so it is the primary stop,
/// and it is the closed end of [`TEXT_IDS`].
pub(crate) const IM_END_ID: u32 = 248046;
/// The end-of-text protocol row (`<|endoftext|>`): the additional stop every
/// Qwen chat dialect declares on top of the primary one.
pub(crate) const END_OF_TEXT_ID: u32 = 248044;
