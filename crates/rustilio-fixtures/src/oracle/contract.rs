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

/// The engine-parity class bound: the measured maximum, as a fraction of the
/// compared position's reference peak, of the distance between the quantized
/// product path and the exact-F32 reference on the calibration artifact.
///
/// The class and its bound are declared by the owner ruling on LQ-018
/// ("we have to have feature parity to strata and other inference engines in
/// this regard") and recorded in
/// `openspec/changes/product-accelerator/evidence/pt0049-engine-parity-class.md`.
/// It is not a rounder number: it is the largest of the eight measured
/// quantized reference-versus-engine values, 7.738166e-1 over a reference peak
/// of 22.864 (3.384419e-2), rounded up at the third significant figure to
/// 3.4e-2. The next measured value is 3.3e-2 at the same position of the same
/// class, so the bound admits the measurement and nothing more.
///
/// **This bound is this engine's own anti-regression tripwire and is never to be
/// cited as parity *with* strata** — not a shared tolerance, not an industry
/// number and not another engine's measurement. What it says is that this
/// engine's own quantized path stays where this engine's own measurement found
/// it. Headroom is 0.46%, so a near-bound reading after a kernel change is a
/// re-derivation event and never a flake to retry.
///
/// The eight values were measured by the LQ-018 diagnosis, whose source table
/// lives on the unmerged PT-0016 branch and not on `main`:
/// `openspec/changes/product-accelerator/evidence/pt0016-lq018-divergence.md` at
/// `work/2027-01-01-pt-0016-68da95e42067`, tip
/// `ee8c31b189cf7ea1817ee9555f04842cd983f9d0`, defined by
/// `e4bc71b472bbdd081301951c7a0dc2fd16002218`. The record that lands with this
/// constant carries the same table and the branch citation, so the derivation
/// is reachable from `main` without that branch ever landing.
pub const ENGINE_PARITY_PEAK_FRACTION: f64 = 3.4e-2;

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

/// The identity that produced a pinned logit digest.
///
/// A digest over raw F32 logits reproduces only on a host whose codegen and
/// libm agree with the host that filled it, because the oracle computes its
/// values with `exp`, `ln_1p`, `sqrt`, `powf`, `sin` and `cos`. The pin
/// therefore records the declaration beside the digests (finding
/// F-PT-0016-02): `toolchain` names the build for a reader, and `libm` is the
/// digest of the oracle's own transcendental outputs over the declared inputs
/// of [`crate::oracle::profile`], so the harness can decide at run time
/// whether the digests are comparable here instead of calling a portability
/// difference a model regression.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnchorProfile {
    /// The declared toolchain: rustc release, target and profile.
    pub toolchain: String,
    /// The digest of the declared libm fingerprint at the pinning host.
    pub libm: [u8; 32],
}

impl AnchorProfile {
    /// Whether this profile names the same libm identity as `other`. The
    /// toolchain string is a declaration for a reader; the fingerprint is what
    /// the comparison uses, because it is the only part the run observes.
    pub fn same_libm(&self, other: &AnchorProfile) -> bool {
        self.libm == other.libm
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
    /// The toolchain and libm identity that produced the digests above.
    pub anchor: AnchorProfile,
    pub cases: Vec<PinnedCase>,
}

const MAGIC: &[u8; 8] = b"Q35PIN2\0";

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
    /// The largest magnitude of the reference vector, which the engine-parity
    /// class is a fraction of.
    pub reference_peak: f64,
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
        reference_peak: peak(reference),
    })
}

/// The largest magnitude of `values`: the scale the engine-parity class is a
/// fraction of. Zero for an empty vector, which [`compare_logits_to_peak`]
/// refuses anyway.
pub fn peak(values: &[f32]) -> f64 {
    values.iter().fold(0.0_f64, |largest, &value| {
        largest.max(f64::from(value).abs())
    })
}

/// Compare the logits of one position under the engine-parity class.
///
/// The class is the one the owner ruling on LQ-018 declares: a quantizing
/// engine is judged the way every engine that quantizes activations and the
/// key/value cache is judged, and not against exact F32 at the strict pair.
/// The vectors pass when every value of both is finite, the largest logit is
/// at the same token in both, and `max_abs_diff <= fraction * peak` for the
/// reference peak of this position.
///
/// The strict comparison in [`compare_logits`] is a separate row and this
/// function never widens it: a caller that wants the strict pair calls that
/// one. Vectors of different lengths and an empty vector are refused, and a
/// fraction that is not finite or not positive is refused, so a class cannot
/// be turned into a pass by handing it a degenerate bound.
pub fn compare_logits_to_peak(
    reference: &[f32],
    actual: &[f32],
    fraction: f64,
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
    if !fraction.is_finite() || fraction <= 0.0 {
        return Err("the class fraction must be finite and positive".to_string());
    }

    let not_finite = reference
        .iter()
        .chain(actual)
        .any(|value| !value.is_finite());
    let mut max_abs_diff = 0.0_f64;
    let mut max_abs_diff_at = 0;
    for (index, (&expected, &value)) in reference.iter().zip(actual).enumerate() {
        let diff = (f64::from(expected) - f64::from(value)).abs();
        if diff > max_abs_diff {
            max_abs_diff = diff;
            max_abs_diff_at = index;
        }
    }
    let reference_peak = peak(reference);
    let reference_argmax = argmax(reference);
    let actual_argmax = argmax(actual);
    Ok(LogitReport {
        position: 0,
        passes: !not_finite
            && reference_argmax == actual_argmax
            && max_abs_diff <= fraction * reference_peak,
        max_abs_diff,
        max_abs_diff_at,
        reference_argmax,
        actual_argmax,
        not_finite,
        reference_peak,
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
    /// | 0 | 8 | magic `Q35PIN2\0` |
    /// | 8 | 32 | corpus freeze hash |
    /// | 40 | 8 | artifact length |
    /// | 48 | 32 | artifact SHA-256 |
    /// | 80 | 4 | end-of-sequence token |
    /// | 84 | 8 | absolute tolerance |
    /// | 92 | 8 | relative tolerance |
    /// | 100 | | the anchor profile: toolchain text, libm fingerprint |
    /// | | 4 | case count |
    /// | | | the cases, in order |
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
        let toolchain = reader.text("anchor toolchain")?;
        let libm = reader.digest("anchor libm fingerprint")?;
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
            anchor: AnchorProfile { toolchain, libm },
            cases,
        })
    }
}
