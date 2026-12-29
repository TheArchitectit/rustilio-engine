// spec: product-loopback-03
//! Bounded admission: accept, queue or reject before allocation.
//!
//! Admission consumes the P3.2a resource contract
//! (`openspec/changes/product-measurement/specs/resource-accounting/spec.md`,
//! product-measurement-03/-11/-12). For every declared step the demand is
//! physical resident bytes per tier — weights, graph state, scratch, read-ahead
//! window and outputs — and the gate refuses before committing bytes when any
//! term is unknown or the demand exceeds the tier budget, naming the tier, the
//! step and the limiting term. No silent spill, precision change, context cut
//! or partial model is permitted. Logical referenced bytes are never offered as
//! demand.
//!
//! The three decisions are accept, queue and reject:
//!
//! * accept — a slot is free and the demand closes under every bound; the
//!   request runs holding a [`Permit`] until its terminal outcome.
//! * queue — no slot is free and the queue has room; the request waits its turn
//!   in arrival (FIFO) order and is admitted or rejected at that turn.
//! * reject — the documented classes, never interchanged: `queue_full` and
//!   `capacity_contention` are the retryable 429 overload class where the
//!   identical request can succeed later; `unsupported_pack` and
//!   `unknown_demand_term` are the final 400 class — never queued, never
//!   retried, nothing allocated.
//!
//! Every bound is finite and declared: queue length (`max_queue`), in-flight
//! sessions (`max_in_flight`), per-stream buffer bytes
//! (`max_stream_buffer_bytes`) and per-tier bytes (`budget`). The reviewed
//! beyond-memory packs — Flash-Next (~94 GB class) and DeepSeek (116.84 GB) —
//! are refused under policy before any allocation
//! (`docs/MODEL-CANDIDATES.md`, `docs/review-2026/README.md`). Counters record
//! the whole admission lifecycle so a later request can prove recovery after
//! overload.

use std::sync::{Condvar, Mutex};

/// The placement tiers the resource contract closes over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    Gpu,
    Ram,
    Ssd,
}

impl Tier {
    pub const ALL: [Tier; 3] = [Tier::Gpu, Tier::Ram, Tier::Ssd];

    pub fn name(self) -> &'static str {
        match self {
            Tier::Gpu => "gpu",
            Tier::Ram => "ram",
            Tier::Ssd => "ssd",
        }
    }

    pub fn index(self) -> usize {
        match self {
            Tier::Gpu => 0,
            Tier::Ram => 1,
            Tier::Ssd => 2,
        }
    }
}

/// The P3.2a demand terms of one tier at one declared step: physical resident
/// bytes only (product-measurement-11). `None` is an unknown term and is
/// refused, never guessed as zero.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Terms {
    pub weights: Option<u64>,
    pub graph_state: Option<u64>,
    pub scratch: Option<u64>,
    pub read_ahead: Option<u64>,
    pub outputs: Option<u64>,
}

impl Terms {
    /// Every term known and summed, or the name of the first unknown term.
    pub fn total(self) -> Result<u64, &'static str> {
        let mut sum = 0u64;
        for (value, name) in [
            (self.weights, "weights"),
            (self.graph_state, "graph_state"),
            (self.scratch, "scratch"),
            (self.read_ahead, "read_ahead"),
            (self.outputs, "outputs"),
        ] {
            match value {
                Some(bytes) => sum = sum.saturating_add(bytes),
                None => return Err(name),
            }
        }
        Ok(sum)
    }

    /// The term at which the running sum first exceeds `budget`: the limiting
    /// term in P3.2a declaration order, or the last term when only the total
    /// is known to exceed.
    pub fn limiting(self, budget: u64) -> &'static str {
        let mut sum = 0u64;
        let mut last = "outputs";
        for (value, name) in [
            (self.weights, "weights"),
            (self.graph_state, "graph_state"),
            (self.scratch, "scratch"),
            (self.read_ahead, "read_ahead"),
            (self.outputs, "outputs"),
        ] {
            last = name;
            sum = sum.saturating_add(value.unwrap_or(0));
            if sum > budget {
                return name;
            }
        }
        last
    }

    /// Every term known as the same byte figure.
    pub fn uniform(bytes: u64) -> Self {
        Self {
            weights: Some(bytes),
            graph_state: Some(bytes),
            scratch: Some(bytes),
            read_ahead: Some(bytes),
            outputs: Some(bytes),
        }
    }
}

/// A declared pack and its physical resident weight bytes. Beyond-memory packs
/// are declared here so admission can refuse them before any allocation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pack {
    pub id: &'static str,
    pub resident_bytes: u64,
}

/// Flash-Next mixed-type 3-shard set: the 94.53 GB class figure recorded in
/// `docs/review-2026/README.md` (GB = 10^9 there; a class figure, not a
/// byte-exact manifest sum).
pub const FLASH_NEXT: Pack = Pack {
    id: "qwen3.8-flash-next",
    resident_bytes: 94_530_000_000,
};

/// The second Flash-Next 3-shard set: the 93.94 GB class figure from the same
/// record.
pub const FLASH_NEXT_ALT: Pack = Pack {
    id: "qwen3.8-flash-next-alt",
    resident_bytes: 93_940_000_000,
};

/// DeepSeek-V4.1-Flash 3-shard set: the corrected shard sum 116,838,698,912 B
/// (`docs/review-2026/README.md`, labelled 116.84 GB).
pub const DEEPSEEK_FLASH: Pack = Pack {
    id: "deepseek-v4.1-flash",
    resident_bytes: 116_838_698_912,
};

/// One request's declared run demand at one declared step, per tier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Demand {
    /// Declared step name carried into every refusal message.
    pub step: &'static str,
    pub gpu: Terms,
    pub ram: Terms,
    pub ssd: Terms,
    /// Declared pack identity for the beyond-memory policy check.
    pub pack: Option<Pack>,
}

impl Demand {
    /// The declared demand of the serial answer-only surface at its decode
    /// step, at the default CPU context. Every figure is a labelled declared
    /// bound taken from a named surface constant, not a measurement
    /// (product-measurement-12).
    pub fn serial() -> Self {
        Self::for_context(super::DEFAULT_CONTEXT)
    }

    /// The declared demand for a listener whose served context is `context`
    /// positions: weights 0 (the prepared model is committed at startup, not
    /// per request); graph_state 1 KiB per position; scratch and outputs the
    /// context-derived body and output bounds (context × MAX_TOKEN_BYTES);
    /// read_ahead 4 MiB (DEFAULT_WINDOW_BYTES). Every term is a declared bound.
    pub fn for_context(context: usize) -> Self {
        Self {
            step: "decode",
            gpu: Terms::uniform(0),
            ram: Terms {
                weights: Some(0),
                graph_state: Some((context << 10) as u64),
                scratch: Some((context * super::MAX_TOKEN_BYTES) as u64),
                read_ahead: Some(4 << 20),
                outputs: Some((context * super::MAX_TOKEN_BYTES) as u64),
            },
            ssd: Terms::uniform(0),
            pack: None,
        }
    }

    fn terms(self, tier: Tier) -> Terms {
        match tier {
            Tier::Gpu => self.gpu,
            Tier::Ram => self.ram,
            Tier::Ssd => self.ssd,
        }
    }
}

/// The documented reject classes, never interchanged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RejectClass {
    /// 429, the documented retryable overload class (`queue_full`,
    /// `capacity_contention`): the identical request can succeed later.
    Retryable(&'static str),
    /// 400, the unsupported class: final, never queued, never retryable.
    Unsupported(&'static str),
}

/// One refusal of admission, with the stable response class.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rejection {
    pub class: RejectClass,
    pub message: String,
}

impl Rejection {
    fn retryable_error(code: &'static str, message: String) -> Self {
        Self {
            class: RejectClass::Retryable(code),
            message,
        }
    }

    fn unsupported(code: &'static str, message: String) -> Self {
        Self {
            class: RejectClass::Unsupported(code),
            message,
        }
    }

    pub fn status(&self) -> u16 {
        match self.class {
            RejectClass::Retryable(_) => 429,
            RejectClass::Unsupported(_) => 400,
        }
    }

    pub fn code(&self) -> &'static str {
        match self.class {
            RejectClass::Retryable(code) | RejectClass::Unsupported(code) => code,
        }
    }

    pub fn retryable(&self) -> bool {
        matches!(self.class, RejectClass::Retryable(_))
    }
}

/// The declared admission bounds. Every bound is finite.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AdmissionLimits {
    /// In-flight sessions allowed at once.
    pub max_in_flight: usize,
    /// Requests allowed to wait for a slot before the next one is rejected
    /// with `queue_full`.
    pub max_queue: usize,
    /// Per-stream buffer bound in bytes, enforced where the surface holds
    /// streamed text (the held tool stream and the re-decoded text buffer).
    pub max_stream_buffer_bytes: usize,
    /// Per-tier usable bytes in `(gpu, ram, ssd)` order.
    pub budget: [u64; 3],
}

/// The per-stream buffer bound of the serial surface: a declared ceiling on
/// the generated text one stream may hold, independent of the request body
/// bound (which is now derived from the served context).
pub const MAX_STREAM_BUFFER: usize = 64 * 1024;

/// The declared RAM budget of the serial answer-only surface: a labelled
/// bound for the CPU oracle surface, not an observed capacity figure.
pub const SERIAL_RAM_BUDGET: u64 = 256 << 20;

impl AdmissionLimits {
    /// The serial answer-only surface: one in-flight session, no queue, and a
    /// per-tier budget only on the RAM tier the CPU oracle runs from.
    pub fn serial() -> Self {
        Self {
            max_in_flight: 1,
            max_queue: 0,
            max_stream_buffer_bytes: MAX_STREAM_BUFFER,
            budget: [0, SERIAL_RAM_BUDGET, 0],
        }
    }
}

/// The admission lifecycle counters. Every figure is observed at the gate.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counters {
    pub accepted: u64,
    pub queued: u64,
    pub rejected_queue_full: u64,
    pub rejected_capacity_contention: u64,
    pub rejected_unsupported_pack: u64,
    pub rejected_unknown_term: u64,
    pub rejected_over_budget: u64,
    pub completed: u64,
    pub in_flight: usize,
    pub queue_depth: usize,
    pub peak_in_flight: usize,
    pub peak_queue: usize,
    pub committed: [u64; 3],
}

impl Counters {
    fn rejected(&mut self, code: &'static str) {
        match code {
            "queue_full" => self.rejected_queue_full += 1,
            "capacity_contention" => self.rejected_capacity_contention += 1,
            "unsupported_pack" => self.rejected_unsupported_pack += 1,
            "unknown_demand_term" => self.rejected_unknown_term += 1,
            _ => self.rejected_over_budget += 1,
        }
    }
}

/// The pure capacity decision at one instant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Accept,
    Queue,
    Reject,
}

struct State {
    in_flight: usize,
    waiting: usize,
    next_ticket: u64,
    serving: u64,
    committed: [u64; 3],
    counters: Counters,
}

/// The bounded admission gate. See the module docs for the contract.
pub struct Admission {
    limits: AdmissionLimits,
    state: Mutex<State>,
    ready: Condvar,
}

/// One admitted request's slot. Released on drop, which returns the held
/// per-tier bytes and wakes the next queued request in fairness order.
pub struct Permit<'a> {
    gate: &'a Admission,
    totals: [u64; 3],
}

impl std::fmt::Debug for Permit<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Permit")
            .field("totals", &self.totals)
            .finish()
    }
}

impl Permit<'_> {
    /// The per-tier physical resident bytes this permit holds.
    pub fn totals(&self) -> [u64; 3] {
        self.totals
    }
}

impl Drop for Permit<'_> {
    fn drop(&mut self) {
        let mut state = self.gate.state.lock().unwrap();
        for tier in 0..3 {
            state.committed[tier] = state.committed[tier].saturating_sub(self.totals[tier]);
        }
        state.in_flight = state.in_flight.saturating_sub(1);
        state.counters.in_flight = state.in_flight;
        state.counters.completed += 1;
        drop(state);
        self.gate.ready.notify_all();
    }
}

impl Admission {
    pub fn new(limits: AdmissionLimits) -> Self {
        Self {
            limits,
            state: Mutex::new(State {
                in_flight: 0,
                waiting: 0,
                next_ticket: 0,
                serving: 0,
                committed: [0; 3],
                counters: Counters::default(),
            }),
            ready: Condvar::new(),
        }
    }

    pub fn limits(&self) -> &AdmissionLimits {
        &self.limits
    }

    pub fn counters(&self) -> Counters {
        self.state.lock().unwrap().counters
    }

    /// The capacity decision at this instant, under the fairness rule that a
    /// queued waiter is never barged past: a free slot is offered to the queue
    /// head first.
    pub fn decide(&self) -> Decision {
        let state = self.state.lock().unwrap();
        if state.in_flight < self.limits.max_in_flight && state.waiting == 0 {
            Decision::Accept
        } else if state.waiting < self.limits.max_queue {
            Decision::Queue
        } else {
            Decision::Reject
        }
    }

    /// The P3.2a closure (product-measurement-03): every demand term known and
    /// the demand alone fitting its tier budget, or the refusal names the tier,
    /// the step and the limiting term. Nothing is allocated either way.
    pub fn close(&self, demand: &Demand) -> Result<[u64; 3], Rejection> {
        let mut totals = [0u64; 3];
        for tier in Tier::ALL {
            match demand.terms(tier).total() {
                Ok(total) => totals[tier.index()] = total,
                Err(term) => {
                    return Err(Rejection::unsupported(
                        "unknown_demand_term",
                        format!(
                            "unknown demand term `{term}` on the {} tier at step `{}`; admission refuses before allocation",
                            tier.name(),
                            demand.step
                        ),
                    ));
                }
            }
        }
        // Beyond-memory policy (product-loopback-03): the reviewed Flash-Next
        // and DeepSeek packs are refused under policy, never attempted, never
        // queued, before any allocation.
        if let Some(pack) = demand.pack {
            let weight_tiers = self.limits.budget[Tier::Gpu.index()]
                .saturating_add(self.limits.budget[Tier::Ram.index()]);
            if pack.resident_bytes > weight_tiers {
                return Err(Rejection::unsupported(
                    "unsupported_pack",
                    format!(
                        "pack `{}` declares {} physical resident weight bytes and is beyond the {}-byte weight tier budget; refused before allocation",
                        pack.id, pack.resident_bytes, weight_tiers
                    ),
                ));
            }
        }
        for tier in Tier::ALL {
            let budget = self.limits.budget[tier.index()];
            if totals[tier.index()] > budget {
                let limiting = demand.terms(tier).limiting(budget);
                return Err(Rejection::unsupported(
                    "over_budget",
                    format!(
                        "demand exceeds the {} budget at step `{}`: {} bytes over the {}-byte budget, limiting term `{}`; refused before allocation",
                        tier.name(),
                        demand.step,
                        totals[tier.index()],
                        budget,
                        limiting
                    ),
                ));
            }
        }
        Ok(totals)
    }

    /// Decide for one request and hold its slot until the permit drops.
    ///
    /// Order: the P3.2a closure first (final classes, nothing allocated), then
    /// the capacity decision (accept or queue in FIFO order), then the
    /// per-tier contention check at the slot (the retryable class).
    pub fn admit(&self, demand: &Demand) -> Result<Permit<'_>, Rejection> {
        let totals = match self.close(demand) {
            Ok(totals) => totals,
            Err(rejection) => {
                // Every final-class refusal is counted at the gate, so the
                // whole admission lifecycle (accepted, queued, every reject
                // class, completed) is observable.
                self.state
                    .lock()
                    .unwrap()
                    .counters
                    .rejected(rejection.code());
                return Err(rejection);
            }
        };
        let mut state = self.state.lock().unwrap();
        let ticket = if state.in_flight < self.limits.max_in_flight && state.waiting == 0 {
            None
        } else {
            if state.waiting >= self.limits.max_queue {
                state.counters.rejected("queue_full");
                return Err(Rejection::retryable_error(
                    "queue_full",
                    format!(
                        "the admission queue is full ({} waiting); the identical request can succeed later",
                        self.limits.max_queue
                    ),
                ));
            }
            let ticket = state.next_ticket;
            state.next_ticket += 1;
            state.waiting += 1;
            state.counters.queued += 1;
            state.counters.queue_depth = state.waiting;
            state.counters.peak_queue = state.counters.peak_queue.max(state.waiting);
            Some(ticket)
        };
        if let Some(ticket) = ticket {
            loop {
                state = self.ready.wait(state).unwrap();
                if state.serving == ticket && state.in_flight < self.limits.max_in_flight {
                    break;
                }
            }
            // The turn is consumed whether this request is admitted or
            // rejected at it, so the next waiter is never stranded.
            state.serving += 1;
            state.waiting -= 1;
            state.counters.queue_depth = state.waiting;
            self.ready.notify_all();
        }
        for tier in Tier::ALL {
            let index = tier.index();
            if state.committed[index].saturating_add(totals[index]) > self.limits.budget[index] {
                state.counters.rejected("capacity_contention");
                return Err(Rejection::retryable_error(
                    "capacity_contention",
                    format!(
                        "in-flight demand leaves no room on the {} tier at step `{}`; the identical request can succeed later",
                        tier.name(),
                        demand.step
                    ),
                ));
            }
        }
        state.in_flight += 1;
        for tier in 0..3 {
            state.committed[tier] += totals[tier];
        }
        state.counters.accepted += 1;
        state.counters.in_flight = state.in_flight;
        state.counters.committed = state.committed;
        state.counters.peak_in_flight = state.counters.peak_in_flight.max(state.in_flight);
        Ok(Permit { gate: self, totals })
    }
}

impl super::LoopbackChat {
    /// Bind the loopback listener with explicit admission bounds and one
    /// declared demand. The demand is labelled declared input, never an
    /// observed capacity figure.
    pub fn bind_admission(
        port: u16,
        model: &'static str,
        limits: AdmissionLimits,
        demand: Demand,
    ) -> std::io::Result<Self> {
        let mut server = Self::bind_named(port, model)?;
        server.admission = Admission::new(limits);
        server.demand = demand;
        Ok(server)
    }

    /// The gate this listener admits through.
    pub fn admission(&self) -> &Admission {
        &self.admission
    }

    /// The declared demand every admission closes against.
    pub fn demand(&self) -> &Demand {
        &self.demand
    }

    /// Try to admit one request. On rejection the caller records the terminal
    /// and answers with the rejection's stable class; the returned permit
    /// releases the slot and its bytes when the request finishes.
    pub fn try_admit(
        &self,
        life: &mut super::Lifecycle,
    ) -> Result<Permit<'_>, super::JsonResponse> {
        match self.admission.admit(&self.demand) {
            Ok(permit) => Ok(permit),
            Err(rejection) => {
                life.terminate(super::Terminal::Rejected(rejection.status()));
                Err(super::error(
                    rejection.status(),
                    "invalid_request_error",
                    rejection.code(),
                    &rejection.message,
                ))
            }
        }
    }
}
