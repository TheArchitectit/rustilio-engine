//! The comparison contract and the pin file format.
//!
//! The bounds and the pass condition are declared in
//! `openspec/changes/product-core/evidence/p12b/00-declarations.md`, written
//! before any comparison existed. Nothing here chooses a number of its own.

use std::collections::HashSet;

/// A tolerance pair of the declared form `atol + rtol * abs(reference)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LogitTolerance {
    pub atol: f64,
    pub rtol: f64,
}

/// The workload contract WC-03 pair for the Phase 1 artifact, as declared in
/// `openspec/changes/product-core/evidence/p12b/00-declarations.md`
/// (absolute `1e-3`, relative `1e-3`).
pub const WC03_TOLERANCE: LogitTolerance = LogitTolerance {
    atol: 1e-3,
    rtol: 1e-3,
};

/// One pinned input with the stream the external CPU reference produced.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PinnedCase {
    pub id: String,
    pub prompt: Vec<u32>,
    pub expected: Vec<u32>,
    pub stop_token: u32,
    pub stop_reason: String,
    /// One slot per compared position, in order: the last prompt position,
    /// then one per expected token.
    ///
    /// Each slot holds the SHA-256 of the oracle's logits at that position.
    /// A slot is zero, which means empty, until the oracle has run for that
    /// position and its stream is recorded as matching the pin. A case whose
    /// oracle stream is not recorded as matching holds no digest.
    pub logit_digests: Vec<[u8; 32]>,
}

/// A digest slot that holds no digest yet.
pub const EMPTY_DIGEST: [u8; 32] = [0_u8; 32];

impl PinnedCase {
    /// The number of positions a comparison covers: the last prompt position,
    /// then one per expected token.
    pub fn compared_positions(&self) -> usize {
        1 + self.expected.len()
    }

    /// The oracle's logit digest at `position`, or `None` while that slot is
    /// empty.
    pub fn logit_digest(&self, position: usize) -> Option<[u8; 32]> {
        match self.logit_digests.get(position) {
            Some(&digest) if digest != EMPTY_DIGEST => Some(digest),
            _ => None,
        }
    }
}

/// The pinned inputs and the identity of what they are pinned to.
///
/// `Pins` has no `Eq` because the tolerance terms are floats.
#[derive(Clone, Debug, PartialEq)]
pub struct Pins {
    /// The C-CAL-1 freeze hash, the SHA-256 of the corpus `SHA256SUMS` file.
    pub corpus_freeze: [u8; 32],
    /// The length and the whole-file SHA-256 of the held artifact.
    pub artifact_len: u64,
    pub artifact_sha256: [u8; 32],
    pub eos: u32,
    pub tolerance: LogitTolerance,
    pub cases: Vec<PinnedCase>,
}

const MAGIC: &[u8; 8] = b"Q35PIN1\0";

/// The corpus freeze hash: the SHA-256 of the bytes of `SHA256SUMS`.
pub fn corpus_freeze_hash(sums: &[u8]) -> [u8; 32] {
    use sha2::{Digest, Sha256};

    Sha256::digest(sums).into()
}

/// The result of comparing the logits of one position.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LogitReport {
    /// The compared position. `0` is the last prompt position; `n` is the
    /// logits that follow the `n`-th expected token.
    pub position: usize,
    pub passes: bool,
    /// The largest absolute difference over the vocabulary.
    pub max_abs_diff: f64,
    /// The vocabulary index of `max_abs_diff`.
    pub max_abs_diff_at: usize,
    /// The token with the largest logit in the reference and in the actual
    /// values, the lowest id on a tie.
    pub reference_argmax: u32,
    pub actual_argmax: u32,
    /// Whether any value of either vector is not finite.
    pub not_finite: bool,
}

impl LogitReport {
    /// The same report, for the compared position `position`.
    pub fn at_position(mut self, position: usize) -> Self {
        self.position = position;
        self
    }
}

/// Compare the logits of one position under the declared condition.
///
/// The vectors pass when every value of both is finite, when
/// `abs(reference - actual) <= atol + rtol * abs(reference)` holds for every
/// value, and when the largest logit is at the same token in both.
///
/// Vectors of different lengths are refused. The report carries position 0;
/// [`LogitReport::at_position`] names another position.
pub fn compare_logits(
    reference: &[f32],
    actual: &[f32],
    tolerance: LogitTolerance,
) -> Result<LogitReport, String> {
    if reference.len() != actual.len() {
        return Err(format!(
            "logit vectors differ in length: reference {}, actual {}",
            reference.len(),
            actual.len()
        ));
    }
    if reference.is_empty() {
        return Err("logit vectors are empty".to_string());
    }
    if !tolerance.atol.is_finite() || !tolerance.rtol.is_finite() {
        return Err("tolerance terms must be finite".to_string());
    }

    let not_finite = reference
        .iter()
        .chain(actual)
        .any(|value| !value.is_finite());
    let mut max_abs_diff = 0.0_f64;
    let mut max_abs_diff_at = 0;
    let mut within = true;
    for (index, (&expected, &value)) in reference.iter().zip(actual).enumerate() {
        let expected = f64::from(expected);
        let value = f64::from(value);
        let diff = (expected - value).abs();
        if diff > max_abs_diff {
            max_abs_diff = diff;
            max_abs_diff_at = index;
        }
        if diff > tolerance.atol + tolerance.rtol * expected.abs() {
            within = false;
        }
    }

    let reference_argmax = argmax(reference);
    let actual_argmax = argmax(actual);
    Ok(LogitReport {
        position: 0,
        passes: !not_finite && within && reference_argmax == actual_argmax,
        max_abs_diff,
        max_abs_diff_at,
        reference_argmax,
        actual_argmax,
        not_finite,
    })
}

/// The token with the largest logit, the lowest id on a tie: the comparison
/// is strict, so a tie keeps the earlier index.
fn argmax(values: &[f32]) -> u32 {
    let mut best = 0_usize;
    for index in 1..values.len() {
        if values[index] > values[best] {
            best = index;
        }
    }
    best as u32
}

/// A reader over the bytes of a pin file, little-endian throughout.
struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, len: usize, what: &str) -> Result<&'a [u8], String> {
        let end = self
            .at
            .checked_add(len)
            .ok_or_else(|| format!("pin file: {what} length overflows"))?;
        let slice = self
            .bytes
            .get(self.at..end)
            .ok_or_else(|| format!("pin file: truncated at {what}"))?;
        self.at = end;
        Ok(slice)
    }

    fn array<const N: usize>(&mut self, what: &str) -> Result<[u8; N], String> {
        let mut out = [0_u8; N];
        out.copy_from_slice(self.take(N, what)?);
        Ok(out)
    }

    fn u32(&mut self, what: &str) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.array::<4>(what)?))
    }

    fn u64(&mut self, what: &str) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.array::<8>(what)?))
    }

    fn f64(&mut self, what: &str) -> Result<f64, String> {
        Ok(f64::from_le_bytes(self.array::<8>(what)?))
    }

    fn digest(&mut self, what: &str) -> Result<[u8; 32], String> {
        self.array::<32>(what)
    }

    fn text(&mut self, what: &str) -> Result<String, String> {
        let len = self.u32(what)? as usize;
        let bytes = self.take(len, what)?;
        String::from_utf8(bytes.to_vec()).map_err(|_| format!("pin file: {what} is not UTF-8"))
    }

    fn ids(&mut self, what: &str) -> Result<Vec<u32>, String> {
        let len = self.u32(what)? as usize;
        // A corrupt count must not turn into a large allocation before the
        // bytes are read.
        let mut ids = Vec::with_capacity(len.min(bytes_left(self)));
        for _ in 0..len {
            ids.push(self.u32(what)?);
        }
        Ok(ids)
    }
}

/// The number of four byte values that can still be read from the reader.
fn bytes_left(reader: &Reader<'_>) -> usize {
    (reader.bytes.len() - reader.at) / 4
}

impl Pins {
    /// Read a pin file.
    ///
    /// The layout, all little-endian:
    ///
    /// | Offset | Size | Field |
    /// | --- | --- | --- |
    /// | 0 | 8 | magic `Q35PIN1\0` |
    /// | 8 | 32 | corpus freeze hash |
    /// | 40 | 8 | artifact length |
    /// | 48 | 32 | artifact SHA-256 |
    /// | 80 | 4 | end-of-sequence token |
    /// | 84 | 8 | absolute tolerance |
    /// | 92 | 8 | relative tolerance |
    /// | 100 | 4 | case count |
    /// | 104 | | the cases, in order |
    ///
    /// Each case holds its id, its prompt ids, its expected ids, its stop token,
    /// its stop reason, the number of positions it compares and one 32-byte
    /// SHA-256 per compared position. Every length and count is a `u32`; a
    /// string is its length followed by UTF-8 bytes. A case compares one more
    /// position than it has expected ids.
    ///
    /// The per-position digests are the oracle's logit digests. A slot is
    /// empty, all zero, for a position the oracle has not run for and for
    /// every position of a case whose oracle stream is not recorded as
    /// matching.
    ///
    /// A wrong magic, a truncated file, a count that does not match the bytes
    /// left and a byte after the last case are refused.
    pub fn load(bytes: &[u8]) -> Result<Pins, String> {
        let mut reader = Reader { bytes, at: 0 };
        let magic = reader.take(8, "magic")?;
        if magic != &MAGIC[..] {
            return Err("pin file: wrong magic".to_string());
        }
        let corpus_freeze = reader.digest("corpus freeze hash")?;
        let artifact_len = reader.u64("artifact length")?;
        let artifact_sha256 = reader.digest("artifact digest")?;
        let eos = reader.u32("end-of-sequence token")?;
        let atol = reader.f64("absolute tolerance")?;
        let rtol = reader.f64("relative tolerance")?;
        let count = reader.u32("case count")?;

        let mut cases = Vec::new();
        let mut seen = HashSet::with_capacity((count as usize).min(bytes_left(&reader)));
        for _ in 0..count {
            let id = reader.text("case id")?;
            let prompt = reader.ids("prompt id")?;
            let expected = reader.ids("expected id")?;
            let stop_token = reader.u32("stop token")?;
            let stop_reason = reader.text("stop reason")?;
            let compared = reader.u32("compared position count")? as usize;
            if compared != 1 + expected.len() {
                return Err(format!(
                    "pin file: case {id} compares {compared} positions, one more than \
                     its {} expected ids was expected",
                    expected.len()
                ));
            }
            let mut logit_digests = Vec::with_capacity(compared);
            for _ in 0..compared {
                logit_digests.push(reader.digest("logit digest")?);
            }
            if prompt.is_empty() {
                return Err(format!("pin file: case {id} has an empty prompt"));
            }
            if !seen.insert(id.clone()) {
                return Err(format!("pin file: case {id} appears twice"));
            }
            cases.push(PinnedCase {
                id,
                prompt,
                expected,
                stop_token,
                stop_reason,
                logit_digests,
            });
        }
        if reader.at != bytes.len() {
            return Err(format!(
                "pin file: {} trailing byte(s) after the last case",
                bytes.len() - reader.at
            ));
        }

        Ok(Pins {
            corpus_freeze,
            artifact_len,
            artifact_sha256,
            eos,
            tolerance: LogitTolerance { atol, rtol },
            cases,
        })
    }
}
