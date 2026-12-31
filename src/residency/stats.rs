// spec: product-efficiency-14, product-efficiency-17
//! Observed RAM/SSD tier counters and their two stable log lines: the process
//! total and one request's own delta.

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
    /// Reads served from the SSD tier after a RAM miss.
    pub ssd_hits: u64,
    pub ssd_hit_bytes: u64,
    /// Ranges and bytes demoted from RAM to SSD, promoted back, and currently
    /// resident on the SSD tier.
    pub demoted_ranges: u64,
    pub demoted_bytes: u64,
    pub promoted_ranges: u64,
    pub promoted_bytes: u64,
    pub ssd_used_bytes: u64,
    /// Entries dropped because a newer fill superseded them.
    pub discarded_ranges: u64,
    pub discarded_bytes: u64,
    /// Physical transfers reported by the SSD tier itself, including
    /// compaction rewrites.
    pub ssd_spilled_bytes: u64,
    pub ssd_reread_bytes: u64,
    pub ssd_spill_events: u64,
    pub ssd_reread_events: u64,
    /// Bytes a miss fetched past the bytes the caller asked for: the measured
    /// read-ahead of the declared window fill. A read wider than the window is
    /// served uncached, so this never pays for whole-request widening.
    pub read_ahead_bytes: u64,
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
            ssd_hits: sub(self.ssd_hits, before.ssd_hits),
            ssd_hit_bytes: sub(self.ssd_hit_bytes, before.ssd_hit_bytes),
            demoted_ranges: sub(self.demoted_ranges, before.demoted_ranges),
            demoted_bytes: sub(self.demoted_bytes, before.demoted_bytes),
            promoted_ranges: sub(self.promoted_ranges, before.promoted_ranges),
            promoted_bytes: sub(self.promoted_bytes, before.promoted_bytes),
            ssd_used_bytes: self.ssd_used_bytes,
            discarded_ranges: sub(self.discarded_ranges, before.discarded_ranges),
            discarded_bytes: sub(self.discarded_bytes, before.discarded_bytes),
            ssd_spilled_bytes: sub(self.ssd_spilled_bytes, before.ssd_spilled_bytes),
            ssd_reread_bytes: sub(self.ssd_reread_bytes, before.ssd_reread_bytes),
            ssd_spill_events: sub(self.ssd_spill_events, before.ssd_spill_events),
            ssd_reread_events: sub(self.ssd_reread_events, before.ssd_reread_events),
            read_ahead_bytes: sub(self.read_ahead_bytes, before.read_ahead_bytes),
        }
    }

    /// One line, stable key order, for the server log.
    pub fn line(&self) -> String {
        format!(
            "residency: scope=cumulative hits={} misses={} hit_bytes={} miss_bytes={} bytes_read={} fills={} evictions={} used_bytes={} budget_bytes={} window_bytes={} ssd_hits={} ssd_hit_bytes={} demoted_ranges={} demoted_bytes={} promoted_ranges={} promoted_bytes={} ssd_used_bytes={} discarded_ranges={} discarded_bytes={} ssd_spilled_bytes={} ssd_reread_bytes={} ssd_spill_events={} ssd_reread_events={} read_ahead_bytes={}",
            self.hits,
            self.misses,
            self.hit_bytes,
            self.miss_bytes,
            self.bytes_read,
            self.fills,
            self.evictions,
            self.used_bytes,
            self.budget_bytes,
            self.window_bytes,
            self.ssd_hits,
            self.ssd_hit_bytes,
            self.demoted_ranges,
            self.demoted_bytes,
            self.promoted_ranges,
            self.promoted_bytes,
            self.ssd_used_bytes,
            self.discarded_ranges,
            self.discarded_bytes,
            self.ssd_spilled_bytes,
            self.ssd_reread_bytes,
            self.ssd_spill_events,
            self.ssd_reread_events,
            self.read_ahead_bytes
        )
    }

    /// One request's own delta, in the cumulative line's key order over the
    /// subtractable counters, with the declared fill bound and the measured
    /// read-ahead last. `req` is the served row's join key.
    ///
    /// Every counter `since` differences is carried, the four SSD physical
    /// counters included: `ssd_spilled_bytes`, `ssd_reread_bytes`,
    /// `ssd_spill_events` and `ssd_reread_events`.
    ///
    /// The gauges are left out on purpose: `used_bytes` and `ssd_used_bytes`
    /// are occupancy at the snapshot, so their difference is not a transfer
    /// and would read as one. `window_bytes` is the declared bound this
    /// request's fills stayed inside, not a delta.
    pub fn request_line(&self, req: &str) -> String {
        format!(
            "residency-request: scope=request req={req} hits={} misses={} hit_bytes={} miss_bytes={} bytes_read={} fills={} evictions={} ssd_hits={} ssd_hit_bytes={} demoted_ranges={} demoted_bytes={} promoted_ranges={} promoted_bytes={} discarded_ranges={} discarded_bytes={} ssd_spilled_bytes={} ssd_reread_bytes={} ssd_spill_events={} ssd_reread_events={} window_bytes={} read_ahead_bytes={}",
            self.hits,
            self.misses,
            self.hit_bytes,
            self.miss_bytes,
            self.bytes_read,
            self.fills,
            self.evictions,
            self.ssd_hits,
            self.ssd_hit_bytes,
            self.demoted_ranges,
            self.demoted_bytes,
            self.promoted_ranges,
            self.promoted_bytes,
            self.discarded_ranges,
            self.discarded_bytes,
            self.ssd_spilled_bytes,
            self.ssd_reread_bytes,
            self.ssd_spill_events,
            self.ssd_reread_events,
            self.window_bytes,
            self.read_ahead_bytes
        )
    }
}
