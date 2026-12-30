//! Verified-read binding for the packed artifact factory (AUD-03).
//!
//! `DigestTable` records one SHA-256 per `CHUNK_BYTES` chunk plus the
//! whole-file digest, computed once at startup by positional reads that never
//! disturb a cursor. `VerifiedPack` is a `Read + Seek` reader over the verified
//! inode: it re-hashes every chunk it serves from before copying the requested
//! bytes, so an in-place rewrite that the open-time metadata check cannot see
//! (mtime restored inside one timestamp tick) still fails closed with
//! `io::ErrorKind::InvalidData` rather than serving tampered bytes.

use crate::Error;
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::os::unix::fs::FileExt;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// Verification granule. A read re-hashes each covering chunk of this size.
const CHUNK_BYTES: usize = 1 << 20;

/// Process-cumulative bytes this reader served after re-hashing them.
///
/// A SHA-256 over every served weight byte lands inside prompt processing and
/// is invisible to the in-process harness, so the served row records it
/// (`verify_bytes`). The increment happens once per served chunk read, only
/// when the counters are compiled in; the served path is single-threaded, so a
/// snapshot before and after one request is that request's figure.
static VERIFIED_BYTES: AtomicU64 = AtomicU64::new(0);

/// Bytes `VerifiedPack` has re-hashed and served so far in this process. With
/// the counters compiled out this answers nothing, so callers report `-`.
pub fn verified_bytes() -> Option<u64> {
    crate::metrics::compiled().then(|| VERIFIED_BYTES.load(Ordering::Relaxed))
}

fn problem(error: io::Error) -> Error {
    Error::Backend(format!("verified pack: {error}"))
}

/// Startup digests over one packed artifact: one `[u8; 32]` per chunk plus the
/// whole-file digest. Built once; shared by every cursor through an `Arc`.
pub(crate) struct DigestTable {
    chunks: Vec<[u8; 32]>,
    len: u64,
    whole: [u8; 32],
}

impl DigestTable {
    /// Scan `file` without moving its cursor. `len` is the artifact length the
    /// caller authorized; every byte in `0..len` is hashed.
    pub(crate) fn scan(file: &mut File, len: u64) -> crate::Result<Self> {
        let chunk = CHUNK_BYTES as u64;
        if len / chunk >= usize::MAX as u64 {
            return Err(Error::Backend(
                "verified pack: artifact too large to index".into(),
            ));
        }
        let count = if len == 0 {
            0
        } else {
            ((len - 1) / chunk + 1) as usize
        };
        let mut chunks = Vec::with_capacity(count);
        let mut whole = Sha256::new();
        let mut buf = vec![0u8; CHUNK_BYTES];
        let mut offset = 0u64;
        for _ in 0..count {
            let n = (len - offset).min(chunk) as usize;
            file.read_exact_at(&mut buf[..n], offset).map_err(problem)?;
            chunks.push(Sha256::digest(&buf[..n]).into());
            whole.update(&buf[..n]);
            offset += n as u64;
        }
        Ok(Self {
            chunks,
            len,
            whole: whole.finalize().into(),
        })
    }

    /// The whole-file SHA-256 as lowercase hex, matching the pinned artifact id.
    pub(crate) fn whole_hex(&self) -> String {
        use std::fmt::Write;
        let mut out = String::with_capacity(64);
        for byte in self.whole {
            write!(out, "{byte:02x}").expect("writing to a String cannot fail");
        }
        out
    }

    pub(crate) fn len(&self) -> u64 {
        self.len
    }
}

/// A `Read + Seek` cursor over the verified inode. Every byte served has its
/// covering chunk re-hashed first; a mismatch is `InvalidData`.
pub(crate) struct VerifiedPack {
    fd: File,
    table: Arc<DigestTable>,
    pos: u64,
    scratch: Vec<u8>,
}

impl VerifiedPack {
    /// Reopen the retained handle through `/proc/self/fd` — a fresh open file
    /// description of the same inode — and confirm it still names the
    /// startup-recorded `dev`/`inode`. Reads then go through positional reads on
    /// `fd`.
    pub(crate) fn reopen(
        retained: &File,
        recorded: (u64, u64),
        table: Arc<DigestTable>,
    ) -> crate::Result<Self> {
        use std::os::fd::AsRawFd;
        use std::os::unix::fs::MetadataExt;
        let via = std::path::PathBuf::from(format!("/proc/self/fd/{}", retained.as_raw_fd()));
        let fd = File::open(&via).map_err(problem)?;
        let got = fd.metadata().map_err(problem)?;
        if recorded != (got.dev(), got.ino()) {
            return Err(Error::Backend(
                "verified pack: reopen no longer names the verified inode".into(),
            ));
        }
        if got.len() != table.len() {
            return Err(Error::Backend(
                "verified pack: reopened artifact length differs from the verified length".into(),
            ));
        }
        Ok(Self {
            fd,
            table,
            pos: 0,
            scratch: vec![0u8; CHUNK_BYTES],
        })
    }

    /// The underlying verified open file description. The cursor of this handle
    /// is never used by `Read`/`Seek` (those use positional reads and a private
    /// offset), so a caller may inspect it without disturbing a cursor.
    #[cfg(test)]
    pub(crate) fn file(&self) -> &File {
        &self.fd
    }
}

impl Read for VerifiedPack {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let len = self.table.len;
        if buf.is_empty() || self.pos >= len {
            return Ok(0);
        }
        let want = (len - self.pos).min(buf.len() as u64) as usize;
        let chunk = CHUNK_BYTES as u64;
        let first = self.pos / chunk;
        let last = (self.pos + want as u64 - 1) / chunk;
        let mut copied = 0usize;
        for index in first..=last {
            let start = index * chunk;
            let n = (len - start).min(chunk) as usize;
            self.fd.read_exact_at(&mut self.scratch[..n], start)?;
            let seen: [u8; 32] = Sha256::digest(&self.scratch[..n]).into();
            if seen != self.table.chunks[index as usize] {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "the verified artifact file changed",
                ));
            }
            let in_chunk = self.pos + copied as u64 - start;
            let take = (n as u64 - in_chunk).min((want - copied) as u64) as usize;
            let from = in_chunk as usize;
            buf[copied..copied + take].copy_from_slice(&self.scratch[from..from + take]);
            copied += take;
        }
        self.pos += copied as u64;
        if crate::metrics::compiled() {
            VERIFIED_BYTES.fetch_add(copied as u64, Ordering::Relaxed);
        }
        Ok(copied)
    }
}

impl Seek for VerifiedPack {
    fn seek(&mut self, from: SeekFrom) -> io::Result<u64> {
        let next = match from {
            SeekFrom::Start(n) => n,
            SeekFrom::Current(delta) => add_offset(self.pos, delta)?,
            SeekFrom::End(delta) => add_offset(self.table.len, delta)?,
        };
        self.pos = next;
        Ok(next)
    }
}

fn add_offset(base: u64, delta: i64) -> io::Result<u64> {
    let next = base as i128 + delta as i128;
    if next < 0 || next > u64::MAX as i128 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "seek to a negative or overflowing position",
        ));
    }
    Ok(next as u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn unique_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "rustilio-verified-pack-unit-{}-{}",
            std::process::id(),
            tag
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn content(len: usize) -> Vec<u8> {
        (0..len)
            .map(|i| (i.wrapping_mul(31) ^ 0x5a) as u8)
            .collect()
    }

    fn recorded(file: &std::fs::File) -> (u64, u64) {
        use std::os::unix::fs::MetadataExt;
        let meta = file.metadata().unwrap();
        (meta.dev(), meta.ino())
    }

    fn reopen(path: &std::path::Path, len: u64) -> (std::fs::File, VerifiedPack) {
        let mut retained = std::fs::File::open(path).unwrap();
        let table = Arc::new(DigestTable::scan(&mut retained, len).unwrap());
        let pack = VerifiedPack::reopen(&retained, recorded(&retained), table).unwrap();
        (retained, pack)
    }

    #[test]
    fn reopen_refuses_a_mismatched_recorded_identity() {
        let dir = unique_dir("identity");
        let path = dir.join("pack.bin");
        let bytes = content(32);
        std::fs::write(&path, &bytes).unwrap();

        let mut retained = std::fs::File::open(&path).unwrap();
        let table = Arc::new(DigestTable::scan(&mut retained, bytes.len() as u64).unwrap());
        let (dev, ino) = recorded(&retained);
        let err = match VerifiedPack::reopen(&retained, (dev, ino ^ 1), table) {
            Ok(_) => panic!("a mismatched recorded identity must be refused"),
            Err(err) => err,
        };
        assert!(
            format!("{err:?}").contains("no longer names the verified inode"),
            "{err:?}"
        );

        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn scan_hashes_and_read_seek_returns_exact_bytes() {
        let dir = unique_dir("scan");
        let path = dir.join("pack.bin");
        // Spans several chunks plus a partial tail.
        let bytes = content(2 * CHUNK_BYTES + 17);
        std::fs::write(&path, &bytes).unwrap();

        let mut retained = std::fs::File::open(&path).unwrap();
        let table = DigestTable::scan(&mut retained, bytes.len() as u64).unwrap();
        assert_eq!(table.len(), bytes.len() as u64);
        assert_eq!(
            table.whole_hex(),
            format!("{:x}", Sha256::digest(&bytes)),
            "scan must report the whole-file SHA-256"
        );
        drop(retained);

        let (_retained, mut pack) = reopen(&path, bytes.len() as u64);
        let mut all = Vec::new();
        pack.read_to_end(&mut all).unwrap();
        assert_eq!(all, bytes, "read must return exactly the scanned bytes");

        assert_eq!(pack.seek(SeekFrom::Start(5)).unwrap(), 5);
        let mut window = [0u8; 9];
        pack.read_exact(&mut window).unwrap();
        assert_eq!(
            &window[..],
            &bytes[5..14],
            "seek+read must honour the offset"
        );

        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn two_cursors_from_one_handle_read_independently() {
        let dir = unique_dir("cursors");
        let path = dir.join("pack.bin");
        let bytes = content(4096);
        std::fs::write(&path, &bytes).unwrap();

        let (retained, mut first) = reopen(&path, bytes.len() as u64);
        let mut second =
            VerifiedPack::reopen(&retained, recorded(&retained), first.table.clone()).unwrap();

        let mut a = [0u8; 4];
        first.read_exact(&mut a).unwrap();
        assert_eq!(&a, &bytes[..4]);

        second.seek(SeekFrom::Start(100)).unwrap();
        let mut b = [0u8; 4];
        second.read_exact(&mut b).unwrap();
        assert_eq!(&b, &bytes[100..104]);

        let mut c = [0u8; 4];
        first.read_exact(&mut c).unwrap();
        assert_eq!(
            &c,
            &bytes[4..8],
            "the second cursor must not move the first"
        );

        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn in_place_same_size_rewrite_fails_reads_closed() {
        let dir = unique_dir("rewrite");
        let path = dir.join("pack.bin");
        let bytes = content(64);
        std::fs::write(&path, &bytes).unwrap();

        let (_retained, mut pack) = reopen(&path, bytes.len() as u64);
        // Serve the pristine bytes once to prove the table matches.
        let mut head = [0u8; 8];
        pack.read_exact(&mut head).unwrap();
        assert_eq!(&head, &bytes[..8]);

        // Same-size, in-place rewrite: the inode and length are unchanged, so
        // only the served-byte hash can catch it. No clock assumption.
        {
            let mut w = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
            let mut tampered = bytes.clone();
            tampered[0] ^= 0xff;
            w.write_all(&tampered).unwrap();
        }

        pack.seek(SeekFrom::Start(0)).unwrap();
        let err = pack
            .read_exact(&mut head)
            .expect_err("tampered bytes must be refused");
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidData, "{err:?}");

        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn read_at_and_past_end_returns_zero_and_seek_past_end_is_allowed() {
        let dir = unique_dir("eof");
        let path = dir.join("pack.bin");
        let bytes = content(10);
        std::fs::write(&path, &bytes).unwrap();

        let (_retained, mut pack) = reopen(&path, bytes.len() as u64);
        assert_eq!(pack.seek(SeekFrom::End(0)).unwrap(), 10);
        let mut at_end = [0u8; 4];
        assert_eq!(pack.read(&mut at_end).unwrap(), 0, "at end reads nothing");

        assert_eq!(
            pack.seek(SeekFrom::Start(50)).unwrap(),
            50,
            "seeking past end is allowed"
        );
        assert_eq!(pack.read(&mut at_end).unwrap(), 0, "past end reads nothing");

        std::fs::remove_dir_all(&dir).unwrap();
    }
}
