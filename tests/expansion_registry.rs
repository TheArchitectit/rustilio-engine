// spec: product-release-02
//! Integration tests for the independent expansion-track qualification registry
//! (PT-0021 / TK-0091..TK-0095).
//!
//! All inputs below are synthetic contract fixtures exercising state-machine
//! isolation and fail-closed refusal rules (D-REV-2); no real model asset,
//! device run, or release qualification is claimed here.

use rustilio_engine::expansion_registry::{
    AssetIdentity, BeyondMemoryCandidate, BeyondMemoryProof, ContainerFormat, EvidenceClass,
    EvidenceRecord, ExpansionRegistry, ExpansionTrack, GateDisposition, MultiDeviceProof,
    NativeContainerProof, NotRunMeta, RegistryError, SidecarCoupling, SpeculativeProof,
    SurfaceProof, TrackProof, VisionEmbeddingProof,
};

fn fresh_registry() -> ExpansionRegistry {
    ExpansionRegistry::new("2027-02-01").expect("valid default expiry")
}

fn asset(id: &str, container: ContainerFormat, shards: u16) -> AssetIdentity {
    AssetIdentity {
        asset_id: id.into(),
        container,
        sha256: format!("digest-{id}"),
        shard_count: shards,
        expected_shards: shards,
        download_required: false,
    }
}

fn evidence(track: ExpansionTrack, asset: AssetIdentity, proof: TrackProof) -> EvidenceRecord {
    EvidenceRecord {
        track,
        cell: "synthetic-contract-cell".into(),
        owner: track.default_owner().into(),
        command: format!("contract-test {}", track.label()),
        evidence_path: format!("evidence/{}.md", track.label()),
        evidence_class: EvidenceClass::Measured,
        asset,
        proof,
        cited_tracks: vec![],
        portfolio_wide_claim: false,
        inherited_from: None,
    }
}

fn native_ev() -> EvidenceRecord {
    let mut ev = evidence(
        ExpansionTrack::NativeContainer,
        asset("synthetic-native-pack", ContainerFormat::NativePack, 2),
        TrackProof::NativeContainer(NativeContainerProof {
            index_digest: "idx-0001".into(),
            shard_digests: vec!["s0".into(), "s1".into()],
            parity_max_delta: 1e-5,
            parity_tolerance: 1e-4,
        }),
    );
    ev.cited_tracks = vec![ExpansionTrack::NativeContainer];
    ev
}

fn vision_ev() -> EvidenceRecord {
    evidence(
        ExpansionTrack::VisionEmbeddingParity,
        asset("synthetic-vision", ContainerFormat::VisionProjector, 1),
        TrackProof::VisionEmbeddingParity(VisionEmbeddingProof {
            coupling: SidecarCoupling::HeaderCoupled {
                target_digest: "target-sha-01".into(),
            },
            separate_projector_budget: true,
            projector_budget_bytes: 512 * 1024 * 1024,
            observed_projector_bytes: 400 * 1024 * 1024,
            tower_complete: true,
            embedding_max_delta: 1e-4,
            embedding_tolerance: 1e-3,
            tokens_match_reference: true,
        }),
    )
}

fn speculative_ev() -> EvidenceRecord {
    evidence(
        ExpansionTrack::SpeculativeVerifierDifferential,
        asset("synthetic-drafter", ContainerFormat::SpeculativeSidecar, 1),
        TrackProof::SpeculativeVerifierDifferential(SpeculativeProof {
            coupling: SidecarCoupling::HeaderCoupled {
                target_digest: "target-sha-01".into(),
            },
            target_tokens_unchanged: true,
            tool_events_unchanged: true,
            acceptance_rate: 0.72,
            claims_acceptance_as_quality: false,
            verified_differential: true,
        }),
    )
}

fn beyond_memory_ev(candidate: BeyondMemoryCandidate) -> EvidenceRecord {
    let (active, total, size_x100, id) = match candidate {
        BeyondMemoryCandidate::FlashNext => (10, 512, 9450, "synthetic-flash-next"),
        BeyondMemoryCandidate::DeepSeek => (6, 384, 11684, "synthetic-deepseek"),
    };
    evidence(
        ExpansionTrack::BeyondMemoryAdmission(candidate),
        asset(id, ContainerFormat::Gguf, 3),
        TrackProof::BeyondMemoryAdmission(BeyondMemoryProof {
            candidate,
            declared_size_gb_x100: size_x100,
            active_experts: active,
            total_experts: total,
            present_shards: 3,
            expected_shards: 3,
            download_attempted: false,
            fit_checked_before_alloc: true,
            claims_device_inference: true,
            p5_device_cell_passed: true,
        }),
    )
}

#[test]
fn unobserved_tracks_start_and_stay_not_run_with_blocker_owner_expiry() {
    let reg = fresh_registry();
    assert_eq!(reg.entries().count(), ExpansionTrack::ALL.len());
    for track in ExpansionTrack::ALL {
        match reg.disposition(track) {
            GateDisposition::NotRun(meta) => {
                assert!(!meta.blocker.is_empty());
                assert!(!meta.owner.is_empty());
                assert_eq!(meta.expiry, "2027-02-01");
            }
            other => panic!("expected NOT_RUN for {track:?}, got {other:?}"),
        }
    }
    let mapped = GateDisposition::from_workflow_blocked("p5 cell missing", "owner", "2027-02-01")
        .expect("BLOCKED maps to NOT_RUN");
    assert_eq!(mapped.status_label(), "NOT_RUN");
}

#[test]
fn independent_track_pass_isolates_all_other_tracks() {
    let mut reg = fresh_registry();
    reg.record_pass(native_ev()).unwrap();
    assert_eq!(
        reg.disposition(ExpansionTrack::NativeContainer),
        &GateDisposition::Pass
    );
    for track in ExpansionTrack::ALL {
        if track != ExpansionTrack::NativeContainer {
            assert_eq!(reg.disposition(track).status_label(), "NOT_RUN");
        }
    }
}

#[test]
fn bundled_inherited_and_portfolio_claims_reject_and_revert_to_not_run() {
    let mut reg = fresh_registry();
    reg.record_pass(native_ev()).unwrap();
    reg.record_pass(vision_ev()).unwrap();

    // Bundled claim citing NativeContainer + MultiDevice reverts both, leaves Vision untouched.
    let mut bundled = native_ev();
    bundled.cited_tracks = vec![ExpansionTrack::NativeContainer, ExpansionTrack::MultiDevice];
    assert!(matches!(
        reg.record_pass(bundled),
        Err(RegistryError::BundledClaim { .. })
    ));
    assert_eq!(
        reg.disposition(ExpansionTrack::NativeContainer)
            .status_label(),
        "NOT_RUN"
    );
    assert_eq!(
        reg.disposition(ExpansionTrack::MultiDevice).status_label(),
        "NOT_RUN"
    );
    assert_eq!(
        reg.disposition(ExpansionTrack::VisionEmbeddingParity),
        &GateDisposition::Pass
    );

    // Inherited claim from VisionEmbeddingParity to Speculative reverts both.
    let mut inherited = speculative_ev();
    inherited.inherited_from = Some(ExpansionTrack::VisionEmbeddingParity);
    assert_eq!(
        reg.record_pass(inherited).unwrap_err(),
        RegistryError::InheritedClaim {
            source: ExpansionTrack::VisionEmbeddingParity,
            target: ExpansionTrack::SpeculativeVerifierDifferential,
        }
    );
    assert_eq!(
        reg.disposition(ExpansionTrack::VisionEmbeddingParity)
            .status_label(),
        "NOT_RUN"
    );
    assert_eq!(
        reg.disposition(ExpansionTrack::SpeculativeVerifierDifferential)
            .status_label(),
        "NOT_RUN"
    );

    // Portfolio-wide claim reverts every track in the ledger.
    reg.record_pass(native_ev()).unwrap();
    let mut portfolio = vision_ev();
    portfolio.portfolio_wide_claim = true;
    assert_eq!(
        reg.record_pass(portfolio).unwrap_err(),
        RegistryError::PortfolioWideClaim
    );
    for track in ExpansionTrack::ALL {
        assert_eq!(reg.disposition(track).status_label(), "NOT_RUN");
    }

    // Document-level bundled rejection reverts all named tracks.
    reg.record_pass(native_ev()).unwrap();
    reg.record_pass(vision_ev()).unwrap();
    let err = reg.reject_bundled_claim(
        &[
            ExpansionTrack::NativeContainer,
            ExpansionTrack::VisionEmbeddingParity,
        ],
        "bundled release note",
    );
    assert!(matches!(err, RegistryError::BundledClaim { .. }));
    assert_eq!(
        reg.disposition(ExpansionTrack::NativeContainer)
            .status_label(),
        "NOT_RUN"
    );
    assert_eq!(
        reg.disposition(ExpansionTrack::VisionEmbeddingParity)
            .status_label(),
        "NOT_RUN"
    );
}

#[test]
fn gguf_pass_cannot_satisfy_native_container_track() {
    let mut reg = fresh_registry();
    reg.record_pass(native_ev()).unwrap();
    let mut gguf_for_native = native_ev();
    gguf_for_native.asset.container = ContainerFormat::Gguf;
    assert_eq!(
        reg.record_pass(gguf_for_native).unwrap_err(),
        RegistryError::GgufCannotSatisfyNative
    );
    assert_eq!(
        reg.disposition(ExpansionTrack::NativeContainer)
            .status_label(),
        "NOT_RUN"
    );
}

#[test]
fn vision_track_refuses_partial_tower_proximity_and_shared_budget() {
    let mut reg = fresh_registry();

    let mut partial = vision_ev();
    if let TrackProof::VisionEmbeddingParity(ref mut p) = partial.proof {
        p.tower_complete = false;
    }
    assert_eq!(
        reg.record_pass(partial).unwrap_err(),
        RegistryError::PartialVisionTower
    );

    let mut proximity = vision_ev();
    if let TrackProof::VisionEmbeddingParity(ref mut p) = proximity.proof {
        p.coupling = SidecarCoupling::ProximityPaired;
    }
    assert_eq!(
        reg.record_pass(proximity).unwrap_err(),
        RegistryError::ProximityPairingRefused
    );

    let mut shared = vision_ev();
    if let TrackProof::VisionEmbeddingParity(ref mut p) = shared.proof {
        p.separate_projector_budget = false;
    }
    assert!(matches!(
        reg.record_pass(shared),
        Err(RegistryError::TrackConstraintFailed(_))
    ));
    assert_eq!(
        reg.disposition(ExpansionTrack::VisionEmbeddingParity)
            .status_label(),
        "NOT_RUN"
    );
}

#[test]
fn speculative_track_refuses_acceptance_as_quality_and_proximity_pairing() {
    let mut reg = fresh_registry();

    let mut acc = speculative_ev();
    if let TrackProof::SpeculativeVerifierDifferential(ref mut p) = acc.proof {
        p.claims_acceptance_as_quality = true;
    }
    assert_eq!(
        reg.record_pass(acc).unwrap_err(),
        RegistryError::AcceptanceIsNotQuality
    );

    let mut proximity = speculative_ev();
    if let TrackProof::SpeculativeVerifierDifferential(ref mut p) = proximity.proof {
        p.coupling = SidecarCoupling::ProximityPaired;
    }
    assert_eq!(
        reg.record_pass(proximity).unwrap_err(),
        RegistryError::ProximityPairingRefused
    );

    let mut changed_tools = speculative_ev();
    if let TrackProof::SpeculativeVerifierDifferential(ref mut p) = changed_tools.proof {
        p.tool_events_unchanged = false;
    }
    assert!(matches!(
        reg.record_pass(changed_tools),
        Err(RegistryError::TrackConstraintFailed(_))
    ));

    reg.record_pass(speculative_ev()).unwrap();
    assert_eq!(
        reg.disposition(ExpansionTrack::SpeculativeVerifierDifferential),
        &GateDisposition::Pass
    );
}

#[test]
fn beyond_memory_tracks_are_separate_and_reject_deepseek_partial_2_of_5_and_downloads() {
    let mut reg = fresh_registry();
    let flash = ExpansionTrack::BeyondMemoryAdmission(BeyondMemoryCandidate::FlashNext);
    let deepseek = ExpansionTrack::BeyondMemoryAdmission(BeyondMemoryCandidate::DeepSeek);

    reg.record_pass(beyond_memory_ev(BeyondMemoryCandidate::FlashNext))
        .unwrap();
    assert_eq!(reg.disposition(flash), &GateDisposition::Pass);
    assert_eq!(reg.disposition(deepseek).status_label(), "NOT_RUN");

    // Partial 2/5 DeepSeek shard set is rejected fail-closed.
    let mut partial = beyond_memory_ev(BeyondMemoryCandidate::DeepSeek);
    partial.asset.shard_count = 2;
    partial.asset.expected_shards = 5;
    if let TrackProof::BeyondMemoryAdmission(ref mut p) = partial.proof {
        p.present_shards = 2;
        p.expected_shards = 5;
    }
    assert_eq!(
        reg.record_pass(partial).unwrap_err(),
        RegistryError::PartialShardSet {
            present: 2,
            expected: 5,
        }
    );

    // Download attempt is rejected fail-closed.
    let mut download = beyond_memory_ev(BeyondMemoryCandidate::DeepSeek);
    if let TrackProof::BeyondMemoryAdmission(ref mut p) = download.proof {
        p.download_attempted = true;
    }
    assert_eq!(
        reg.record_pass(download).unwrap_err(),
        RegistryError::DownloadProhibited
    );

    // Cross-candidate proof reverts both tracks.
    let mut cross = beyond_memory_ev(BeyondMemoryCandidate::FlashNext);
    cross.track = deepseek;
    assert!(matches!(
        reg.record_pass(cross),
        Err(RegistryError::CrossTrackProof { .. })
    ));
    assert_eq!(reg.disposition(flash).status_label(), "NOT_RUN");
}

#[test]
fn non_measured_and_missing_p5_fail_closed_and_ledger_has_all_rows() {
    let mut reg = fresh_registry();

    let mut header_only = native_ev();
    header_only.evidence_class = EvidenceClass::Inspected;
    assert_eq!(
        reg.record_pass(header_only).unwrap_err(),
        RegistryError::NonMeasuredEvidence(EvidenceClass::Inspected)
    );

    let multi_no_p5 = evidence(
        ExpansionTrack::MultiDevice,
        asset("synthetic-split-plan", ContainerFormat::MultiDevicePlan, 1),
        TrackProof::MultiDevice(MultiDeviceProof {
            device_count: 2,
            p5_device_cell_passed: false,
            split_plan_verified: true,
            rollback_verified: true,
        }),
    );
    assert_eq!(
        reg.record_pass(multi_no_p5).unwrap_err(),
        RegistryError::MissingP5DeviceEvidence
    );

    let surface_no_p5 = evidence(
        ExpansionTrack::ProductSurfaces,
        asset("synthetic-surface", ContainerFormat::ServiceSurface, 1),
        TrackProof::ProductSurfaces(SurfaceProof {
            surface_name: "loopback-http".into(),
            claims_device_inference: true,
            p5_device_cell_passed: false,
            contract_passed: true,
        }),
    );
    assert_eq!(
        reg.record_pass(surface_no_p5).unwrap_err(),
        RegistryError::MissingP5DeviceEvidence
    );

    reg.record_fail(
        ExpansionTrack::ProductSurfaces,
        "contract mismatch",
        "qualification-lead/surface-owner",
    )
    .unwrap();
    assert_eq!(
        reg.disposition(ExpansionTrack::ProductSurfaces)
            .status_label(),
        "FAIL"
    );
    reg.record_not_run(
        ExpansionTrack::ProductSurfaces,
        NotRunMeta::new(
            "awaiting rerun",
            "qualification-lead/surface-owner",
            "2027-02-01",
        )
        .unwrap(),
    );

    let ledger = reg.render_ledger_markdown();
    for track in ExpansionTrack::ALL {
        assert!(ledger.contains(track.label()));
    }
    assert_eq!(ledger.lines().count(), 2 + ExpansionTrack::ALL.len());
}
