// spec: product-efficiency-04, product-efficiency-05, product-efficiency-07, product-efficiency-08, product-efficiency-09, product-efficiency-10, product-efficiency-11, product-efficiency-12, product-efficiency-14, product-efficiency-15
//! Tiered residency: a bounded RAM read cache in front of the artifact file,
//! an optional SSD tier behind it, checked row gathers without whole-table
//! promotion, and separated expert-bank versus row-table placement policies.
//!
//! Owner ruling D-LI-12 dedicates 90% of host RAM to the tiered cache, keeping
//! 10% for the OS and other processes. The cache is engine memory, so the
//! ratified H-DD-01 anonymous-RSS ceiling still binds: the budget is the smaller
//! of the RAM share and the ceiling headroom. Every read reports hit and miss
//! counters and the read-ahead window is a declared, bounded fill.

mod cache;
pub mod gather;
mod gather_types;
#[cfg(feature = "gguf")]
pub mod placement;
mod plan;
pub mod policy;
mod reader;
pub mod route;
pub mod spill;
mod ssd;
mod stats;

pub use cache::RangeCache;
#[cfg(feature = "gguf")]
pub use placement::{PlacementError, PlacementSet};
pub use plan::{SegmentPlacement, TierBudgetError, TierPlan};
pub use reader::CachedReader;
pub use stats::CacheStats;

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
/// The SSD tier's path key. The settings surface reads the same pair, so the
/// name is declared once here and imported there rather than repeated.
pub const ENV_SSD_PATH: &str = "RUSTILIO_CHAT_SSD_PATH";
/// The SSD tier's byte ceiling; the pair is all-or-nothing.
pub const ENV_SSD_BYTES: &str = "RUSTILIO_CHAT_SSD_BYTES";

use std::cell::RefCell;
use std::rc::Rc;

/// The SSD tier a process declares, from the pair the settings surface also
/// validates: a non-empty path and a positive byte ceiling. Half a pair, an
/// empty path, a ceiling that is not a byte count and a zero ceiling all
/// declare no tier — a bounded file only ever comes from a bound that was
/// stated, never from a guess. This is the resolver only: `served_cache_from`
/// is the boundary that refuses a half pair instead of dropping it.
pub fn declared_ssd_tier(path: Option<String>, bytes: Option<String>) -> Option<(String, u64)> {
    let path = path.filter(|path| !path.is_empty())?;
    let ceiling = bytes?.trim().parse::<u64>().ok().filter(|n| *n > 0)?;
    Some((path, ceiling))
}

/// The tier's declared state, from the ceiling the run attached. One rule with
/// three readers — the placement plan line and the served adapter's readiness
/// line — so a zero ceiling can never print as one state in a plan and the other
/// at a listener, and neither can be quoted as an exercised tier.
pub fn ssd_tier_state(backing_bytes: u64) -> &'static str {
    if backing_bytes == 0 {
        "disabled"
    } else {
        "enabled"
    }
}

/// The RAM cache the MiniCPM5 listener reads through, with the SSD tier attached
/// when this process declares one. Declaring the pair is the only way the
/// staging tier exists, so a served model reaches the tier the run declared
/// instead of a RAM-only cache while `ssd_backing_bytes` stays zero (PT-0047).
pub fn served_cache() -> crate::Result<Rc<RefCell<RangeCache>>> {
    served_cache_from(
        std::env::var(ENV_SSD_PATH).ok(),
        std::env::var(ENV_SSD_BYTES).ok(),
    )
}

/// The same construction from the pair as the process stated it, so the
/// declaration rule is exercised without touching the environment.
///
/// Half a pair is refused here, with the wording the settings surface uses: a
/// path with no ceiling, or a ceiling with no path, stops the listener rather
/// than serving RAM-only while the row prints `backing_bytes=0` and the operator
/// believes staging is on. "No pair at all" stays the disabled default and is
/// not an error.
pub fn served_cache_from(
    path: Option<String>,
    bytes: Option<String>,
) -> crate::Result<Rc<RefCell<RangeCache>>> {
    let path_declared = path.as_deref().is_some_and(|path| !path.is_empty());
    let ceiling = bytes
        .as_deref()
        .and_then(|bytes| bytes.trim().parse::<u64>().ok())
        .filter(|ceiling| *ceiling > 0);
    if path_declared != ceiling.is_some() {
        return Err(crate::Error::Backend(String::from(
            "ssd_path and ssd_bytes must be set together (path and a positive byte count)",
        )));
    }
    served_cache_with(declared_ssd_tier(path, bytes))
}

/// The same construction from an already-resolved pair, so the wiring is
/// testable without touching the process environment.
pub fn served_cache_with(tier: Option<(String, u64)>) -> crate::Result<Rc<RefCell<RangeCache>>> {
    let cache = Rc::new(RefCell::new(RangeCache::from_env()));
    if let Some((path, ceiling)) = tier {
        // A declared tier this process cannot open is refused rather than
        // silently served from RAM: the operator declared staging, so a listener
        // that cannot provide it must not report a run that never had it.
        cache
            .borrow_mut()
            .attach_ssd(std::path::Path::new(&path), ceiling)
            .map_err(|error| crate::Error::Backend(format!("SSD tier: {error}")))?;
    }
    Ok(cache)
}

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
