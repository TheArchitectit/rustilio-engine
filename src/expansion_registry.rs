// spec: product-release-02
//! Independent expansion-track qualification registry for P6.2b (TK-0091..TK-0095).
//!
//! Each expansion track owns an isolated gate disposition (`Pass`, `Fail`, or
//! `NotRun` with blocker, owner, and expiry), evidence record, asset identity,
//! and owner role. Any bundled, cross-track, inherited, GGUF-for-native, or
//! portfolio-wide claim is rejected fail-closed and reverts all affected tracks
//! to `NotRun`. Unobserved tracks always stay `NotRun`.

use std::collections::BTreeMap;

pub mod error;
pub mod proofs;
pub use error::RegistryError;
pub use proofs::{
    AssetIdentity, BeyondMemoryProof, ContainerFormat, EvidenceClass, MultiDeviceProof,
    NativeContainerProof, SidecarCoupling, SpeculativeProof, SurfaceProof, TrackProof,
    VisionEmbeddingProof,
};

/// Beyond-memory admission candidates tracked as separate ledger rows (TK-0094).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BeyondMemoryCandidate {
    /// Flash-Next (~94 GB, 10/512 active/total experts, complete 3-shard set).
    FlashNext,
    /// DeepSeek (116.84 GB, 6/384 active/total experts; partial 2/5 set rejected).
    DeepSeek,
}

impl BeyondMemoryCandidate {
    pub const fn label(self) -> &'static str {
        match self {
            Self::FlashNext => "beyond-memory:flash-next",
            Self::DeepSeek => "beyond-memory:deepseek",
        }
    }

    pub const fn default_asset(self) -> &'static str {
        match self {
            Self::FlashNext => "Flash-Next (~94 GB, 10/512, 3-shard set)",
            Self::DeepSeek => "DeepSeek (116.84 GB, 6/384, 3-shard set; 2/5 partial rejected)",
        }
    }

    /// Expected `(active_experts, total_experts, min_gb_x100, max_gb_x100)`.
    pub const fn expected_profile(self) -> (u16, u16, u32, u32) {
        match self {
            Self::FlashNext => (10, 512, 9300, 9550),
            Self::DeepSeek => (6, 384, 11600, 11750),
        }
    }
}

/// The seven independently gated expansion tracks in P6.2b (TK-0091..TK-0095).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ExpansionTrack {
    NativeContainer,
    VisionEmbeddingParity,
    SpeculativeVerifierDifferential,
    ProductSurfaces,
    MultiDevice,
    BeyondMemoryAdmission(BeyondMemoryCandidate),
}

impl ExpansionTrack {
    pub const ALL: [Self; 7] = [
        Self::NativeContainer,
        Self::VisionEmbeddingParity,
        Self::SpeculativeVerifierDifferential,
        Self::ProductSurfaces,
        Self::MultiDevice,
        Self::BeyondMemoryAdmission(BeyondMemoryCandidate::FlashNext),
        Self::BeyondMemoryAdmission(BeyondMemoryCandidate::DeepSeek),
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::NativeContainer => "native-container",
            Self::VisionEmbeddingParity => "vision-embedding-parity",
            Self::SpeculativeVerifierDifferential => "speculative-verifier-differential",
            Self::ProductSurfaces => "product-surfaces",
            Self::MultiDevice => "multi-device",
            Self::BeyondMemoryAdmission(c) => c.label(),
        }
    }

    pub const fn default_owner(self) -> &'static str {
        match self {
            Self::NativeContainer => "qualification-lead/container-owner",
            Self::VisionEmbeddingParity => "qualification-lead/vision-owner",
            Self::SpeculativeVerifierDifferential => "qualification-lead/speculative-owner",
            Self::ProductSurfaces => "qualification-lead/surface-owner",
            Self::MultiDevice => "qualification-lead/multi-device-owner",
            Self::BeyondMemoryAdmission(_) => "qualification-lead/residency-owner",
        }
    }

    pub const fn default_asset(self) -> &'static str {
        match self {
            Self::NativeContainer => "Inkling-2-Mini native pack (19.37 GB; GGUF excluded)",
            Self::VisionEmbeddingParity => "Header-coupled vision projector (complete tower)",
            Self::SpeculativeVerifierDifferential => {
                "Header-coupled drafter sidecar (verifier differential)"
            }
            Self::ProductSurfaces => "Product operator and serving surfaces",
            Self::MultiDevice => "Multi-device split and rollback target (>= 2 GPUs)",
            Self::BeyondMemoryAdmission(c) => c.default_asset(),
        }
    }
}

/// Required metadata for any `NOT_RUN` gate disposition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotRunMeta {
    pub blocker: String,
    pub owner: String,
    pub expiry: String,
}

impl NotRunMeta {
    pub fn new(
        blocker: impl Into<String>,
        owner: impl Into<String>,
        expiry: impl Into<String>,
    ) -> Result<Self, RegistryError> {
        let meta = Self {
            blocker: blocker.into(),
            owner: owner.into(),
            expiry: expiry.into(),
        };
        if meta.blocker.trim().is_empty()
            || meta.owner.trim().is_empty()
            || meta.expiry.trim().is_empty()
        {
            return Err(RegistryError::IncompleteMetadata(
                "NOT_RUN requires non-empty blocker, owner, and expiry",
            ));
        }
        Ok(meta)
    }
}

/// Tri-state gate disposition (`PASS` | `FAIL` | `NOT_RUN`).
///
/// Workflow `BLOCKED` is never a gate disposition; use
/// [`GateDisposition::from_workflow_blocked`] to map it explicitly to `NotRun`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GateDisposition {
    Pass,
    Fail { reason: String },
    NotRun(NotRunMeta),
}

impl GateDisposition {
    pub fn from_workflow_blocked(
        blocker: impl Into<String>,
        owner: impl Into<String>,
        expiry: impl Into<String>,
    ) -> Result<Self, RegistryError> {
        Ok(Self::NotRun(NotRunMeta::new(blocker, owner, expiry)?))
    }

    pub const fn status_label(&self) -> &'static str {
        match self {
            Self::Pass => "PASS",
            Self::Fail { .. } => "FAIL",
            Self::NotRun(_) => "NOT_RUN",
        }
    }
}

/// Complete per-track evidence submission checked fail-closed by [`ExpansionRegistry`].
#[derive(Clone, Debug, PartialEq)]
pub struct EvidenceRecord {
    pub track: ExpansionTrack,
    pub cell: String,
    pub owner: String,
    pub command: String,
    pub evidence_path: String,
    pub evidence_class: EvidenceClass,
    pub asset: AssetIdentity,
    pub proof: TrackProof,
    /// Tracks cited by this evidence; must be empty or contain only `self.track`.
    pub cited_tracks: Vec<ExpansionTrack>,
    /// True if the submission claims portfolio-wide release credit (always rejected).
    pub portfolio_wide_claim: bool,
    /// Set if the submission inherits a pass from another track (always rejected).
    pub inherited_from: Option<ExpansionTrack>,
}

/// Ledger row owned by a single [`ExpansionTrack`].
#[derive(Clone, Debug, PartialEq)]
pub struct TrackEntry {
    pub track: ExpansionTrack,
    pub owner: String,
    pub default_expiry: String,
    pub disposition: GateDisposition,
    pub asset: Option<AssetIdentity>,
    pub evidence: Option<EvidenceRecord>,
}

/// Independent expansion-track qualification ledger (product-release-02).
#[derive(Clone, Debug)]
pub struct ExpansionRegistry {
    entries: BTreeMap<ExpansionTrack, TrackEntry>,
}

impl ExpansionRegistry {
    /// Initialize all seven expansion tracks as unobserved `NOT_RUN` rows with
    /// explicit blocker, owner role, and expiry.
    pub fn new(default_expiry: impl Into<String>) -> Result<Self, RegistryError> {
        let expiry = default_expiry.into();
        if expiry.trim().is_empty() {
            return Err(RegistryError::IncompleteMetadata(
                "default_expiry must be non-empty",
            ));
        }
        let mut entries = BTreeMap::new();
        for track in ExpansionTrack::ALL {
            let owner = track.default_owner().to_string();
            let disposition = GateDisposition::NotRun(NotRunMeta::new(
                "unobserved: no measured cell evidence recorded for this track",
                owner.clone(),
                expiry.clone(),
            )?);
            entries.insert(
                track,
                TrackEntry {
                    track,
                    owner,
                    default_expiry: expiry.clone(),
                    disposition,
                    asset: None,
                    evidence: None,
                },
            );
        }
        Ok(Self { entries })
    }

    pub fn entry(&self, track: ExpansionTrack) -> &TrackEntry {
        &self.entries[&track]
    }

    pub fn disposition(&self, track: ExpansionTrack) -> &GateDisposition {
        &self.entry(track).disposition
    }

    pub fn entries(&self) -> impl Iterator<Item = &TrackEntry> {
        self.entries.values()
    }

    /// Record an independent `PASS` for `evidence.track`. Any bundled,
    /// cross-track, inherited, portfolio-wide, GGUF-for-native, or track-rule
    /// violation is rejected fail-closed and reverts all affected tracks to `NOT_RUN`.
    pub fn record_pass(&mut self, evidence: EvidenceRecord) -> Result<(), RegistryError> {
        let target = evidence.track;
        if evidence.portfolio_wide_claim {
            self.revert_tracks(
                &ExpansionTrack::ALL,
                "rejected portfolio-wide release claim",
            );
            return Err(RegistryError::PortfolioWideClaim);
        }
        if let Some(source) = evidence.inherited_from {
            let reason = format!(
                "rejected inherited claim from {} to {}",
                source.label(),
                target.label()
            );
            self.revert_tracks(&[source, target], &reason);
            return Err(RegistryError::InheritedClaim { source, target });
        }
        let foreign: Vec<ExpansionTrack> = evidence
            .cited_tracks
            .iter()
            .copied()
            .filter(|t| *t != target)
            .collect();
        if !foreign.is_empty() {
            let mut affected = vec![target];
            affected.extend_from_slice(&foreign);
            let reason = format!(
                "rejected bundled/cross-track claim targeting {}",
                target.label()
            );
            self.revert_tracks(&affected, &reason);
            return Err(RegistryError::BundledClaim {
                target,
                cited: foreign,
            });
        }
        let proof_track = evidence.proof.track();
        if proof_track != target {
            let reason = format!(
                "rejected cross-track proof ({} offered for {})",
                proof_track.label(),
                target.label()
            );
            self.revert_tracks(&[target, proof_track], &reason);
            return Err(RegistryError::CrossTrackProof {
                expected: target,
                actual: proof_track,
            });
        }
        if let Err(err) = validate_single_track_evidence(&evidence) {
            self.revert_tracks(&[target], &err.to_string());
            return Err(err);
        }
        let entry = self
            .entries
            .get_mut(&target)
            .expect("all tracks initialized");
        entry.owner = evidence.owner.clone();
        entry.asset = Some(evidence.asset.clone());
        entry.evidence = Some(evidence);
        entry.disposition = GateDisposition::Pass;
        Ok(())
    }

    /// Record an isolated `FAIL` for one track without touching any other track.
    pub fn record_fail(
        &mut self,
        track: ExpansionTrack,
        reason: impl Into<String>,
        owner: impl Into<String>,
    ) -> Result<(), RegistryError> {
        let reason = reason.into();
        let owner = owner.into();
        if reason.trim().is_empty() || owner.trim().is_empty() {
            return Err(RegistryError::IncompleteMetadata(
                "FAIL requires non-empty reason and owner",
            ));
        }
        let entry = self
            .entries
            .get_mut(&track)
            .expect("all tracks initialized");
        entry.owner = owner;
        entry.evidence = None;
        entry.disposition = GateDisposition::Fail { reason };
        Ok(())
    }

    /// Record an explicit `NOT_RUN` disposition for one track.
    pub fn record_not_run(&mut self, track: ExpansionTrack, meta: NotRunMeta) {
        let entry = self
            .entries
            .get_mut(&track)
            .expect("all tracks initialized");
        entry.owner = meta.owner.clone();
        entry.evidence = None;
        entry.disposition = GateDisposition::NotRun(meta);
    }

    /// Reject a document-level bundled claim spanning `tracks` and revert every
    /// affected track to `NOT_RUN`.
    pub fn reject_bundled_claim(
        &mut self,
        tracks: &[ExpansionTrack],
        reason: &str,
    ) -> RegistryError {
        let target = tracks
            .first()
            .copied()
            .unwrap_or(ExpansionTrack::NativeContainer);
        let cited = tracks.iter().skip(1).copied().collect();
        self.revert_tracks(tracks, reason);
        RegistryError::BundledClaim { target, cited }
    }

    /// Render the one-row-per-track Markdown qualification ledger.
    pub fn render_ledger_markdown(&self) -> String {
        let mut out = String::from(
            "| Track | Asset | Gate | Evidence | Owner | Status |\n\
             | --- | --- | --- | --- | --- | --- |\n",
        );
        for entry in self.entries.values() {
            let asset = entry
                .asset
                .as_ref()
                .map(|a| a.asset_id.as_str())
                .unwrap_or_else(|| entry.track.default_asset());
            let evidence = match (&entry.disposition, &entry.evidence) {
                (GateDisposition::Pass, Some(ev)) => {
                    format!("{} ({})", ev.evidence_path, ev.evidence_class.as_str())
                }
                (GateDisposition::Fail { reason }, _) => format!("FAIL: {reason}"),
                (GateDisposition::NotRun(meta), _) => {
                    format!("blocker: {}; expiry: {}", meta.blocker, meta.expiry)
                }
                _ => "none".to_string(),
            };
            out.push_str(&format!(
                "| {} | {} | {} | {} | {} | {} |\n",
                entry.track.label(),
                asset,
                entry.track.label(),
                evidence,
                entry.owner,
                entry.disposition.status_label(),
            ));
        }
        out
    }

    fn revert_tracks(&mut self, tracks: &[ExpansionTrack], blocker: &str) {
        for &track in tracks {
            let entry = self
                .entries
                .get_mut(&track)
                .expect("all tracks initialized");
            entry.evidence = None;
            entry.asset = None;
            entry.disposition = GateDisposition::NotRun(NotRunMeta {
                blocker: blocker.to_string(),
                owner: entry.owner.clone(),
                expiry: entry.default_expiry.clone(),
            });
        }
    }
}

fn validate_single_track_evidence(evidence: &EvidenceRecord) -> Result<(), RegistryError> {
    if evidence.cell.trim().is_empty()
        || evidence.owner.trim().is_empty()
        || evidence.command.trim().is_empty()
        || evidence.evidence_path.trim().is_empty()
    {
        return Err(RegistryError::IncompleteMetadata(
            "cell, owner, command, and evidence_path must be non-empty",
        ));
    }
    if evidence.evidence_class != EvidenceClass::Measured {
        return Err(RegistryError::NonMeasuredEvidence(evidence.evidence_class));
    }
    evidence.asset.validate()?;
    evidence.proof.validate(&evidence.asset)
}
