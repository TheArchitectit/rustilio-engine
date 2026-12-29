// spec: product-efficiency-04, product-efficiency-05
//! The cache-backed `Read + Seek` view over an artifact.

use std::cell::RefCell;
use std::io::{self, Read, Seek, SeekFrom};
use std::rc::Rc;

use super::{CacheStats, RangeCache};

/// A `Read + Seek` view over an artifact that serves reads through the cache.
pub struct CachedReader<S: Read + Seek> {
    inner: S,
    pos: u64,
    len: u64,
    cache: Rc<RefCell<RangeCache>>,
}

impl<S: Read + Seek> CachedReader<S> {
    pub fn new(mut inner: S, cache: Rc<RefCell<RangeCache>>) -> io::Result<Self> {
        let len = inner.seek(SeekFrom::End(0))?;
        inner.seek(SeekFrom::Start(0))?;
        Ok(Self {
            inner,
            pos: 0,
            len,
            cache,
        })
    }

    pub fn stats(&self) -> CacheStats {
        self.cache.borrow().stats()
    }
}

impl<S: Read + Seek> Read for CachedReader<S> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        if self.pos >= self.len {
            return Ok(0);
        }
        let available = buf
            .len()
            .min(usize::try_from(self.len - self.pos).unwrap_or(usize::MAX));
        let served = self.cache.borrow_mut().read_through(
            &mut self.inner,
            self.pos,
            &mut buf[..available],
        )?;
        self.pos += served as u64;
        Ok(served)
    }
}

impl<S: Read + Seek> Seek for CachedReader<S> {
    fn seek(&mut self, from: SeekFrom) -> io::Result<u64> {
        let target = match from {
            SeekFrom::Start(offset) => offset as i128,
            SeekFrom::Current(delta) => self.pos as i128 + delta as i128,
            SeekFrom::End(delta) => self.len as i128 + delta as i128,
        };
        if target < 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "negative seek in the cached source",
            ));
        }
        self.pos = u64::try_from(target).unwrap_or(u64::MAX);
        Ok(self.pos)
    }
}
