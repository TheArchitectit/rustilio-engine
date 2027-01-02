// spec: product-release-02
//! Fail-closed error types for the independent expansion-track qualification
//! registry (TK-0091..TK-0095).

use std::fmt;

use crate::expansion_registry::{EvidenceClass, ExpansionTrack};

/// Fail-closed rejection reasons returned by [`crate::expansion_registry::ExpansionRegistry`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegistryError {
    IncompleteMetadata(&'static str),
    NonMeasuredEvidence(EvidenceClass),
    BundledClaim {
        target: ExpansionTrack,
        cited: Vec<ExpansionTrack>,
    },
    InheritedClaim {
        source: ExpansionTrack,
        target: ExpansionTrack,
    },
    PortfolioWideClaim,
    CrossTrackProof {
        expected: ExpansionTrack,
        actual: ExpansionTrack,
    },
    GgufCannotSatisfyNative,
    PartialVisionTower,
    ProximityPairingRefused,
    AcceptanceIsNotQuality,
    PartialShardSet {
        present: u16,
        expected: u16,
    },
    DownloadProhibited,
    MissingP5DeviceEvidence,
    TrackConstraintFailed(&'static str),
}

impl fmt::Display for RegistryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::IncompleteMetadata(msg) => write!(f, "incomplete metadata: {msg}"),
            Self::NonMeasuredEvidence(cls) => write!(
                f,
                "gate pass requires measured evidence, got {}",
                cls.as_str()
            ),
            Self::BundledClaim { target, cited } => write!(
                f,
                "bundled/cross-track claim rejected for {} (cited {} track(s)); \
                 affected tracks reverted to NOT_RUN",
                target.label(),
                cited.len()
            ),
            Self::InheritedClaim { source, target } => write!(
                f,
                "inherited claim from {} to {} rejected; affected tracks reverted to NOT_RUN",
                source.label(),
                target.label()
            ),
            Self::PortfolioWideClaim => write!(
                f,
                "portfolio-wide release claim rejected; all tracks reverted to NOT_RUN"
            ),
            Self::CrossTrackProof { expected, actual } => write!(
                f,
                "cross-track proof rejected: expected {}, got {}; \
                 affected tracks reverted to NOT_RUN",
                expected.label(),
                actual.label()
            ),
            Self::GgufCannotSatisfyNative => {
                write!(f, "GGUF evidence cannot satisfy native container gate")
            }
            Self::PartialVisionTower => {
                write!(
                    f,
                    "partial vision tower refused for vision embedding parity"
                )
            }
            Self::ProximityPairingRefused => {
                write!(
                    f,
                    "sidecar proximity pairing refused; header coupling required"
                )
            }
            Self::AcceptanceIsNotQuality => {
                write!(
                    f,
                    "speculative acceptance rate cannot be reported as quality"
                )
            }
            Self::PartialShardSet { present, expected } => write!(
                f,
                "partial shard set ({present}/{expected}) rejected for admission"
            ),
            Self::DownloadProhibited => write!(f, "model or shard download is prohibited"),
            Self::MissingP5DeviceEvidence => {
                write!(
                    f,
                    "device inference track requires measured P5 cell evidence"
                )
            }
            Self::TrackConstraintFailed(msg) => write!(f, "track constraint failed: {msg}"),
        }
    }
}

impl std::error::Error for RegistryError {}
