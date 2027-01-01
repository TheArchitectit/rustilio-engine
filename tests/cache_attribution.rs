// completion audit wiring (2027-01-01): requirements this file proves.
// spec: product-efficiency-05
//   product-efficiency-05 - Route locality is traceable to counters

// spec: product-efficiency-17
//! One request's own RAM/SSD tier delta beside the unchanged cumulative row,
//! the measured read-ahead fill, and the no-whole-table-promotion bound.
//!
//! Every figure here is observed twice: the cache's own counters and the bytes
//! a counting source actually handed over. A counter that agreed only with
//! itself would not be evidence.
use rustilio_engine::residency::{CacheStats, CachedReader, RangeCache};
use std::cell::{Cell, RefCell};
use std::io::{self, Cursor, Read, Seek, SeekFrom};
use std::rc::Rc;

/// A source that counts what the cache physically asked it for.
struct CountingSource {
    inner: Cursor<Vec<u8>>,
    meter: Rc<Cell<u64>>,
}

impl CountingSource {
    fn new(len: usize) -> (Self, Rc<Cell<u64>>) {
        let meter = Rc::new(Cell::new(0));
        let source = Self {
            inner: Cursor::new((0..len).map(|i| (i % 251) as u8).collect()),
            meter: meter.clone(),
        };
        (source, meter)
    }
}

impl Read for CountingSource {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let served = self.inner.read(buf)?;
        self.meter.set(self.meter.get() + served as u64);
        Ok(served)
    }
}

impl Seek for CountingSource {
    fn seek(&mut self, from: SeekFrom) -> io::Result<u64> {
        self.inner.seek(from)
    }
}

fn ssd_path(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "rustilio-attr-{name}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ))
}

/// The delta is the request's own figure only if it adds back up to the
/// cumulative counter it was taken from.
fn assert_reconciles(before: &CacheStats, after: &CacheStats, delta: &CacheStats) {
    let pairs = [
        ("hits", before.hits, after.hits, delta.hits),
        ("misses", before.misses, after.misses, delta.misses),
        (
            "hit_bytes",
            before.hit_bytes,
            after.hit_bytes,
            delta.hit_bytes,
        ),
        (
            "miss_bytes",
            before.miss_bytes,
            after.miss_bytes,
            delta.miss_bytes,
        ),
        (
            "bytes_read",
            before.bytes_read,
            after.bytes_read,
            delta.bytes_read,
        ),
        ("fills", before.fills, after.fills, delta.fills),
        (
            "evictions",
            before.evictions,
            after.evictions,
            delta.evictions,
        ),
        ("ssd_hits", before.ssd_hits, after.ssd_hits, delta.ssd_hits),
        (
            "ssd_hit_bytes",
            before.ssd_hit_bytes,
            after.ssd_hit_bytes,
            delta.ssd_hit_bytes,
        ),
        (
            "demoted_ranges",
            before.demoted_ranges,
            after.demoted_ranges,
            delta.demoted_ranges,
        ),
        (
            "demoted_bytes",
            before.demoted_bytes,
            after.demoted_bytes,
            delta.demoted_bytes,
        ),
        (
            "promoted_ranges",
            before.promoted_ranges,
            after.promoted_ranges,
            delta.promoted_ranges,
        ),
        (
            "promoted_bytes",
            before.promoted_bytes,
            after.promoted_bytes,
            delta.promoted_bytes,
        ),
        (
            "discarded_ranges",
            before.discarded_ranges,
            after.discarded_ranges,
            delta.discarded_ranges,
        ),
        (
            "discarded_bytes",
            before.discarded_bytes,
            after.discarded_bytes,
            delta.discarded_bytes,
        ),
        (
            "read_ahead_bytes",
            before.read_ahead_bytes,
            after.read_ahead_bytes,
            delta.read_ahead_bytes,
        ),
    ];
    for (key, was, now, delta) in pairs {
        assert_eq!(
            now,
            was + delta,
            "{key} does not reconcile: before {was} + delta {delta} != after {now}"
        );
    }
}

/// The request row is a published contract like the cumulative row: fixed
/// order, the join key after the scope, every subtractable counter (the four
/// SSD physical counters included), and the declared bound plus the measured
/// read-ahead last.
#[test]
fn the_request_row_reports_the_delta_in_a_stable_key_order() {
    let delta = CacheStats {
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
        delta.request_line("chatcmpl-probe"),
        "residency-request: scope=request req=chatcmpl-probe hits=4 misses=5 hit_bytes=6 miss_bytes=7 bytes_read=10 fills=8 evictions=9 ssd_hits=11 ssd_hit_bytes=12 demoted_ranges=13 demoted_bytes=14 promoted_ranges=15 promoted_bytes=16 discarded_ranges=18 discarded_bytes=19 ssd_spilled_bytes=20 ssd_reread_bytes=21 ssd_spill_events=22 ssd_reread_events=23 window_bytes=2 read_ahead_bytes=24"
    );
    // The gauges are not deltas and are not printed as if they were.
    let row = delta.request_line("chatcmpl-probe");
    assert!(!row.contains("used_bytes="), "{row}");
    assert!(!row.contains("ssd_used_bytes="), "{row}");
    // The cumulative row keeps its keys; the read-ahead is the only addition,
    // and it is appended last.
    let cumulative = delta.line();
    assert!(cumulative.starts_with("residency: scope=cumulative hits=4"));
    assert!(cumulative.ends_with(" ssd_reread_events=23 read_ahead_bytes=24"));
}

/// The delta a request reports is that request's own transitions, and it adds
/// back up to the cumulative counters it was taken from.
#[test]
fn one_request_delta_reconciles_with_the_cumulative_counters() {
    let path = ssd_path("reconcile");
    let cache = Rc::new(RefCell::new(RangeCache::new(32, 16)));
    cache.borrow_mut().attach_ssd(&path, 1024).unwrap();
    let (source, meter) = CountingSource::new(256);
    let mut reader = CachedReader::new(source, cache.clone()).unwrap();

    // Warm the tier outside the request so the request starts from a real
    // state and not from an empty cache.
    reader.read_exact(&mut [0u8; 16]).unwrap();
    let before = reader.stats();

    for start in [16u64, 32, 0] {
        reader.seek(SeekFrom::Start(start)).unwrap();
        reader.read_exact(&mut [0u8; 16]).unwrap();
    }
    let after = reader.stats();
    let delta = after.since(&before);

    assert_eq!(delta.misses, 3, "three reads missed the RAM tier");
    assert_eq!(delta.hits, 0, "no read was served from RAM");
    assert_eq!(delta.ssd_hits, 1, "the demoted window was served by SSD");
    assert_eq!(delta.ssd_hit_bytes, 16);
    assert_eq!((delta.promoted_ranges, delta.promoted_bytes), (1, 16));
    assert_eq!((delta.demoted_ranges, delta.demoted_bytes), (2, 32));
    assert_eq!(delta.bytes_read, 32, "a promotion reads no artifact byte");
    assert_eq!(delta.read_ahead_bytes, 0, "every read was the whole window");

    assert_reconciles(&before, &after, &delta);

    // The row carries the same figures an operator would add up.
    let row = delta.request_line("-");
    for key in [
        "hits=0",
        "misses=3",
        "ssd_hits=1",
        "ssd_hit_bytes=16",
        "promoted_ranges=1",
        "promoted_bytes=16",
        "demoted_ranges=2",
        "demoted_bytes=32",
        "bytes_read=32",
        "window_bytes=16",
    ] {
        assert!(row.contains(key), "{key} missing from {row}");
    }
    assert_eq!(meter.get(), 16 + 32, "the source handed over both fills");
    let _ = std::fs::remove_file(&path);
}

/// One miss fills the declared window, not the requested slice, and the tail
/// is counted as the read-ahead it is.
#[test]
fn a_miss_fills_the_declared_window_and_counts_the_tail() {
    let cache = Rc::new(RefCell::new(RangeCache::new(1 << 20, 4096)));
    let (source, meter) = CountingSource::new(64 * 1024);
    let mut reader = CachedReader::new(source, cache.clone()).unwrap();
    reader.read_exact(&mut [0u8; 1024]).unwrap();
    let stats = reader.stats();
    assert_eq!(stats.bytes_read, 4096, "the fill, not the 1 KiB request");
    assert_eq!(stats.read_ahead_bytes, 3072, "the measured tail");
    assert_eq!(meter.get(), 4096, "the source agrees with the counter");
    assert_eq!(stats.fills, 1);
    assert!(stats.bytes_read <= stats.window_bytes);
    assert_eq!(stats.window_bytes, 4096, "the declared bound");
}

/// A window is filled once: reads inside it hit and never pay the artifact
/// again, so neither `bytes_read` nor `read_ahead_bytes` inflates.
#[test]
fn repeated_reads_inside_a_window_never_inflate_bytes_read() {
    let cache = Rc::new(RefCell::new(RangeCache::new(1 << 20, 8192)));
    let (source, meter) = CountingSource::new(64 * 1024);
    let mut reader = CachedReader::new(source, cache.clone()).unwrap();
    reader.read_exact(&mut [0u8; 1024]).unwrap();
    let after_first = reader.stats();
    assert_eq!(after_first.bytes_read, 8192);
    assert_eq!(after_first.read_ahead_bytes, 7168);

    for start in [0u64, 512, 1024, 2048, 4096, 7000] {
        reader.seek(SeekFrom::Start(start)).unwrap();
        reader.read_exact(&mut [0u8; 1024]).unwrap();
    }
    let stats = reader.stats();
    assert_eq!(stats.fills, 1, "the window was filled once");
    assert_eq!(stats.hits, 6);
    assert_eq!(stats.bytes_read, 8192, "no second artifact read");
    assert_eq!(stats.read_ahead_bytes, 7168, "the tail is not re-billed");
    assert_eq!(meter.get(), 8192);
    let delta = stats.since(&after_first);
    assert_eq!(delta.bytes_read, 0);
    assert_eq!(delta.read_ahead_bytes, 0);
    assert_eq!((delta.hits, delta.hit_bytes), (6, 6 * 1024));
}

/// A read wider than the declared window is served uncached rather than
/// silently widening the fill: it misses, it reads its own bytes, and it fills
/// nothing.
#[test]
fn a_read_wider_than_the_window_is_served_uncached_not_widened() {
    let cache = Rc::new(RefCell::new(RangeCache::new(4096, 1024)));
    let (source, meter) = CountingSource::new(64 * 1024);
    let mut reader = CachedReader::new(source, cache.clone()).unwrap();
    reader.read_exact(&mut [0u8; 4096]).unwrap();
    let stats = reader.stats();
    assert_eq!(stats.misses, 1);
    assert_eq!(stats.miss_bytes, 4096);
    assert_eq!(stats.bytes_read, 4096, "the request's own bytes only");
    assert_eq!(stats.fills, 0, "a bypassed read retains nothing");
    assert_eq!(stats.used_bytes, 0);
    assert_eq!(stats.read_ahead_bytes, 0, "no tail, so no read-ahead");
    assert_eq!(meter.get(), 4096);

    // A read inside the window is still cached afterwards.
    reader.seek(SeekFrom::Start(0)).unwrap();
    reader.read_exact(&mut [0u8; 1024]).unwrap();
    let cached = reader.stats();
    assert_eq!(cached.fills, 1);
    assert_eq!(cached.used_bytes, 1024);
    assert_eq!(cached.bytes_read, 5120);
    assert_eq!(cached.misses, 2);
}

/// Reading a whole table one window at a time keeps occupancy inside the
/// budget: the table is never resident whole and nothing widens a fill.
#[test]
fn no_sequence_of_reads_promotes_the_table_whole() {
    let table_bytes = 256 * 1024;
    let budget = 8192;
    let window = 4096;
    let cache = Rc::new(RefCell::new(RangeCache::new(budget, window)));
    let (source, meter) = CountingSource::new(table_bytes);
    let mut reader = CachedReader::new(source, cache.clone()).unwrap();
    let mut buf = [0u8; 1024];
    let mut peak = 0;
    for _ in 0..(table_bytes / 1024) {
        reader.read_exact(&mut buf).unwrap();
        let used = reader.stats().used_bytes;
        peak = peak.max(used);
        assert!(used <= budget as u64, "occupancy {used} past {budget}");
    }
    let stats = reader.stats();
    assert_eq!(stats.bytes_read, table_bytes as u64, "each byte read once");
    assert_eq!(meter.get(), table_bytes as u64);
    assert_eq!(peak, budget as u64, "the budget was reached and not passed");
    assert!(stats.evictions > 0, "the table was evicted, never promoted");
    assert_eq!(stats.fills, 64, "one fill per window");
    assert_eq!(stats.hits, 192, "three of every four reads hit the window");
    assert_eq!(stats.read_ahead_bytes, 64 * (window - 1024) as u64);
    let whole_table = table_bytes as u64;
    assert!(peak < whole_table, "the table was never resident whole");
}
