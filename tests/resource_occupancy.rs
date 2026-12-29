// spec: product-measurement-04, product-measurement-13
//! P3.2b physical occupancy, backing-file hardlink dedupe, shared-pool admission,
//! long-context step re-evaluation, and fail-closed missing-counter proofs.

#![cfg(unix)]

use std::cell::RefCell;
use std::fs;
use std::io::{Cursor, Read, Seek, SeekFrom};
use std::rc::Rc;

use rustilio_engine::artifact::HeldArtifact;
use rustilio_engine::graph_state::occupancy::{
    AllocationKind, AmbiguityFlag, BackingInventory, CounterReading, LiveAllocation,
    ObservationPoint, OccupancyError, PhysicalPool, SharingState, StepScheduleTracker,
    TierCounterInputs, TierSnapshot, account_pool, check_shared_pool_admission,
};
use rustilio_engine::residency::{CachedReader, RangeCache};

#[test]
fn normal_snapshot_separates_physical_and_logical_with_io_and_observation_point() {
    let cache = Rc::new(RefCell::new(RangeCache::new(32 * 1024, 4096)));
    let payload: Vec<u8> = (0..(64 * 1024)).map(|i| (i % 251) as u8).collect();
    let mut reader = CachedReader::new(Cursor::new(payload), cache).unwrap();

    let mut buf = [0u8; 2048];
    reader.read_exact(&mut buf).unwrap(); // miss -> fills 4096 B window
    reader.seek(SeekFrom::Start(0)).unwrap();
    reader.read_exact(&mut buf).unwrap(); // hit inside cached window

    let stats = reader.stats();
    assert_eq!(stats.hits, 1);
    assert_eq!(stats.misses, 1);
    assert_eq!(stats.bytes_read, 4096);
    assert_eq!(stats.used_bytes, 4096);

    // Logical referenced bytes exceed physical cache occupancy (e.g. aliases / virtual map).
    let snap = TierSnapshot::from_residency_cache(
        &stats,
        64 * 1024,
        8192,
        ObservationPoint::DecodeStep { step_tokens: 4096 },
        Vec::new(),
    )
    .unwrap();

    assert_eq!(snap.pool, PhysicalPool::Ram);
    assert_eq!(snap.physical_bytes, 4096);
    assert_eq!(snap.logical_referenced_bytes, 64 * 1024);
    assert_eq!(snap.bytes_read, 4096);
    assert_eq!(snap.hits, 1);
    assert_eq!(snap.misses_or_faults, 1);
    assert_eq!(snap.peak_physical_bytes, 8192);
    assert_eq!(snap.steady_physical_bytes, 4096);
    assert_eq!(snap.observation_point.label(), "decode_step@4096");
    assert_eq!(snap.conservative_headroom_bytes(), Some(32 * 1024 - 8192));

    // Offering logical bytes as physical occupancy is rejected.
    let err = snap
        .reject_logical_as_physical(snap.logical_referenced_bytes)
        .unwrap_err();
    assert!(matches!(
        err,
        OccupancyError::LogicalOfferedAsPhysical {
            pool: PhysicalPool::Ram,
            physical_bytes: 4096,
            logical_bytes: 65_536,
        }
    ));
}

#[test]
fn same_inode_two_paths_dedupes_storage_while_charging_two_device_buffers() {
    let dir = tempfile::tempdir().unwrap();
    let path_a = dir.path().join("weights-primary.bin");
    let path_b = dir.path().join("weights-alias.bin");
    let data = vec![0x5Au8; 16 * 1024];
    fs::write(&path_a, &data).unwrap();
    fs::hard_link(&path_a, &path_b).unwrap();

    let held_a = HeldArtifact::open(&path_a).unwrap();
    let held_b = HeldArtifact::open(&path_b).unwrap();
    assert_eq!(held_a.identity().residency(), held_b.identity().residency());

    let mut inventory = BackingInventory::new();
    inventory.record_identity("primary", held_a.identity());
    inventory.record_identity("hardlink-alias", held_b.identity());
    let (dev, ino) = inventory.record_path("direct-stat", &path_b).unwrap();
    assert_eq!((dev, ino), held_a.identity().residency());

    // Record 5 accesses across the single backing inode.
    for _ in 0..5 {
        assert!(inventory.record_access(dev, ino));
    }

    // Storage inventory counts ONE backing file; logical alias bytes record 3 names.
    assert_eq!(inventory.unique_file_count(), 1);
    assert_eq!(inventory.physical_storage_bytes(), 16 * 1024);
    assert_eq!(inventory.logical_alias_bytes(), 3 * 16 * 1024);
    // Trace counts accesses (5), not aliases (3).
    assert_eq!(inventory.total_accesses(), 5);
    assert_eq!(inventory.entry(dev, ino).unwrap().aliases.len(), 3);

    // Two independent device buffers holding the same rows are BOTH charged in GPU pool.
    let device_allocs = vec![
        LiveAllocation {
            label: "gpu-buffer-0".into(),
            pool: PhysicalPool::Gpu,
            kind: AllocationKind::DeviceReplica,
            bytes: 8 * 1024,
            sharing: SharingState::Exclusive,
        },
        LiveAllocation {
            label: "gpu-buffer-1".into(),
            pool: PhysicalPool::Gpu,
            kind: AllocationKind::DeviceReplica,
            bytes: 8 * 1024,
            sharing: SharingState::Exclusive,
        },
        // A virtual mapping over the same rows adds logical bytes only, never physical.
        LiveAllocation {
            label: "gpu-vmap-only".into(),
            pool: PhysicalPool::Gpu,
            kind: AllocationKind::VirtualMapping,
            bytes: 16 * 1024,
            sharing: SharingState::Exclusive,
        },
    ];
    let gpu = account_pool(PhysicalPool::Gpu, &device_allocs).unwrap();
    assert_eq!(gpu.physical_bytes, 16 * 1024);
    assert_eq!(gpu.logical_referenced_bytes, 32 * 1024);
    assert!(gpu.ambiguities.is_empty());
}

#[test]
fn shared_page_cache_proven_dedupes_while_unproven_is_flagged_and_excluded_from_headroom() {
    let allocs = vec![
        LiveAllocation {
            label: "proven-page-user-a".into(),
            pool: PhysicalPool::Ram,
            kind: AllocationKind::ResidentCachePage,
            bytes: 4096,
            sharing: SharingState::ProvenShared {
                shared_id: "inode:42:page:0".into(),
            },
        },
        LiveAllocation {
            label: "proven-page-user-b".into(),
            pool: PhysicalPool::Ram,
            kind: AllocationKind::ResidentCachePage,
            bytes: 4096,
            sharing: SharingState::ProvenShared {
                shared_id: "inode:42:page:0".into(),
            },
        },
        LiveAllocation {
            label: "unproven-page-cache".into(),
            pool: PhysicalPool::Ram,
            kind: AllocationKind::ResidentCachePage,
            bytes: 8192,
            sharing: SharingState::UnprovenShared {
                reason: "kernel page-cache ownership unproven across processes".into(),
            },
        },
    ];

    let accounted = account_pool(PhysicalPool::Ram, &allocs).unwrap();
    // Proven shared page counted once (4096 B); unproven page charged conservatively (8192 B).
    assert_eq!(accounted.physical_bytes, 4096 + 8192);
    assert_eq!(accounted.proven_shared_deduped_bytes, 4096);
    assert_eq!(accounted.unproven_sharing_bytes, 8192);
    assert_eq!(accounted.logical_referenced_bytes, 4096 + 4096 + 8192);
    assert_eq!(accounted.ambiguities.len(), 1);

    let snap = TierSnapshot::build(TierCounterInputs {
        pool: PhysicalPool::Ram,
        budget_bytes: CounterReading::Observed(64 * 1024),
        physical_bytes: CounterReading::Observed(accounted.physical_bytes),
        logical_referenced_bytes: CounterReading::Observed(accounted.logical_referenced_bytes),
        bytes_read: CounterReading::Observed(12 * 1024),
        hits: CounterReading::Observed(2),
        misses_or_faults: CounterReading::Observed(1),
        peak_physical_bytes: CounterReading::Observed(accounted.physical_bytes),
        steady_physical_bytes: CounterReading::Observed(accounted.physical_bytes),
        observation_point: ObservationPoint::SteadyState { step_tokens: 8192 },
        ambiguities: accounted.ambiguities,
    })
    .unwrap();

    // Ambiguous value MUST NOT be reported as headroom.
    assert_eq!(snap.conservative_headroom_bytes(), None);
}

#[test]
fn shared_cpu_gpu_pool_overcommit_and_unproven_sharing_refuse_before_allocation() {
    let shared_budget = 16 * 1024 * 1024; // 16 MiB unified physical pool

    // Case 1: CPU staging (9 MiB) and GPU weights (9 MiB) each fit 16 MiB individually,
    // plus concurrent request state (2 MiB), but simultaneous combined peak is 20 MiB > 16 MiB.
    let simultaneous = vec![
        LiveAllocation {
            label: "cpu-staging".into(),
            pool: PhysicalPool::SharedCpuGpu,
            kind: AllocationKind::StagingBuffer,
            bytes: 9 * 1024 * 1024,
            sharing: SharingState::Exclusive,
        },
        LiveAllocation {
            label: "gpu-weights".into(),
            pool: PhysicalPool::SharedCpuGpu,
            kind: AllocationKind::ResidentWeights,
            bytes: 9 * 1024 * 1024,
            sharing: SharingState::Exclusive,
        },
        LiveAllocation {
            label: "req-2-kv".into(),
            pool: PhysicalPool::SharedCpuGpu,
            kind: AllocationKind::RequestState,
            bytes: 2 * 1024 * 1024,
            sharing: SharingState::Exclusive,
        },
    ];
    let err = check_shared_pool_admission(shared_budget, 8192, 2, &simultaneous).unwrap_err();
    assert_eq!(
        err,
        OccupancyError::SharedPoolOvercommit {
            pool: PhysicalPool::SharedCpuGpu,
            step_tokens: 8192,
            conservative_peak_bytes: 20 * 1024 * 1024,
            budget_bytes: shared_budget,
            unproven_sharing_bytes: 0,
            concurrent_requests: 2,
        }
    );

    // Case 2: Unproven sharing between two 10 MiB buffers conservatively totals 20 MiB > 16 MiB.
    let unproven = vec![
        LiveAllocation {
            label: "cpu-view".into(),
            pool: PhysicalPool::SharedCpuGpu,
            kind: AllocationKind::ResidentWeights,
            bytes: 10 * 1024 * 1024,
            sharing: SharingState::UnprovenShared {
                reason: "zero-copy alias unproven".into(),
            },
        },
        LiveAllocation {
            label: "gpu-view".into(),
            pool: PhysicalPool::SharedCpuGpu,
            kind: AllocationKind::DeviceReplica,
            bytes: 10 * 1024 * 1024,
            sharing: SharingState::UnprovenShared {
                reason: "zero-copy alias unproven".into(),
            },
        },
    ];
    let err = check_shared_pool_admission(shared_budget, 4096, 1, &unproven).unwrap_err();
    assert!(matches!(
        err,
        OccupancyError::SharedPoolOvercommit {
            conservative_peak_bytes: 20_971_520,
            unproven_sharing_bytes: 20_971_520,
            ..
        }
    ));

    // Case 3: Virtual mapping (64 MiB) does not count as resident allocation, so 10 MiB resident fits.
    let with_vmap = vec![
        LiveAllocation {
            label: "resident-spine".into(),
            pool: PhysicalPool::SharedCpuGpu,
            kind: AllocationKind::ResidentWeights,
            bytes: 10 * 1024 * 1024,
            sharing: SharingState::Exclusive,
        },
        LiveAllocation {
            label: "mmap-unfaulted".into(),
            pool: PhysicalPool::SharedCpuGpu,
            kind: AllocationKind::VirtualMapping,
            bytes: 64 * 1024 * 1024,
            sharing: SharingState::Exclusive,
        },
    ];
    let admitted = check_shared_pool_admission(shared_budget, 4096, 1, &with_vmap).unwrap();
    assert_eq!(admitted.physical_bytes, 10 * 1024 * 1024);
    assert_eq!(admitted.logical_referenced_bytes, 74 * 1024 * 1024);
}

#[test]
fn long_context_step_reevaluation_tracks_peak_and_steady_across_declared_steps() {
    let mut tracker = StepScheduleTracker::new();
    let steps = [
        (2048u32, 3_200_000u64, 3_000_000u64),
        (4096, 4_600_000, 4_200_000),
        (8192, 7_400_000, 6_800_000),
        (32_768, 15_500_000, 14_800_000),
    ];

    for (step_tokens, peak, steady) in steps {
        let snap = TierSnapshot::build(TierCounterInputs {
            pool: PhysicalPool::Gpu,
            budget_bytes: CounterReading::Observed(16_000_000),
            physical_bytes: CounterReading::Observed(steady),
            logical_referenced_bytes: CounterReading::Observed(steady + 4_000_000),
            bytes_read: CounterReading::Observed(u64::from(step_tokens) * 128),
            hits: CounterReading::Observed(u64::from(step_tokens) / 64),
            misses_or_faults: CounterReading::Observed(4),
            peak_physical_bytes: CounterReading::Observed(peak),
            steady_physical_bytes: CounterReading::Observed(steady),
            observation_point: ObservationPoint::DecodeStep { step_tokens },
            ambiguities: Vec::new(),
        })
        .unwrap();
        tracker.record(snap);
    }

    assert_eq!(tracker.snapshots().len(), 4);
    let peak = tracker.peak_across_steps(PhysicalPool::Gpu).unwrap();
    assert_eq!(peak.observation_point.label(), "decode_step@32768");
    assert_eq!(peak.peak_physical_bytes, 15_500_000);
    assert_eq!(peak.steady_physical_bytes, 14_800_000);
    assert_eq!(peak.conservative_headroom_bytes(), Some(500_000));
}

#[test]
fn missing_counter_rejects_snapshot_instead_of_reading_zero() {
    let base = TierCounterInputs {
        pool: PhysicalPool::Ram,
        budget_bytes: CounterReading::Observed(1024 * 1024),
        physical_bytes: CounterReading::Observed(256 * 1024),
        logical_referenced_bytes: CounterReading::Observed(512 * 1024),
        bytes_read: CounterReading::Missing("bytes_read"),
        hits: CounterReading::Observed(10),
        misses_or_faults: CounterReading::Observed(2),
        peak_physical_bytes: CounterReading::Observed(300 * 1024),
        steady_physical_bytes: CounterReading::Observed(256 * 1024),
        observation_point: ObservationPoint::AfterPrepare,
        ambiguities: vec![AmbiguityFlag {
            pool: PhysicalPool::Ram,
            subject: "unused".into(),
            conservative_bytes: 0,
            reason: "none".into(),
        }],
    };
    let err = TierSnapshot::build(base).unwrap_err();
    assert_eq!(
        err,
        OccupancyError::MissingCounter {
            pool: PhysicalPool::Ram,
            counter: "bytes_read",
        }
    );

    // Also verify missing peak_physical_bytes rejects rather than defaulting to zero.
    let err2 = TierSnapshot::build(TierCounterInputs {
        pool: PhysicalPool::Gpu,
        budget_bytes: CounterReading::Observed(1024 * 1024),
        physical_bytes: CounterReading::Observed(256 * 1024),
        logical_referenced_bytes: CounterReading::Observed(256 * 1024),
        bytes_read: CounterReading::Observed(0),
        hits: CounterReading::Observed(0),
        misses_or_faults: CounterReading::Observed(0),
        peak_physical_bytes: CounterReading::Missing("peak_physical_bytes"),
        steady_physical_bytes: CounterReading::Observed(256 * 1024),
        observation_point: ObservationPoint::BeforePrefill { step_tokens: 2048 },
        ambiguities: Vec::new(),
    })
    .unwrap_err();
    assert_eq!(
        err2,
        OccupancyError::MissingCounter {
            pool: PhysicalPool::Gpu,
            counter: "peak_physical_bytes",
        }
    );
}
