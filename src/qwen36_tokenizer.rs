//! Raw text tokenizer for the pinned official Qwen3.6-35B-A3B artifact.
use crate::{Error, Result, Token, qwen36_head::QWEN36_VOCAB};
use sha2::{Digest, Sha256};
use std::{fs::File, io::Read, path::Path};
use tokenizers::Tokenizer;

const ARTIFACT_BYTES: u64 = 12_807_982;
const ARTIFACT_SHA: &str = "5f9e4d4901a92b997e463c1f46055088b6cca5ca61a6522d1b9f64c4bb81cb42";

pub struct Qwen36Tokenizer(Tokenizer);

impl Qwen36Tokenizer {
    pub fn load(path: &Path) -> Result<Self> {
        let f = File::open(path).map_err(failure)?;
        let mut packed = Vec::new();
        f.take(ARTIFACT_BYTES + 1)
            .read_to_end(&mut packed)
            .map_err(failure)?;
        if packed.len() as u64 != ARTIFACT_BYTES
            || format!("{:x}", Sha256::digest(&packed)) != ARTIFACT_SHA
        {
            return Err(failure(
                "tokenizer.json does not match the pinned official artifact",
            ));
        }
        let tokenizer = Tokenizer::from_bytes(packed).map_err(failure)?;
        if tokenizer.get_vocab_size(true) != 248_070 {
            return Err(failure("unexpected token-ID inventory"));
        }
        Ok(Self(tokenizer))
    }
    /// Raw encode, no chat template or automatic added specials. Reserved
    /// model output rows need not have an entry in the raw tokenizer.
    pub fn encode(&self, text: &str) -> Result<Vec<Token>> {
        let e = self.0.encode(text, false).map_err(failure)?;
        if e.get_ids().iter().any(|&t| t >= QWEN36_VOCAB) {
            return Err(failure("ID exceeds model vocabulary"));
        }
        Ok(e.get_ids().to_vec())
    }
    #[cfg(feature = "local-chat-api")]
    pub(crate) fn control_tokens(&self) -> impl Iterator<Item = String> + '_ {
        (248044..=248069).map(|id| {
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
fn failure(s: impl std::fmt::Display) -> Error {
    Error::Backend(format!("pinned Qwen3.6 tokenizer: {s}"))
}
