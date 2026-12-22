//! Compact absolute GGUF range coverage for real Inkling tests.
use sha2::{Digest, Sha256};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::Path,
};

pub type Span = (u64, u64, usize, String);

pub struct Ranges {
    spans: Vec<Span>,
    payload: RefCell<File>,
}
impl Ranges {
    pub fn load(dir: &Path, spans: Vec<Span>, pins: &str) -> Self {
        let expected: BTreeMap<_, _> = pins
            .lines()
            .filter(|line| !line.starts_with('#') && !line.is_empty())
            .map(|line| {
                let mut p = line.split_ascii_whitespace();
                let a: u64 = p.next().unwrap().parse().unwrap();
                let n: u64 = p.next().unwrap().parse().unwrap();
                ((a, n), p.next().unwrap())
            })
            .collect();
        assert_eq!(expected.len(), spans.len());
        assert!(spans.windows(2).all(|w| w[0].0 + w[0].1 <= w[1].0));
        let mut payload = File::open(dir.join("ranges.bin")).unwrap();
        let length = payload.metadata().unwrap().len();
        assert_eq!(length, spans.iter().map(|s| s.1).sum::<u64>());
        let mut buf = vec![0_u8; 65_536];
        for (a, n, at, sha) in &spans {
            assert_eq!(expected[&(*a, *n)], sha);
            let offset = *at as u64;
            assert!(
                offset <= length && *n <= length - offset,
                "compact coverage outside proof store"
            );
            payload.seek(SeekFrom::Start(offset)).unwrap();
            let mut remaining = *n;
            let mut hash = Sha256::new();
            while remaining > 0 {
                let size = remaining.min(buf.len() as u64) as usize;
                payload.read_exact(&mut buf[..size]).unwrap();
                hash.update(&buf[..size]);
                remaining -= size as u64;
            }
            assert_eq!(*sha, format!("{:x}", hash.finalize()));
        }
        Self {
            spans,
            payload: RefCell::new(payload),
        }
    }
}

pub struct Pack<'a, const N: usize> {
    pub parts: [&'a Ranges; N],
    pub offset: u64,
    pub deny: Option<u64>,
}
impl<const N: usize> Seek for Pack<'_, N> {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        match pos {
            SeekFrom::Start(v) => {
                self.offset = v;
                Ok(v)
            }
            _ => Err(io::Error::other("only absolute seeks supported")),
        }
    }
}
impl<const N: usize> Read for Pack<'_, N> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        let start = self.offset;
        let end = start
            .checked_add(out.len() as u64)
            .ok_or_else(|| io::Error::other("proof read extent overflow"))?;
        if self.deny.is_some_and(|pos| pos >= start && pos < end) {
            return Err(io::Error::other(
                "deliberate final MLP convolution read failure",
            ));
        }
        for r in self.parts {
            if let Some((a, _, at, _)) = r
                .spans
                .iter()
                .find(|&&(a, n, ..)| a <= start && end <= a + n)
            {
                let offset = *at as u64 + (start - a);
                let mut payload = r.payload.borrow_mut();
                payload.seek(SeekFrom::Start(offset))?;
                payload.read_exact(out)?;
                self.offset = end;
                return Ok(out.len());
            }
        }
        Err(io::Error::other(
            "no exact provider range for this layer read",
        ))
    }
}
