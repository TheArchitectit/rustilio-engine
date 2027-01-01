//! The identity that a pinned logit digest is comparable on.
//!
//! The oracle's logits are computed with `exp`, `ln_1p`, `sqrt`, `powf`, `sin`
//! and `cos`, so a SHA-256 over their raw bytes reproduces only on a host
//! whose codegen and libm agree with the host that filled the pin. Measured on
//! two cells of different architectures, the same artifact and the same oracle
//! source produced different digests for the same positions while the
//! tolerance comparison held (finding F-PT-0016-02).
//!
//! The resolution recorded here is the first of the two the finding offers: a
//! declared toolchain and libm identity beside the digest, of which the libm
//! part is a fingerprint this module computes from the oracle's own
//! transcendental outputs over declared inputs. A declaration alone would name
//! a library; the fingerprint is what makes the claim observable at run time,
//! on the host that is comparing, with no new dependency and no introspection
//! of the platform. The alternative, digesting a transcendental-free
//! intermediate, was refused because every intermediate that drops `exp`,
//! `sin` or `powf` also drops the head, the rotary angles and the gates from
//! the anchor, which is most of what the anchor exists to prove.

use crate::oracle::contract::AnchorProfile;
use crate::oracle::ops::{digest, rms_scale, rope_cache, sigmoid, silu, softplus};

/// The declared inputs of the libm fingerprint. They are bit patterns a run
/// reproduces without arithmetic of its own; the functions applied to them are
/// the oracle's own, so the fingerprint moves exactly when the oracle's
/// transcendental values move.
const EXP: [f32; 8] = [-20.0, -8.0, -1.0, -0.5, 0.0, 0.5, 1.0, 20.0];
const LN1P: [f32; 6] = [0.0, 1e-30, 1e-7, 1e-3, 1.0, 1e6];
const SQRT: [f32; 5] = [0.0, 1e-30, 0.25, 2.0, 1e30];
const POWF: [(f32, f32); 4] = [
    (10_000.0, -0.007_812_5),
    (10_000.0, -0.015_625),
    (1_000_000.0, -0.001),
    (2.0, 0.5),
];
const ANGLES: [(u32, usize, f32); 4] = [
    (1, 128, 10_000.0),
    (7, 64, 1_000_000.0),
    (1024, 128, 10_000.0),
    (65_535, 32, 7.5),
];

/// The oracle's transcendental outputs over the declared inputs, in a fixed
/// order. Two hosts that agree here agree on the functions the oracle is made
/// of; a last-bit difference anywhere shows up as a different digest.
pub fn fingerprint_values() -> Vec<f32> {
    let mut values = Vec::new();
    for &x in &EXP {
        // `silu` and `sigmoid` are the gates `exp` is read through.
        values.push(silu(x));
        values.push(sigmoid(x));
    }
    for &x in &LN1P {
        values.push(softplus(x));
    }
    for &x in &SQRT {
        // `rms_scale` is the only `sqrt` in the oracle.
        values.push(rms_scale(&[x, 2.0 * x], 1e-5));
    }
    for &(base, exponent) in &POWF {
        values.push(base.powf(exponent));
    }
    for &(position, n_rot, freq_base) in &ANGLES {
        for (cos, sin) in rope_cache(position, n_rot, freq_base) {
            values.push(cos);
            values.push(sin);
        }
    }
    values
}

/// The digest of [`fingerprint_values`]: the libm half of an anchor profile.
pub fn libm_fingerprint() -> [u8; 32] {
    digest(&fingerprint_values())
}

/// The running build as a reader sees it: architecture, operating system and
/// profile. The rustc release is the pin's declaration; this string is printed
/// beside it so a record shows both, and the fingerprint is what a comparison
/// uses.
pub fn running_toolchain() -> String {
    let profile = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    format!(
        "oracle {}-{} {profile}",
        std::env::consts::ARCH,
        std::env::consts::OS
    )
}

/// The running build's anchor profile.
pub fn running_profile() -> AnchorProfile {
    AnchorProfile {
        toolchain: running_toolchain(),
        libm: libm_fingerprint(),
    }
}

/// What a pinned logit digest means on this host.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnchorVerdict {
    /// The pin holds no digest for this position.
    Unpinned,
    /// The running digest is the pinned digest: the anchor is proven here.
    Proven,
    /// The pinned and the running libm identities agree and the digest does
    /// not: the oracle's logits moved where the same arithmetic is installed,
    /// which is a regression and never a portability difference.
    Regression,
    /// The libm identities differ, so the digests are not comparable here: the
    /// anchor is not run on this host, and no model failure is inferred from
    /// it.
    Foreign,
}

impl AnchorVerdict {
    /// The one word a row prints, so a record reads the same as this enum.
    pub fn as_str(self) -> &'static str {
        match self {
            AnchorVerdict::Unpinned => "unpinned",
            AnchorVerdict::Proven => "proven",
            AnchorVerdict::Regression => "REGRESSION",
            AnchorVerdict::Foreign => "foreign",
        }
    }

    /// Whether the anchor proves the row here. A foreign host proves nothing
    /// and is not a failure either.
    pub fn proves(self) -> bool {
        matches!(self, AnchorVerdict::Proven)
    }

    /// Whether the verdict is a failure the row must report.
    pub fn fails(self) -> bool {
        matches!(self, AnchorVerdict::Regression)
    }
}

/// Judge one compared position's pinned digest against the running digest.
pub fn judge_anchor(
    pinned: Option<[u8; 32]>,
    pinned_profile: &AnchorProfile,
    actual: [u8; 32],
    running: &AnchorProfile,
) -> AnchorVerdict {
    match pinned {
        None => AnchorVerdict::Unpinned,
        Some(pinned) if pinned == actual => AnchorVerdict::Proven,
        Some(_) if pinned_profile.same_libm(running) => AnchorVerdict::Regression,
        Some(_) => AnchorVerdict::Foreign,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fingerprint_is_a_function_of_the_declared_inputs() {
        assert_eq!(fingerprint_values(), fingerprint_values());
        let values = fingerprint_values();
        assert!(values.iter().all(|value| value.is_finite()));
        // 8 exp + 6 ln_1p + 5 sqrt + 4 powf + (64 + 32 + 64 + 16) pairs.
        assert_eq!(values.len(), 8 * 2 + 6 + 5 + 4 + 2 * (64 + 32 + 64 + 16));
        assert_eq!(libm_fingerprint(), digest(&values));
    }

    #[test]
    fn a_matching_digest_is_proven_whatever_the_identity() {
        let pinned = AnchorProfile {
            toolchain: "declared elsewhere".to_string(),
            libm: [1; 32],
        };
        let running = running_profile();
        let digest = [9; 32];
        assert_eq!(
            judge_anchor(Some(digest), &pinned, digest, &running),
            AnchorVerdict::Proven
        );
        assert_eq!(
            judge_anchor(None, &pinned, digest, &running),
            AnchorVerdict::Unpinned
        );
    }

    #[test]
    fn a_differing_digest_is_a_regression_only_on_the_same_libm() {
        let running = running_profile();
        let same = running.clone();
        let mut other = running.clone();
        other.libm[0] ^= 0xff;
        assert_eq!(
            judge_anchor(Some([1; 32]), &same, [2; 32], &running),
            AnchorVerdict::Regression
        );
        assert_eq!(
            judge_anchor(Some([1; 32]), &other, [2; 32], &running),
            AnchorVerdict::Foreign
        );
        assert!(AnchorVerdict::Regression.fails());
        assert!(!AnchorVerdict::Foreign.fails());
        assert!(!AnchorVerdict::Foreign.proves());
        assert!(AnchorVerdict::Proven.proves());
    }
}
