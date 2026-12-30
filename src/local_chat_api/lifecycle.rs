// spec: product-loopback-01
//! One request's single state path and one terminal outcome.
//!
//! Every request the loopback server receives runs this one forward path and
//! records exactly one terminal outcome. A later success, error or usage
//! event can never replace the recorded outcome: the second termination is
//! refused. A request refused at validation terminates before admission; an
//! admitted request terminates exactly once as stopped, failed, cancelled or
//! disconnected.
//!
//! The same path carries the request's clock (TK-0124). Every advance stamps
//! the phase it enters, so the intervals the design separates —
//! `prepare_ms`, `queue_ms`, `accept_ms` — are read off the path that already
//! exists instead of a second bookkeeping path that could disagree with it.

use super::ServeOutcome;
use crate::Stop;
use std::time::{Duration, Instant};

/// The terminal outcome of one request. Exactly one is recorded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Terminal {
    /// The request completed. `Some` is the generation stop reason; `None` is
    /// a request that answered without generating (the token counter).
    Stopped(Option<Stop>),
    /// Refused before inference, with the stable response status.
    Rejected(u16),
    /// Admitted, then failed, with the stable error status.
    Failed(u16),
    /// The client cancelled at an observed boundary.
    Cancelled,
    /// The peer went away before the response was complete.
    Disconnected,
}

impl Terminal {
    /// The outcome of a wire result. A 200 whose stop reason the path already
    /// knew is recorded precisely before this fallback runs.
    pub fn from_outcome(outcome: &ServeOutcome) -> Self {
        match outcome {
            ServeOutcome::Json(200..=299) => Self::Stopped(None),
            ServeOutcome::Json(status @ 500..=599) => Self::Failed(*status),
            ServeOutcome::Json(status) => Self::Rejected(*status),
            ServeOutcome::StreamComplete(stop) => Self::Stopped(Some(*stop)),
            ServeOutcome::StreamFailed => Self::Failed(503),
            ServeOutcome::StreamDisconnected => Self::Disconnected,
        }
    }

    /// The outcome of an already-built JSON error response.
    pub fn from_status(status: u16) -> Self {
        if (500..=599).contains(&status) {
            Self::Failed(status)
        } else {
            Self::Rejected(status)
        }
    }

    /// Only a stopped request is a success.
    pub fn is_success(self) -> bool {
        matches!(self, Self::Stopped(_))
    }

    /// The stable response status the path answered with.
    pub fn status(self) -> u16 {
        match self {
            Self::Stopped(_) | Self::Cancelled | Self::Disconnected => 200,
            Self::Rejected(status) | Self::Failed(status) => status,
        }
    }
}

/// Where a request is on its one state path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Received,
    Validated,
    Admitted,
    Running,
    Terminal,
}

/// The recorded path of one request.
#[derive(Debug)]
pub struct Lifecycle {
    phase: Phase,
    terminal: Option<Terminal>,
    /// One instant per phase slot, plus the body-read observation that closes
    /// `accept_ms`: the phase machine has no phase between `Received` and
    /// `Validated`, so the endpoint is observed rather than invented.
    marks: [Option<Instant>; SLOTS],
}

/// `Received`, `Validated`, `Admitted`, `Running`, `Terminal`, `body read`.
const SLOTS: usize = 6;
const RECEIVED: usize = 0;
const VALIDATED: usize = 1;
const ADMITTED: usize = 2;
const RUNNING: usize = 3;
const TERMINAL: usize = 4;
const BODY_READ: usize = 5;

/// The intervals one request's phase marks define. `None` is an interval the
/// request never reached (a rejected request has no prompt interval); a key
/// with no interval is printed `-`, never `0`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Timeline {
    marks: [Option<Instant>; SLOTS],
}

impl Timeline {
    fn between(&self, from: usize, to: usize) -> Option<Duration> {
        Some(self.marks[to]?.duration_since(self.marks[from]?))
    }

    /// Request accepted to body read.
    pub fn accept(&self) -> Option<Duration> {
        self.between(RECEIVED, BODY_READ)
    }

    /// Validated to admitted: the `try_admit` window. The serial surface
    /// admits in the same instruction, so this is 0 by construction there and
    /// is still recorded, never omitted.
    pub fn queue(&self) -> Option<Duration> {
        self.between(VALIDATED, ADMITTED)
    }

    /// Validated to running: tokenize, template and prompt rendering. The
    /// lazily opened session is reported separately as `session_init_ms`.
    pub fn prepare(&self) -> Option<Duration> {
        self.between(VALIDATED, RUNNING)
    }

    /// Running to the terminal outcome.
    pub fn run(&self) -> Option<Duration> {
        self.between(RUNNING, TERMINAL)
    }

    /// How long after `Running` an observed instant fell. Used for the first
    /// content frame, which is not a phase and is observed by the writer.
    pub fn since_running(&self, at: Instant) -> Option<Duration> {
        at.checked_duration_since(self.marks[RUNNING]?)
    }
}

impl Default for Lifecycle {
    fn default() -> Self {
        Self::new()
    }
}

impl Lifecycle {
    pub fn new() -> Self {
        Self {
            phase: Phase::Received,
            terminal: None,
            marks: [None; SLOTS],
        }
    }

    /// Stamp the instant the server accepted the request. Called from the one
    /// point that has it (`server.recv()` returned): a mark taken before the
    /// request existed would charge the idle time to `accept_ms`.
    pub fn received(&mut self) {
        if self.phase == Phase::Received && self.marks[RECEIVED].is_none() {
            self.marks[RECEIVED] = Some(Instant::now());
        }
    }

    /// Stamp the instant the request body was read. An observation, not a
    /// phase: it changes no phase and is refused after the request moved on.
    pub fn body_read(&mut self) {
        // An accept interval needs both endpoints: without the accept mark there
        // is nothing to measure from, and a mark taken here alone would report
        // a zero the request never observed.
        if self.phase == Phase::Received && self.marks[RECEIVED].is_some() {
            self.marks[BODY_READ] = Some(Instant::now());
        }
    }

    /// The intervals this request recorded so far.
    pub fn timeline(&self) -> Timeline {
        Timeline { marks: self.marks }
    }

    /// Advance to exactly the next phase of the one forward path. Any other
    /// transition is refused, so a request cannot skip validation or follow
    /// a second path.
    fn advance(&mut self, next: Phase) -> bool {
        let expected = match self.phase {
            Phase::Received => Phase::Validated,
            Phase::Validated => Phase::Admitted,
            Phase::Admitted => Phase::Running,
            Phase::Running | Phase::Terminal => return false,
        };
        if next != expected {
            return false;
        }
        self.phase = next;
        // A refused advance returned above, so a mark never moves on a refused
        // transition.
        self.marks[match next {
            Phase::Received => RECEIVED,
            Phase::Validated => VALIDATED,
            Phase::Admitted => ADMITTED,
            Phase::Running => RUNNING,
            Phase::Terminal => TERMINAL,
        }] = Some(Instant::now());
        true
    }

    pub fn validated(&mut self) -> bool {
        self.advance(Phase::Validated)
    }

    pub fn admitted(&mut self) -> bool {
        self.advance(Phase::Admitted)
    }

    pub fn running(&mut self) -> bool {
        self.advance(Phase::Running)
    }

    /// Record the one terminal outcome. A second outcome is refused, so no
    /// path can report a later success, error or usage event.
    pub fn terminate(&mut self, terminal: Terminal) -> bool {
        if self.terminal.is_some() {
            return false;
        }
        self.terminal = Some(terminal);
        self.phase = Phase::Terminal;
        self.marks[TERMINAL] = Some(Instant::now());
        true
    }

    pub fn terminal(&self) -> Option<Terminal> {
        self.terminal
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }
}

#[cfg(test)]
mod tests {
    use super::{Lifecycle, Phase, Terminal};
    use crate::Stop;

    #[test]
    fn a_normal_path_records_one_stop_reason() {
        let mut life = Lifecycle::new();
        assert!(life.validated());
        assert!(life.admitted());
        assert!(life.running());
        assert!(life.terminate(Terminal::Stopped(Some(Stop::Eos))));
        assert_eq!(life.phase(), Phase::Terminal);
        assert_eq!(life.terminal(), Some(Terminal::Stopped(Some(Stop::Eos))));
        assert!(!life.terminate(Terminal::Stopped(Some(Stop::TokenLimit))));
        assert_eq!(life.terminal(), Some(Terminal::Stopped(Some(Stop::Eos))));
    }

    #[test]
    fn a_rejected_request_never_enters_admission() {
        let mut life = Lifecycle::new();
        assert!(life.validated());
        assert!(life.terminate(Terminal::Rejected(400)));
        assert!(!life.admitted());
        assert!(!life.running());
        assert_eq!(life.terminal(), Some(Terminal::Rejected(400)));
    }

    #[test]
    fn a_failed_request_has_one_error_and_no_later_success() {
        let mut life = Lifecycle::new();
        life.validated();
        life.admitted();
        life.running();
        assert!(life.terminate(Terminal::Failed(503)));
        assert!(!life.terminate(Terminal::Stopped(Some(Stop::Eos))));
        assert_eq!(life.terminal(), Some(Terminal::Failed(503)));
        assert_eq!(life.terminal().unwrap().status(), 503);
    }

    #[test]
    fn cancellation_is_recorded_once_at_every_boundary() {
        // Admission, after prefill, at a decode boundary and during cleanup.
        for steps in 0..=3 {
            let mut life = Lifecycle::new();
            for step in 0..steps {
                match step {
                    0 => assert!(life.validated()),
                    1 => assert!(life.admitted()),
                    _ => assert!(life.running()),
                }
            }
            assert!(life.terminate(Terminal::Cancelled));
            assert!(!life.terminate(Terminal::Disconnected));
            assert!(!life.terminate(Terminal::Stopped(Some(Stop::Eos))));
            assert_eq!(life.terminal(), Some(Terminal::Cancelled));
        }
    }

    #[test]
    fn a_second_terminal_never_replaces_the_first() {
        for first in [
            Terminal::Stopped(Some(Stop::Eos)),
            Terminal::Rejected(413),
            Terminal::Failed(502),
            Terminal::Cancelled,
            Terminal::Disconnected,
        ] {
            let mut life = Lifecycle::new();
            assert!(life.terminate(first));
            for later in [
                Terminal::Stopped(Some(Stop::Eos)),
                Terminal::Failed(500),
                Terminal::Disconnected,
            ] {
                assert!(!life.terminate(later));
            }
            assert_eq!(life.terminal(), Some(first));
        }
    }

    #[test]
    fn the_marks_define_the_phase_intervals_and_never_move_backwards() {
        let mut life = Lifecycle::new();
        assert!(life.timeline().prepare().is_none(), "not validated yet");
        life.received();
        life.body_read();
        assert!(
            life.timeline().accept().is_some(),
            "body read closes accept"
        );
        assert!(life.validated());
        assert!(life.admitted());
        assert!(life.running());
        assert!(life.terminate(Terminal::Stopped(Some(Stop::Eos))));

        let timeline = life.timeline();
        // Every interval the design separates is present on a normal path.
        assert!(timeline.accept().is_some());
        assert!(timeline.queue().is_some());
        assert!(timeline.prepare().is_some());
        assert!(timeline.run().is_some());
        assert!(timeline.queue().unwrap() <= timeline.prepare().unwrap());
    }

    #[test]
    fn an_accept_interval_needs_a_recorded_accept() {
        let mut life = Lifecycle::new();
        life.body_read();
        assert!(life.timeline().accept().is_none(), "no accept was recorded");
        life.received();
        life.body_read();
        assert!(life.timeline().accept().is_some());
    }

    #[test]
    fn a_refused_advance_does_not_move_a_mark() {
        let mut life = Lifecycle::new();
        life.received();
        assert!(!life.admitted(), "validation cannot be skipped");
        assert!(life.timeline().queue().is_none());
        assert!(life.validated());
        assert!(life.admitted());
        let before = life.timeline().queue();
        assert!(!life.admitted(), "a second admission is refused");
        assert_eq!(life.timeline().queue(), before);
    }

    #[test]
    fn a_rejected_request_records_no_prompt_interval() {
        let mut life = Lifecycle::new();
        life.received();
        life.body_read();
        assert!(life.validated());
        assert!(life.terminate(Terminal::Rejected(413)));
        let timeline = life.timeline();
        assert!(timeline.prepare().is_none());
        assert!(timeline.run().is_none());
        assert!(timeline.queue().is_none());
    }
}
