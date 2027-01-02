// spec: product-release-07
//! Integration tests for PT-0018 (SL-0018 / P6.1a): Qwen4 35B-A3B candidate
//! pin, release manifest & NOT_RUN ledger enforcement, and offline packaged
//! operator controls (install/select/start/status/logs/stop/restart/rollback,
//! over-budget rejection before allocation, and silent-substitution refusal).

#![cfg(unix)]

use rustilio_engine::artifact::{Coverage, DigestState, FileIdentity, Timestamp};
use rustilio_engine::graph_state::admission::{AdmissionError, Budget, Demand, Term, Tier};
use rustilio_engine::release_assembly::{
    AssemblyError, BackendPin, CandidateRecord, EvidenceClass, ExecutionBackend, GateStatus,
    LedgerEntry, LedgerStage, ModelPin, NotRunMeta, OperatorPackageControl, PackageSpec,
    ProductBackendKind, ProofState, QWEN4_ACTIVE_EXPERTS, QWEN4_HARDLINK_COUNT,
    QWEN4_SINGLE_GGUF_BYTES, QWEN4_TOTAL_EXPERTS, ReleaseManifest, RuntimePin, ServiceState,
    SidecarCoupling, verify_hardlink_inode_group,
};
use sha2::{Digest, Sha256};
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn pin_file(dir: &Path, name: &str, bytes: &[u8]) -> (PathBuf, u64, u64, u64, String) {
    let path = dir.join(name);
    fs::write(&path, bytes).expect("write fixture");
    let m = fs::metadata(&path).expect("stat fixture");
    (path, m.dev(), m.ino(), m.len(), sha256_hex(bytes))
}

fn demand(weights: u64) -> Demand {
    let k = Term::known;
    Demand {
        weights: k(weights),
        kv: k(10_000),
        recurrent: k(1024),
        scratch: k(8_000),
        read_ahead: k(4096),
        output: k(1024),
        sliding_window: k(0),
        engram: k(0),
        nextn: k(2048),
        safety: k(4096),
    }
}

fn qwen4_id(measured: bool) -> FileIdentity {
    let ts = Timestamp {
        seconds: 1_798_761_600,
        nanos: 0,
    };
    FileIdentity {
        dev: 42,
        ino: 900_001,
        len: QWEN4_SINGLE_GGUF_BYTES,
        mtime: ts,
        ctime: ts,
        digest: if measured {
            DigestState::WholeFile([0xab; 32])
        } else {
            DigestState::NotMeasured
        },
        coverage: if measured {
            Coverage::WholeFile
        } else {
            Coverage::SparseHeader
        },
    }
}

fn gpu_pin(kind: ProductBackendKind, lane: &str) -> BackendPin {
    BackendPin {
        kind,
        device_id: "gpu-0".into(),
        driver_lane: lane.into(),
    }
}

fn build_pkg(
    dir: &Path,
    id: &str,
    ver: &str,
    backend: BackendPin,
    budget_bytes: u64,
    specs: &[(&str, &[u8], u64)],
) -> PackageSpec {
    fs::create_dir_all(dir).expect("mkdir pkg");
    let (bin_path, _, _, _, bin_sha) = pin_file(dir, &format!("{id}.bin"), ver.as_bytes());
    let models: Vec<ModelPin> = specs
        .iter()
        .map(|&(mid, bytes, w)| {
            let (p, dev, ino, len, sha) = pin_file(dir, &format!("{id}-{mid}.gguf"), bytes);
            ModelPin {
                model_id: mid.into(),
                artifact_path: p,
                expected_dev: dev,
                expected_ino: ino,
                expected_len: len,
                expected_sha256: sha,
                required_demand: demand(w),
            }
        })
        .collect();
    PackageSpec {
        package_id: id.into(),
        runtime: RuntimePin {
            version: ver.into(),
            binary_path: bin_path,
            binary_sha256: bin_sha,
        },
        backend,
        default_model_id: models[0].model_id.clone(),
        models,
        budget: Budget {
            tier: Tier::Gpu,
            usable_bytes: budget_bytes,
            step_tokens: 4096,
        },
        offline_only: true,
    }
}

fn row(stage: LedgerStage, ev: EvidenceClass, backend: ExecutionBackend) -> LedgerEntry {
    LedgerEntry {
        stage,
        cell: "declared-cell".into(),
        status: GateStatus::Pass,
        evidence_class: ev,
        backend,
        command: "cargo test --locked".into(),
        evidence_path: format!("openspec/evidence/{}.md", stage.label()),
        not_run: None,
    }
}

#[test]
fn qwen4_candidate_pin_separates_header_facts_from_fit_and_usable_context_proofs() {
    let tmp = TempDir::new().expect("tempdir");
    let p1 = tmp.path().join("a.gguf");
    let p2 = tmp.path().join("b.gguf");
    let p3 = tmp.path().join("c.gguf");
    fs::write(&p1, b"header-fixture").expect("write");
    fs::hard_link(&p1, &p2).expect("link b");
    fs::hard_link(&p1, &p3).expect("link c");
    let (dev, ino, len) = verify_hardlink_inode_group(&[&p1, &p2, &p3]).expect("3 hardlinks");
    assert_eq!(len, 14);

    let copy = tmp.path().join("copy.gguf");
    fs::write(&copy, b"header-fixture").expect("copy");
    let mismatch = verify_hardlink_inode_group(&[&p1, &copy]).expect_err("copy must fail");
    assert!(matches!(
        mismatch,
        AssemblyError::HardlinkMismatch {
            expected_dev,
            expected_ino,
            ..
        } if expected_dev == dev && expected_ino == ino
    ));

    let aliases = ["a.gguf", "b.gguf", "c.gguf"].map(str::to_owned).to_vec();
    let types = ["Q4_K", "Q5_0", "Q6_K"].map(str::to_owned).to_vec();
    let mut rec =
        CandidateRecord::qwen4_header_pin(qwen4_id(false), aliases, 262_144, "Q4_K_M", types)
            .expect("qwen4 pin");
    assert_eq!(rec.identity.len, 38_576_714_016);
    assert_eq!(rec.hardlink_aliases.len(), QWEN4_HARDLINK_COUNT);
    assert_eq!(rec.header_facts.active_experts, QWEN4_ACTIVE_EXPERTS);
    assert_eq!(rec.header_facts.total_experts, QWEN4_TOTAL_EXPERTS);
    assert!(rec.header_facts.has_ssm && rec.header_facts.has_attention);
    assert!(rec.header_facts.has_embedded_nextn);
    assert_eq!(
        rec.header_facts.sidecar_coupling,
        SidecarCoupling::EmbeddedInSingleAsset
    );
    assert_eq!(rec.fit_proof, ProofState::UnprovenHeaderOnly);
    assert_eq!(rec.usable_context_proof, ProofState::UnprovenHeaderOnly);

    assert!(matches!(
        rec.validate_for_release_gate(),
        Err(AssemblyError::IncompleteIdentity { .. })
    ));
    rec.identity = qwen4_id(true);
    assert_eq!(
        rec.validate_for_release_gate(),
        Err(AssemblyError::HeaderFactNotProof { field: "fit" })
    );
    rec.fit_proof = ProofState::Measured {
        cell: "gpu-cell".into(),
        value: 14 << 30,
        evidence_path: "evidence/fit.md".into(),
    };
    assert_eq!(
        rec.validate_for_release_gate(),
        Err(AssemblyError::HeaderFactNotProof {
            field: "usable_context"
        })
    );
    rec.usable_context_proof = ProofState::Measured {
        cell: "gpu-cell".into(),
        value: 32_768,
        evidence_path: "evidence/ctx.md".into(),
    };
    assert!(rec.validate_for_release_gate().is_ok());
}

#[test]
fn manifest_enforces_not_run_for_missing_gpu_p5_2_and_forbids_cpu_product_fallback() {
    assert_eq!(
        GateStatus::from_workflow_status("BLOCKED").expect("map"),
        GateStatus::NotRun
    );
    let aliases = ["a", "b", "c"].map(str::to_owned).to_vec();
    let cand = CandidateRecord::qwen4_header_pin(
        qwen4_id(false),
        aliases,
        262_144,
        "Q4_K_M",
        vec!["Q4_K".into(), "Q5_0".into()],
    )
    .expect("candidate");
    let p0_p4: Vec<LedgerEntry> = LedgerStage::REQUIRED[..5]
        .iter()
        .map(|&s| row(s, EvidenceClass::Measured, ExecutionBackend::CpuOracleOnly))
        .collect();

    let m = ReleaseManifest::assemble(
        "0.1.0",
        "12e50b8",
        cand.clone(),
        p0_p4.clone(),
        "rel-eng",
        "2027-02-01",
    )
    .expect("assemble");
    let p5_2 = &m.entries[&LedgerStage::P5_2PrimaryGpu];
    assert_eq!(p5_2.status, GateStatus::NotRun);
    let meta = p5_2.not_run.as_ref().expect("NOT_RUN meta");
    assert_eq!(
        (meta.owner.as_str(), meta.expiry.as_str()),
        ("rel-eng", "2027-02-01")
    );
    assert!(meta.blocker.contains("P5.2-primary-gpu"));
    assert_eq!(m.evaluate_release_readiness().status, GateStatus::NotRun);

    let bad = NotRunMeta {
        owner: String::new(),
        blocker: "gpu".into(),
        expiry: "2027-02-01".into(),
    };
    assert!(matches!(
        bad.validate(LedgerStage::P5_2PrimaryGpu),
        Err(AssemblyError::IncompleteNotRunMetadata {
            missing_field: "owner",
            ..
        })
    ));

    let mut cpu_fb = p0_p4;
    cpu_fb.push(row(
        LedgerStage::P5_2PrimaryGpu,
        EvidenceClass::Measured,
        ExecutionBackend::CpuOracleOnly,
    ));
    let err = ReleaseManifest::assemble(
        "0.1.0",
        "12e50b8",
        cand.clone(),
        cpu_fb,
        "rel-eng",
        "2027-02-01",
    )
    .expect_err("CPU fallback must fail");
    assert_eq!(
        err,
        AssemblyError::CpuProductFallbackForbidden {
            context: "P5.2-primary-gpu"
        }
    );

    let gpu = ExecutionBackend::GpuOpenGguf {
        device_id: "gpu-0".into(),
        driver_lane: "nvdriver".into(),
    };
    let inf = vec![row(
        LedgerStage::P5_2PrimaryGpu,
        EvidenceClass::Inferred,
        gpu,
    )];
    let err = ReleaseManifest::assemble("0.1.0", "12e50b8", cand, inf, "rel-eng", "2027-02-01")
        .expect_err("inferred PASS must fail");
    assert!(matches!(err, AssemblyError::UnmeasuredPassClaim { .. }));
}

#[test]
fn packaged_operator_controls_exercise_full_lifecycle_restart_and_rollback() {
    let tmp = TempDir::new().expect("tempdir");
    let backend = gpu_pin(ProductBackendKind::GpuCuda, "nvdriver-pinned");
    let pkg_v1 = build_pkg(
        &tmp.path().join("v1"),
        "rc-v1",
        "0.1.0-rc1",
        backend.clone(),
        100_000,
        &[
            ("model-a", b"gguf-a", 40_000),
            ("model-b", b"gguf-b", 30_000),
        ],
    );
    let sha_b = pkg_v1.models[1].expected_sha256.clone();

    let mut ctrl = OperatorPackageControl::install(tmp.path().join("st"), pkg_v1).expect("install");
    assert_eq!(ctrl.status().state, ServiceState::Stopped);
    ctrl.select_model("model-b").expect("select");
    let occ = ctrl.start().expect("start");
    assert_eq!(occ.total_bytes, 60_288);
    assert_eq!(ctrl.status().selected_model_sha256, sha_b);
    assert_eq!(ctrl.status().allocations_performed, 1);

    assert_eq!(ctrl.restart().expect("restart"), occ);
    assert_eq!(ctrl.status().restart_count, 1);
    assert_eq!(ctrl.status().selected_model_id, "model-b");
    assert_eq!(ctrl.status().backend, backend);

    ctrl.stop().expect("stop");
    assert_eq!(ctrl.status().state, ServiceState::Stopped);

    let pkg_v2 = build_pkg(
        &tmp.path().join("v2"),
        "rc-v2",
        "0.1.0-rc2",
        backend.clone(),
        100_000,
        &[("model-c", b"gguf-c", 50_000)],
    );
    ctrl.upgrade(pkg_v2).expect("upgrade");
    ctrl.start().expect("start v2");
    assert_eq!(ctrl.status().previous_package_id.as_deref(), Some("rc-v1"));

    let rolled = ctrl.rollback("model-b", &backend).expect("rollback");
    assert_eq!(rolled.package_id, "rc-v1");
    assert_eq!(rolled.runtime_version, "0.1.0-rc1");
    assert_eq!(rolled.selected_model_id, "model-b");
    assert_eq!(rolled.selected_model_sha256, sha_b);
    assert_eq!(rolled.backend, backend);
    assert_eq!(rolled.state, ServiceState::Running);

    let actions: Vec<&str> = ctrl.logs().iter().map(|e| e.action.as_str()).collect();
    for a in [
        "install",
        "select_model",
        "start",
        "restart",
        "stop",
        "upgrade",
        "rollback",
    ] {
        assert!(actions.contains(&a), "missing log action {a}");
    }
}

#[test]
fn over_budget_rejects_before_allocation_and_offline_identity_guards_fail_closed() {
    let tmp = TempDir::new().expect("tempdir");
    let over = build_pkg(
        &tmp.path().join("pkg"),
        "rc-over",
        "0.1.0-rc1",
        gpu_pin(ProductBackendKind::GpuCuda, "nvdriver-pinned"),
        50_000,
        &[("qwen4-over", b"gguf-over", 60_000)],
    );
    let mut ctrl =
        OperatorPackageControl::install(tmp.path().join("st"), over.clone()).expect("install");
    assert!(matches!(
        ctrl.start(),
        Err(AssemblyError::FitRejected {
            ref model_id,
            error: AdmissionError::OverBudget { limiting: "weights", .. }
        }) if model_id == "qwen4-over"
    ));
    assert_eq!(
        (ctrl.status().state, ctrl.status().allocations_performed),
        (ServiceState::Stopped, 0)
    );

    // In-place same-length tampering fails closed before allocation.
    fs::write(&over.models[0].artifact_path, b"gguf-TAM!").expect("tamper");
    assert!(matches!(
        ctrl.start(),
        Err(AssemblyError::IdentityMismatch { .. })
    ));
    assert_eq!(ctrl.status().allocations_performed, 0);

    let mut online = over.clone();
    online.offline_only = false;
    assert!(matches!(
        OperatorPackageControl::install(tmp.path().join("s-on"), online),
        Err(AssemblyError::NetworkOrDownloadForbidden { .. })
    ));

    let mut remote = over.clone();
    remote.models[0].artifact_path = PathBuf::from("https://example.invalid/model.gguf");
    assert!(matches!(
        OperatorPackageControl::install(tmp.path().join("s-rem"), remote),
        Err(AssemblyError::NetworkOrDownloadForbidden { .. })
    ));

    let mut cpu = over;
    cpu.backend.kind = ProductBackendKind::CpuForbidden;
    assert!(matches!(
        OperatorPackageControl::install(tmp.path().join("s-cpu"), cpu),
        Err(AssemblyError::CpuProductFallbackForbidden { .. })
    ));
}

#[test]
fn rollback_and_restart_refuse_silent_model_or_backend_substitution() {
    let tmp = TempDir::new().expect("tempdir");
    let cuda = gpu_pin(ProductBackendKind::GpuCuda, "nvdriver-pinned");
    let vulkan = gpu_pin(ProductBackendKind::GpuVulkan, "vulkan-pinned");
    let pkg_v1 = build_pkg(
        &tmp.path().join("v1"),
        "rc-v1",
        "0.1.0-rc1",
        cuda.clone(),
        100_000,
        &[("model-a", b"gguf-a", 30_000)],
    );
    let pkg_v2 = build_pkg(
        &tmp.path().join("v2"),
        "rc-v2",
        "0.1.0-rc2",
        cuda.clone(),
        100_000,
        &[("model-b", b"gguf-b", 30_000)],
    );
    let mut ctrl = OperatorPackageControl::install(tmp.path().join("st"), pkg_v1).expect("install");
    ctrl.upgrade(pkg_v2).expect("upgrade");

    assert!(matches!(
        ctrl.rollback("model-different", &cuda),
        Err(AssemblyError::SilentSubstitution { field: "model", .. })
    ));
    assert!(matches!(
        ctrl.rollback("model-a", &vulkan),
        Err(AssemblyError::SilentSubstitution {
            field: "backend",
            ..
        })
    ));

    let tampered = format!(
        "package_id=rc-v2\nselected_model_id=model-b\nbackend={}\nstate=stopped\n",
        vulkan.summary()
    );
    fs::write(ctrl.state_file_path(), tampered).expect("tamper state");
    assert!(matches!(
        ctrl.restart(),
        Err(AssemblyError::SilentSubstitution {
            field: "backend",
            ..
        })
    ));
}
