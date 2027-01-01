// spec: product-efficiency-14, product-efficiency-13
//! The declared per-tier placement plan and its admission arithmetic.
use super::RangeCache;
use crate::graph_state::admission::Tier;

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
    /// Bytes the SSD tier backs, or zero when no SSD tier is configured.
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
    /// D-LI-12, and the SSD budget the cache carries. The two device figures
    /// are unknown rather than zero: this constructor cannot see the index the
    /// device set is read from.
    pub fn for_run(artifact_bytes: u64, cache: &RangeCache) -> Self {
        let ram_budget_bytes = cache.budget() as u64;
        Self {
            artifact_bytes,
            gpu_bytes: None,
            gpu_scratch_bytes: None,
            ram_budget_bytes,
            ssd_backing_bytes: cache.ssd_budget(),
            window_bytes: cache.stats().window_bytes,
            reject_threshold_bytes: Self::threshold_for(None, ram_budget_bytes, cache.ssd_budget()),
        }
    }

    /// The same plan with the device set declared: the weight bytes the index
    /// implies and the peak scratch of its widest prepared call. Both are read
    /// off the header index, so the plan stays what it claims to be, emitted
    /// before the backend exists and before the first weight byte. The caller
    /// passes the admitted placement's own byte sum, so a bounded device budget
    /// is declared as the bytes the run keeps, never as the whole retainable
    /// set.
    ///
    /// The reject threshold is restated here because the device set is one of
    /// its three terms: a plan that declared 1.44 GiB of device weights beside a
    /// RAM-only threshold would refuse at `RouteRun::admit` the very placement
    /// it just printed.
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
    ///
    /// The SSD figure prints beside the tier's declared state, from the one
    /// resolver in `ssd_tier_state`, so a run that left the tier off cannot be
    /// quoted as evidence that it was on.
    pub fn line(&self) -> String {
        format!(
            "placement-plan: gpu_bytes={} gpu_scratch_bytes={} ram_cache_budget_bytes={} ssd_backing_bytes={} ssd_tier={} artifact_bytes={} window_bytes={} reject_threshold_bytes={}",
            declared(self.gpu_bytes),
            declared(self.gpu_scratch_bytes),
            self.ram_budget_bytes,
            self.ssd_backing_bytes,
            super::ssd_tier_state(self.ssd_backing_bytes),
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
