//! Raw codec for the pinned first-party Inkling-2-Mini tokenizer.
//!
//! Plain text does not recognize control markers. The explicit control-aware
//! path is for already-framed text; neither mode applies a chat template.
use crate::{Error, Result, Token};
use sha2::{Digest, Sha256};
use std::{collections::HashMap, fs::File, io::Read, path::Path};
use tokenizers::Tokenizer;

const ARTIFACT_BYTES: u64 = 26_178_678;
const ARTIFACT_SHA: &str = "7f332727f9a3f093dd452a39cc978e6757627e5dad1b0673aa4e75174f236dd6";
const FIRST_CONTROL: Token = 199_998;
const MAX_CONTROL: usize = 30;
pub const VOCAB_SIZE: Token = 200_058;
pub const BOS: Token = 200_028;
pub const EOS: Token = 200_006;
pub const PAD: Token = 199_999;

pub struct Inkling2Tokenizer {
    tokenizer: Tokenizer,
    controls: HashMap<String, Token>,
}

impl Inkling2Tokenizer {
    pub fn load(path: &Path) -> Result<Self> {
        let mut bytes = Vec::new();
        File::open(path)
            .map_err(failure)?
            .take(ARTIFACT_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(failure)?;
        if bytes.len() as u64 != ARTIFACT_BYTES
            || format!("{:x}", Sha256::digest(&bytes)) != ARTIFACT_SHA
        {
            return Err(failure(
                "tokenizer.json does not match the pinned first-party artifact",
            ));
        }
        let mut tokenizer = Tokenizer::from_bytes(bytes).map_err(failure)?;
        let added = tokenizer.get_added_tokens_decoder();
        if tokenizer.get_vocab_size(false) != FIRST_CONTROL as usize
            || tokenizer.get_vocab_size(true) != VOCAB_SIZE as usize
            || added.len() != (VOCAB_SIZE - FIRST_CONTROL) as usize
            || [
                (BOS, "<|begin_of_text|>"),
                (EOS, "<|content_model_end_sampling|>"),
                (PAD, "<|endoftext|>"),
            ]
            .into_iter()
            .any(|(id, wanted)| tokenizer.id_to_token(id).as_deref() != Some(wanted))
        {
            return Err(failure("unexpected token-ID inventory"));
        }
        let mut controls = HashMap::with_capacity(added.len());
        for (id, token) in added {
            let t = &token.content;
            if !token.special
                || token.normalized
                || token.single_word
                || token.lstrip
                || token.rstrip
                || !(FIRST_CONTROL..VOCAB_SIZE).contains(&id)
                || !t.is_ascii()
                || !(4..=MAX_CONTROL).contains(&t.len())
                || !t.starts_with("<|")
                || !t.ends_with("|>")
                || t[2..t.len() - 2].contains("<|")
                || t[2..t.len() - 2].contains("|>")
                || controls.insert(token.content, id).is_some()
            {
                return Err(failure("unexpected control-token inventory"));
            }
        }
        // Tokenizers names this flag from the model's point of view: true
        // bypasses AddedToken special matching and encodes the spelling as text.
        tokenizer.set_encode_special_tokens(true);
        Ok(Self {
            tokenizer,
            controls,
        })
    }

    /// Encode ordinary text without interpreting control spellings or adding wrapper IDs.
    pub fn encode(&self, text: &str) -> Result<Vec<Token>> {
        let e = self.tokenizer.encode_fast(text, false).map_err(failure)?;
        if e.get_ids().iter().any(|&id| id >= FIRST_CONTROL) {
            return Err(failure("plain text produced a control or foreign ID"));
        }
        Ok(e.get_ids().to_vec())
    }

    /// Encode exact control literals in already-framed text, without adding any.
    /// Do not use this entry point directly on untrusted prompt text.
    pub fn encode_controls(&self, text: &str) -> Result<Vec<Token>> {
        let mut ids = Vec::new();
        let mut from = 0;
        for (start, _) in text.match_indices("<|") {
            if start < from {
                continue;
            }
            let tail = &text.as_bytes()[start + 2..];
            let search = &tail[..tail.len().min(MAX_CONTROL - 2)];
            let Some(end) = search.windows(2).position(|p| p == b"|>") else {
                continue;
            };
            // The matched ASCII closer means this index is a UTF-8 boundary.
            let stop = start + end + 4;
            if let Some(&id) = self.controls.get(&text[start..stop]) {
                ids.extend(self.encode(&text[from..start])?);
                ids.push(id);
                from = stop;
            }
        }
        ids.extend(self.encode(&text[from..])?);
        Ok(ids)
    }

    /// Join the stored token bytes without decoding partial UTF-8 prematurely.
    pub fn decode_bytes(&self, ids: &[Token]) -> Result<Vec<u8>> {
        let mut bytes = Vec::new();
        for &id in ids {
            if id >= VOCAB_SIZE {
                return Err(failure(format_args!("no tokenizer entry for ID {id}")));
            }
            let piece = self
                .tokenizer
                .id_to_token(id)
                .ok_or_else(|| failure(format_args!("no tokenizer entry for ID {id}")))?;
            if id >= FIRST_CONTROL {
                bytes.extend_from_slice(piece.as_bytes());
            } else {
                for c in piece.chars() {
                    let byte = BYTE_ALPHABET
                        .get(c as usize)
                        .copied()
                        .flatten()
                        .ok_or_else(|| failure(format_args!("invalid byte piece at ID {id}")))?;
                    bytes.push(byte);
                }
            }
        }
        Ok(bytes)
    }

    /// Decode valid IDs, replacing invalid UTF-8 as in the Strata text codec.
    pub fn decode(&self, ids: &[Token]) -> Result<String> {
        let bytes = self.decode_bytes(ids)?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }
}

const BYTE_ALPHABET: [Option<u8>; 324] = {
    let mut map = [None; 324];
    let mut b = 0;
    let mut virtual_char = 256;
    while b < 256 {
        let c = if (b >= 33 && b <= 126) || (b >= 161 && b <= 172) || b >= 174 {
            b
        } else {
            let c = virtual_char;
            virtual_char += 1;
            c
        };
        map[c] = Some(b as u8);
        b += 1;
    }
    map
};

fn failure(msg: impl std::fmt::Display) -> Error {
    Error::Backend(format!("pinned Inkling-2 tokenizer: {msg}"))
}
