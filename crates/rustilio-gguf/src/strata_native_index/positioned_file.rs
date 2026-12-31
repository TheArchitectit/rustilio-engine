//! Opt-in Unix positioned file I/O for the existing native reader.

use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    os::unix::fs::FileExt,
};

use super::{NativeStaticCacheStats, NativeTensorReader, StaticReadCache};
use crate::Result;

/// Immutable native model source with a private logical cursor. Reads use
/// Unix file offsets without moving the original file description's cursor.
/// There is no prefetch. Use `NativeTensorReader::open_positioned` to open it.
pub struct NativePositionedFile {
    file: File,
    position: u64,
}

impl NativePositionedFile {
    /// Recover the original file. This adapter never advanced its cursor.
    pub fn into_file(self) -> File {
        self.file
    }
}

impl Read for NativePositionedFile {
    fn read(&mut self, raw: &mut [u8]) -> io::Result<usize> {
        let n = self.file.read_at(raw, self.position)?;
        self.position = self
            .position
            .checked_add(n as u64)
            .ok_or(io::ErrorKind::InvalidInput)?;
        Ok(n)
    }
}

impl Seek for NativePositionedFile {
    fn seek(&mut self, from: SeekFrom) -> io::Result<u64> {
        let position = match from {
            SeekFrom::Start(n) => Some(n),
            SeekFrom::Current(delta) => self.position.checked_add_signed(delta),
            SeekFrom::End(delta) => self.file.metadata()?.len().checked_add_signed(delta),
        }
        .ok_or(io::ErrorKind::InvalidInput)?;
        self.position = position;
        Ok(position)
    }
}

impl NativeTensorReader<NativePositionedFile> {
    /// Open one immutable Unix file through the same index, bounds, and
    /// engine as `open`. Metadata and model reads preserve the underlying
    /// file description's cursor, including through cloned file handles.
    pub fn open_positioned(file: File) -> Result<Self> {
        Self::open(NativePositionedFile { file, position: 0 })
    }

    /// Optional reader-local retained payload; identical rules to file mode.
    /// Zero disables retention. This does not bound system memory or RSS.
    pub fn with_native_static_cache(mut self, max_payload_bytes: usize) -> Result<Self> {
        self.set_static_cache_limit(max_payload_bytes)?;
        Ok(self)
    }

    /// Reader-local counters; `None` means retention is disabled.
    pub fn native_static_cache_stats(&self) -> Option<NativeStaticCacheStats> {
        self.static_read_cache.as_ref().map(StaticReadCache::stats)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn positioned_file_exact_reads_and_failed_seeks_do_not_move_descriptor_cursor() {
        let mut file = tempfile::tempfile().unwrap();
        file.write_all(b"abcdef").unwrap();
        file.seek(SeekFrom::Start(3)).unwrap();
        let mut observer = file.try_clone().unwrap();
        let mut source = NativePositionedFile { file, position: 0 };
        let mut bytes = [0; 2];
        source.read_exact(&mut bytes).unwrap();
        assert_eq!(&bytes, b"ab");
        assert_eq!(observer.stream_position().unwrap(), 3);
        assert!(source.seek(SeekFrom::Current(-3)).is_err());
        assert_eq!(source.stream_position().unwrap(), 2);
        assert_eq!(source.seek(SeekFrom::End(-1)).unwrap(), 5);
        assert_eq!(
            source.read_exact(&mut bytes).unwrap_err().kind(),
            io::ErrorKind::UnexpectedEof
        );
        assert_eq!(source.stream_position().unwrap(), 6);
        assert_eq!(observer.stream_position().unwrap(), 3);
        assert_eq!(source.into_file().stream_position().unwrap(), 3);
    }
}
