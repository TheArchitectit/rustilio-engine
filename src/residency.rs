// spec: product-efficiency-04, product-efficiency-05
//! Tiered residency: a bounded RAM read cache in front of the artifact file.
//!
//! Owner ruling D-LI-12 dedicates 90% of host RAM to the tiered cache, keeping
//! 10% for the OS and other processes. The cache is engine memory, so the
//! ratified H-DD-01 anonymous-RSS ceiling still binds: the budget is the smaller
//! of the RAM share and the ceiling headroom. Every read reports hit and miss
//! counters and the read-ahead window is a declared, bounded fill.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::{self, Read, Seek, SeekFrom};
use std::rc::Rc;

/// D-LI-12: the RAM share of the tiered cache, in whole percent of host RAM.
pub const RAM_SHARE_PERCENT: u64 = 90;
/// H-DD-01: host RSS ceiling for the engine process.
pub const HOST_RSS_CEILING_BYTES: u64 = 52 << 30;
/// Headroom kept below the H-DD-01 ceiling for every other engine allocation.
pub const HOST_RSS_HEADROOM_BYTES: u64 = 2 << 30;
/// The declared read-ahead window; a miss fills at most this many bytes.
pub const DEFAULT_WINDOW_BYTES: usize = 4 << 20;

const ENV_BUDGET: &str = "RUSTILIO_CACHE_RAM_BYTES";
const ENV_WINDOW: &str = "RUSTILIO_CACHE_WINDOW_BYTES";

/// Host RAM from `/proc/meminfo`, or `None` where the file is not readable.
fn host_ram_bytes() -> Option<u64> {
    let text = std::fs::read_to_string("/proc/meminfo").ok()?;
    let line = text.lines().find(|l| l.starts_with("MemTotal:"))?;
    let kib: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    kib.checked_mul(1024)
}

/// The budget for a host RAM figure: the D-LI-12 share, clamped below H-DD-01.
pub fn budget_for_ram(ram: u64) -> u64 {
    let share = ram.saturating_mul(RAM_SHARE_PERCENT) / 100;
    share.min(HOST_RSS_CEILING_BYTES.saturating_sub(HOST_RSS_HEADROOM_BYTES))
}

/// The cache budget: the env override, else the share of the observed host RAM.
pub fn cache_budget_bytes() -> usize {
    if let Some(bytes) = std::env::var(ENV_BUDGET)
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
    {
        return usize::try_from(bytes).unwrap_or(usize::MAX);
    }
    match host_ram_bytes() {
        Some(ram) => usize::try_from(budget_for_ram(ram)).unwrap_or(usize::MAX),
        // No readable memory figure: refuse the cache rather than guess.
        None => 0,
    }
}

/// The declared read-ahead window: the env override, else the default.
pub fn window_bytes() -> usize {
    std::env::var(ENV_WINDOW)
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|v| *v > 0)
        .unwrap_or(DEFAULT_WINDOW_BYTES)
}

/// One snapshot of the cache counters; every figure is observed, never derived.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CacheStats {
    pub budget_bytes: u64,
    pub window_bytes: u64,
    pub used_bytes: u64,
    pub hits: u64,
    pub misses: u64,
    pub hit_bytes: u64,
    pub miss_bytes: u64,
    /// Bytes physically fetched from the artifact, including the read-ahead tail.
    pub bytes_read: u64,
    pub fills: u64,
    pub evictions: u64,
}

impl CacheStats {
    /// One line, stable key order, for the server log.
    pub fn line(&self) -> String {
        format!(
            "residency: scope=cumulative hits={} misses={} hit_bytes={} miss_bytes={} bytes_read={} fills={} evictions={} used_bytes={} budget_bytes={} window_bytes={}",
            self.hits,
            self.misses,
            self.hit_bytes,
            self.miss_bytes,
            self.bytes_read,
            self.fills,
            self.evictions,
            self.used_bytes,
            self.budget_bytes,
            self.window_bytes
        )
    }
}

/// The declared tier plan: every byte the run places, before the first read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TierPlan {
    /// Weight bytes the artifact holds and streams.
    pub artifact_bytes: u64,
    /// Weight bytes spawned on the device. The file-backed path spawns none.
    pub gpu_bytes: u64,
    /// The RAM cache budget the tier may occupy.
    pub ram_budget_bytes: u64,
    /// Bytes the SSD tier backs. Nothing spills there yet, so this is zero.
    pub ssd_backing_bytes: u64,
    /// The declared read-ahead window.
    pub window_bytes: u64,
    /// The declared reject threshold: an artifact larger than the RAM tier plus
    /// the declared SSD backing would be refused before the first read. It is
    /// declared only; enforcement lands with 4.2b.
    pub reject_threshold_bytes: u64,
}

impl TierPlan {
    /// The plan for a run: RAM budget from D-LI-12, no device copy, no SSD tier.
    pub fn for_run(artifact_bytes: u64, cache: &RangeCache) -> Self {
        let ram_budget_bytes = cache.budget() as u64;
        Self {
            artifact_bytes,
            gpu_bytes: 0,
            ram_budget_bytes,
            ssd_backing_bytes: 0,
            window_bytes: cache.stats().window_bytes,
            reject_threshold_bytes: ram_budget_bytes.saturating_add(0),
        }
    }

    /// One line, stable key order, emitted before the backend and model exist.
    pub fn line(&self) -> String {
        format!(
            "placement-plan: gpu_bytes={} ram_cache_budget_bytes={} ssd_backing_bytes={} artifact_bytes={} window_bytes={} reject_threshold_bytes={}",
            self.gpu_bytes,
            self.ram_budget_bytes,
            self.ssd_backing_bytes,
            self.artifact_bytes,
            self.window_bytes,
            self.reject_threshold_bytes
        )
    }
}

struct Range {
    data: Box<[u8]>,
    tick: u64,
}

/// A byte-range cache keyed by start offset. A hit must cover the whole read.
pub struct RangeCache {
    budget: usize,
    window: usize,
    used: usize,
    tick: u64,
    ranges: BTreeMap<u64, Range>,
    stats: CacheStats,
}

impl RangeCache {
    pub fn new(budget: usize, window: usize) -> Self {
        Self {
            budget,
            window: window.max(1),
            used: 0,
            tick: 0,
            ranges: BTreeMap::new(),
            stats: CacheStats {
                budget_bytes: budget as u64,
                window_bytes: window.max(1) as u64,
                ..CacheStats::default()
            },
        }
    }

    /// The budget D-LI-12 and H-DD-01 give this process, with env overrides.
    pub fn from_env() -> Self {
        Self::new(cache_budget_bytes(), window_bytes())
    }

    pub fn stats(&self) -> CacheStats {
        let mut stats = self.stats;
        stats.used_bytes = self.used as u64;
        stats.window_bytes = self.window.min(self.budget) as u64;
        stats
    }

    pub fn budget(&self) -> usize {
        self.budget
    }

    fn evict_to(&mut self, target: usize) {
        while self.used > target {
            let victim = self
                .ranges
                .iter()
                .min_by_key(|(_, r)| r.tick)
                .map(|(start, _)| *start);
            let Some(start) = victim else { break };
            if let Some(range) = self.ranges.remove(&start) {
                self.used -= range.data.len();
                self.stats.evictions += 1;
            }
        }
    }

    /// The tick of the range holding `start..end`, or `None`.
    fn covering(&self, start: u64, end: u64) -> Option<u64> {
        let (key, range) = self.ranges.range(..=start).next_back()?;
        let covered = range.data.len() as u64;
        (start - key + (end - start) <= covered).then_some(*key)
    }

    /// Serve `len` bytes at `start`; a miss fills up to the window from `fill`.
    fn read_through<S: Read + Seek>(
        &mut self,
        inner: &mut S,
        start: u64,
        buf: &mut [u8],
    ) -> io::Result<usize> {
        let len = buf.len();
        self.tick += 1;
        let tick = self.tick;
        if let Some(key) = self.covering(start, start + len as u64) {
            let Some(range) = self.ranges.get_mut(&key) else {
                return Err(io::Error::other("cached range vanished"));
            };
            let offset = usize::try_from(start - key)
                .map_err(|e| io::Error::other(format!("cached range offset: {e}")))?;
            range.tick = tick;
            buf.copy_from_slice(&range.data[offset..offset + len]);
            self.stats.hits += 1;
            self.stats.hit_bytes += len as u64;
            return Ok(len);
        }
        self.stats.misses += 1;
        self.stats.miss_bytes += len as u64;

        // A request larger than the budget bypasses the cache entirely.
        if len > self.budget {
            inner.seek(SeekFrom::Start(start))?;
            inner.read_exact(buf)?;
            self.stats.bytes_read += len as u64;
            return Ok(len);
        }

        let fill = len.max(self.window).min(self.budget);
        self.evict_to(self.budget.saturating_sub(fill));
        let mut data = vec![0u8; fill];
        inner.seek(SeekFrom::Start(start))?;
        let mut filled = 0usize;
        while filled < fill {
            match inner.read(&mut data[filled..])? {
                0 => break,
                n => filled += n,
            }
        }
        data.truncate(filled);
        self.stats.bytes_read += filled as u64;
        if filled < len {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "read past the end of the cached source",
            ));
        }
        buf.copy_from_slice(&data[..len]);
        // The new fill replaces every range it overlaps, so occupancy is exact.
        let end = start + data.len() as u64;
        let overlapping: Vec<u64> = self
            .ranges
            .range(..end)
            .filter(|(key, range)| **key + range.data.len() as u64 > start)
            .map(|(key, _)| *key)
            .collect();
        for key in overlapping {
            if let Some(previous) = self.ranges.remove(&key) {
                self.used -= previous.data.len();
            }
        }
        self.used += data.len();
        self.ranges.insert(
            start,
            Range {
                data: data.into_boxed_slice(),
                tick,
            },
        );
        self.stats.fills += 1;
        Ok(len)
    }
}

/// A `Read + Seek` view over an artifact that serves reads through the cache.
pub struct CachedReader<S: Read + Seek> {
    inner: S,
    pos: u64,
    len: u64,
    cache: Rc<RefCell<RangeCache>>,
}

impl<S: Read + Seek> CachedReader<S> {
    pub fn new(mut inner: S, cache: Rc<RefCell<RangeCache>>) -> io::Result<Self> {
        let len = inner.seek(SeekFrom::End(0))?;
        inner.seek(SeekFrom::Start(0))?;
        Ok(Self {
            inner,
            pos: 0,
            len,
            cache,
        })
    }

    pub fn stats(&self) -> CacheStats {
        self.cache.borrow().stats()
    }
}

impl<S: Read + Seek> Read for CachedReader<S> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        if self.pos >= self.len {
            return Ok(0);
        }
        let available = buf
            .len()
            .min(usize::try_from(self.len - self.pos).unwrap_or(usize::MAX));
        let served = self.cache.borrow_mut().read_through(
            &mut self.inner,
            self.pos,
            &mut buf[..available],
        )?;
        self.pos += served as u64;
        Ok(served)
    }
}

impl<S: Read + Seek> Seek for CachedReader<S> {
    fn seek(&mut self, from: SeekFrom) -> io::Result<u64> {
        let target = match from {
            SeekFrom::Start(offset) => offset as i128,
            SeekFrom::Current(delta) => self.pos as i128 + delta as i128,
            SeekFrom::End(delta) => self.len as i128 + delta as i128,
        };
        if target < 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "negative seek in the cached source",
            ));
        }
        self.pos = u64::try_from(target).unwrap_or(u64::MAX);
        Ok(self.pos)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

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
        let plan = TierPlan::for_run(4096, &cache);
        assert_eq!(plan.gpu_bytes, 0);
        assert_eq!(plan.ram_budget_bytes, 1 << 20);
        assert_eq!(plan.ssd_backing_bytes, 0);
        assert_eq!(
            plan.line(),
            "placement-plan: gpu_bytes=0 ram_cache_budget_bytes=1048576 ssd_backing_bytes=0 artifact_bytes=4096 window_bytes=4096 reject_threshold_bytes=1048576"
        );
    }

    #[test]
    fn the_reported_window_never_exceeds_the_budget() {
        let cache = RangeCache::new(1024, 4096);
        assert_eq!(cache.stats().window_bytes, 1024);
    }

    #[test]
    fn a_request_exactly_the_budget_flushes_the_cache_and_fills() {
        let cache = Rc::new(RefCell::new(RangeCache::new(4096, 1024)));
        let mut reader = CachedReader::new(source(64 * 1024), cache.clone()).unwrap();
        let mut first = [0u8; 1024];
        reader.read_exact(&mut first).unwrap();
        reader.seek(SeekFrom::Start(16384)).unwrap();
        let mut second = vec![0u8; 4096];
        reader.read_exact(&mut second).unwrap();
        let stats = reader.stats();
        assert_eq!(stats.used_bytes, 4096);
        assert_eq!(stats.evictions, 1);
        assert_eq!(stats.fills, 2);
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
        };
        assert_eq!(
            stats.line(),
            "residency: scope=cumulative hits=4 misses=5 hit_bytes=6 miss_bytes=7 bytes_read=10 fills=8 evictions=9 used_bytes=3 budget_bytes=1 window_bytes=2"
        );
    }
}
