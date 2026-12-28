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
/// (`docs/research/dense-targets.md`), so this is far above any real split and
/// still bounded.
pub const MAX_SHARDS: usize = 256;

fn invalid(description: &str) -> Error {
    Error::Backend(format!("shard manifest: {description}"))
}

/// Codecs the manifest can size. Membership is pinned to block geometry the
/// engine already carries in [`crate::quant_codecs`]; a codec without a pinned
/// block size (for example `IQ2_XXS`, which appears in both target packs but has
/// no constants here) is rejected instead of being guessed.
#[allow(non_camel_case_types)] // GGML spelling: `Q4_K`, not `Q4k`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Codec {
    Q2_0,
    Q2_K,
    Q3_K,
    Q4_K,
    Iq2Xs,
    Iq1S,
    Iq1M,
}

impl Codec {
    /// Every codec the manifest accepts, in stable order.
    pub const ALL: [Self; 7] = [
        Self::Q2_0,
        Self::Q2_K,
        Self::Q3_K,
        Self::Q4_K,
        Self::Iq2Xs,
        Self::Iq1S,
        Self::Iq1M,
    ];

    /// The manifest spelling. Case-sensitive: `Q4_K`, not `q4_k`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Q2_0 => "Q2_0",
            Self::Q2_K => "Q2_K",
            Self::Q3_K => "Q3_K",
            Self::Q4_K => "Q4_K",
            Self::Iq2Xs => "IQ2_XS",
            Self::Iq1S => "IQ1_S",
            Self::Iq1M => "IQ1_M",
        }
    }

    /// Exact, case-sensitive lookup.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|codec| codec.name() == name)
    }

    /// Values encoded by one block of this codec.
    pub fn block_values(self) -> usize {
        match self {
            // Q2_0 is the one 64-value codec here (GGML QK2_0).
            Self::Q2_0 => crate::quant_codecs::QK2_0,
            _ => crate::quant_codecs::QK_K,
        }
    }

    /// Bytes one block occupies, from the engine's pinned GGML constants.
    pub fn block_bytes(self) -> usize {
        match self {
            Self::Q2_0 => crate::quant_codecs::Q2_0_BLOCK_BYTES,
            Self::Q2_K => crate::quant_codecs::Q2_K_BLOCK_BYTES,
            Self::Q3_K => crate::quant_codecs::Q3_K_BLOCK_BYTES,
            Self::Q4_K => crate::quant_codecs::Q4_K_BLOCK_BYTES,
            Self::Iq2Xs => crate::quant_codecs::IQ2_XS_BLOCK_BYTES,
            Self::Iq1S => crate::quant_codecs::IQ1_S_BLOCK_BYTES,
            Self::Iq1M => crate::quant_codecs::IQ1_M_BLOCK_BYTES,
        }
    }

    /// Encoded byte length of one shard slice, or `None` when a tensor slice is
    /// not a whole number of blocks. A shard range is bank-aligned by
    /// construction, so this is only reachable through a caller-built geometry
    /// that skipped validation; the per-tensor check is here because block
    /// alignment is a property of each tensor's rows, not of their sum.
    pub fn encoded_bytes(self, hidden: usize, start: usize, end: usize) -> Option<usize> {
        let per_tensor = end.checked_sub(start)?.checked_mul(hidden)?;
        let per_block = self.block_values();
        if per_block == 0 || !per_tensor.is_multiple_of(per_block) {
            return None;
        }
        let values = per_tensor.checked_mul(TENSORS)?;
        (values / per_block).checked_mul(self.block_bytes())
    }
}

/// What the caller believes it is binding. Both dimensions and the target name
/// are compared against the manifest, so a correctly shaped manifest for the
/// other dense target is refused instead of being accepted for coinciding
/// arithmetic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Geometry<'a> {
    pub target: &'a str,
    pub hidden: usize,
    pub intermediate: usize,
}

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

fn validate_target(target: &str) -> Result<()> {
    if target.is_empty() || target.len() > MAX_TARGET {
        return Err(invalid("target must be 1..=64 characters"));
    }
    if !target.bytes().all(|byte| {
        byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'-' | b'.')
    }) {
        return Err(invalid(
            "target must be lowercase ASCII letters, digits, `-` or `.`",
        ));
    }
    Ok(())
}

/// Canonical unsigned decimal: digits only, no sign, no separator, no leading
/// zero (so `to_text` and `parse` are exact inverses).
fn parse_count(value: &str) -> Option<usize> {
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    if value.len() > 1 && value.starts_with('0') {
        return None;
    }
    value.parse().ok()
}

fn parse_shard(line: &str, position: usize, hidden: usize, codec: Codec) -> Result<Entry> {
    let fields: Vec<&str> = line.split(' ').collect();
    if fields.first() != Some(&"shard") {
        return Err(invalid(&format!(
            "expected only `shard` lines after `codec`, found `{}`",
            fields.first().copied().unwrap_or("")
        )));
    }
    if fields.len() != 6 {
        return Err(invalid(
            "a shard line is `shard <index> <start> <end> <bytes> <digest>`",
        ));
    }
    let mut counts = [0usize; 4];
    for (slot, text) in counts.iter_mut().zip(&fields[1..5]) {
        *slot = parse_count(text)
            .ok_or_else(|| invalid(&format!("shard field `{text}` is not canonical decimal")))?;
    }
    let [index, start, end, bytes] = counts;
    if index != position {
        return Err(invalid(&format!(
            "shard {index} is out of order; index {position} was expected here"
        )));
    }
    if start >= end {
        return Err(invalid(&format!("shard {index} range must be non-empty")));
    }
    if !start.is_multiple_of(BANK) || !end.is_multiple_of(BANK) {
        return Err(invalid(&format!(
            "shard {index} boundaries must be whole banks"
        )));
    }
    let derived = codec
        .encoded_bytes(hidden, start, end)
        .ok_or_else(|| invalid(&format!("shard {index} is not a whole number of blocks")))?;
    if bytes != derived {
        return Err(invalid(&format!(
            "shard {index} declares {bytes} bytes but the codec derives {derived}"
        )));
    }
    let (algorithm, hex) = fields[5]
        .split_once(':')
        .ok_or_else(|| invalid("shard digest must be `<algorithm>:<hex>`"))?;
    if algorithm != DIGEST_ALGORITHM {
        return Err(invalid(&format!(
            "shard {index} uses digest algorithm `{algorithm}`; this loader verifies only `{DIGEST_ALGORITHM}` and refuses to load an unverified shard"
        )));
    }
    let digest =
        parse_hex16(hex).ok_or_else(|| invalid("shard digest must be 16 lowercase hex digits"))?;
    Ok(Entry {
        index,
        start,
        end,
        bytes,
        digest,
    })
}

fn parse_hex16(text: &str) -> Option<u64> {
    if text.len() != 16 {
        return None;
    }
    let mut value = 0u64;
    for byte in text.bytes() {
        let digit = match byte {
            b'0'..=b'9' => u64::from(byte - b'0'),
            b'a'..=b'f' => u64::from(byte - b'a') + 10,
            _ => return None,
        };
        value = (value << 4) | digit;
    }
    Some(value)
}
