// spec: product-accelerator-18, product-efficiency-17
//! The served-path row and the join key (design Sec. 4, Sec. 5).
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
use std::cell::{Cell, RefCell};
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
    /// The backend that actually ran this request, declared by the adapter that
    /// ran it. `None` prints `-`: a request whose adapter declared no backend
    /// never claims one, and a CPU row never prints a device backend.
    pub backend: Option<BackendName>,
}

/// The backends an adapter may declare in the served row. The `backend=` key is
/// the adapter's own fact, never a literal in the formatter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackendName {
    Cpu,
    Cuda,
}

impl BackendName {
    pub fn name(self) -> &'static str {
        match self {
            Self::Cpu => "cpu",
            Self::Cuda => "cuda",
        }
    }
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

/// The two cache rows one request earns, printed only when the run records
/// served rows: this request's own delta labeled `scope=request`, then the
/// unchanged process-cumulative counters. `req` is the served row's join key.
///
/// The request row is `CacheStats::request_line` — one formatter for every lane,
/// with the truncation-free key order and `read_ahead_bytes` included — and the
/// cumulative row is `CacheStats::line`, so a delta is never printed as the
/// totals (the defect recorded as N-04) and the two rows cannot drift apart.
pub fn report_request_cache(now: &CacheStats, before: &CacheStats, req: &str) {
    if let Some((request, cumulative)) = request_cache_rows(now, before, req, served_recording()) {
        println!("{request}");
        println!("{cumulative}");
    }
}

/// The helper's whole gate: both rows exist exactly when recording is on, and
/// the pair is ordered request-then-cumulative so a log consumer reads the delta
/// beside the totals. Public so the pair is testable without touching the
/// process environment the gate reads.
pub fn request_cache_rows(
    now: &CacheStats,
    before: &CacheStats,
    req: &str,
    recording: bool,
) -> Option<(String, String)> {
    recording.then(|| (now.since(before).request_line(req), now.line()))
}

thread_local! {
    /// The id of the request this thread is serving. Entered by the listener
    /// with the id it admitted, around the backend call that prints the cache
    /// rows, and restored on drop. A backend driven without a request (a unit
    /// test, a direct call) reads `-`, the format's unknown.
    static REQUEST: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Enter request `req` for the rest of this scope: every cache row printed
/// inside carries `req` as its join key, the same id the request's served row
/// prints. Dropping the guard restores the outer id, so a nested or later call
/// never inherits this request's key.
pub fn scope(req: &str) -> Scope {
    let previous = REQUEST.with(|cell| cell.borrow_mut().replace(req.to_string()));
    Scope(previous)
}

/// The guard `scope` returns; its own value is the id it restored over.
pub struct Scope(Option<String>);

impl Drop for Scope {
    fn drop(&mut self) {
        let previous = self.0.take();
        REQUEST.with(|cell| *cell.borrow_mut() = previous);
    }
}

/// The join key this request's rows carry: the id the listener admitted, or `-`
/// when the backend was driven without one. Never a claimed key a consumer
/// cannot join on.
pub fn request_id() -> String {
    REQUEST.with(|cell| cell.borrow().clone().unwrap_or_else(|| "-".to_string()))
}

/// A backend's one call per request: print this request's two cache rows and
/// return the facts the served row carries. `req` is the request's join key
/// (`request_id()` in every served adapter), so the rows pair with the served
/// row instead of printing the unknown.
pub fn request_facts(now: &CacheStats, before: &CacheStats, req: &str) -> ServedFacts {
    report_request_cache(now, before, req);
    cache_facts(&now.since(before))
}

impl ServedRequest<'_> {
    /// The one line, in the design's fixed key order.
    ///
    /// Printing is gated by `served_recording()`; formatting is not, so the
    /// contract is testable without touching the process environment.
    // spec: minicpm5-packed-moe-05
    pub fn line(&self) -> String {
        // Design Sec. 5: prefill done to first content frame.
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
            self.facts.backend.map_or("-", BackendName::name),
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
    *ENABLED.get_or_init(|| recording_enabled(std::env::var_os("RUSTILIO_PROFILE").as_deref()))
}

/// The switch itself, separated from the once-per-process environment read so a
/// test can drive both positions without leaving environment state behind.
fn recording_enabled(profile: Option<&std::ffi::OsStr>) -> bool {
    profile.is_some_and(|v| v == "1")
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
    use std::ffi::OsStr;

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
                backend: Some(BackendName::Cuda),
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

    /// The `backend=` key is the adapter's own declaration: a CPU request never
    /// prints a device backend, and an adapter that declared none prints the
    /// unknown rather than inheriting the neighbouring lane's answer.
    #[test]
    fn a_cpu_row_never_prints_a_device_backend() {
        let mut probe = request("chatcmpl-cpu");
        probe.facts.backend = Some(BackendName::Cpu);
        let cpu = probe.line();
        assert!(cpu.contains("backend=cpu "), "{cpu}");
        assert!(!cpu.contains("backend=cuda"), "{cpu}");
        probe.facts.backend = Some(BackendName::Cuda);
        assert!(probe.line().contains("backend=cuda "));
        probe.facts.backend = None;
        let undeclared = probe.line();
        assert!(undeclared.contains("backend=- "), "{undeclared}");
        assert!(!undeclared.contains("backend=cuda"), "{undeclared}");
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

    /// A request prints exactly two cache rows: its own delta under
    /// `scope=request`, in the shared formatter's key order, and then the
    /// unchanged totals. The delta is never printed as them.
    #[test]
    fn a_request_prints_one_delta_row_and_one_cumulative_row() {
        let (request, cumulative) = request_cache_rows(
            &snapshot(3, 6, 40_960),
            &snapshot(1, 4, 32_768),
            "chatcmpl-probe",
            true,
        )
        .expect("recording prints the pair");
        assert!(
            request.starts_with(
                "residency-request: scope=request req=chatcmpl-probe hits=2 misses=2 hit_bytes=8192 miss_bytes=16384 bytes_read=8192"
            ),
            "{request}"
        );
        assert!(
            request.ends_with(" window_bytes=0 read_ahead_bytes=0"),
            "{request}"
        );
        assert!(!request.contains("scope=cumulative"), "{request}");
        // The gauges are the totals' own; a delta row does not claim them.
        assert!(!request.contains("used_bytes"), "{request}");
        assert!(
            cumulative.starts_with("residency: scope=cumulative hits=3 misses=6"),
            "{cumulative}"
        );
        assert!(!cumulative.contains("req="), "{cumulative}");
    }

    /// The printing gate is real, not decorative: the pair exists exactly when
    /// recording is on, and the switch parses only the one documented value. The
    /// environment is read once per process, so both positions are driven
    /// through the predicate rather than by mutating it under other tests.
    #[test]
    fn the_rows_print_only_when_recording_is_on() {
        let now = snapshot(2, 0, 0);
        assert!(
            request_cache_rows(&now, &snapshot(0, 0, 0), "-", false).is_none(),
            "the rows are suppressed when recording is off"
        );
        let (request, cumulative) =
            request_cache_rows(&now, &snapshot(0, 0, 0), "-", true).expect("recording prints");
        assert!(
            request.starts_with("residency-request: scope=request req=- hits=2"),
            "{request}"
        );
        assert!(
            cumulative.starts_with("residency: scope=cumulative hits=2"),
            "{cumulative}"
        );
        assert!(recording_enabled(Some(OsStr::new("1"))));
        for off in [
            None,
            Some(OsStr::new("")),
            Some(OsStr::new("0")),
            Some(OsStr::new("true")),
        ] {
            assert!(!recording_enabled(off), "{off:?} is not recording");
        }
        // The live gate is the predicate, read from this process's environment.
        assert_eq!(
            served_recording(),
            recording_enabled(std::env::var_os("RUSTILIO_PROFILE").as_deref())
        );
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
