// spec: product-efficiency-14, product-efficiency-17
//! The bounded RAM range cache and its SSD read-through/demotion policy.
use super::ssd::SsdTier;
use super::stats::CacheStats;
use super::{cache_budget_bytes, window_bytes};
use std::collections::BTreeMap;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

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
    ssd: Option<SsdTier>,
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
            ssd: None,
        }
    }

    /// Attach a file-backed SSD tier. The file is truncated: entries from a
    /// previous process are not a valid cache for this run.
    pub fn attach_ssd(&mut self, path: &Path, ceiling: u64) -> io::Result<()> {
        self.ssd = Some(SsdTier::open(path, ceiling)?);
        Ok(())
    }

    /// The declared SSD budget, zero when no SSD tier is configured.
    pub fn ssd_budget(&self) -> u64 {
        self.ssd.as_ref().map_or(0, |ssd| ssd.ceiling)
    }

    #[cfg(test)]
    pub(super) fn fail_ssd_writes(&mut self) {
        if let Some(ssd) = self.ssd.as_mut() {
            ssd.fail_writes = true;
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
        if let Some(ssd) = &self.ssd {
            let transfers = ssd.stats();
            stats.ssd_used_bytes = ssd.used;
            stats.discarded_ranges = ssd.discarded_ranges;
            stats.discarded_bytes = ssd.discarded_bytes;
            stats.ssd_spilled_bytes = transfers.spilled_bytes;
            stats.ssd_reread_bytes = transfers.reread_bytes;
            stats.ssd_spill_events = transfers.spill_events;
            stats.ssd_reread_events = transfers.reread_events;
        }
        stats
    }

    pub fn budget(&self) -> usize {
        self.budget
    }

    fn evict_to(&mut self, target: usize) -> io::Result<()> {
        while self.used > target {
            let victim = self
                .ranges
                .iter()
                .min_by_key(|(_, r)| r.tick)
                .map(|(start, _)| *start);
            let Some(start) = victim else { break };
            if let Some(range) = self.ranges.remove(&start) {
                let len = range.data.len();
                self.used -= len;
                if let Some(ssd) = self.ssd.as_mut() {
                    if let Err(error) = ssd.demote(start, &range.data) {
                        // Fail closed: the bytes stay resident rather than
                        // disappearing because the lower tier refused them.
                        self.ranges.insert(start, range);
                        self.used += len;
                        return Err(error);
                    }
                    self.stats.demoted_ranges += 1;
                    self.stats.demoted_bytes += len as u64;
                }
                self.stats.evictions += 1;
            }
        }
        Ok(())
    }

    fn remove_overlapping(&mut self, start: u64, end: u64) {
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
    }

    /// The SSD entry covering `start..start+len`, with its own start and
    /// length, when the tier has one.
    fn ssd_covering(&self, start: u64, len: usize) -> Option<(u64, u64)> {
        self.ssd.as_ref()?.covering_len(start, len)
    }

    /// Consume one SSD entry and count the promotion. The caller has already
    /// made room in RAM, so a failed eviction cannot drop the entry.
    fn promote_ssd_entry(&mut self, entry_start: u64) -> io::Result<Option<Vec<u8>>> {
        let promoted = self
            .ssd
            .as_mut()
            .map(|ssd| ssd.promote(entry_start))
            .transpose()?
            .flatten();
        if let Some(data) = &promoted {
            self.stats.promoted_ranges += 1;
            self.stats.promoted_bytes += data.len() as u64;
        }
        Ok(promoted)
    }

    /// The tick of the range holding `start..end`, or `None`.
    fn covering(&self, start: u64, end: u64) -> Option<u64> {
        let (key, range) = self.ranges.range(..=start).next_back()?;
        let covered = range.data.len() as u64;
        (start - key + (end - start) <= covered).then_some(*key)
    }

    /// The bytes one miss fills: the declared window, never past the budget and
    /// never widened to the request. A read wider than this is served uncached.
    fn fill_len(&self) -> usize {
        self.window.min(self.budget)
    }

    /// Serve `len` bytes at `start`; a miss fills up to the window from `fill`.
    pub(super) fn read_through<S: Read + Seek>(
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

        // A read wider than one bounded fill bypasses the cache entirely: it is
        // never widened into a larger fill, so no single request can pull a
        // whole table in.
        if len > self.fill_len() {
            inner.seek(SeekFrom::Start(start))?;
            inner.read_exact(buf)?;
            self.stats.bytes_read += len as u64;
            return Ok(len);
        }

        let fill = self.fill_len();
        if let Some((entry_start, entry_len)) = self.ssd_covering(start, len) {
            // Make room before consuming the SSD entry. If eviction fails, the
            // entry is still in the tier and the read fails without losing it.
            self.evict_to(self.budget.saturating_sub(entry_len as usize))?;
            if let Some(data) = self.promote_ssd_entry(entry_start)? {
                let offset = usize::try_from(start - entry_start)
                    .map_err(|e| io::Error::other(format!("SSD range offset: {e}")))?;
                let end = entry_start + data.len() as u64;
                self.remove_overlapping(entry_start, end);
                if let Some(ssd) = self.ssd.as_mut() {
                    ssd.discard_overlapping(entry_start, end)?;
                }
                let data_len = data.len();
                buf.copy_from_slice(&data[offset..offset + len]);
                self.used += data_len;
                self.ranges.insert(
                    entry_start,
                    Range {
                        data: data.into_boxed_slice(),
                        tick,
                    },
                );
                self.stats.fills += 1;
                self.stats.ssd_hits += 1;
                self.stats.ssd_hit_bytes += len as u64;
                return Ok(len);
            }
        }
        self.evict_to(self.budget.saturating_sub(fill))?;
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
        // The fill is the declared window capped by the budget and the read is
        // never wider than it, so the tail is the measured read-ahead. A
        // truncated tail (short source) credits nothing.
        self.stats.read_ahead_bytes += filled.saturating_sub(len) as u64;
        if filled < len {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "read past the end of the cached source",
            ));
        }
        buf.copy_from_slice(&data[..len]);
        // The new fill replaces every range it overlaps, in RAM and on SSD,
        // so occupancy is exact and a stale lower-tier copy cannot survive.
        let end = start + data.len() as u64;
        self.remove_overlapping(start, end);
        if let Some(ssd) = self.ssd.as_mut() {
            ssd.discard_overlapping(start, end)?;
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
