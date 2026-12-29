// spec: product-efficiency-06
//! Spill tier transfers and accounting. Spilled and re-read bytes are counted
//! where the transfer happens, so a run's fallback figures reconcile with the
//! tier's own counters. A re-read moves the entry back (the spill tier no
//! longer holds those bytes); a discard drops an entry at teardown without
//! counting a transfer.

use std::collections::BTreeMap;
use std::fmt;
use std::io::{Read, Seek, SeekFrom, Write};

/// Spill and re-read accounting for one run. Every figure is a counted
/// transfer, never a derived estimate.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SpillStats {
    /// Bytes written to the spill tier.
    pub spilled_bytes: u64,
    /// Bytes read back from the spill tier.
    pub reread_bytes: u64,
    /// Completed writes to the spill tier.
    pub spill_events: u64,
    /// Completed reads back from the spill tier.
    pub reread_events: u64,
}

impl SpillStats {
    /// One line, stable key order, for the server log.
    pub fn line(&self) -> String {
        format!(
            "spill: spilled_bytes={} reread_bytes={} spill_events={} reread_events={}",
            self.spilled_bytes, self.reread_bytes, self.spill_events, self.reread_events
        )
    }
}

/// Failures of the spill tier. Every variant fails closed: a failed transfer
/// leaves the entry where it was and counts nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpillError {
    /// The segment already holds spilled bytes; a second spill is refused.
    DuplicateSegment { segment: String },
    /// The segment holds no spilled bytes to read or discard.
    UnknownSegment { segment: String },
    /// The bytes offered do not match the length the run declared.
    LengthMismatch {
        segment: String,
        expected: u64,
        actual: u64,
    },
    /// The backing sink failed. The detail never carries payload bytes.
    Io(String),
}

impl fmt::Display for SpillError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateSegment { segment } => {
                write!(f, "spill refused: {segment} already holds spilled bytes")
            }
            Self::UnknownSegment { segment } => {
                write!(f, "spill tier holds no bytes for {segment}")
            }
            Self::LengthMismatch {
                segment,
                expected,
                actual,
            } => write!(
                f,
                "spill length mismatch on {segment}: offered {actual} B, expected {expected} B"
            ),
            Self::Io(detail) => write!(f, "spill tier I/O failure: {detail}"),
        }
    }
}

impl std::error::Error for SpillError {}

/// The spill tier a run hands its bytes to. `spill` moves a segment's resident
/// bytes onto the tier and counts the transfer; `reread` moves them back and
/// consumes the entry; `discard` drops an entry at teardown without counting a
/// transfer. Implementations count every figure at the transfer itself.
pub trait SpillSink {
    /// Write `bytes` as the segment's spilled home and count the transfer. A
    /// byte count that disagrees with `declared` is refused with `LengthMismatch`
    /// before anything is written.
    fn spill(&mut self, segment: &str, declared: u64, bytes: &[u8]) -> Result<u64, SpillError>;
    /// Move the segment's spilled bytes back and count the transfer.
    fn reread(&mut self, segment: &str) -> Result<Vec<u8>, SpillError>;
    /// Drop the segment's spilled bytes at teardown; not a counted transfer.
    fn discard(&mut self, segment: &str) -> Result<u64, SpillError>;
    /// Whether the tier currently holds spilled bytes for the segment.
    fn contains(&self, segment: &str) -> bool;
    /// The length of the segment's spilled bytes, when present.
    fn spilled_len(&self, segment: &str) -> Option<u64>;
    /// This tier's cumulative transfer counters.
    fn stats(&self) -> SpillStats;
}

/// A spill tier over any `Write + Read + Seek` sink: a real file on the SSD
/// tier in the engine, a synthetic sink in tests. Entries are appended at the
/// sink's end offset and a re-read consumes its entry.
pub struct SpillStore<S> {
    sink: S,
    entries: BTreeMap<String, (u64, u64)>,
    next_offset: u64,
    stats: SpillStats,
}

impl<S: Write + Read + Seek> SpillStore<S> {
    /// A store over `sink`, appending at the sink's current end offset.
    pub fn new(mut sink: S) -> Result<Self, SpillError> {
        let next_offset = sink
            .seek(SeekFrom::End(0))
            .map_err(|error| SpillError::Io(error.to_string()))?;
        Ok(Self {
            sink,
            entries: BTreeMap::new(),
            next_offset,
            stats: SpillStats::default(),
        })
    }
}

impl<S: Write + Read + Seek> SpillSink for SpillStore<S> {
    fn spill(&mut self, segment: &str, declared: u64, bytes: &[u8]) -> Result<u64, SpillError> {
        if self.entries.contains_key(segment) {
            return Err(SpillError::DuplicateSegment {
                segment: segment.to_owned(),
            });
        }
        if bytes.len() as u64 != declared {
            return Err(SpillError::LengthMismatch {
                segment: segment.to_owned(),
                expected: declared,
                actual: bytes.len() as u64,
            });
        }
        let offset = self.next_offset;
        self.sink
            .seek(SeekFrom::Start(offset))
            .map_err(|error| SpillError::Io(error.to_string()))?;
        self.sink
            .write_all(bytes)
            .map_err(|error| SpillError::Io(error.to_string()))?;
        self.sink
            .flush()
            .map_err(|error| SpillError::Io(error.to_string()))?;
        self.next_offset = offset + bytes.len() as u64;
        self.entries
            .insert(segment.to_owned(), (offset, bytes.len() as u64));
        self.stats.spilled_bytes += bytes.len() as u64;
        self.stats.spill_events += 1;
        Ok(bytes.len() as u64)
    }

    fn reread(&mut self, segment: &str) -> Result<Vec<u8>, SpillError> {
        let Some(&(offset, len)) = self.entries.get(segment) else {
            return Err(SpillError::UnknownSegment {
                segment: segment.to_owned(),
            });
        };
        let mut buf = vec![0u8; len as usize];
        self.sink
            .seek(SeekFrom::Start(offset))
            .map_err(|error| SpillError::Io(error.to_string()))?;
        self.sink
            .read_exact(&mut buf)
            .map_err(|error| SpillError::Io(error.to_string()))?;
        self.entries.remove(segment);
        self.stats.reread_bytes += len;
        self.stats.reread_events += 1;
        Ok(buf)
    }

    fn discard(&mut self, segment: &str) -> Result<u64, SpillError> {
        let Some((_, len)) = self.entries.remove(segment) else {
            return Err(SpillError::UnknownSegment {
                segment: segment.to_owned(),
            });
        };
        Ok(len)
    }

    fn contains(&self, segment: &str) -> bool {
        self.entries.contains_key(segment)
    }

    fn spilled_len(&self, segment: &str) -> Option<u64> {
        self.entries.get(segment).map(|(_, len)| *len)
    }

    fn stats(&self) -> SpillStats {
        self.stats
    }
}
