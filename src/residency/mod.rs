// spec: product-efficiency-04, product-efficiency-05, product-efficiency-07, product-efficiency-08, product-efficiency-09, product-efficiency-10, product-efficiency-11, product-efficiency-12
//! Tiered residency: a bounded RAM read cache in front of the artifact file,
//! checked row gathers without whole-table promotion, and separated expert-bank
//! versus row-table placement policies.
//!
//! Owner ruling D-LI-12 dedicates 90% of host RAM to the tiered cache, keeping
//! 10% for the OS and other processes. The cache is engine memory, so the
//! ratified H-DD-01 anonymous-RSS ceiling still binds: the budget is the smaller
//! of the RAM share and the ceiling headroom. Every read reports hit and miss
//! counters and the read-ahead window is a declared, bounded fill.

use std::collections::BTreeMap;
use std::io::{self, Read, Seek, SeekFrom};

use crate::graph_state::admission::Tier;

pub mod gather;
mod gather_types;
pub mod policy;
mod reader;
pub mod route;
pub mod spill;

pub use reader::CachedReader;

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
    /// What one request physically did to the RAM tier: the difference between
    /// the snapshot taken before it and the one taken after. Bytes the tier
    /// served are reported next to the bytes the operators requested, never
    /// merged with them (a read-ahead window fetches past the requested tile).
    pub fn since(&self, before: &Self) -> Self {
        fn sub(now: u64, before: u64) -> u64 {
            now.saturating_sub(before)
        }
        Self {
            budget_bytes: self.budget_bytes,
            window_bytes: self.window_bytes,
            used_bytes: self.used_bytes,
            hits: sub(self.hits, before.hits),
            misses: sub(self.misses, before.misses),
            hit_bytes: sub(self.hit_bytes, before.hit_bytes),
            miss_bytes: sub(self.miss_bytes, before.miss_bytes),
            bytes_read: sub(self.bytes_read, before.bytes_read),
            fills: sub(self.fills, before.fills),
            evictions: sub(self.evictions, before.evictions),
        }
    }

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
    /// Weight bytes the plan places on the device, or `None` where the caller
    /// cannot derive the device set. `None` prints as `-`: a run that knows it
    /// holds no device weights prints `0`, and the two are never the same fact.
    pub gpu_bytes: Option<u64>,
    /// The peak device scratch one prepared call needs beside those weights, or
    /// `None` where the plan cannot derive it. Scratch is allocated per call and
    /// dropped, so the honest figure is the widest call's peak, not a sum.
    pub gpu_scratch_bytes: Option<u64>,
    /// The RAM cache budget the tier may occupy.
    pub ram_budget_bytes: u64,
    /// Bytes the SSD tier backs. Nothing spills there yet, so this is zero.
    pub ssd_backing_bytes: u64,
    /// The declared read-ahead window.
    pub window_bytes: u64,
    /// The declared reject threshold: the sum of the three tier budgets the
    /// route admits against, so an artifact larger than every tier together is
    /// refused before the first read. It is declared only; enforcement lands
    /// with 4.2b.
    pub reject_threshold_bytes: u64,
}

impl TierPlan {
    /// The plan for a run that declares no device set, a RAM budget from
    /// D-LI-12, and no SSD tier. The two device figures are unknown rather than
    /// zero: this constructor cannot see the index the device set is read from.
    pub fn for_run(artifact_bytes: u64, cache: &RangeCache) -> Self {
        let ram_budget_bytes = cache.budget() as u64;
        Self {
            artifact_bytes,
            gpu_bytes: None,
            gpu_scratch_bytes: None,
            ram_budget_bytes,
            ssd_backing_bytes: 0,
            window_bytes: cache.stats().window_bytes,
            reject_threshold_bytes: Self::threshold_for(None, ram_budget_bytes, 0),
        }
    }

    /// The same plan with the device set declared: the weight bytes the index
    /// implies and the peak scratch of its widest prepared call. Both are read
    /// off the header index, so the plan stays what it claims to be, emitted
    /// before the backend exists and before the first weight byte.
    ///
    /// The reject threshold is restated here because the device set is one of
    /// its three terms: a plan that declared 1.44 GiB of device weights beside a
    /// RAM-only threshold would refuse at [`Route::admit`] the very placement it
    /// just printed.
    ///
    /// [`Route::admit`]: route::RouteRun::admit
    pub fn with_device(self, weights_bytes: u64, scratch_bytes: u64) -> Self {
        Self {
            gpu_bytes: Some(weights_bytes),
            gpu_scratch_bytes: Some(scratch_bytes),
            reject_threshold_bytes: Self::threshold_for(
                Some(weights_bytes),
                self.ram_budget_bytes,
                self.ssd_backing_bytes,
            ),
            ..self
        }
    }

    /// The sum of the three tier budgets [`Route::admit`] admits a route
    /// against, and so the threshold it compares the route total to. One rule
    /// with two readers: a placement admitted tier by tier is never refused by
    /// the total, and an unknown device set counts as the zero `admit` reads it
    /// as.
    ///
    /// [`Route::admit`]: route::RouteRun::admit
    fn threshold_for(gpu_bytes: Option<u64>, ram_budget_bytes: u64, ssd_backing_bytes: u64) -> u64 {
        gpu_bytes
            .unwrap_or(0)
            .saturating_add(ram_budget_bytes)
            .saturating_add(ssd_backing_bytes)
    }

    /// One line, stable key order, emitted before the backend and model exist.
    pub fn line(&self) -> String {
        format!(
            "placement-plan: gpu_bytes={} gpu_scratch_bytes={} ram_cache_budget_bytes={} ssd_backing_bytes={} artifact_bytes={} window_bytes={} reject_threshold_bytes={}",
            declared(self.gpu_bytes),
            declared(self.gpu_scratch_bytes),
            self.ram_budget_bytes,
            self.ssd_backing_bytes,
            self.artifact_bytes,
            self.window_bytes,
            self.reject_threshold_bytes
        )
    }

    /// Place each declared `(name, bytes)` segment on the fastest tier with
    /// remaining capacity.
    ///
    /// The set is the artifact's own bounds and nothing else, so it is checked
    /// before it is placed: every segment must lie inside the artifact and the
    /// set must sum to it. A set that covers short, covers past the end, or
    /// leaves part of the artifact unplaced is refused, because a placement
    /// built from it would report the artifact covered while a reader can still
    /// reach bytes no segment declares. The second of the two defects the
    /// residency record names as prerequisites.
    pub fn assign_segments(
        &self,
        segments: &[(&str, u64)],
    ) -> Result<Vec<SegmentPlacement>, TierBudgetError> {
        let mut declared_total = 0u64;
        for &(name, bytes) in segments {
            if bytes == 0 {
                return Err(TierBudgetError {
                    required_bytes: 0,
                    available_bytes: self.artifact_bytes,
                    segment: Some(name.to_owned()),
                });
            }
            if bytes > self.artifact_bytes {
                return Err(TierBudgetError {
                    required_bytes: bytes,
                    available_bytes: self.artifact_bytes,
                    segment: Some(name.to_owned()),
                });
            }
            declared_total = declared_total.saturating_add(bytes);
        }
        if declared_total != self.artifact_bytes {
            return Err(TierBudgetError {
                required_bytes: declared_total,
                available_bytes: self.artifact_bytes,
                segment: None,
            });
        }

        let mut gpu_remaining = self.gpu_bytes.unwrap_or(0);
        let mut ram_remaining = self.ram_budget_bytes;
        let mut ssd_remaining = self.ssd_backing_bytes;
        let mut placed = Vec::with_capacity(segments.len());
        for &(name, bytes) in segments {
            let tier = if bytes <= gpu_remaining {
                gpu_remaining -= bytes;
                Tier::Gpu
            } else if bytes <= ram_remaining {
                ram_remaining -= bytes;
                Tier::Ram
            } else if bytes <= ssd_remaining {
                ssd_remaining -= bytes;
                Tier::Ssd
            } else {
                return Err(TierBudgetError {
                    required_bytes: bytes,
                    available_bytes: gpu_remaining
                        .saturating_add(ram_remaining)
                        .saturating_add(ssd_remaining),
                    segment: Some(name.to_owned()),
                });
            };
            placed.push(SegmentPlacement {
                name: name.to_owned(),
                bytes,
                tier,
            });
        }
        Ok(placed)
    }
}

/// One segment's resolved placement: the artifact's own bound, its size and the
/// tier the plan put it on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SegmentPlacement {
    pub name: String,
    pub bytes: u64,
    pub tier: Tier,
}

/// Why a declared segment set is refused: a segment outside the artifact, a set
/// that does not sum to it, or a segment no tier has room for. Every variant
/// names the segment where the segment itself is the failure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TierBudgetError {
    pub required_bytes: u64,
    pub available_bytes: u64,
    pub segment: Option<String>,
}

impl std::fmt::Display for TierBudgetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.segment {
            Some(name) => write!(
                f,
                "segment {name} ({}) B does not fit ({} B available)",
                self.required_bytes, self.available_bytes
            ),
            None => write!(
                f,
                "segments cover {} B against an artifact of {} B",
                self.required_bytes, self.available_bytes
            ),
        }
    }
}

impl std::error::Error for TierBudgetError {}

/// A declared tier figure as the plan prints it: the number when it is known,
/// `-` when it is not. A zero is a declared none and a dash is unknown; the
/// campaign's own row contract draws exactly this line
/// (`next-window/0022-campaign-script.sh`, the oracle check: "0 is true, - is
/// unknown").
fn declared(value: Option<u64>) -> String {
    value.map_or_else(|| "-".to_owned(), |bytes| bytes.to_string())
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::io::Cursor;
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
