// spec: product-efficiency-14
//! The file-backed SSD tier behind the RAM cache.
use super::spill::{SpillSink, SpillStats, SpillStore};
use std::collections::BTreeMap;
use std::fs::{File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

/// The SSD tier behind the RAM cache. Entries are keyed by their artifact
/// start offset; a demotion writes the bytes once and a promotion consumes the
/// entry. `used` is live logical bytes, while `file_len` is the append-only
/// file's physical length. The file is compacted before a write would push
/// its physical length past the declared ceiling, so both stay bounded.
pub(super) struct SsdTier {
    store: SpillStore<File>,
    path: PathBuf,
    pub(super) ceiling: u64,
    pub(super) used: u64,
    file_len: u64,
    pub(super) entries: BTreeMap<u64, u64>,
    pub(super) discarded_ranges: u64,
    pub(super) discarded_bytes: u64,
    archived: SpillStats,
    #[cfg(test)]
    pub(super) fail_writes: bool,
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
            path: path.to_path_buf(),
            ceiling,
            used: 0,
            file_len: 0,
            entries: BTreeMap::new(),
            discarded_ranges: 0,
            discarded_bytes: 0,
            archived: SpillStats::default(),
            #[cfg(test)]
            fail_writes: false,
        })
    }

    fn key(start: u64) -> String {
        start.to_string()
    }

    pub(super) fn demote(&mut self, start: u64, bytes: &[u8]) -> io::Result<()> {
        let len = bytes.len() as u64;
        if self.used.saturating_add(len) > self.ceiling {
            return Err(io::Error::other("SSD tier is full"));
        }
        #[cfg(test)]
        if self.fail_writes {
            return Err(io::Error::other("injected SSD write failure"));
        }
        if self.file_len.saturating_add(len) > self.ceiling {
            self.compact()?;
        }
        if self.entries.contains_key(&start) {
            self.discard(start)?;
        }
        self.store
            .spill(&Self::key(start), len, bytes)
            .map_err(io::Error::other)?;
        self.entries.insert(start, len);
        self.used += len;
        self.file_len += len;
        Ok(())
    }

    /// The entry whose byte range covers `start..start+len`, if any.
    pub(super) fn covering_len(&self, start: u64, len: usize) -> Option<(u64, u64)> {
        let (entry_start, entry_len) = self.entries.range(..=start).next_back()?;
        (start - entry_start + len as u64 <= *entry_len).then_some((*entry_start, *entry_len))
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
        self.discarded_ranges += 1;
        self.discarded_bytes += len;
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

    pub(super) fn stats(&self) -> SpillStats {
        let current = self.store.stats();
        SpillStats {
            spilled_bytes: self.archived.spilled_bytes + current.spilled_bytes,
            reread_bytes: self.archived.reread_bytes + current.reread_bytes,
            spill_events: self.archived.spill_events + current.spill_events,
            reread_events: self.archived.reread_events + current.reread_events,
        }
    }

    /// Rewrite the live entries into a fresh file so the physical length
    /// returns to the logical occupancy. On any failure the old entries are
    /// re-appended to the old store, so the tier keeps serving them.
    fn compact(&mut self) -> io::Result<()> {
        if self.entries.is_empty() {
            let file = OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(true)
                .open(&self.path)?;
            let old = self.store.stats();
            self.archived.spilled_bytes += old.spilled_bytes;
            self.archived.reread_bytes += old.reread_bytes;
            self.archived.spill_events += old.spill_events;
            self.archived.reread_events += old.reread_events;
            self.store = SpillStore::new(file).map_err(io::Error::other)?;
            self.file_len = 0;
            return Ok(());
        }
        let keys: Vec<u64> = self.entries.keys().copied().collect();
        let mut saved = Vec::with_capacity(keys.len());
        for start in keys {
            match self.store.reread(&Self::key(start)) {
                Ok(bytes) => saved.push((start, bytes)),
                Err(error) => {
                    // Put back the entries already removed so the tier's map
                    // and store stay consistent; the artifact remains the
                    // source of truth either way.
                    for (saved_start, bytes) in &saved {
                        let _ =
                            self.store
                                .spill(&Self::key(*saved_start), bytes.len() as u64, bytes);
                    }
                    return Err(io::Error::other(error));
                }
            }
        }
        let saved_bytes: u64 = saved.iter().map(|(_, bytes)| bytes.len() as u64).sum();
        match self.write_compacted(&saved) {
            Ok(()) => {
                self.entries = saved
                    .iter()
                    .map(|(start, bytes)| (*start, bytes.len() as u64))
                    .collect();
                self.used = saved_bytes;
                self.file_len = saved_bytes;
                Ok(())
            }
            Err(error) => {
                // Restore the entries into the old append-only store. The
                // file grows on this error path, but the tier keeps its bytes.
                for (start, bytes) in &saved {
                    let len = bytes.len() as u64;
                    self.store
                        .spill(&Self::key(*start), len, bytes)
                        .map_err(io::Error::other)?;
                }
                self.entries = saved
                    .iter()
                    .map(|(start, bytes)| (*start, bytes.len() as u64))
                    .collect();
                self.used = saved_bytes;
                self.file_len = self.file_len.saturating_add(saved_bytes);
                Err(error)
            }
        }
    }

    fn write_compacted(&mut self, saved: &[(u64, Vec<u8>)]) -> io::Result<()> {
        let directory = self
            .path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos());
        let temporary = directory.join(format!(
            ".{}.{}.{}.compact",
            self.path
                .file_name()
                .map(|name| name.to_string_lossy())
                .unwrap_or_default(),
            std::process::id(),
            unique
        ));
        let result = (|| {
            let file = OpenOptions::new()
                .read(true)
                .write(true)
                .create_new(true)
                .open(&temporary)?;
            let mut store = SpillStore::new(file).map_err(io::Error::other)?;
            for (start, bytes) in saved {
                store
                    .spill(&Self::key(*start), bytes.len() as u64, bytes)
                    .map_err(io::Error::other)?;
            }
            std::fs::rename(&temporary, &self.path)?;
            // The writer's descriptor follows the renamed inode and its
            // entry map is the one just written, so keep it. The replaced
            // store's physical counters stay in the archive.
            let old = self.store.stats();
            self.archived.spilled_bytes += old.spilled_bytes;
            self.archived.reread_bytes += old.reread_bytes;
            self.archived.spill_events += old.spill_events;
            self.archived.reread_events += old.reread_events;
            self.store = store;
            Ok(())
        })();
        if result.is_err() {
            let _ = std::fs::remove_file(&temporary);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use crate::residency::{CachedReader, RangeCache};
    use std::cell::RefCell;
    use std::io::{Cursor, Read, Seek, SeekFrom};
    use std::rc::Rc;

    fn source(len: usize) -> Cursor<Vec<u8>> {
        Cursor::new((0..len).map(|i| (i % 251) as u8).collect())
    }

    #[test]
    fn an_injected_write_failure_keeps_the_range_resident() {
        let path = std::env::temp_dir().join(format!(
            "rustilio-ssd-fault-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let cache = Rc::new(RefCell::new(RangeCache::new(16, 16)));
        cache.borrow_mut().attach_ssd(&path, 1024).unwrap();
        cache.borrow_mut().fail_ssd_writes();
        let mut reader = CachedReader::new(source(64), cache.clone()).unwrap();
        reader.read_exact(&mut [0u8; 16]).unwrap();
        reader.seek(SeekFrom::Start(16)).unwrap();
        assert!(reader.read_exact(&mut [0u8; 16]).is_err());
        let stats = reader.stats();
        assert_eq!(stats.used_bytes, 16, "the refused range stays resident");
        assert_eq!(stats.ssd_used_bytes, 0);
        assert_eq!(
            stats.bytes_read, 16,
            "the second artifact read never happened"
        );
        let _ = std::fs::remove_file(&path);
    }
}
