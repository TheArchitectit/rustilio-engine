// spec: inkling2-raw-tokenizer-01, inkling2-raw-tokenizer-02, inkling2-raw-tokenizer-03
//! Raw codec for the pinned first-party Inkling-2-Mini tokenizer.
//!
//! Plain text does not recognize control markers. The explicit control-aware
//! path is for already-framed text; neither mode applies a chat template.
use rustilio_base::{Error, Result, Token};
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

/// Incremental decoding for the same stored byte pieces as one-shot decode.
/// A valid UTF-8 prefix is emitted immediately. At most three incomplete
/// trailing bytes remain between calls; malformed bytes use the same lossy policy.
#[cfg(any(test, feature = "strata-native-index"))]
pub(crate) struct Inkling2TextStream<'a> {
    codec: &'a Inkling2Tokenizer,
    pending: Utf8Tail,
}

#[cfg(any(test, feature = "strata-native-index"))]
impl<'a> Inkling2TextStream<'a> {
    pub(crate) fn new(codec: &'a Inkling2Tokenizer) -> Self {
        Self {
            codec,
            pending: Utf8Tail::default(),
        }
    }

    pub(crate) fn push(&mut self, id: Token) -> Result<String> {
        Ok(self.pending.push(&self.codec.decode_bytes(&[id])?))
    }

    pub(crate) fn finish(self) -> String {
        self.pending.finish()
    }
}

#[cfg(any(test, feature = "strata-native-index"))]
#[derive(Default)]
struct Utf8Tail(Vec<u8>);

#[cfg(any(test, feature = "strata-native-index"))]
impl Utf8Tail {
    fn push(&mut self, bytes: &[u8]) -> String {
        self.0.extend_from_slice(bytes);
        let mut delta = String::new();
        let mut offset = 0;
        loop {
            let rest = &self.0[offset..];
            match std::str::from_utf8(rest) {
                Ok(valid) => {
                    delta.push_str(valid);
                    offset = self.0.len();
                    break;
                }
                Err(error) => {
                    let valid = error.valid_up_to();
                    delta.push_str(
                        std::str::from_utf8(&rest[..valid]).expect("validated UTF-8 prefix"),
                    );
                    offset += valid;
                    let Some(invalid_len) = error.error_len() else {
                        break;
                    };
                    delta.push('\u{fffd}');
                    offset += invalid_len;
                }
            }
        }
        drop(self.0.drain(..offset));
        debug_assert!(self.0.len() <= 3);
        delta
    }

    fn finish(self) -> String {
        String::from_utf8_lossy(&self.0).into_owned()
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

#[cfg(test)]
mod incremental_tests {
    use super::*;

    #[test]
    fn utf8_tail_matches_batch_lossy_at_all_two_cut_boundaries() {
        let cases: &[&[u8]] = &[
            b"",
            b"pip install",
            b"a\xc2\xa2\xe2\x82\xac\xf0\x9f\x92\xa9z",
            b"\xe2\x82",
            b"\x80\xff\xe2\x82A\xf0\x9f\x92",
            b"\xed\xa0\x80\xf4\x90\x80\x80",
            b"\xe2\x28\xa1\xc0\xaf\xf0\x9f\xf0\x9f\x92\xa9",
        ];
        for &case in cases {
            for first in 0..=case.len() {
                for second in first..=case.len() {
                    let mut decoder = Utf8Tail::default();
                    let mut answer = String::new();
                    for bytes in [&case[..first], &case[first..second], &case[second..]] {
                        answer.push_str(&decoder.push(bytes));
                        assert!(decoder.0.len() <= 3);
                    }
                    answer.push_str(&decoder.finish());
                    assert_eq!(
                        answer,
                        String::from_utf8_lossy(case),
                        "{case:02x?}, {first}, {second}"
                    );
                }
            }
        }
    }

    #[test]
    #[ignore = "requires the verified public Inkling-2 tokenizer JSON"]
    fn inkling_text_stream_preserves_split_byte_tokens_and_replacement_policy() {
        let file = std::env::var_os("INKLING_NATIVE_RAW_TOKENIZER").expect("pinned tokenizer path");
        let codec = Inkling2Tokenizer::load(Path::new(&file)).unwrap();
        let cases: &[(&[Token], &[&str], &str)] = &[
            (&[158, 224, 105], &["", "", "€"], ""),
            (&[172, 253, 240, 102], &["", "", "", "\u{1F4A9}"], ""),
            (
                &[222, 187, 158, 224, 32, 172, 253, 240],
                &["\u{FFFD}", "\u{FFFD}", "", "", "\u{FFFD}A", "", "", ""],
                "\u{FFFD}",
            ),
            (
                &[158, 7, 222, 169, 254, 222],
                &[
                    "",
                    "\u{FFFD}(",
                    "\u{FFFD}",
                    "",
                    "\u{FFFD}\u{FFFD}",
                    "\u{FFFD}",
                ],
                "",
            ),
        ];
        for &(ids, expected, suffix) in cases {
            let mut stream = Inkling2TextStream::new(&codec);
            let deltas: Vec<_> = ids.iter().map(|&id| stream.push(id).unwrap()).collect();
            assert_eq!(deltas, expected);
            assert_eq!(stream.finish(), suffix);
            assert_eq!(
                [deltas.concat(), suffix.into()].concat(),
                codec.decode(ids).unwrap()
            );
        }
        let mut stream = Inkling2TextStream::new(&codec);
        assert_eq!(stream.push(158).unwrap(), "");
        assert!(stream.push(VOCAB_SIZE).is_err());
        assert_eq!(stream.push(224).unwrap(), "");
        assert_eq!(stream.push(105).unwrap(), "€");
        assert_eq!(stream.finish(), "");
    }
}
