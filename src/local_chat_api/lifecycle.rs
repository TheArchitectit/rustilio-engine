// spec: product-loopback-01
//! One request's single state path and one terminal outcome.
//!
//! Every request the loopback server receives runs this one forward path and
//! records exactly one terminal outcome. A later success, error or usage
//! event can never replace the recorded outcome: the second termination is
//! refused. A request refused at validation terminates before admission; an
//! admitted request terminates exactly once as stopped, failed, cancelled or
//! disconnected.

use super::ServeOutcome;
use crate::Stop;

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
        }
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
}
