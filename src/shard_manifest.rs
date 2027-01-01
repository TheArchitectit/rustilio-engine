// spec: recover-packed-dense-06
//! Closed shard manifest and fail-closed loader validation for the dense FFN.
//!
//! Queue item 35. [`crate::ffn_shard`] splits the intermediate axis into shards
//! at run time; this module is the *record* of that split: a text manifest that
//! names the target, the two geometry dimensions, the packed codec and one entry
//! per shard, and a loader that accepts a shard set only when the set is
//! **closed** — exact tiling of `[0, intermediate)` in whole banks, one entry per
//! index, a byte length derived from the codec's own block geometry, and a
//! content digest that matches the payload the caller supplies.
//!
//! The validation is deliberately all-or-nothing. There is no partial plan and
//! no fallback path: a missing shard, a duplicate or unknown index, a short or
//! long payload, a digest mismatch, an unknown codec, an unknown digest algorithm
//! or a geometry mismatch returns an error and no [`Plan`]. A loader that
//! silently skips an unverified shard would make every later row number a claim
//! about data nobody checked, so the absence of a fallback is the point of the
//! module rather than an omission.
//!
//! The digest is FNV-1a 64 over the shard payload. It is an integrity check
//! against truncation, splicing and accidental edits inside one run; it is not
//! a cryptographic boundary, and the manifest says so by naming the algorithm
//! per shard (`fnv1a64:…`) instead of leaving it implicit. A manifest with any
//! other algorithm is rejected, not downgraded.
//!
//! Everything here is text parsing and byte arithmetic on caller-supplied
//! slices: no pack is opened, no weights are read, no device, no driver, no
//! service, no download. The tests build payloads of the derived length in
//! memory.

use crate::ffn_shard::{BANK, Ffn, Shard};
use crate::{Error, Result};

/// First line of every manifest.
pub const HEADER: &str = "rustilio-shard-manifest v1";
/// The only digest algorithm this loader verifies. Named per shard so an
/// unsupported scheme is an error rather than an unverified accept.
pub const DIGEST_ALGORITHM: &str = "fnv1a64";
/// Tensors one shard covers: `gate` rows, `up` rows and `down` columns all use
/// the same intermediate range, so a shard's payload is three encoded slices.
pub const TENSORS: usize = 3;
/// Largest manifest text accepted, so a hostile file cannot be parsed unbounded.
pub const MAX_BYTES: usize = 1 << 20;
/// Largest accepted target identifier.
pub const MAX_TARGET: usize = 64;
/// Largest accepted shard count. Both dense targets have at most 78 banks
/// (`docs/history/dense-targets.md`), so this is far above any real split and
/// still bounded.
pub const MAX_SHARDS: usize = 256;

fn invalid(description: &str) -> Error {
    Error::Backend(format!("shard manifest: {description}"))
}

mod codec;
pub use codec::{Codec, Geometry};

/// One shard line: an intermediate range plus the encoded length and content
/// digest of that shard's three tensor slices.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    index: usize,
    start: usize,
    end: usize,
    bytes: usize,
    digest: u64,
}

impl Entry {
    pub fn index(&self) -> usize {
        self.index
    }
    pub fn start(&self) -> usize {
        self.start
    }
    pub fn end(&self) -> usize {
        self.end
    }
    pub fn len(&self) -> usize {
        self.end - self.start
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn bytes(&self) -> usize {
        self.bytes
    }
    pub fn digest(&self) -> u64 {
        self.digest
    }
}

/// A parsed, validated, closed manifest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Manifest {
    target: String,
    hidden: usize,
    intermediate: usize,
    codec: Codec,
    shards: Vec<Entry>,
}

impl Manifest {
    /// Parse and validate a manifest. Every failure is an error; nothing is
    /// repaired, defaulted or skipped.
    pub fn parse(text: &str) -> Result<Self> {
        if text.len() > MAX_BYTES {
            return Err(invalid("text exceeds the manifest size limit"));
        }
        if text.contains('\0') {
            return Err(invalid("manifest contains a NUL byte"));
        }
        if text.bytes().any(|byte| byte < 0x20 && byte != b'\n') {
            return Err(invalid(
                "manifest contains a control character; entries are LF-terminated ASCII",
            ));
        }
        let body = text.strip_suffix('\n').unwrap_or(text);
        if body.is_empty() {
            return Err(invalid("manifest is empty"));
        }
        let mut lines = body.split('\n');
        let header = lines.next().expect("nonempty body");
        if header != HEADER {
            return Err(invalid("first line must be `rustilio-shard-manifest v1`"));
        }

        let target = parse_scalar(lines.next(), "target")?;
        validate_target(target)?;
        let hidden = parse_dimension(lines.next(), "hidden")?;
        let intermediate = parse_dimension(lines.next(), "intermediate")?;
        if !intermediate.is_multiple_of(BANK) {
            return Err(invalid(
                "intermediate must be a whole number of banks so a shard boundary cannot split a block",
            ));
        }
        let codec_text = parse_scalar(lines.next(), "codec")?;
        let codec = Codec::from_name(codec_text).ok_or_else(|| {
            invalid(&format!(
                "unsupported codec `{codec_text}`: the engine has no pinned block geometry for it"
            ))
        })?;

        let mut shards = Vec::new();
        for (position, line) in lines.enumerate() {
            if line.is_empty() {
                return Err(invalid("blank line inside the manifest"));
            }
            if shards.len() >= MAX_SHARDS {
                return Err(invalid("too many shards"));
            }
            shards.push(parse_shard(line, position, hidden, codec)?);
        }
        if shards.is_empty() {
            return Err(invalid("manifest declares no shards"));
        }

        let manifest = Self {
            target: target.to_string(),
            hidden,
            intermediate,
            codec,
            shards,
        };
        manifest.check_closed()?;
        Ok(manifest)
    }

    /// Re-validate the tiling. Called by [`Manifest::parse`] and available for
    /// callers that build a manifest through a future writer.
    pub fn check_closed(&self) -> Result<()> {
        if self.shards.len() > MAX_SHARDS {
            return Err(invalid("too many shards"));
        }
        if self.hidden == 0 || self.intermediate == 0 {
            return Err(invalid("geometry dimensions must be nonzero"));
        }
        let mut next = 0usize;
        for (position, entry) in self.shards.iter().enumerate() {
            if entry.index != position {
                return Err(invalid("shard indices must be consecutive from zero"));
            }
            if entry.start != next {
                return Err(invalid(
                    "shards must tile the intermediate range without a gap or an overlap",
                ));
            }
            if entry.is_empty() {
                return Err(invalid("shard range must be non-empty"));
            }
            if !entry.start.is_multiple_of(BANK) || !entry.end.is_multiple_of(BANK) {
                return Err(invalid(
                    "shard boundaries must fall on bank boundaries so a block is never split",
                ));
            }
            if entry.end > self.intermediate {
                return Err(invalid("shard range runs past the intermediate size"));
            }
            let derived = self
                .codec
                .encoded_bytes(self.hidden, entry.start, entry.end)
                .ok_or_else(|| invalid("shard range is not a whole number of codec blocks"))?;
            if entry.bytes != derived {
                return Err(invalid(&format!(
                    "shard {} declares {} bytes but {} x {} x {} values in {} demand {derived}",
                    entry.index,
                    entry.bytes,
                    entry.len(),
                    self.hidden,
                    TENSORS,
                    self.codec.name(),
                )));
            }
            next = entry.end;
        }
        if next != self.intermediate {
            return Err(invalid(
                "partition must end exactly at the intermediate size",
            ));
        }
        Ok(())
    }

    pub fn target(&self) -> &str {
        &self.target
    }
    pub fn hidden(&self) -> usize {
        self.hidden
    }
    pub fn intermediate(&self) -> usize {
        self.intermediate
    }
    pub fn codec(&self) -> Codec {
        self.codec
    }
    pub fn shards(&self) -> &[Entry] {
        &self.shards
    }

    /// The manifest's ranges as the operator's own shard type, for
    /// [`Ffn::check_partition`] and `Ffn::forward_shards`.
    pub fn partition(&self) -> Vec<Shard> {
        self.shards
            .iter()
            .map(|entry| {
                Shard::new(entry.index, entry.start, entry.end)
                    .expect("validated shard range is non-empty")
            })
            .collect()
    }

    /// Check that an FFN has the manifest's geometry and that the manifest's
    /// ranges tile it. Records the same values the operator would consume.
    pub fn check_against(&self, ffn: &Ffn<'_>) -> Result<()> {
        if ffn.hidden() != self.hidden {
            return Err(invalid(&format!(
                "manifest hidden {} does not match FFN hidden {}",
                self.hidden,
                ffn.hidden()
            )));
        }
        if ffn.intermediate() != self.intermediate {
            return Err(invalid(&format!(
                "manifest intermediate {} does not match FFN intermediate {}",
                self.intermediate,
                ffn.intermediate()
            )));
        }
        ffn.check_partition(&self.partition())
    }

    /// Validate caller-supplied payloads and return a bound [`Plan`].
    ///
    /// `payloads` is keyed by shard index. Every manifest shard must be present
    /// exactly once, with the derived length and the declared digest. The
    /// function holds no partial state: an error means nothing is bound.
    pub fn bind(&self, expect: Geometry<'_>, payloads: &[(usize, &[u8])]) -> Result<Plan> {
        if expect.target != self.target {
            return Err(invalid(&format!(
                "manifest target `{}` does not match requested `{}`",
                self.target, expect.target
            )));
        }
        if expect.hidden != self.hidden || expect.intermediate != self.intermediate {
            return Err(invalid(&format!(
                "manifest geometry {}x{} does not match requested {}x{}",
                self.hidden, self.intermediate, expect.hidden, expect.intermediate
            )));
        }
        let mut seen = vec![false; self.shards.len()];
        let mut bound = vec![None; self.shards.len()];
        for (index, payload) in payloads {
            let Some(slot) = seen.get_mut(*index) else {
                return Err(invalid(&format!(
                    "payload names shard {index}, which the manifest does not declare"
                )));
            };
            if *slot {
                return Err(invalid(&format!("shard {index} was supplied twice")));
            }
            *slot = true;
            let entry = &self.shards[*index];
            if payload.len() != entry.bytes {
                return Err(invalid(&format!(
                    "shard {index} payload is {} bytes, manifest derives {}",
                    payload.len(),
                    entry.bytes
                )));
            }
            let actual = digest(payload);
            if actual != entry.digest {
                return Err(invalid(&format!(
                    "shard {index} digest is {}, manifest declares {}",
                    digest_tag(actual),
                    digest_tag(entry.digest)
                )));
            }
            bound[*index] = Some(Bound {
                shard: Shard::new(entry.index, entry.start, entry.end)
                    .expect("validated shard range is non-empty"),
                bytes: entry.bytes,
                digest: entry.digest,
            });
        }
        for (index, present) in seen.iter().enumerate() {
            if !present {
                return Err(invalid(&format!(
                    "shard {index} is missing; a closed set is all-or-nothing"
                )));
            }
        }
        let shards: Vec<Bound> = bound
            .into_iter()
            .map(|slot| slot.expect("every shard was present"))
            .collect();
        Ok(Plan {
            target: self.target.clone(),
            hidden: self.hidden,
            intermediate: self.intermediate,
            codec: self.codec,
            shards,
        })
    }

    /// Canonical text for this manifest. Parsing it back is the identity.
    pub fn to_text(&self) -> String {
        let mut text = String::new();
        text.push_str(HEADER);
        text.push('\n');
        text.push_str("target ");
        text.push_str(&self.target);
        text.push('\n');
        text.push_str(&format!("hidden {}\n", self.hidden));
        text.push_str(&format!("intermediate {}\n", self.intermediate));
        text.push_str(&format!("codec {}\n", self.codec.name()));
        for entry in &self.shards {
            text.push_str(&format!(
                "shard {} {} {} {} {}\n",
                entry.index,
                entry.start,
                entry.end,
                entry.bytes,
                digest_tag(entry.digest)
            ));
        }
        text
    }
}

/// One verified shard. Only [`Manifest::bind`] constructs these.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bound {
    shard: Shard,
    bytes: usize,
    digest: u64,
}

impl Bound {
    pub fn shard(&self) -> Shard {
        self.shard
    }
    pub fn index(&self) -> usize {
        self.shard.index()
    }
    pub fn start(&self) -> usize {
        self.shard.range().start
    }
    pub fn end(&self) -> usize {
        self.shard.range().end
    }
    pub fn bytes(&self) -> usize {
        self.bytes
    }
    pub fn digest(&self) -> u64 {
        self.digest
    }

    /// Re-check one payload against this binding. A later loader can call this
    /// before decode instead of trusting that nothing changed since bind.
    pub fn verify(&self, payload: &[u8]) -> Result<()> {
        if payload.len() != self.bytes {
            return Err(invalid(&format!(
                "shard {} payload is {} bytes, binding records {}",
                self.index(),
                payload.len(),
                self.bytes
            )));
        }
        let actual = digest(payload);
        if actual != self.digest {
            return Err(invalid(&format!(
                "shard {} digest is {}, binding records {}",
                self.index(),
                digest_tag(actual),
                digest_tag(self.digest)
            )));
        }
        Ok(())
    }
}

/// A closed, verified shard set. It carries ranges and digests, not weights.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    target: String,
    hidden: usize,
    intermediate: usize,
    codec: Codec,
    shards: Vec<Bound>,
}

impl Plan {
    pub fn target(&self) -> &str {
        &self.target
    }
    pub fn hidden(&self) -> usize {
        self.hidden
    }
    pub fn intermediate(&self) -> usize {
        self.intermediate
    }
    pub fn codec(&self) -> Codec {
        self.codec
    }
    pub fn shards(&self) -> &[Bound] {
        &self.shards
    }

    /// Ranges for [`Ffn::forward_shards`].
    pub fn partition(&self) -> Vec<Shard> {
        self.shards.iter().map(Bound::shard).collect()
    }

    /// Check the plan against an FFN, the same way [`Manifest::check_against`]
    /// does. A plan that passes `bind` still has to match the tensor it is used
    /// with, and that check is here rather than implied.
    pub fn check_against(&self, ffn: &Ffn<'_>) -> Result<()> {
        if ffn.hidden() != self.hidden || ffn.intermediate() != self.intermediate {
            return Err(invalid(&format!(
                "plan geometry {}x{} does not match FFN {}x{}",
                self.hidden,
                self.intermediate,
                ffn.hidden(),
                ffn.intermediate()
            )));
        }
        ffn.check_partition(&self.partition())
    }

    /// Total intermediate values this plan covers, exactly once.
    pub fn covered(&self) -> usize {
        self.shards
            .iter()
            .map(|bound| bound.end() - bound.start())
            .sum()
    }
}

/// FNV-1a 64 over a payload. Integrity within a run, not a signature.
pub fn digest(payload: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in payload {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// The manifest spelling of a digest: `fnv1a64:` plus 16 lowercase hex digits.
pub fn digest_tag(value: u64) -> String {
    format!("{DIGEST_ALGORITHM}:{value:016x}")
}

mod parse;
use parse::*;
