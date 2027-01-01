// spec: recover-packed-dense-02
//! Async-ring scheduler skeleton over an in-memory chunk source.
//!
//! A packed dense engine streams chunks through a small ring of staging slots:
//! the host fills a slot, a consumer takes it, and the slot returns to the ring
//! only after its result has been collected. The hardware form of that pipeline
//! pins the staging memory and lets copies and compute overlap across streams
//! (queue item H5 on build-host). This module is the ordering half only. It proves
//! the slot state machine, the bounded occupancy and the in-order return of
//! out-of-order completions on a CPU against an in-memory source. It never opens
//! a device, a driver, a file or a thread.
//!
//! # Lifecycle
//!
//! ```text
//! Free    --admit (copy one source chunk in)--> Filled
//! Filled  --dispatch (issue a ticket)---------> Running
//! Running --complete(ticket) (record digest)--> Complete
//! Complete--drain (in submission order)-------> Free
//! ```
//!
//! Only the head of the submission queue may drain, so a chunk whose work
//! finished early waits in its slot until every earlier chunk has been
//! collected. Emission order is therefore source order, independent of the order
//! in which completions arrive. That property, not speed, is what a hardware
//! ring must preserve, and it is checkable without a device because the caller
//! supplies the completion order.
//!
//! # What the skeleton does not do
//!
//! - **No pinning.** Slot buffers are ordinary heap `Vec<u8>`; `cudaHostAlloc`
//!   and the overlap measurement are H5/build-host work.
//! - **No asynchronous copy.** `admit` copies the chunk synchronously. A real
//!   ring adds a `Copying` state between `Free` and `Filled`; the rest of the
//!   state machine and every ordering rule stay as they are here.
//! - **No threading.** `admit`, `dispatch`, `complete` and `drain` are called
//!   from one thread. [`Stats`] counts events so a later hardware run can report
//!   occupancy, but nothing here measures wall clock.
//!
//! # Stale bytes
//!
//! A fill writes exactly the bytes of its chunk; when the last chunk is short,
//! bytes past its length keep whatever an earlier chunk left there. They are
//! never hashed: [`Emitted::bytes`] bounds every digest, and the tests check the
//! short final chunk against the reference hash of only its own bytes.

use crate::{Error, Result};
use std::collections::VecDeque;

/// Default ring depth: one slot in flight, one being refilled, one draining.
pub const DEFAULT_SLOTS: usize = 3;

/// Lifecycle of one ring slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotState {
    /// The slot may be filled.
    Free,
    /// A source chunk has been copied in and is waiting for a ticket.
    Filled,
    /// A ticket has been issued and the work is in flight.
    Running,
    /// The work finished and its digest is recorded, waiting for in-order drain.
    Complete,
}

/// Ring geometry. Both sizes are validated once, in [`Scheduler::new`].
#[derive(Clone, Copy, Debug)]
pub struct Config {
    /// Ring depth. Three covers fill, run and drain; deeper rings prefetch more
    /// at the cost of `slots * chunk_bytes` of staging memory.
    pub slots: usize,
    /// Bytes in one chunk; the ring copies at most this many per admit.
    pub chunk_bytes: usize,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            slots: DEFAULT_SLOTS,
            chunk_bytes: 4096,
        }
    }
}

impl Config {
    pub fn validate(&self) -> Result<()> {
        if self.slots == 0 {
            return Err(Error::Request("async ring needs at least one slot"));
        }
        if self.chunk_bytes == 0 {
            return Err(Error::Request(
                "async ring chunk width must be at least one byte",
            ));
        }
        Ok(())
    }
}

/// One chunk returned to the caller, in source order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Emitted {
    /// Source chunk index, counting from zero.
    pub chunk: usize,
    /// Bytes actually hashed; shorter than `chunk_bytes` only for the last one.
    pub bytes: usize,
    /// [`digest`] of exactly those bytes.
    pub digest: u64,
}

/// Event counts. Deterministic for a given completion schedule; no timing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub admitted: u64,
    pub dispatched: u64,
    pub completed: u64,
    pub emitted: u64,
    /// Largest number of slots holding an undrained chunk.
    pub max_outstanding: usize,
    /// Largest number of chunks simultaneously in flight.
    pub max_running: usize,
}

/// FNV-1a 64 over one chunk. Self-contained so the skeleton adds no dependency
/// and a harness can recompute the same value independently.
pub fn digest(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// Where chunks come from. Only the in-memory form ships here; a later item can
/// add a file-backed source without touching the ring.
pub trait ChunkSource {
    /// Fixed width the source hands out, except for a possibly short last chunk.
    fn chunk_bytes(&self) -> usize;
    /// Total chunks, including the short last one.
    fn chunk_count(&self) -> usize;
    /// Copy chunk `index` into the front of `dst` and return how many bytes were
    /// written. `dst` is at least [`chunk_bytes`](Self::chunk_bytes) long.
    fn read_chunk(&self, index: usize, dst: &mut [u8]) -> Result<usize>;
}

/// The whole source in memory: no file, no map, no device.
#[derive(Clone, Debug)]
pub struct MemorySource {
    data: Vec<u8>,
    chunk_bytes: usize,
}

impl MemorySource {
    pub fn new(data: impl Into<Vec<u8>>, chunk_bytes: usize) -> Result<Self> {
        if chunk_bytes == 0 {
            return Err(Error::Request(
                "memory source chunk width must be at least one byte",
            ));
        }
        Ok(Self {
            data: data.into(),
            chunk_bytes,
        })
    }

    pub fn data(&self) -> &[u8] {
        &self.data
    }
}

impl ChunkSource for MemorySource {
    fn chunk_bytes(&self) -> usize {
        self.chunk_bytes
    }

    fn chunk_count(&self) -> usize {
        self.data.len().div_ceil(self.chunk_bytes)
    }

    fn read_chunk(&self, index: usize, dst: &mut [u8]) -> Result<usize> {
        if dst.len() < self.chunk_bytes {
            return Err(Error::Request("destination is smaller than one chunk"));
        }
        let start = index
            .checked_mul(self.chunk_bytes)
            .ok_or(Error::Request("chunk index overflows the address space"))?;
        let Some(tail) = self.data.get(start..) else {
            return Err(Error::Request("chunk index is past the end of the source"));
        };
        let len = tail.len().min(self.chunk_bytes);
        dst[..len].copy_from_slice(&tail[..len]);
        Ok(len)
    }
}

#[derive(Clone, Debug)]
struct Slot {
    buffer: Vec<u8>,
    state: SlotState,
    /// Source chunk held, valid only while `state != Free`.
    chunk: usize,
    /// Bytes of that chunk that were written and must be hashed.
    len: usize,
    /// Result recorded by `complete`, valid only while `state == Complete`.
    digest: u64,
}

/// Bounded staging ring with in-order emission of out-of-order completions.
pub struct Scheduler<S: ChunkSource> {
    source: S,
    slots: Vec<Slot>,
    /// Slots holding an undrained chunk, oldest chunk first.
    queue: VecDeque<usize>,
    /// Ticket index to live slot. A completed ticket is retired to `None`.
    tickets: Vec<Option<usize>>,
    next_chunk: usize,
    stats: Stats,
}

impl<S: ChunkSource> Scheduler<S> {
    pub fn new(source: S, config: Config) -> Result<Self> {
        config.validate()?;
        if source.chunk_bytes() != config.chunk_bytes {
            return Err(Error::Request(
                "source chunk width must equal the ring chunk width",
            ));
        }
        let slots = (0..config.slots)
            .map(|_| Slot {
                buffer: vec![0u8; config.chunk_bytes],
                state: SlotState::Free,
                chunk: 0,
                len: 0,
                digest: 0,
            })
            .collect();
        Ok(Self {
            source,
            slots,
            queue: VecDeque::new(),
            tickets: Vec::new(),
            next_chunk: 0,
            stats: Stats::default(),
        })
    }

    pub fn chunk_bytes(&self) -> usize {
        self.source.chunk_bytes()
    }

    pub fn chunk_count(&self) -> usize {
        self.source.chunk_count()
    }

    pub fn slot_count(&self) -> usize {
        self.slots.len()
    }

    /// Slots holding an undrained chunk (filled, running or complete).
    pub fn outstanding(&self) -> usize {
        self.queue.len()
    }

    pub fn slot_state(&self, slot: usize) -> Result<SlotState> {
        self.slots
            .get(slot)
            .map(|slot| slot.state)
            .ok_or(Error::Request("slot index is outside the ring"))
    }

    /// The chunk a live ticket refers to; an error once it has completed.
    pub fn ticket_chunk(&self, ticket: u64) -> Result<usize> {
        let index = usize::try_from(ticket)
            .map_err(|_| Error::Request("ticket does not fit this platform"))?;
        let Some(Some(slot)) = self.tickets.get(index).copied() else {
            return Err(Error::Request("ticket is not outstanding"));
        };
        Ok(self.slots[slot].chunk)
    }

    pub fn stats(&self) -> Stats {
        self.stats
    }

    /// True once every source chunk has been drained.
    pub fn is_done(&self) -> bool {
        self.next_chunk == self.source.chunk_count() && self.queue.is_empty()
    }

    /// Copy the next source chunk into a free slot. `Ok(None)` means the ring is
    /// full (backpressure) or the source is exhausted, not that anything failed.
    pub fn admit(&mut self) -> Result<Option<usize>> {
        if self.next_chunk == self.source.chunk_count() {
            return Ok(None);
        }
        let Some(slot) = self
            .slots
            .iter()
            .position(|slot| slot.state == SlotState::Free)
        else {
            return Ok(None);
        };
        let chunk = self.next_chunk;
        let dst = &mut self.slots[slot].buffer;
        let len = self.source.read_chunk(chunk, dst)?;
        if len > dst.len() {
            return Err(Error::Request(
                "source reported more bytes than a slot holds",
            ));
        }
        let entry = &mut self.slots[slot];
        entry.state = SlotState::Filled;
        entry.chunk = chunk;
        entry.len = len;
        entry.digest = 0;
        self.queue.push_back(slot);
        self.next_chunk += 1;
        self.stats.admitted += 1;
        self.stats.max_outstanding = self.stats.max_outstanding.max(self.queue.len());
        Ok(Some(slot))
    }

    /// Issue a ticket for the oldest filled chunk. `None` when nothing is filled.
    /// Tickets are issued in chunk order, which is what lets the queue be a
    /// plain FIFO of slots rather than a priority queue.
    pub fn dispatch(&mut self) -> Option<u64> {
        let position = self
            .queue
            .iter()
            .position(|&slot| self.slots[slot].state == SlotState::Filled)?;
        let slot = self.queue[position];
        let ticket = self.tickets.len() as u64;
        self.tickets.push(Some(slot));
        self.slots[slot].state = SlotState::Running;
        self.stats.dispatched += 1;
        let running = self
            .slots
            .iter()
            .filter(|slot| slot.state == SlotState::Running)
            .count();
        self.stats.max_running = self.stats.max_running.max(running);
        Some(ticket)
    }

    /// Record the result for a live ticket. Retires the ticket, so a second
    /// completion of the same ticket is an error rather than a silent no-op.
    pub fn complete(&mut self, ticket: u64) -> Result<()> {
        let index = usize::try_from(ticket)
            .map_err(|_| Error::Request("ticket does not fit this platform"))?;
        let slot = match self.tickets.get(index).copied() {
            None => {
                return Err(Error::Request(
                    "completion names a ticket the ring never issued",
                ));
            }
            Some(None) => {
                return Err(Error::Request(
                    "completion names a ticket that already completed",
                ));
            }
            Some(Some(slot)) => slot,
        };
        if self.slots[slot].state != SlotState::Running {
            return Err(Error::Request(
                "completion names a slot that is not running",
            ));
        }
        let entry = &mut self.slots[slot];
        entry.digest = digest(&entry.buffer[..entry.len]);
        entry.state = SlotState::Complete;
        self.tickets[index] = None;
        self.stats.completed += 1;
        Ok(())
    }

    /// Release every completed chunk at the head of the submission queue and
    /// return them in source order. Stops at the first unfinished chunk.
    pub fn drain(&mut self) -> Vec<Emitted> {
        let mut emitted = Vec::new();
        while let Some(&slot) = self.queue.front() {
            if self.slots[slot].state != SlotState::Complete {
                break;
            }
            self.queue.pop_front();
            let entry = &mut self.slots[slot];
            emitted.push(Emitted {
                chunk: entry.chunk,
                bytes: entry.len,
                digest: entry.digest,
            });
            // Reset everything the next fill or dispatch could otherwise read.
            entry.state = SlotState::Free;
            entry.chunk = 0;
            entry.len = 0;
            entry.digest = 0;
            self.stats.emitted += 1;
        }
        emitted
    }

    /// Admit until backpressure, then dispatch every filled slot. Returns the
    /// tickets issued by this call, oldest first.
    pub fn pump(&mut self) -> Result<Vec<u64>> {
        while self.admit()?.is_some() {}
        let mut tickets = Vec::new();
        while let Some(ticket) = self.dispatch() {
            tickets.push(ticket);
        }
        Ok(tickets)
    }
}
