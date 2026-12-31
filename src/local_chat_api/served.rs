// spec: product-accelerator-18
//! The served-path row and the join key (design §4, §5).
//!
//! One line per admitted request, on the server's stdout, in the design's fixed
//! key order. The client harness prints one `CLIENT` line carrying the same
//! `req`, so the two join per request; a `CLIENT` row without a `PROFILE` row of
//! the same id is a rejected request and is never averaged in.
//!
//! Two rules the format keeps:
//!
//! - unknown is `-`, never `0`. An interval the request never reached, a
//!   counter that was not compiled in and a key the cell cannot answer are all
//!   `-`;
//! - the intervals are named separately and never folded together. `prepare_ms`
//!   is the phase machine's validated-to-running window **plus** the per-request
//!   session construction the lazy path performs after it; both halves are
//!   reported (`prepare_ms`, `session_init_ms`), and `prompt_ms` is prompt
//!   processing only, so the session's own allocation is visible in one place
//!   and not double counted in another.
//!
//! `path=` is derived from the session, never written here: it is the arm the
//! request's own session selected (`SessionFacts::arm`), so a `reference` control
//! request cannot be printed as `batched`, and a session that never selected an
//! arm prints `-`.

use crate::local_chat_api::lifecycle::Timeline;
use crate::metrics::{self, Counters};
use crate::residency::CacheStats;
use crate::{PrefillArm, SessionFacts, Stop};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

/// What one request's backend measured, independent of the wire shape.
#[derive(Clone, Copy, Debug, Default)]
pub struct ServedFacts {
    /// `Generation::prefill_ms`: prompt processing only.
    pub prefill_ms: Option<u64>,
    /// `Generation::total_ms`: the model-side total, never the wire total.
    pub total_ms: u64,
    /// Per-request session construction, from `Generation::session`.
    pub session: SessionFacts,
    /// Bytes the verified pack re-hashed and served for this request.
    pub verify_bytes: Option<u64>,
    /// Physically fetched bytes the RAM tier served, from `CacheStats::since`.
    pub file_bytes: u64,
    pub cache_hits: u64,
    pub cache_misses: u64,
    /// The tied head as one operator. `None` when the counters were not
    /// compiled in: the head row would otherwise claim a zero it never saw.
    pub head: Option<Head>,
    /// The device counter delta over the request, or `None` when the counters
    /// were compiled out.
    pub counters: Option<Counters>,
}

/// The tied head's share of one request, taken from its operator rows.
#[derive(Clone, Copy, Debug, Default)]
pub struct Head {
    pub resident: bool,
    pub calls: u64,
    pub bytes: u64,
}

/// Where the first content frame was flushed (`Sse::content` through
/// `EventWriter::event`). Shared with the streaming surface because the writer
/// is moved into it.
pub type FirstContent = Rc<Cell<Option<Instant>>>;

/// One admitted request, ready to print.
pub struct ServedRequest<'a> {
    pub req: &'a str,
    pub shape: &'static str,
    /// The rendered prompt size. `None` for an admitted request that failed
    /// before it prefilled: `-`, not a zero.
    pub prompt_tokens: Option<usize>,
    pub timeline: Timeline,
    /// Prefill done to first content frame: the server half of a client TTFT.
    pub first_content: Option<Instant>,
    pub facts: ServedFacts,
    pub stop: Option<Stop>,
    pub generated_tokens: Option<usize>,
}

fn env_or(unknown: &str, name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| unknown.to_string())
}

fn ms(value: Option<f64>) -> String {
    value.map_or_else(|| "-".to_string(), |v| format!("{v:.3}"))
}

fn duration_ms(value: Option<std::time::Duration>) -> String {
    ms(value.map(|d| d.as_secs_f64() * 1e3))
}

fn flag(value: Option<bool>) -> String {
    value.map_or_else(
        || "-".to_string(),
        |v| (if v { "true" } else { "false" }).to_string(),
    )
}

fn count(value: Option<u64>) -> String {
    value.map_or_else(|| "-".to_string(), |v| v.to_string())
}

/// The RAM-tier share of one request, in the served row's three cache keys: the
/// delta between the pre-request and post-request cache snapshots.
pub fn cache_facts(delta: &CacheStats) -> ServedFacts {
    ServedFacts {
        file_bytes: delta.bytes_read,
        cache_hits: delta.hits,
        cache_misses: delta.misses,
        ..ServedFacts::default()
    }
}

/// One request's own RAM/SSD row: `scope=request`, in the tier line's key
/// order. `CacheStats::line()` is the process-cumulative row and is never
/// printed for a delta — the two rows are distinct and sit side by side.
pub fn request_line(delta: &CacheStats, req: &str) -> String {
    format!(
        "residency-request: scope=request req={req} hits={} misses={} hit_bytes={} miss_bytes={} bytes_read={} fills={} evictions={} ssd_hits={} ssd_hit_bytes={} demoted_ranges={} demoted_bytes={} promoted_ranges={} promoted_bytes={} discarded_ranges={} discarded_bytes={} ssd_spilled_bytes={} ssd_reread_bytes={} ssd_spill_events={} ssd_reread_events={} window_bytes={}",
        delta.hits,
        delta.misses,
        delta.hit_bytes,
        delta.miss_bytes,
        delta.bytes_read,
        delta.fills,
        delta.evictions,
        delta.ssd_hits,
        delta.ssd_hit_bytes,
        delta.demoted_ranges,
        delta.demoted_bytes,
        delta.promoted_ranges,
        delta.promoted_bytes,
        delta.discarded_ranges,
        delta.discarded_bytes,
        delta.ssd_spilled_bytes,
        delta.ssd_reread_bytes,
        delta.ssd_spill_events,
        delta.ssd_reread_events,
        delta.window_bytes
    )
}

/// The two cache rows a request earns, printed only when the run records served
/// rows: this request's own delta labeled `scope=request`, then the unchanged
/// process-cumulative counters. The delta is never printed as the totals, so a
/// log consumer reads it beside them and cannot count it twice.
pub fn report_request_cache(now: &CacheStats, before: &CacheStats, req: &str) {
    if served_recording() {
        println!("{}", request_line(&now.since(before), req));
        println!("{}", now.line());
    }
}

/// A backend's one call per request: print this request's two cache rows and
/// return the facts the served row carries. A `ChatBackend` does not see the
/// request id, so it passes `-` (the format's unknown, never a claimed key) and
/// the listener re-emits the joinable PROFILE row with the real id.
pub fn request_facts(now: &CacheStats, before: &CacheStats, req: &str) -> ServedFacts {
    report_request_cache(now, before, req);
    cache_facts(&now.since(before))
}

impl ServedRequest<'_> {
    /// The one line, in the design's fixed key order.
    ///
    /// Printing is gated by `served_recording()`; formatting is not, so the
    /// contract is testable without touching the process environment.
    pub fn line(&self) -> String {
        // Design §5: prefill done to first content frame.
        let first_token_ms = self.first_content.and_then(|at| {
            let since_running = self.timeline.since_running(at)?;
            let prefill = self.facts.prefill_ms.unwrap_or(0) as f64;
            Some((since_running.as_secs_f64() * 1e3 - prefill).max(0.0))
        });
        let counters = self
            .facts
            .counters
            .map_or_else(unknown_counters, |c| c.line());
        let prompt_ms = match (self.facts.prefill_ms, self.facts.session.init_us) {
            // `prefill_ms` is measured around `session.prefill`, and the session
            // is built inside it: subtract the construction so the two keys do
            // not both claim it.
            (Some(prefill), init_us) => Some((prefill as f64 - init_us as f64 / 1e3).max(0.0)),
            (None, _) => None,
        };
        let prepare_ms = self
            .timeline
            .prepare()
            .map(|phase| phase.as_secs_f64() * 1e3 + self.facts.session.construction_ms());
        format!(
            "PROFILE v=1 req={} cell={} lane={} backend={} path={} prompt_tokens={} cache={} build_rev={} counter_build={} {} file_bytes={} verify_bytes={} cache_hits={} cache_misses={} head_resident={} head_calls={} head_bytes={} session_alloc_bytes={} session_init_ms={} prepare_ms={} queue_ms={} prompt_ms={} first_token_ms={} total_ms={} shape={} stop={} generated_tokens={} n=1",
            self.req,
            env_or("-", "RUSTILIO_PROFILE_CELL"),
            env_or("-", "RUSTILIO_PROFILE_LANE"),
            "cuda",
            self.facts.session.arm.map_or("-", PrefillArm::name),
            count(self.prompt_tokens.map(|n| n as u64)),
            env_or("-", "RUSTILIO_PROFILE_CACHE"),
            env_or("-", "RUSTILIO_BUILD_REV"),
            metrics::counter_build(),
            counters,
            self.facts.file_bytes,
            count(self.facts.verify_bytes),
            self.facts.cache_hits,
            self.facts.cache_misses,
            flag(self.facts.head.map(|head| head.resident)),
            count(self.facts.head.map(|head| head.calls)),
            count(self.facts.head.map(|head| head.bytes)),
            self.facts.session.alloc_bytes,
            ms(Some(self.facts.session.construction_ms())),
            ms(prepare_ms),
            duration_ms(self.timeline.queue()),
            ms(prompt_ms),
            ms(first_token_ms),
            self.facts.total_ms,
            self.shape,
            stop_name(self.stop),
            count(self.generated_tokens.map(|n| n as u64)),
        )
    }
}

fn unknown_counters() -> String {
    "launches=- launch_failures=- syncs=- h2d_copies=- h2d_bytes=- dtoh_copies=- dtoh_bytes=- alloc_calls=- alloc_bytes=- scratch_bytes=- reduction_scratch_bytes=-".to_string()
}

fn stop_name(stop: Option<Stop>) -> &'static str {
    match stop {
        Some(Stop::Eos) => "eos",
        Some(Stop::TokenLimit) => "token_limit",
        Some(Stop::ContextLimit) => "context_limit",
        None => "-",
    }
}

/// Whether this run prints served rows: `RUSTILIO_PROFILE=1`, read once.
pub fn served_recording() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("RUSTILIO_PROFILE").is_some_and(|v| v == "1"))
}

/// Print the row for one admitted request. A refused or failed request that
/// never reached running records no row, and its client row is reported as a
/// rejected request instead of being averaged in.
pub fn emit(request: &ServedRequest<'_>) {
    if served_recording() {
        println!("{}", request.line());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::local_chat_api::lifecycle::Lifecycle;

    fn timeline() -> Timeline {
        let mut life = Lifecycle::new();
        life.received();
        life.body_read();
        assert!(life.validated());
        assert!(life.admitted());
        assert!(life.running());
        assert!(life.terminate(crate::local_chat_api::Terminal::Stopped(Some(Stop::Eos))));
        life.timeline()
    }

    fn request<'a>(req: &'a str) -> ServedRequest<'a> {
        ServedRequest {
            req,
            shape: "stream",
            prompt_tokens: Some(512),
            timeline: timeline(),
            first_content: Some(Instant::now()),
            facts: ServedFacts {
                prefill_ms: Some(40),
                total_ms: 41,
                session: SessionFacts {
                    alloc_bytes: 6_000_000,
                    source_open_us: 100,
                    init_us: 900,
                    arm: Some(PrefillArm::Batched),
                },
                verify_bytes: Some(1024),
                file_bytes: 2048,
                cache_hits: 1,
                cache_misses: 2,
                head: Some(Head {
                    resident: true,
                    calls: 1,
                    bytes: 4096,
                }),
                counters: None,
            },
            stop: Some(Stop::Eos),
            generated_tokens: Some(1),
        }
    }

    #[test]
    fn the_row_carries_the_join_key_and_the_separated_intervals() {
        let line = request("chatcmpl-probe").line();
        for key in [
            "req=chatcmpl-probe",
            "prompt_tokens=512",
            "prepare_ms=",
            "queue_ms=",
            "prompt_ms=",
            "first_token_ms=",
            "session_alloc_bytes=6000000",
            "session_init_ms=1.000",
            "verify_bytes=1024",
            "n=1",
        ] {
            assert!(line.contains(key), "{key} missing from {line}");
        }
        // The counter block is present with unknown, never a zeroed claim.
        assert!(line.contains("launches=-"), "{line}");
        assert!(line.contains("head_resident=true"), "{line}");
        assert!(!line.contains("launches=0"), "{line}");
        // The session's own allocation is not claimed twice.
        assert!(line.contains("prompt_ms=39.100"), "{line}");
        // `path` keeps its place in the key order and names the arm it ran.
        assert!(
            line.contains("backend=cuda path=batched prompt_tokens=512"),
            "{line}"
        );
        assert_eq!(stop_name(Some(Stop::TokenLimit)), "token_limit");
    }

    /// The path key is the session's own arm, never a literal: a reference
    /// control request cannot be printed as the product path, and a session that
    /// selected no arm prints `-` rather than claiming one.
    #[test]
    fn the_path_key_follows_the_session_arm() {
        for (arm, expected) in [
            (
                Some(PrefillArm::Batched),
                "backend=cuda path=batched prompt_tokens=512",
            ),
            (
                Some(PrefillArm::Reference),
                "backend=cuda path=reference prompt_tokens=512",
            ),
            (None, "backend=cuda path=- prompt_tokens=512"),
        ] {
            let mut probe = request("chatcmpl-arm");
            probe.facts.session.arm = arm;
            let line = probe.line();
            assert!(line.contains(expected), "{arm:?}: {line}");
        }
    }

    #[test]
    fn an_unreached_interval_is_unknown_not_zero() {
        let mut refused = request("chatcmpl-refused");
        refused.timeline = Lifecycle::new().timeline();
        refused.first_content = None;
        let line = refused.line();
        assert!(line.contains("prepare_ms=-"), "{line}");
        assert!(line.contains("queue_ms=-"), "{line}");
        assert!(line.contains("first_token_ms=-"), "{line}");
    }

    fn snapshot(hits: u64, misses: u64, bytes_read: u64) -> CacheStats {
        CacheStats {
            hits,
            misses,
            hit_bytes: hits * 4096,
            miss_bytes: misses * 8192,
            bytes_read,
            ..CacheStats::default()
        }
    }

    /// A request delta is never printed as the cumulative row: the request row
    /// says `scope=request`, keeps the tier line's key order for the keys it
    /// carries and names the join key it was given.
    #[test]
    fn the_request_row_is_scoped_to_the_request() {
        let line = request_line(&snapshot(2, 3, 24_576), "chatcmpl-probe");
        assert!(
            line.starts_with(
                "residency-request: scope=request req=chatcmpl-probe hits=2 misses=3 hit_bytes=8192 miss_bytes=24576 bytes_read=24576 fills=0 evictions=0 ssd_hits=0"
            ),
            "{line}"
        );
        assert!(!line.contains("scope=cumulative"), "{line}");
        assert!(line.ends_with("window_bytes=0"), "{line}");
    }

    /// The cumulative row keeps its own literal, unchanged, so the two rows read
    /// differently and a consumer can tell the delta from the totals.
    #[test]
    fn the_cumulative_row_is_unchanged_beside_the_request_row() {
        let stats = snapshot(2, 3, 24_576);
        assert!(
            stats
                .line()
                .starts_with("residency: scope=cumulative hits=2 misses=3"),
            "{}",
            stats.line()
        );
        assert!(!stats.line().contains("req="), "{}", stats.line());
    }

    /// The three facts a served row carries are the delta's own values, taken
    /// from the post-request snapshot against the pre-request one.
    #[test]
    fn the_facts_carry_exactly_the_request_delta() {
        let before = snapshot(1, 4, 32_768);
        let now = snapshot(3, 6, 40_960);
        let delta = now.since(&before);
        for facts in [cache_facts(&delta), request_facts(&now, &before, "-")] {
            assert_eq!(facts.file_bytes, delta.bytes_read, "{}", facts.file_bytes);
            assert_eq!(facts.cache_hits, delta.hits);
            assert_eq!(facts.cache_misses, delta.misses);
            assert_eq!((delta.hits, delta.misses, delta.bytes_read), (2, 2, 8192));
            // Nothing else in the served row is filled from the cache.
            assert_eq!((facts.verify_bytes, facts.total_ms), (None, 0));
        }
    }
}
