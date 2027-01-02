// spec: product-accelerator-12
//! Off-device integration tests for PT-0017 (P5.2b — split plan and rollback).

use rustilio_engine::split_plan::{
    BoundaryError, DEEPSEEK_V41_FLASH_BYTES, DeviceSlot, DriverTrackQualification, EvidenceClass,
    FLASH_NEXT_A_BYTES, FLASH_NEXT_B_BYTES, FailurePolicy, GateDisposition,
    LING_MOE_ISOLATION_BYTES, NotRunRecord, ObservedDevice, PackBoundaryRequest,
    PackClassification, PackRole, PeerAccessAssumption, RollbackTarget, SplitEnvironment,
    SplitError, SplitPlan, check_p5_driver_tracks, classify_pack_boundary,
};

const GIB: u64 = 1024 * 1024 * 1024;

fn passing_track(cell_id: &str) -> DriverTrackQualification {
    DriverTrackQualification {
        cell_id: cell_id.to_owned(),
        stock_controls: GateDisposition::Pass,
        nvdriver_same_cell: GateDisposition::Pass,
        nvdriver_separate_approval: true,
        nvdriver_replaces_stock: false,
    }
}

fn slot(ordinal: u32, cell_id: &str, start_layer: u32, end_layer: u32) -> DeviceSlot {
    DeviceSlot {
        ordinal,
        cell_id: cell_id.to_owned(),
        start_layer,
        end_layer,
        weight_bytes: 8 * GIB,
        kv_budget_bytes: 2 * GIB,
        qualified_single_device: true,
    }
}

fn valid_two_device_plan(peer_access: PeerAccessAssumption) -> SplitPlan {
    SplitPlan {
        plan_id: "p52b-two-device-plan-v1".to_owned(),
        total_layers: 32,
        slots: vec![slot(0, "cell-gpu-0", 0, 16), slot(1, "cell-gpu-1", 16, 32)],
        peer_access,
        failure_policy: FailurePolicy::FailClosedExplicitRollback,
        rollback: RollbackTarget::SingleDevice {
            ordinal: 0,
            cell_id: "cell-gpu-0".to_owned(),
        },
    }
}

fn healthy_environment() -> SplitEnvironment {
    SplitEnvironment {
        single_device_parity_pass: true,
        single_device_transfer_measured: true,
        driver_tracks: vec![passing_track("cell-gpu-0"), passing_track("cell-gpu-1")],
        available_devices: vec![
            ObservedDevice {
                ordinal: 0,
                cell_id: "cell-gpu-0".to_owned(),
                free_bytes: 16 * GIB,
                healthy: true,
            },
            ObservedDevice {
                ordinal: 1,
                cell_id: "cell-gpu-1".to_owned(),
                free_bytes: 16 * GIB,
                healthy: true,
            },
        ],
        p2p_pairs: vec![(0, 1)],
    }
}

fn pack_req(
    pack_id: &str,
    total_bytes: u64,
    proposed_role: PackRole,
    engram_manifest_present: bool,
    partial_shards: Option<(u8, u8)>,
) -> PackBoundaryRequest {
    PackBoundaryRequest {
        pack_id: pack_id.to_owned(),
        total_bytes,
        proposed_role,
        engram_manifest_present,
        partial_shards,
    }
}

#[test]
fn declared_split_plan_establishes_and_reports_exact_placement() {
    let plan = valid_two_device_plan(PeerAccessAssumption::DirectP2pRequired);
    let mut active = plan
        .establish(&healthy_environment())
        .expect("qualified two-device plan with P2P must establish");
    let report = active.placement_report();
    assert_eq!(report.plan_id, "p52b-two-device-plan-v1");
    assert_eq!(report.slots.len(), 2);
    assert_eq!(report.peer_access, PeerAccessAssumption::DirectP2pRequired);
    assert!(report.rollback.is_product_rollback());

    let line = report.line();
    for needle in [
        "plan=p52b-two-device-plan-v1",
        "devices=2",
        "peer_access=direct-p2p-required",
        "rollback=single-device:0:cell-gpu-0",
        "dev0:cell-gpu-0:layers=0..16",
        "dev1:cell-gpu-1:layers=16..32",
    ] {
        assert!(line.contains(needle), "missing {needle} in {line}");
    }

    assert_eq!(active.execute_step(&[0, 1]).expect("healthy step"), report);
    assert!(!active.is_failed_closed());
    assert_eq!(
        active.rollback_explicit(),
        Err(SplitError::RollbackWithoutFailure)
    );
}

#[test]
fn host_staged_peer_assumption_establishes_without_p2p_links() {
    let plan = valid_two_device_plan(PeerAccessAssumption::HostStagedExplicit);
    let mut env = healthy_environment();
    env.p2p_pairs.clear();
    let line = plan
        .establish(&env)
        .expect("host-staged plan does not require direct P2P")
        .placement_report()
        .line();
    assert!(line.contains("peer_access=host-staged-explicit"), "{line}");
}

#[test]
fn cpu_oracle_is_rejected_as_product_rollback_and_silent_fallback() {
    let mut cpu_rollback = valid_two_device_plan(PeerAccessAssumption::DirectP2pRequired);
    cpu_rollback.rollback = RollbackTarget::CpuOracleReferenceOnly;
    assert!(!cpu_rollback.rollback.is_product_rollback());
    assert_eq!(
        cpu_rollback.validate(),
        Err(SplitError::CpuOracleNotProductFallback)
    );
    assert_eq!(
        cpu_rollback.establish(&healthy_environment()),
        Err(SplitError::CpuOracleNotProductFallback)
    );

    for forbidden in [
        FailurePolicy::SilentCpuFallback,
        FailurePolicy::SilentRebalance,
    ] {
        let mut plan = valid_two_device_plan(PeerAccessAssumption::DirectP2pRequired);
        plan.failure_policy = forbidden;
        assert_eq!(
            plan.validate(),
            Err(SplitError::SilentFallbackForbidden(forbidden))
        );
    }
}

#[test]
fn static_validation_rejects_malformed_or_unqualified_plans() {
    let mut single_slot = valid_two_device_plan(PeerAccessAssumption::DirectP2pRequired);
    single_slot.slots.pop();
    assert!(matches!(
        single_slot.validate(),
        Err(SplitError::InvalidPlan(_))
    ));

    let unverified = valid_two_device_plan(PeerAccessAssumption::Unverified);
    assert_eq!(unverified.validate(), Err(SplitError::PeerAccessUnverified));

    let mut unqualified = valid_two_device_plan(PeerAccessAssumption::DirectP2pRequired);
    unqualified.slots[1].qualified_single_device = false;
    assert_eq!(
        unqualified.validate(),
        Err(SplitError::UnqualifiedDevice {
            ordinal: 1,
            cell_id: "cell-gpu-1".to_owned(),
        })
    );

    let mut gapped = valid_two_device_plan(PeerAccessAssumption::DirectP2pRequired);
    gapped.slots[1].start_layer = 17;
    assert!(matches!(gapped.validate(), Err(SplitError::InvalidPlan(_))));

    let mut dup = valid_two_device_plan(PeerAccessAssumption::DirectP2pRequired);
    dup.slots[1].ordinal = 0;
    assert!(matches!(dup.validate(), Err(SplitError::InvalidPlan(_))));
}

#[test]
fn unavailable_split_fails_closed_without_silent_rebalance_or_fallback() {
    let plan = valid_two_device_plan(PeerAccessAssumption::DirectP2pRequired);

    let mut no_parity = healthy_environment();
    no_parity.single_device_parity_pass = false;
    assert!(matches!(
        plan.establish(&no_parity),
        Err(SplitError::PrerequisiteUnmet(_))
    ));

    let mut no_transfer = healthy_environment();
    no_transfer.single_device_transfer_measured = false;
    assert!(matches!(
        plan.establish(&no_transfer),
        Err(SplitError::PrerequisiteUnmet(_))
    ));

    let mut missing_dev = healthy_environment();
    missing_dev.available_devices.pop();
    assert!(matches!(
        plan.establish(&missing_dev),
        Err(SplitError::DeviceUnavailable { ordinal: 1, .. })
    ));

    let mut low_mem = healthy_environment();
    low_mem.available_devices[1].free_bytes = 4 * GIB;
    assert!(matches!(
        plan.establish(&low_mem),
        Err(SplitError::InsufficientDeviceMemory { ordinal: 1, .. })
    ));

    let mut no_p2p = healthy_environment();
    no_p2p.p2p_pairs.clear();
    assert_eq!(
        plan.establish(&no_p2p),
        Err(SplitError::PeerAccessUnavailable { from: 0, to: 1 })
    );
}

#[test]
fn mid_run_device_failure_stops_fail_closed_and_requires_explicit_rollback() {
    let plan = valid_two_device_plan(PeerAccessAssumption::DirectP2pRequired);
    let mut active = plan
        .establish(&healthy_environment())
        .expect("split must establish before mid-run failure");

    active.execute_step(&[0, 1]).expect("step 1 healthy");

    let err = active
        .execute_step(&[0])
        .expect_err("loss of planned device 1 must stop fail-closed");
    assert!(matches!(
        err,
        SplitError::MidRunDeviceFailure { ordinal: 1, .. }
    ));
    assert!(active.is_failed_closed());

    let retry = active
        .execute_step(&[0, 1])
        .expect_err("failed-closed split must never silently resume");
    assert!(matches!(retry, SplitError::AlreadyFailedClosed { .. }));

    let rollback = active
        .rollback_explicit()
        .expect("explicit single-device rollback after failure");
    assert_eq!(rollback.target_ordinal, 0);
    assert_eq!(rollback.target_cell_id, "cell-gpu-0");
    assert_eq!(rollback.preserved_disposition, GateDisposition::Fail);
    assert_eq!(rollback.preserved_failure, err);

    let line = rollback.summary_line();
    assert!(line.contains("target=single-device:0:cell-gpu-0"), "{line}");
    assert!(line.contains("disposition=FAIL"), "{line}");
    assert!(
        line.contains("mid-run failure on planned device 1"),
        "{line}"
    );
}

#[test]
fn nvdriver_stays_separate_required_track_and_never_replaces_stock_controls() {
    let valid = passing_track("cell-gpu-0");
    assert_eq!(check_p5_driver_tracks(&valid), Ok(()));

    let mut replaces = valid.clone();
    replaces.nvdriver_replaces_stock = true;
    assert_eq!(
        check_p5_driver_tracks(&replaces),
        Err(BoundaryError::NvdriverCannotReplaceStock {
            cell_id: "cell-gpu-0".to_owned(),
        })
    );

    let mut unapproved = valid.clone();
    unapproved.nvdriver_separate_approval = false;
    assert_eq!(
        check_p5_driver_tracks(&unapproved),
        Err(BoundaryError::NvdriverRequiresSeparateApproval {
            cell_id: "cell-gpu-0".to_owned(),
        })
    );

    let mut stock_not_run = valid.clone();
    stock_not_run.stock_controls = GateDisposition::NotRun;
    assert_eq!(
        check_p5_driver_tracks(&stock_not_run),
        Err(BoundaryError::StockControlsNotPassing {
            cell_id: "cell-gpu-0".to_owned(),
            state: GateDisposition::NotRun,
        })
    );

    let mut nv_not_run = valid;
    nv_not_run.nvdriver_same_cell = GateDisposition::NotRun;
    assert_eq!(
        check_p5_driver_tracks(&nv_not_run),
        Err(BoundaryError::NvdriverSameCellNotPassing {
            cell_id: "cell-gpu-0".to_owned(),
            state: GateDisposition::NotRun,
        })
    );

    let plan = valid_two_device_plan(PeerAccessAssumption::DirectP2pRequired);
    let mut env = healthy_environment();
    env.driver_tracks[1].nvdriver_replaces_stock = true;
    assert!(matches!(
        plan.establish(&env),
        Err(SplitError::DriverTrackRejected(
            BoundaryError::NvdriverCannotReplaceStock { .. }
        ))
    ));
}

#[test]
fn beyond_memory_engram_and_ling_moe_isolation_boundaries_hold() {
    for (id, bytes) in [
        ("qwen3.8-flash-next-a", FLASH_NEXT_A_BYTES),
        ("qwen3.8-flash-next-b", FLASH_NEXT_B_BYTES),
    ] {
        assert_eq!(
            classify_pack_boundary(&pack_req(
                id,
                bytes,
                PackRole::P5QualificationCell,
                false,
                None
            )),
            Err(BoundaryError::BeyondMemoryPackNotP5Cell {
                pack_id: id.to_owned(),
                total_bytes: bytes,
            })
        );
        assert_eq!(
            classify_pack_boundary(&pack_req(
                id,
                bytes,
                PackRole::AdmissionRejectTwoOfFive,
                false,
                None
            )),
            Ok(PackClassification::BeyondMemoryAdmissionReject {
                pack_id: id.to_owned(),
                total_bytes: bytes,
                requires_engram_manifest: false,
                p5_cell_allowed: false,
            })
        );
    }

    assert_eq!(
        classify_pack_boundary(&pack_req(
            "deepseek-v4.1-flash",
            DEEPSEEK_V41_FLASH_BYTES,
            PackRole::P5QualificationCell,
            true,
            None
        )),
        Err(BoundaryError::BeyondMemoryPackNotP5Cell {
            pack_id: "deepseek-v4.1-flash".to_owned(),
            total_bytes: DEEPSEEK_V41_FLASH_BYTES,
        })
    );
    assert_eq!(
        classify_pack_boundary(&pack_req(
            "deepseek-v4.1-flash",
            DEEPSEEK_V41_FLASH_BYTES,
            PackRole::AdmissionRejectTwoOfFive,
            false,
            None
        )),
        Err(BoundaryError::EngramManifestRequired {
            pack_id: "deepseek-v4.1-flash".to_owned(),
        })
    );
    assert_eq!(
        classify_pack_boundary(&pack_req(
            "deepseek-v4.1-flash",
            DEEPSEEK_V41_FLASH_BYTES,
            PackRole::AdmissionRejectTwoOfFive,
            true,
            Some((2, 5))
        )),
        Err(BoundaryError::PartialSetRejected {
            pack_id: "deepseek-v4.1-flash".to_owned(),
            present: 2,
            total: 5,
        })
    );
    assert_eq!(
        classify_pack_boundary(&pack_req(
            "deepseek-v4.1-flash",
            DEEPSEEK_V41_FLASH_BYTES,
            PackRole::AdmissionRejectTwoOfFive,
            true,
            None
        )),
        Ok(PackClassification::BeyondMemoryAdmissionReject {
            pack_id: "deepseek-v4.1-flash".to_owned(),
            total_bytes: DEEPSEEK_V41_FLASH_BYTES,
            requires_engram_manifest: true,
            p5_cell_allowed: false,
        })
    );

    assert_eq!(
        classify_pack_boundary(&pack_req(
            "ling-q8-moe",
            LING_MOE_ISOLATION_BYTES,
            PackRole::AdmissionRejectTwoOfFive,
            false,
            None
        )),
        Err(BoundaryError::LingIsMoeIsolationNotBeyondMemory {
            pack_id: "ling-q8-moe".to_owned(),
            total_bytes: LING_MOE_ISOLATION_BYTES,
        })
    );
    assert_eq!(
        classify_pack_boundary(&pack_req(
            "ling-q8-moe",
            LING_MOE_ISOLATION_BYTES,
            PackRole::MoeIsolationTest,
            false,
            None
        )),
        Ok(PackClassification::MoeIsolation {
            pack_id: "ling-q8-moe".to_owned(),
            total_bytes: LING_MOE_ISOLATION_BYTES,
            beyond_memory: false,
        })
    );
}

#[test]
fn tri_state_not_run_record_and_vocabularies_stay_disjoint() {
    let valid = NotRunRecord {
        task_id: "TK-0077".to_owned(),
        disposition: GateDisposition::NotRun,
        blocker: "no passing single-device P5.2a primary parity or transfer evidence exists".into(),
        owner_role: "accelerator lead".into(),
        expiry: "next approved multi-device window after P5.2a single-device PASS".into(),
    };
    assert_eq!(valid.validate(), Ok(()));

    let missing_expiry = NotRunRecord {
        expiry: "   ".into(),
        ..valid
    };
    assert!(matches!(
        missing_expiry.validate(),
        Err(BoundaryError::IncompleteNotRunRecord(_))
    ));

    assert_eq!(
        GateDisposition::parse("NOT_RUN"),
        Ok(GateDisposition::NotRun)
    );
    assert!(GateDisposition::parse("BLOCKED").is_err());
    assert!(GateDisposition::parse("BEHAVIOR-PENDING").is_err());
    assert!(GateDisposition::parse("SKIP").is_err());

    for (raw, expected) in [
        ("measured", EvidenceClass::Measured),
        ("inspected", EvidenceClass::Inspected),
        ("inferred", EvidenceClass::Inferred),
        ("unverified", EvidenceClass::Unverified),
    ] {
        assert_eq!(EvidenceClass::parse(raw), Ok(expected));
    }
    assert!(EvidenceClass::parse("NOT_RUN").is_err());
    assert!(EvidenceClass::parse("BEHAVIOR-PENDING").is_err());
}
