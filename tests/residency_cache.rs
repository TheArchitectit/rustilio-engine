//! RAM/SSD tier behavior: hits, misses, demotion, promotion and fail-closed.
use rustilio_engine::residency::{
    CacheStats, CachedReader, ENV_SSD_BYTES, ENV_SSD_PATH, RangeCache, TierPlan, budget_for_ram,
    declared_ssd_tier, served_cache_with,
};
use std::cell::RefCell;
use std::io::{Cursor, Read, Seek, SeekFrom};
use std::rc::Rc;

fn source(len: usize) -> Cursor<Vec<u8>> {
    Cursor::new((0..len).map(|i| (i % 251) as u8).collect())
}

#[test]
fn second_pass_reports_hits_and_the_first_reports_misses() {
    let cache = Rc::new(RefCell::new(RangeCache::new(1 << 20, 4096)));
    let mut reader = CachedReader::new(source(64 * 1024), cache.clone()).unwrap();
    let mut first = vec![0u8; 4096];
    reader.read_exact(&mut first).unwrap();
    reader.seek(SeekFrom::Start(0)).unwrap();
    let mut second = vec![0u8; 4096];
    reader.read_exact(&mut second).unwrap();
    assert_eq!(first, second);
    let stats = reader.stats();
    assert_eq!((stats.hits, stats.misses), (1, 1));
    assert_eq!((stats.hit_bytes, stats.miss_bytes), (4096, 4096));
    assert_eq!(stats.bytes_read, 4096);
    assert_eq!(stats.fills, 1);
    assert_eq!(stats.used_bytes, 4096);
}

#[test]
fn a_read_inside_a_filled_window_hits_without_a_second_fill() {
    let cache = Rc::new(RefCell::new(RangeCache::new(1 << 20, 8192)));
    let mut reader = CachedReader::new(source(64 * 1024), cache.clone()).unwrap();
    let mut buf = [0u8; 1024];
    reader.read_exact(&mut buf).unwrap();
    reader.seek(SeekFrom::Start(4096)).unwrap();
    let mut inner = vec![0u8; 2048];
    reader.read_exact(&mut inner).unwrap();
    let stats = reader.stats();
    assert_eq!((stats.hits, stats.misses, stats.fills), (1, 1, 1));
    assert_eq!(stats.used_bytes, 8192);
}

#[test]
fn a_miss_fills_only_the_declared_window() {
    let cache = Rc::new(RefCell::new(RangeCache::new(1 << 20, 16 * 1024)));
    let mut reader = CachedReader::new(source(64 * 1024), cache.clone()).unwrap();
    let mut buf = [0u8; 1024];
    reader.read_exact(&mut buf).unwrap();
    let stats = reader.stats();
    assert_eq!(stats.used_bytes, 16 * 1024);
    assert_eq!(stats.window_bytes, 16 * 1024);
}

#[test]
fn a_request_larger_than_the_budget_bypasses_and_retains_nothing() {
    let cache = Rc::new(RefCell::new(RangeCache::new(2048, 1024)));
    let mut reader = CachedReader::new(source(64 * 1024), cache.clone()).unwrap();
    let mut buf = vec![0u8; 4096];
    reader.read_exact(&mut buf).unwrap();
    let stats = reader.stats();
    assert_eq!(stats.misses, 1);
    assert_eq!(stats.used_bytes, 0);
    assert_eq!(stats.fills, 0);
}

#[test]
fn the_oldest_range_is_evicted_before_the_budget_is_exceeded() {
    let cache = Rc::new(RefCell::new(RangeCache::new(2 * 1024, 1024)));
    let mut reader = CachedReader::new(source(64 * 1024), cache.clone()).unwrap();
    for start in [0u64, 4096, 8192] {
        reader.seek(SeekFrom::Start(start)).unwrap();
        let mut buf = [0u8; 1024];
        reader.read_exact(&mut buf).unwrap();
    }
    let stats = reader.stats();
    assert_eq!(stats.used_bytes, 2 * 1024);
    assert_eq!(stats.evictions, 1);
    reader.seek(SeekFrom::Start(0)).unwrap();
    let mut buf = [0u8; 1024];
    reader.read_exact(&mut buf).unwrap();
    assert_eq!(reader.stats().misses, 4);
}

#[test]
fn a_zero_budget_caches_nothing_and_still_reads() {
    let cache = Rc::new(RefCell::new(RangeCache::new(0, 1024)));
    let mut reader = CachedReader::new(source(8192), cache).unwrap();
    let mut buf = vec![0u8; 4096];
    reader.read_exact(&mut buf).unwrap();
    assert_eq!(reader.stats().used_bytes, 0);
    assert_eq!(reader.stats().misses, 1);
}

#[test]
fn reads_clamp_at_the_end_of_the_source() {
    let cache = Rc::new(RefCell::new(RangeCache::new(1 << 20, 1024)));
    let mut reader = CachedReader::new(source(4096), cache).unwrap();
    reader.seek(SeekFrom::Start(3000)).unwrap();
    let mut buf = vec![0u8; 4096];
    let n = reader.read(&mut buf).unwrap();
    assert_eq!(n, 1096);
    assert_eq!(
        buf[..n],
        (3000..4096).map(|i| (i % 251) as u8).collect::<Vec<_>>()
    );
}

#[test]
fn the_budget_is_the_share_of_ram_clamped_below_the_rss_ceiling() {
    // 15 GiB host: 90% is 13.5 GiB, below the ceiling.
    assert_eq!(budget_for_ram(15 << 30), 14_495_514_624);
    // 64 GiB host: 90% would be 57.6 GiB, so the H-DD-01 headroom binds.
    assert_eq!(budget_for_ram(64 << 30), 50 << 30);
    assert_eq!(budget_for_ram(0), 0);
}

#[test]
fn the_plan_declares_each_tier_before_the_first_read() {
    let cache = RangeCache::new(1 << 20, 4096);
    // The numbers the pinned Qwen3.8 2B Q6_K table implies, derived in
    // 0025c §2 from the artifact's own tensor directory: the 24 base
    // blocks' Q6_K projections plus the tied head, and the head call's peak
    // scratch. A plan that printed nothing here would be under-reporting
    // the device by 1.44 GiB, so the figure is pinned, not just the shape.
    let plan = TierPlan::for_run(1_595_361_536, &cache).with_device(1_543_234_560, 8_941_600);
    assert_eq!(plan.gpu_bytes, Some(1_543_234_560));
    assert_eq!(plan.gpu_scratch_bytes, Some(8_941_600));
    assert_eq!(plan.ram_budget_bytes, 1 << 20);
    assert_eq!(plan.ssd_backing_bytes, 0);
    assert_eq!(
        plan.line(),
        "placement-plan: gpu_bytes=1543234560 gpu_scratch_bytes=8941600 ram_cache_budget_bytes=1048576 ssd_backing_bytes=0 artifact_bytes=1595361536 window_bytes=4096 reject_threshold_bytes=1544283136"
    );
}

#[test]
fn the_reject_threshold_is_the_sum_of_the_tier_budgets_the_route_admits_against() {
    // The record names the disagreement as a defect: `for_run` set the
    // threshold to RAM only while `Route::admit` admits against GPU + RAM +
    // SSD. One rule, two readers, so the threshold is restated from the same
    // three terms, including when the device set arrives late.
    let cache = RangeCache::new(1 << 20, 4096);
    let unknown = TierPlan::for_run(1_595_361_536, &cache);
    assert_eq!(unknown.reject_threshold_bytes, 1_048_576);
    let declared = unknown.with_device(1_543_234_560, 8_941_600);
    assert_eq!(
        declared.reject_threshold_bytes,
        declared.gpu_bytes.unwrap() + declared.ram_budget_bytes + declared.ssd_backing_bytes
    );
    assert_eq!(declared.reject_threshold_bytes, 1_544_283_136);
    // Scratch is allocated per call and dropped, so it is not a tier budget
    // and the threshold does not grow by it.
    assert!(declared.reject_threshold_bytes < 1_544_283_136 + 8_941_600);
}

#[test]
fn an_undeclared_device_set_prints_a_dash_and_never_a_zero() {
    let cache = RangeCache::new(1 << 20, 4096);
    let unknown = TierPlan::for_run(4096, &cache);
    assert_eq!(unknown.gpu_bytes, None);
    assert_eq!(unknown.gpu_scratch_bytes, None);
    assert_eq!(
        unknown.line(),
        "placement-plan: gpu_bytes=- gpu_scratch_bytes=- ram_cache_budget_bytes=1048576 ssd_backing_bytes=0 artifact_bytes=4096 window_bytes=4096 reject_threshold_bytes=1048576"
    );
    // A declared none is a different fact from an unknown and prints
    // differently, so neither state can quietly become the other.
    let none = unknown.with_device(0, 0);
    assert_eq!(none.gpu_bytes, Some(0));
    assert!(none.line().contains("gpu_bytes=0 gpu_scratch_bytes=0 "));
    assert!(!none.line().contains("gpu_bytes=-"));
}

#[test]
fn the_reported_window_never_exceeds_the_budget() {
    let cache = RangeCache::new(1024, 4096);
    assert_eq!(cache.stats().window_bytes, 1024);
}

#[test]
fn a_request_wider_than_the_window_bypasses_and_leaves_the_fill_alone() {
    let cache = Rc::new(RefCell::new(RangeCache::new(4096, 1024)));
    let mut reader = CachedReader::new(source(64 * 1024), cache.clone()).unwrap();
    let mut first = [0u8; 1024];
    reader.read_exact(&mut first).unwrap();
    reader.seek(SeekFrom::Start(16384)).unwrap();
    let mut second = vec![0u8; 4096];
    reader.read_exact(&mut second).unwrap();
    let stats = reader.stats();
    // A read wider than the declared window is served uncached and is never
    // silently widened into a 4 KiB fill: the 1 KiB range stays resident, no
    // eviction is paid for the wider read and its tail pays no read-ahead.
    assert_eq!(stats.used_bytes, 1024);
    assert_eq!(stats.evictions, 0);
    assert_eq!(stats.fills, 1);
    assert_eq!(stats.bytes_read, 1024 + 4096);
    assert_eq!(stats.read_ahead_bytes, 0);
}

fn ssd_path(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "rustilio-{name}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ))
}

#[test]
fn an_evicted_range_demotes_to_ssd_and_promotes_with_identical_bytes() {
    let path = ssd_path("demote-promote");
    let cache = Rc::new(RefCell::new(RangeCache::new(32, 16)));
    cache.borrow_mut().attach_ssd(&path, 1024).unwrap();
    let mut reader = CachedReader::new(source(256), cache.clone()).unwrap();
    for start in [0u64, 16, 32] {
        reader.seek(SeekFrom::Start(start)).unwrap();
        let mut buf = [0u8; 16];
        reader.read_exact(&mut buf).unwrap();
    }
    let stats = reader.stats();
    assert_eq!(stats.demoted_ranges, 1);
    assert_eq!(stats.demoted_bytes, 16);
    assert_eq!(stats.ssd_used_bytes, 16);
    assert_eq!(stats.bytes_read, 48);

    reader.seek(SeekFrom::Start(0)).unwrap();
    let mut promoted = [0u8; 16];
    reader.read_exact(&mut promoted).unwrap();
    let expected: Vec<u8> = (0..16).map(|i| (i % 251) as u8).collect();
    assert_eq!(&promoted[..], &expected[..]);
    let stats = reader.stats();
    assert_eq!(stats.ssd_hits, 1);
    assert_eq!(stats.ssd_hit_bytes, 16);
    assert_eq!(stats.promoted_ranges, 1);
    assert_eq!(stats.promoted_bytes, 16);
    assert_eq!(stats.bytes_read, 48, "promotion does not read the artifact");
    assert_eq!(stats.ssd_used_bytes, 16, "the next LRU range demoted");
    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_read_inside_a_demoted_window_promotes_that_window() {
    let path = ssd_path("offset-promote");
    let cache = Rc::new(RefCell::new(RangeCache::new(32, 16)));
    cache.borrow_mut().attach_ssd(&path, 1024).unwrap();
    let mut reader = CachedReader::new(source(256), cache.clone()).unwrap();
    for start in [0u64, 16, 32] {
        reader.seek(SeekFrom::Start(start)).unwrap();
        let mut buf = [0u8; 16];
        reader.read_exact(&mut buf).unwrap();
    }
    // Offset 8 is inside the demoted 0..16 window, not its start key.
    reader.seek(SeekFrom::Start(8)).unwrap();
    let mut buf = [0u8; 8];
    reader.read_exact(&mut buf).unwrap();
    let expected: Vec<u8> = (8..16).map(|i| (i % 251) as u8).collect();
    assert_eq!(&buf[..], &expected[..]);
    let stats = reader.stats();
    assert_eq!(stats.ssd_hits, 1);
    assert_eq!(stats.ssd_hit_bytes, 8);
    assert_eq!(stats.promoted_ranges, 1);
    assert_eq!(stats.promoted_bytes, 16);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_full_ssd_tier_keeps_the_range_resident_and_fails_closed() {
    let path = ssd_path("full");
    let cache = Rc::new(RefCell::new(RangeCache::new(16, 16)));
    cache.borrow_mut().attach_ssd(&path, 8).unwrap();
    let mut reader = CachedReader::new(source(64), cache.clone()).unwrap();
    reader.read_exact(&mut [0u8; 16]).unwrap();
    reader.seek(SeekFrom::Start(16)).unwrap();
    let mut buf = [0u8; 16];
    assert!(reader.read_exact(&mut buf).is_err());
    let stats = reader.stats();
    assert_eq!(stats.used_bytes, 16, "the refused range stays resident");
    assert_eq!(stats.ssd_used_bytes, 0);
    assert_eq!(
        stats.bytes_read, 16,
        "the second artifact read never happened"
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn the_spill_file_stays_within_its_ceiling_and_counters_reconcile() {
    let path = ssd_path("compact");
    let cache = Rc::new(RefCell::new(RangeCache::new(16, 16)));
    cache.borrow_mut().attach_ssd(&path, 64).unwrap();
    let mut reader = CachedReader::new(source(256), cache.clone()).unwrap();
    for start in [0u64, 16, 32, 48, 8, 56] {
        reader.seek(SeekFrom::Start(start)).unwrap();
        let mut buf = [0u8; 16];
        reader.read_exact(&mut buf).unwrap();
    }
    let stats = reader.stats();
    let file_len = std::fs::metadata(&path).unwrap().len();
    assert!(file_len <= 64, "spill file is {file_len} bytes");
    assert!(stats.discarded_bytes > 0, "superseded entries are counted");
    assert!(
        stats.ssd_spilled_bytes > stats.demoted_bytes,
        "compaction rewrote live entries"
    );
    assert_eq!(
        stats.demoted_bytes - stats.promoted_bytes - stats.discarded_bytes,
        stats.ssd_used_bytes,
        "logical demotion, promotion and discard reconcile with occupancy"
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn the_plan_declares_a_configured_ssd_budget() {
    let path = ssd_path("plan");
    let mut cache = RangeCache::new(1 << 20, 4096);
    cache.attach_ssd(&path, 8 << 20).unwrap();
    let plan = TierPlan::for_run(1_595_361_536, &cache);
    assert_eq!(plan.ssd_backing_bytes, 8 << 20);
    assert_eq!(
        plan.reject_threshold_bytes,
        (1 << 20) + (8 << 20),
        "the threshold includes the declared SSD budget"
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn the_line_reports_every_counter() {
    let stats = CacheStats {
        budget_bytes: 1,
        window_bytes: 2,
        used_bytes: 3,
        hits: 4,
        misses: 5,
        hit_bytes: 6,
        miss_bytes: 7,
        bytes_read: 10,
        fills: 8,
        evictions: 9,
        ssd_hits: 11,
        ssd_hit_bytes: 12,
        demoted_ranges: 13,
        demoted_bytes: 14,
        promoted_ranges: 15,
        promoted_bytes: 16,
        ssd_used_bytes: 17,
        discarded_ranges: 18,
        discarded_bytes: 19,
        ssd_spilled_bytes: 20,
        ssd_reread_bytes: 21,
        ssd_spill_events: 22,
        ssd_reread_events: 23,
        read_ahead_bytes: 24,
    };
    assert_eq!(
        stats.line(),
        "residency: scope=cumulative hits=4 misses=5 hit_bytes=6 miss_bytes=7 bytes_read=10 fills=8 evictions=9 used_bytes=3 budget_bytes=1 window_bytes=2 ssd_hits=11 ssd_hit_bytes=12 demoted_ranges=13 demoted_bytes=14 promoted_ranges=15 promoted_bytes=16 ssd_used_bytes=17 discarded_ranges=18 discarded_bytes=19 ssd_spilled_bytes=20 ssd_reread_bytes=21 ssd_spill_events=22 ssd_reread_events=23 read_ahead_bytes=24"
    );
}

/// Every served adapter — Qwen3.6, Qwen3.8 and MiniCPM5 — builds its cache
/// through `served_cache`, so the SSD pair a process declares is the tier every
/// served model reads through, and the `ssd_backing_bytes=0` row belongs to a
/// run that declared no pair. A half-stated, zero or non-numeric ceiling
/// declares no tier rather than an unbounded file.
#[test]
fn the_served_cache_attaches_the_declared_ssd_tier() {
    assert_eq!(
        served_cache_with(None)
            .expect("the RAM-only cache builds")
            .borrow()
            .ssd_budget(),
        0
    );

    let dir = tempfile::tempdir().expect("a temporary directory");
    let tier = served_cache_with(Some((
        dir.path().join("tier.bin").display().to_string(),
        4 << 20,
    )))
    .expect("the declared tier attaches");
    assert_eq!(tier.borrow().ssd_budget(), 4 << 20);
    // The plan restates the attached tier, so the device row and the plan agree.
    assert_eq!(
        TierPlan::for_run(1 << 30, &tier.borrow()).ssd_backing_bytes,
        4 << 20
    );

    for (path, bytes) in [
        (Some(String::new()), Some(String::from("1048576"))),
        (Some(String::from("/tmp/tier.bin")), None),
        (None, Some(String::from("1048576"))),
        (Some(String::from("/tmp/tier.bin")), Some(String::from("0"))),
        (
            Some(String::from("/tmp/tier.bin")),
            Some(String::from("4M")),
        ),
    ] {
        assert_eq!(
            declared_ssd_tier(path.clone(), bytes.clone()),
            None,
            "{path:?} {bytes:?} declares no tier"
        );
    }
    // One name for the pair: the settings surface and the served cache read the
    // same keys, so a declared budget can never reach the plan and miss the
    // adapter that serves the request.
    assert_eq!(ENV_SSD_PATH, "RUSTILIO_CHAT_SSD_PATH");
    assert_eq!(ENV_SSD_BYTES, "RUSTILIO_CHAT_SSD_BYTES");
}
