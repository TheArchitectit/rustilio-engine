// spec: product-efficiency-16
//! The Qwen3.6 adapter's artifact reads go through the shared tiered cache, so
//! they land in the same RAM/SSD counters the Qwen3.8 path reports.
//!
//! These tests exercise the adapter's source construction site
//! (`qwen36_generate::cached_source`) with a synthetic artifact. They do not
//! build a real 35B pack, so they make no model-output claim.
#![cfg(all(feature = "gguf", feature = "qwen-tokenizer"))]
use rustilio_engine::{
    gguf::Index,
    qwen36_generate::{FileBackedQwen36, cached_source},
    residency::{CacheStats, CachedReader, RangeCache},
};
use std::{
    cell::{Cell, RefCell},
    io::{Cursor, Read, Seek, SeekFrom},
    rc::Rc,
};

const CHUNK: usize = 4096;
const CHUNKS: usize = 16;

/// A synthetic artifact cursor that counts the bytes it physically serves, so a
/// test can compare the cache's `bytes_read` with the source's own figure.
struct Counting {
    inner: Cursor<Vec<u8>>,
    served: Rc<Cell<u64>>,
}

impl Counting {
    fn new(len: usize, served: &Rc<Cell<u64>>) -> Self {
        Self {
            inner: Cursor::new((0..len).map(|i| (i % 251) as u8).collect()),
            served: Rc::clone(served),
        }
    }
}

impl Read for Counting {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.served.set(self.served.get() + n as u64);
        Ok(n)
    }
}

impl Seek for Counting {
    fn seek(&mut self, from: SeekFrom) -> std::io::Result<u64> {
        self.inner.seek(from)
    }
}

fn cache(budget: usize, window: usize) -> Rc<RefCell<RangeCache>> {
    Rc::new(RefCell::new(RangeCache::new(budget, window)))
}

/// Read the whole synthetic artifact the way the adapter does: one independent
/// cursor per pass, every byte through the shared cache.
fn pass(cache: &Rc<RefCell<RangeCache>>, len: usize) -> (u64, Vec<u8>) {
    let served = Rc::new(Cell::new(0));
    let mut reader = cached_source(|| Ok(Counting::new(len, &served)), cache).unwrap();
    let mut all = Vec::with_capacity(len);
    let mut chunk = [0u8; CHUNK];
    while all.len() < len {
        reader.read_exact(&mut chunk).unwrap();
        all.extend_from_slice(&chunk);
    }
    (served.get(), all)
}

fn stats(cache: &Rc<RefCell<RangeCache>>) -> CacheStats {
    cache.borrow().stats()
}

#[test]
fn the_adapter_source_counts_first_pass_misses_and_bytes() {
    let cache = cache(1 << 20, CHUNK);
    let len = CHUNK * CHUNKS;
    let (served, data) = pass(&cache, len);
    let stats = stats(&cache);
    assert_eq!(data.len(), len);
    assert_eq!(stats.misses, CHUNKS as u64, "{stats:?}");
    assert_eq!(stats.hits, 0, "{stats:?}");
    assert_eq!(stats.miss_bytes, len as u64, "{stats:?}");
    assert_eq!(stats.bytes_read, len as u64, "{stats:?}");
    // The counter and the artifact agree: nothing was served uncounted.
    assert_eq!(stats.bytes_read, served, "{stats:?}");
    assert_eq!(stats.budget_bytes, 1 << 20);
}

#[test]
fn a_second_pass_is_served_from_the_ram_tier() {
    let cache = cache(1 << 20, CHUNK);
    let len = CHUNK * CHUNKS;
    let (_, first) = pass(&cache, len);
    let after_first = stats(&cache);
    let (served, second) = pass(&cache, len);
    let after_second = stats(&cache);
    assert_eq!(first, second);
    // The second pass touched the artifact for zero bytes.
    assert_eq!(served, 0);
    assert_eq!(after_second.bytes_read, after_first.bytes_read);
    assert_eq!(after_second.hits, CHUNKS as u64, "{after_second:?}");
    assert_eq!(after_second.hit_bytes, len as u64, "{after_second:?}");
    assert_eq!(after_second.misses, after_first.misses);
    let delta = after_second.since(&after_first);
    assert_eq!(delta.bytes_read, 0);
    assert_eq!(delta.hits, CHUNKS as u64);
    assert_eq!(delta.misses, 0);
}

#[test]
fn every_adapter_source_reads_one_shared_counter_set() {
    // Two cursors, as preparation and a session open: one handle, one counter.
    let cache = cache(1 << 20, CHUNK);
    let served = Rc::new(Cell::new(0));
    let mut one = cached_source(|| Ok(Counting::new(CHUNK, &served)), &cache).unwrap();
    let mut two = cached_source(|| Ok(Counting::new(CHUNK, &served)), &cache).unwrap();
    let mut buf = [0u8; CHUNK];
    one.read_exact(&mut buf).unwrap();
    two.read_exact(&mut buf).unwrap();
    let stats = stats(&cache);
    assert_eq!(stats.misses, 1, "{stats:?}");
    assert_eq!(stats.hits, 1, "{stats:?}");
    assert_eq!(stats.bytes_read, CHUNK as u64, "{stats:?}");
    assert_eq!(one.stats(), stats);
    assert_eq!(two.stats(), stats);
}

#[test]
fn the_qwen3_6_seam_and_the_qwen3_8_construction_site_share_the_counters() {
    // `CachedReader::new` is the construction site the Qwen3.8 adapter uses;
    // `cached_source` is the Qwen3.6 one. Same handle, same figures.
    let cache = cache(1 << 20, CHUNK);
    let served = Rc::new(Cell::new(0));
    let mut qwen38 = CachedReader::new(Counting::new(CHUNK, &served), Rc::clone(&cache)).unwrap();
    let mut qwen36 = cached_source(|| Ok(Counting::new(CHUNK, &served)), &cache).unwrap();
    let mut buf = [0u8; CHUNK];
    qwen38.read_exact(&mut buf).unwrap();
    qwen36.read_exact(&mut buf).unwrap();
    let stats = stats(&cache);
    assert_eq!(stats.hits + stats.misses, 2, "{stats:?}");
    assert_eq!(stats.hits, 1, "{stats:?}");
    assert_eq!(stats.bytes_read, CHUNK as u64, "{stats:?}");
}

#[test]
fn the_adapter_seam_feeds_the_ssd_tier_and_reports_its_counters() {
    let dir = std::env::temp_dir();
    let path = dir.join(format!(
        "rustilio-qwen36-tiered-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    {
        let mut cache = RangeCache::new(2 * CHUNK, CHUNK);
        cache.attach_ssd(&path, 1 << 20).unwrap();
        assert_eq!(cache.ssd_budget(), 1 << 20);
        let cache = Rc::new(RefCell::new(cache));
        let len = CHUNK * CHUNKS;
        let (_, first) = pass(&cache, len);
        let after_first = stats(&cache);
        assert_eq!(after_first.bytes_read, len as u64, "{after_first:?}");
        assert!(after_first.demoted_ranges > 0, "{after_first:?}");
        assert_eq!(
            after_first.demoted_ranges - after_first.promoted_ranges,
            after_first.ssd_used_bytes.div_ceil(CHUNK as u64),
            "{after_first:?}"
        );
        let (served, second) = pass(&cache, len);
        let after_second = stats(&cache);
        assert_eq!(first, second);
        assert!(after_second.ssd_hits > 0, "{after_second:?}");
        assert!(after_second.promoted_bytes > 0, "{after_second:?}");
        // A promoted range is served from the tier, not the artifact.
        assert!(served < len as u64, "served {served} of {len}");
        // Every requested byte came from a RAM hit, the SSD tier or the
        // artifact, and nothing else.
        assert_eq!(
            after_second.bytes_read + after_second.ssd_hit_bytes + after_second.hit_bytes,
            after_second.miss_bytes + after_second.hit_bytes,
            "{after_second:?}"
        );
        let delta = after_second.since(&after_first);
        assert!(delta.ssd_hits > 0, "{delta:?}");
        assert_eq!(delta.bytes_read, served, "{delta:?}");
    }
    std::fs::remove_file(&path).unwrap();
}

/// The existing caller (the loopback chat server) still calls `prepare` without
/// a cache, so the cache-free signature is the coherence gate for it. This
/// function is never run; instantiating it makes the compiler check the shape.
fn uncached_shape<F, R>(
    index: &Index,
    open: F,
    max_context: usize,
) -> rustilio_engine::Result<FileBackedQwen36<'_, F>>
where
    F: Fn() -> rustilio_engine::Result<R>,
    R: Read + Seek + 'static,
{
    FileBackedQwen36::prepare(index, open, max_context)
}

/// The shared-cache constructor takes the caller's handle.
fn shared_shape<F, R>(
    index: &Index,
    open: F,
    max_context: usize,
    cache: Rc<RefCell<RangeCache>>,
) -> rustilio_engine::Result<FileBackedQwen36<'_, F>>
where
    F: Fn() -> rustilio_engine::Result<R>,
    R: Read + Seek + 'static,
{
    FileBackedQwen36::prepare_with_cache(index, open, max_context, cache)
}

#[test]
fn prepare_keeps_its_cache_free_public_shape() {
    type Factory = fn() -> rustilio_engine::Result<Cursor<Vec<u8>>>;
    let _ = uncached_shape::<Factory, Cursor<Vec<u8>>>;
    let _ = shared_shape::<Factory, Cursor<Vec<u8>>>;
}

#[test]
fn the_minicpm5_session_seam_reads_through_the_same_cache() {
    // `minicpm5_graph::cached_source` is where a MiniCPM5 session opens the
    // pin; it takes the same `Rc<RefCell<RangeCache>>` type as both Qwen seams.
    let path = temp_path("minicpm5");
    std::fs::write(
        &path,
        (0..CHUNK).map(|i| (i % 251) as u8).collect::<Vec<_>>(),
    )
    .unwrap();
    let cache = cache(1 << 20, CHUNK);
    let mut first = rustilio_engine::minicpm5_graph::cached_source(&path, &cache).unwrap();
    let mut buf = [0u8; CHUNK];
    first.read_exact(&mut buf).unwrap();
    let after_first = stats(&cache);
    assert_eq!(after_first.misses, 1, "{after_first:?}");
    assert_eq!(after_first.bytes_read, CHUNK as u64, "{after_first:?}");
    let mut second = rustilio_engine::minicpm5_graph::cached_source(&path, &cache).unwrap();
    second.read_exact(&mut buf).unwrap();
    let after_second = stats(&cache);
    assert_eq!(after_second.hits, 1, "{after_second:?}");
    assert_eq!(after_second.bytes_read, after_first.bytes_read);
    std::fs::remove_file(&path).unwrap();
}

#[test]
fn a_zero_budget_cache_still_counts_every_artifact_read() {
    // The quiet path the synthetic-source rows use: it stores nothing, so it
    // cannot serve a stale or read-ahead range, but the read is still counted.
    let cache = cache(0, 1);
    let served = Rc::new(Cell::new(0));
    let mut reader = cached_source(|| Ok(Counting::new(CHUNK, &served)), &cache).unwrap();
    let mut buf = [0u8; CHUNK];
    reader.read_exact(&mut buf).unwrap();
    let stats = stats(&cache);
    assert_eq!(stats.budget_bytes, 0);
    assert_eq!(stats.hits, 0, "{stats:?}");
    assert_eq!(stats.misses, 1, "{stats:?}");
    assert_eq!(stats.bytes_read, CHUNK as u64, "{stats:?}");
    assert_eq!(stats.bytes_read, served.get(), "{stats:?}");
}

fn temp_path(label: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "rustilio-{label}-tiered-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ))
}
