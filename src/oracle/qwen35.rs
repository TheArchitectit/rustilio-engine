//! The CPU oracle: a scalar F32 forward pass over the pinned artifact.
//!
//! The oracle is independent of the graph-state runtime and of the runtime's
//! codecs. It shares only the held-artifact handle and container reader, the
//! bit-exact F16 conversion, the hash and the comparison contract. It reads
//! the artifact's length and whole-file digest before any tensor byte, and
//! every architecture number comes from the file's own metadata.
//!
//! One product is summed in column order in F32. Output rows may be split
//! across threads; the order inside a row never changes, so the result does
//! not depend on the number of threads.

use std::collections::BTreeMap;
use std::io::Read;

use sha2::{Digest, Sha256};

use crate::artifact::{ArtifactAdapter, GgufAdapter, HeldArtifact, TensorView};

use super::config::Config;
use super::inventory::Inventory;
use super::meta::{self, Meta};
use super::ops::{digest, largest};
use super::q6k::thread_count;
use super::qwen35_model::Model;
use super::qwen35_step::{self, State, Trace};

/// The identity of the artifact an oracle is opened for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Identity {
    /// The length of the file in bytes.
    pub len: u64,
    /// The SHA-256 of the whole file.
    pub sha256: [u8; 32],
}

/// How a generation ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    /// The stop token had the largest logit. It is not part of the stream.
    Eos,
    /// The stated maximum number of tokens was generated.
    Maximum,
}

/// A greedy generation from a prompt.
#[derive(Clone, Debug, PartialEq)]
pub struct Stream {
    /// The generated tokens, without the stop token.
    pub tokens: Vec<u32>,
    pub stop: Stop,
}

/// The header of a container: its metadata, and its tensors counted and
/// listed by name. It is read from the start of the file; no tensor byte
/// is read.
pub struct Header {
    pub metadata: BTreeMap<String, Meta>,
    pub inventory: Inventory,
    tensors: Vec<TensorView>,
}

/// The oracle over one held artifact.
pub struct Oracle {
    model: Model,
    metadata: BTreeMap<String, Meta>,
    inventory: Inventory,
    state: State,
    threads: usize,
}

impl Oracle {
    /// The length and the whole-file SHA-256 of a held file.
    pub fn identify(held: &HeldArtifact) -> Result<Identity, String> {
        Ok(Identity {
            len: held.identity().len,
            sha256: whole_file_digest(held)?,
        })
    }

    /// The header of a container.
    pub fn inspect(held: &HeldArtifact) -> Result<Header, String> {
        let view = GgufAdapter
            .read(held)
            .map_err(|failure| format!("the container is not read: {failure}"))?;
        Ok(Header {
            inventory: Inventory::of(&view.tensors),
            metadata: meta::read(held)?,
            tensors: view.tensors,
        })
    }

    /// Open the artifact after checking that it is the expected one.
    ///
    /// The length is compared first, then the SHA-256 of the whole file, and
    /// only then is the container read. A metadata key or a tensor the oracle
    /// does not support is refused by name.
    pub fn open(held: &HeldArtifact, expected: &Identity) -> Result<Self, String> {
        let found = Self::identify(held)?;
        if found.len != expected.len {
            return Err(format!(
                "the artifact is {} bytes long, the pin names {} bytes",
                found.len, expected.len
            ));
        }
        if found.sha256 != expected.sha256 {
            return Err(format!(
                "the artifact's SHA-256 is {}, the pin names {}",
                hex(&found.sha256),
                hex(&expected.sha256)
            ));
        }
        let header = Self::inspect(held)?;
        let config = Config::from_metadata(&header.metadata)?;
        let model = Model::load(held, config, &header.tensors)?;
        let state = State::new(&model);
        Ok(Self {
            model,
            metadata: header.metadata,
            inventory: header.inventory,
            state,
            threads: thread_count(),
        })
    }

    /// The numbers read from the metadata of the file.
    pub fn config(&self) -> &Config {
        &self.model.config
    }

    /// The number of tokens the head scores.
    pub fn vocabulary(&self) -> usize {
        self.model.vocab
    }

    /// The metadata of the container, by key.
    pub fn metadata(&self) -> &BTreeMap<String, Meta> {
        &self.metadata
    }

    /// The tensors of the container, counted.
    pub fn inventory(&self) -> &Inventory {
        &self.inventory
    }

    /// The number of tokens evaluated so far, which is the position of the
    /// next one.
    pub fn position(&self) -> u32 {
        self.state.position
    }

    /// Forget every token: the next one is at position 0.
    pub fn reset(&mut self) {
        self.state = State::new(&self.model);
    }

    /// A copy of the state, to come back to after evaluating other tokens.
    pub fn snapshot(&self) -> State {
        self.state.clone()
    }

    /// Continue from a copy of a state of this oracle.
    pub fn restore(&mut self, state: State) {
        self.state = state;
    }

    /// Evaluate one token at the next position and return the logits that
    /// follow it, one per token of the vocabulary.
    pub fn step(&mut self, token: u32) -> Result<Vec<f32>, String> {
        qwen35_step::step(&self.model, &mut self.state, token, self.threads)
    }

    /// Evaluate one token and return its logits with the sizes of the state
    /// in every layer. The step is the one `step` evaluates.
    pub fn step_traced(&mut self, token: u32) -> Result<(Vec<f32>, Vec<Trace>), String> {
        let mut trace = Vec::new();
        let logits = qwen35_step::step_traced(
            &self.model,
            &mut self.state,
            token,
            self.threads,
            Some(&mut trace),
        )?;
        Ok((logits, trace))
    }

    /// Evaluate a prompt and return the logits that follow its last token.
    ///
    /// The state is reset first, so the prompt starts at position 0.
    pub fn evaluate(&mut self, prompt: &[u32]) -> Result<Vec<f32>, String> {
        self.reset();
        self.extend(prompt)
    }

    /// Evaluate further tokens after the ones already evaluated.
    pub fn extend(&mut self, tokens: &[u32]) -> Result<Vec<f32>, String> {
        let mut logits = Vec::new();
        for &token in tokens {
            logits = self.step(token)?;
        }
        Ok(logits)
    }

    /// Generate greedily from a prompt, starting at position 0.
    ///
    /// The generation ends when the stop token has the largest logit, or
    /// after `max_new` tokens. The stop token is not part of the stream.
    pub fn generate(
        &mut self,
        prompt: &[u32],
        stop: u32,
        max_new: usize,
    ) -> Result<Stream, String> {
        let mut logits = self.evaluate(prompt)?;
        let mut tokens = Vec::new();
        for _ in 0..max_new {
            let next = largest(&logits).ok_or("the logits hold a value that is not finite")?;
            if next == stop {
                return Ok(Stream {
                    tokens,
                    stop: Stop::Eos,
                });
            }
            tokens.push(next);
            logits = self.step(next)?;
        }
        Ok(Stream {
            tokens,
            stop: Stop::Maximum,
        })
    }

    /// The token with the largest logit, the lowest id on a tie.
    pub fn largest(logits: &[f32]) -> Option<u32> {
        largest(logits)
    }

    /// The SHA-256 of the logits as native little-endian F32 bytes, in token
    /// order.
    pub fn digest(logits: &[f32]) -> [u8; 32] {
        digest(logits)
    }
}

/// The SHA-256 of every byte of the held file, read once in order.
fn whole_file_digest(held: &HeldArtifact) -> Result<[u8; 32], String> {
    let mut reader = held.reader();
    let mut hasher = Sha256::new();
    let mut buffer = vec![0_u8; 1 << 20];
    loop {
        let read = reader
            .read(&mut buffer)
            .map_err(|failure| format!("the artifact is not read: {failure}"))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    let mut out = [0_u8; 32];
    out.copy_from_slice(&hasher.finalize());
    Ok(out)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_artifact_of_another_length_is_refused_before_it_is_read() {
        let file = tempfile::NamedTempFile::new().expect("a temporary file");
        std::fs::write(file.path(), b"not a model").expect("the file is written");
        let held = HeldArtifact::open(file.path()).expect("the file is held");
        let expected = Identity {
            len: held.identity().len + 1,
            sha256: [0_u8; 32],
        };
        let failure = refusal(&held, &expected);
        assert!(failure.contains("bytes long"), "{failure}");

        let expected = Oracle::identify(&held).expect("the file is read");
        let failure = refusal(&held, &expected);
        assert!(failure.contains("container"), "{failure}");
        // The header of a file that is not a container is refused as well.
        assert!(Oracle::inspect(&held).is_err());

        let mut wrong = expected;
        wrong.sha256[0] ^= 0xFF;
        let failure = refusal(&held, &wrong);
        assert!(failure.contains("SHA-256"), "{failure}");
    }

    /// The message of a refused open.
    fn refusal(held: &HeldArtifact, expected: &Identity) -> String {
        match Oracle::open(held, expected) {
            Err(failure) => failure,
            Ok(_) => panic!("the artifact is not the expected one"),
        }
    }

    #[test]
    fn the_whole_file_digest_is_the_sha256_of_the_bytes() {
        let bytes: Vec<u8> = (0..=255_u8).cycle().take(1_000_003).collect();
        let file = tempfile::NamedTempFile::new().expect("a temporary file");
        std::fs::write(file.path(), &bytes).expect("the file is written");
        let held = HeldArtifact::open(file.path()).expect("the file is held");
        assert_eq!(
            whole_file_digest(&held).unwrap()[..],
            Sha256::digest(&bytes)[..]
        );
    }

    #[test]
    fn the_helpers_match_their_definitions() {
        assert_eq!(Oracle::largest(&[1.0, 2.0, 2.0]), Some(1));
        assert_eq!(Oracle::largest(&[]), None);
        assert_eq!(Oracle::digest(&[1.0])[..], digest(&[1.0])[..]);
        assert_eq!(hex(&[0xDE, 0xAD]), "dead");
    }
}
