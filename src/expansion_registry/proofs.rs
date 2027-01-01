// spec: product-release-02
//! Per-track asset identities, coupling checks, and proof validators for the
//! independent expansion-qualification registry (TK-0091..TK-0095).

use crate::expansion_registry::{BeyondMemoryCandidate, ExpansionTrack, RegistryError};

/// Evidence-class vocabulary fixed by O-REV-4. `NOT_RUN` is a gate disposition,
/// never an evidence class.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvidenceClass {
    Measured,
    Inspected,
    Inferred,
    Unverified,
}

impl EvidenceClass {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Measured => "measured",
            Self::Inspected => "inspected",
            Self::Inferred => "inferred",
            Self::Unverified => "unverified",
        }
    }
}

/// Container format carried by an expansion asset identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContainerFormat {
    NativePack,
    Gguf,
    VisionProjector,
    SpeculativeSidecar,
    ServiceSurface,
    MultiDevicePlan,
}

/// Sidecar-to-target coupling proof. Only explicit header coupling is valid;
/// filename or directory proximity is rejected fail-closed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SidecarCoupling {
    HeaderCoupled { target_digest: String },
    ProximityPaired,
    Unbound,
}

/// Pinned logical identity of the asset under qualification (D-REV-1: logical
/// identifier and digests only, never personal paths or hostnames).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssetIdentity {
    pub asset_id: String,
    pub container: ContainerFormat,
    pub sha256: String,
    pub shard_count: u16,
    pub expected_shards: u16,
    pub download_required: bool,
}

impl AssetIdentity {
    pub(crate) fn validate(&self) -> Result<(), RegistryError> {
        if self.asset_id.trim().is_empty() || self.sha256.trim().is_empty() {
            return Err(RegistryError::IncompleteMetadata(
                "asset_id and sha256 must be non-empty",
            ));
        }
        if self.download_required {
            return Err(RegistryError::DownloadProhibited);
        }
        if self.expected_shards == 0 || self.shard_count != self.expected_shards {
            return Err(RegistryError::PartialShardSet {
                present: self.shard_count,
                expected: self.expected_shards,
            });
        }
        Ok(())
    }
}

/// TK-0091: native container index/shard identity and parity proof.
#[derive(Clone, Debug, PartialEq)]
pub struct NativeContainerProof {
    pub index_digest: String,
    pub shard_digests: Vec<String>,
    pub parity_max_delta: f32,
    pub parity_tolerance: f32,
}

/// TK-0092: vision projector embedding and token parity proof.
#[derive(Clone, Debug, PartialEq)]
pub struct VisionEmbeddingProof {
    pub coupling: SidecarCoupling,
    pub separate_projector_budget: bool,
    pub projector_budget_bytes: u64,
    pub observed_projector_bytes: u64,
    pub tower_complete: bool,
    pub embedding_max_delta: f32,
    pub embedding_tolerance: f32,
    pub tokens_match_reference: bool,
}

/// TK-0093: speculative verifier-only differential proof.
#[derive(Clone, Debug, PartialEq)]
pub struct SpeculativeProof {
    pub coupling: SidecarCoupling,
    pub target_tokens_unchanged: bool,
    pub tool_events_unchanged: bool,
    pub acceptance_rate: f32,
    pub claims_acceptance_as_quality: bool,
    pub verified_differential: bool,
}

/// TK-0094: product surfaces independent gate proof.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SurfaceProof {
    pub surface_name: String,
    pub claims_device_inference: bool,
    pub p5_device_cell_passed: bool,
    pub contract_passed: bool,
}

/// TK-0094: multi-device split and rollback proof.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MultiDeviceProof {
    pub device_count: u16,
    pub p5_device_cell_passed: bool,
    pub split_plan_verified: bool,
    pub rollback_verified: bool,
}

/// TK-0094: beyond-memory admission proof for Flash-Next or DeepSeek.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BeyondMemoryProof {
    pub candidate: BeyondMemoryCandidate,
    pub declared_size_gb_x100: u32,
    pub active_experts: u16,
    pub total_experts: u16,
    pub present_shards: u16,
    pub expected_shards: u16,
    pub download_attempted: bool,
    pub fit_checked_before_alloc: bool,
    pub claims_device_inference: bool,
    pub p5_device_cell_passed: bool,
}

/// Track-specific evidence payload bound to one [`ExpansionTrack`].
#[derive(Clone, Debug, PartialEq)]
pub enum TrackProof {
    NativeContainer(NativeContainerProof),
    VisionEmbeddingParity(VisionEmbeddingProof),
    SpeculativeVerifierDifferential(SpeculativeProof),
    ProductSurfaces(SurfaceProof),
    MultiDevice(MultiDeviceProof),
    BeyondMemoryAdmission(BeyondMemoryProof),
}

impl TrackProof {
    pub const fn track(&self) -> ExpansionTrack {
        match self {
            Self::NativeContainer(_) => ExpansionTrack::NativeContainer,
            Self::VisionEmbeddingParity(_) => ExpansionTrack::VisionEmbeddingParity,
            Self::SpeculativeVerifierDifferential(_) => {
                ExpansionTrack::SpeculativeVerifierDifferential
            }
            Self::ProductSurfaces(_) => ExpansionTrack::ProductSurfaces,
            Self::MultiDevice(_) => ExpansionTrack::MultiDevice,
            Self::BeyondMemoryAdmission(p) => ExpansionTrack::BeyondMemoryAdmission(p.candidate),
        }
    }

    pub(crate) fn validate(&self, asset: &AssetIdentity) -> Result<(), RegistryError> {
        match self {
            Self::NativeContainer(p) => validate_native(p, asset),
            Self::VisionEmbeddingParity(p) => validate_vision(p),
            Self::SpeculativeVerifierDifferential(p) => validate_speculative(p),
            Self::ProductSurfaces(p) => validate_surface(p),
            Self::MultiDevice(p) => validate_multi_device(p),
            Self::BeyondMemoryAdmission(p) => validate_beyond_memory(p),
        }
    }
}

fn check_header_coupling(coupling: &SidecarCoupling) -> Result<(), RegistryError> {
    match coupling {
        SidecarCoupling::HeaderCoupled { target_digest } if !target_digest.trim().is_empty() => {
            Ok(())
        }
        SidecarCoupling::ProximityPaired => Err(RegistryError::ProximityPairingRefused),
        SidecarCoupling::Unbound | SidecarCoupling::HeaderCoupled { .. } => Err(
            RegistryError::TrackConstraintFailed("sidecar requires non-empty header coupling"),
        ),
    }
}

fn check_tolerance(delta: f32, tolerance: f32, label: &'static str) -> Result<(), RegistryError> {
    if !delta.is_finite()
        || !tolerance.is_finite()
        || delta < 0.0
        || tolerance < 0.0
        || delta > tolerance
    {
        return Err(RegistryError::TrackConstraintFailed(label));
    }
    Ok(())
}

fn validate_native(p: &NativeContainerProof, asset: &AssetIdentity) -> Result<(), RegistryError> {
    if asset.container == ContainerFormat::Gguf {
        return Err(RegistryError::GgufCannotSatisfyNative);
    }
    if asset.container != ContainerFormat::NativePack {
        return Err(RegistryError::TrackConstraintFailed(
            "native container gate requires ContainerFormat::NativePack",
        ));
    }
    if p.index_digest.trim().is_empty()
        || p.shard_digests.is_empty()
        || p.shard_digests.len() != usize::from(asset.expected_shards)
        || p.shard_digests.iter().any(|d| d.trim().is_empty())
    {
        return Err(RegistryError::TrackConstraintFailed(
            "native container requires complete index and shard digests",
        ));
    }
    check_tolerance(
        p.parity_max_delta,
        p.parity_tolerance,
        "native parity exceeds declared tolerance",
    )
}

fn validate_vision(p: &VisionEmbeddingProof) -> Result<(), RegistryError> {
    if !p.tower_complete {
        return Err(RegistryError::PartialVisionTower);
    }
    check_header_coupling(&p.coupling)?;
    if !p.separate_projector_budget
        || p.projector_budget_bytes == 0
        || p.observed_projector_bytes > p.projector_budget_bytes
    {
        return Err(RegistryError::TrackConstraintFailed(
            "vision projector requires a separate, non-zero, within-limit budget",
        ));
    }
    check_tolerance(
        p.embedding_max_delta,
        p.embedding_tolerance,
        "vision embedding parity exceeds declared tolerance",
    )?;
    if !p.tokens_match_reference {
        return Err(RegistryError::TrackConstraintFailed(
            "vision projector tokens did not match reference",
        ));
    }
    Ok(())
}

fn validate_speculative(p: &SpeculativeProof) -> Result<(), RegistryError> {
    if p.claims_acceptance_as_quality {
        return Err(RegistryError::AcceptanceIsNotQuality);
    }
    check_header_coupling(&p.coupling)?;
    if !p.acceptance_rate.is_finite() || !(0.0..=1.0).contains(&p.acceptance_rate) {
        return Err(RegistryError::TrackConstraintFailed(
            "speculative acceptance rate must be finite in [0.0, 1.0]",
        ));
    }
    if !p.verified_differential || !p.target_tokens_unchanged || !p.tool_events_unchanged {
        return Err(RegistryError::TrackConstraintFailed(
            "speculative gate requires verified differential with unchanged target tokens and tool events",
        ));
    }
    Ok(())
}

fn validate_surface(p: &SurfaceProof) -> Result<(), RegistryError> {
    if p.surface_name.trim().is_empty() {
        return Err(RegistryError::IncompleteMetadata(
            "surface_name must be non-empty",
        ));
    }
    if p.claims_device_inference && !p.p5_device_cell_passed {
        return Err(RegistryError::MissingP5DeviceEvidence);
    }
    if !p.contract_passed {
        return Err(RegistryError::TrackConstraintFailed(
            "product surface contract check did not pass",
        ));
    }
    Ok(())
}

fn validate_multi_device(p: &MultiDeviceProof) -> Result<(), RegistryError> {
    if p.device_count < 2 {
        return Err(RegistryError::TrackConstraintFailed(
            "multi-device gate requires at least 2 devices",
        ));
    }
    if !p.p5_device_cell_passed {
        return Err(RegistryError::MissingP5DeviceEvidence);
    }
    if !p.split_plan_verified || !p.rollback_verified {
        return Err(RegistryError::TrackConstraintFailed(
            "multi-device gate requires verified split plan and rollback",
        ));
    }
    Ok(())
}

fn validate_beyond_memory(p: &BeyondMemoryProof) -> Result<(), RegistryError> {
    if p.download_attempted {
        return Err(RegistryError::DownloadProhibited);
    }
    if p.expected_shards == 0 || p.present_shards != p.expected_shards {
        return Err(RegistryError::PartialShardSet {
            present: p.present_shards,
            expected: p.expected_shards,
        });
    }
    let (exp_active, exp_total, min_gb_x100, max_gb_x100) = p.candidate.expected_profile();
    if p.active_experts != exp_active
        || p.total_experts != exp_total
        || p.declared_size_gb_x100 < min_gb_x100
        || p.declared_size_gb_x100 > max_gb_x100
    {
        return Err(RegistryError::TrackConstraintFailed(
            "beyond-memory candidate geometry or footprint does not match declared profile",
        ));
    }
    if !p.fit_checked_before_alloc {
        return Err(RegistryError::TrackConstraintFailed(
            "beyond-memory admission must fail closed before allocation",
        ));
    }
    if p.claims_device_inference && !p.p5_device_cell_passed {
        return Err(RegistryError::MissingP5DeviceEvidence);
    }
    Ok(())
}
