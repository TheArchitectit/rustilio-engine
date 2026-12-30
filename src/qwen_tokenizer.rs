//! Raw text tokenizer shared by the Qwen3.6 and Qwen3.8 adapters.
//!
//! Cross-model module (naming rule: a module used by more than one model
//! carries no single model's name). It binds the pinned official Qwen-family
//! tokenizer artifact and applies the family row map from
//! [`crate::qwen_vocab`]; the artifact identity, the vocabulary size and the
//! content/control row ranges are owned there, not here.
#[cfg(feature = "local-chat-api")]
use crate::qwen_vocab::CONTROL_IDS;
use crate::{
    Error, Result, Token,
    qwen_vocab::{QWEN_VOCAB, TOKENIZER_BYTES, TOKENIZER_SHA, TOKENIZER_VOCAB},
};
use sha2::{Digest, Sha256};
use std::{fs::File, io::Read, path::Path};
use tokenizers::Tokenizer;

pub struct QwenTokenizer(Tokenizer);

impl QwenTokenizer {
    pub fn load(path: &Path) -> Result<Self> {
        let f = File::open(path).map_err(failure)?;
        let mut packed = Vec::new();
        f.take(TOKENIZER_BYTES + 1)
            .read_to_end(&mut packed)
            .map_err(failure)?;
        if packed.len() as u64 != TOKENIZER_BYTES
            || format!("{:x}", Sha256::digest(&packed)) != TOKENIZER_SHA
        {
            return Err(failure(
                "tokenizer.json does not match the pinned official artifact",
            ));
        }
        let tokenizer = Tokenizer::from_bytes(packed).map_err(failure)?;
        if tokenizer.get_vocab_size(true) != TOKENIZER_VOCAB as usize {
            return Err(failure("unexpected token-ID inventory"));
        }
        Ok(Self(tokenizer))
    }
    /// Raw encode, no chat template or automatic added specials. Reserved
    /// model output rows need not have an entry in the raw tokenizer.
    pub fn encode(&self, text: &str) -> Result<Vec<Token>> {
        let e = self.0.encode(text, false).map_err(failure)?;
        if e.get_ids().iter().any(|&t| t >= QWEN_VOCAB) {
            return Err(failure("ID exceeds model vocabulary"));
        }
        Ok(e.get_ids().to_vec())
    }
    #[cfg(feature = "local-chat-api")]
    pub(crate) fn control_tokens(&self) -> impl Iterator<Item = String> + '_ {
        CONTROL_IDS.map(|id| {
            self.0
                .id_to_token(id)
                .expect("pinned control token inventory")
        })
    }
    pub fn decode(&self, ids: &[Token]) -> Result<String> {
        if ids.iter().any(|t| self.0.id_to_token(*t).is_none()) {
            return Err(failure("no text token for one of the requested IDs"));
        }
        self.0.decode(ids, false).map_err(failure)
    }
}

/// The one capability a chat render needs: the raw encode above.
impl crate::chat_template::PromptTokenizer for QwenTokenizer {
    fn encode(&self, text: &str) -> Result<Vec<Token>> {
        QwenTokenizer::encode(self, text)
    }
}

fn failure(s: impl std::fmt::Display) -> Error {
    Error::Backend(format!("pinned Qwen3.6 tokenizer: {s}"))
}
