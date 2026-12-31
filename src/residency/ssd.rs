//! The file-backed SSD tier behind the RAM cache.
use super::spill::{SpillSink, SpillStore};
use std::collections::BTreeMap;
use std::fs::{File, OpenOptions};
use std::io;
use std::path::Path;

/// The SSD tier behind the RAM cache. Entries are keyed by their artifact
/// start offset; a demotion writes the bytes once and a promotion consumes the
/// entry. `used` is tracked here because `SpillStore` also supports discard,
/// which is not a counted transfer.
pub(super) struct SsdTier {
    pub(super) store: SpillStore<File>,
    pub(super) ceiling: u64,
    pub(super) used: u64,
    pub(super) entries: BTreeMap<u64, u64>,
}

impl SsdTier {
    pub(super) fn open(path: &Path, ceiling: u64) -> io::Result<Self> {
        if ceiling == 0 {
            return Err(io::Error::other("SSD tier ceiling must be positive"));
        }
        if let Some(parent) = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        {
            std::fs::create_dir_all(parent)?;
        }
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(true)
            .open(path)?;
        let store = SpillStore::new(file).map_err(io::Error::other)?;
        Ok(Self {
            store,
            ceiling,
            used: 0,
            entries: BTreeMap::new(),
        })
    }

    pub(super) fn key(start: u64) -> String {
        start.to_string()
    }

    pub(super) fn demote(&mut self, start: u64, bytes: &[u8]) -> io::Result<()> {
        let len = bytes.len() as u64;
        if self.used.saturating_add(len) > self.ceiling {
            return Err(io::Error::other("SSD tier is full"));
        }
        if self.entries.contains_key(&start) {
            self.discard(start)?;
        }
        self.store
            .spill(&Self::key(start), len, bytes)
            .map_err(io::Error::other)?;
        self.entries.insert(start, len);
        self.used += len;
        Ok(())
    }

    /// The entry whose byte range covers `start..start+len`, if any.
    pub(super) fn covering(&self, start: u64, len: usize) -> Option<u64> {
        let (entry_start, entry_len) = self.entries.range(..=start).next_back()?;
        (start - entry_start + len as u64 <= *entry_len).then_some(*entry_start)
    }

    pub(super) fn promote(&mut self, start: u64) -> io::Result<Option<Vec<u8>>> {
        if !self.entries.contains_key(&start) {
            return Ok(None);
        }
        let bytes = self
            .store
            .reread(&Self::key(start))
            .map_err(io::Error::other)?;
        if let Some(len) = self.entries.remove(&start) {
            self.used = self.used.saturating_sub(len);
        }
        Ok(Some(bytes))
    }

    pub(super) fn discard(&mut self, start: u64) -> io::Result<()> {
        if !self.entries.contains_key(&start) {
            return Ok(());
        }
        let len = self
            .store
            .discard(&Self::key(start))
            .map_err(io::Error::other)?;
        self.entries.remove(&start);
        self.used = self.used.saturating_sub(len);
        Ok(())
    }

    pub(super) fn discard_overlapping(&mut self, start: u64, end: u64) -> io::Result<()> {
        let stale: Vec<u64> = self
            .entries
            .range(..end)
            .filter(|(entry_start, len)| **entry_start + **len > start)
            .map(|(entry_start, _)| *entry_start)
            .collect();
        for entry_start in stale {
            self.discard(entry_start)?;
        }
        Ok(())
    }
}
