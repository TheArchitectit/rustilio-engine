// spec: minicpm5-packed-moe-03
//! The pinned MiniCPM5 publisher identity, split out of `minicpm5_graph.rs` so
//! the graph module stays inside its size ceiling.
//!
//! This is a move, not a rewrite: the pin, the measurement and the refusal are
//! the ones the served graph binds against. `minicpm5_graph` re-exports every
//! name here, so `minicpm5_graph::Identity` and `minicpm5_graph::PACK_BYTES`
//! keep working.
use crate::{Error, Result};

/// Bytes of the pinned publisher artifact (`MiniCPM5-15B-A2.5B-Q4_K_M.gguf`).
pub const PACK_BYTES: u64 = 9_115_883_936;
/// LFS SHA-256 of the pinned publisher artifact, from the PT-0022 evidence.
pub const PACK_SHA256: &str = "658e7b698a9ad0a7bd061b9a676a48c5c6acc0cf8bb98e327d6b3c8b306cf523";
/// Publisher repository commit the pack was pinned at (PT-0022 evidence).
pub const REPOSITORY_COMMIT: &str = "b88a7997e986940c7c55bb6f584ff73d2322ae66";

fn bad(message: impl std::fmt::Display) -> Error {
    Error::Backend(format!("MiniCPM5 graph: {message}"))
}

/// The measured identity of one publisher artifact: byte count and whole-file
/// SHA-256. A graph binds only after this record matches the pinned PT-0022 one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identity {
    pub bytes: u64,
    pub sha256: String,
}

impl Identity {
    /// Stream the artifact once and record its byte count and SHA-256. Nothing is
    /// read into memory beyond one chunk, so the 9.1 GB pack never has to fit.
    pub fn measure(path: &std::path::Path) -> Result<Self> {
        use sha2::{Digest, Sha256};
        use std::io::Read;
        let file = std::fs::File::open(path)
            .map_err(|e| bad(format_args!("cannot open the pinned pack: {e}")))?;
        let bytes = file
            .metadata()
            .map_err(|e| bad(format_args!("cannot stat the pinned pack: {e}")))?
            .len();
        let mut reader = std::io::BufReader::with_capacity(1 << 20, file);
        let mut hasher = Sha256::new();
        let mut chunk = vec![0u8; 1 << 20];
        loop {
            let read = reader
                .read(&mut chunk)
                .map_err(|e| bad(format_args!("cannot read the pinned pack: {e}")))?;
            if read == 0 {
                break;
            }
            hasher.update(&chunk[..read]);
        }
        let sha256 = format!("{:x}", hasher.finalize());
        Ok(Self { bytes, sha256 })
    }

    /// Refuse unless the measured identity is exactly the PT-0022 pin.
    pub fn require_pinned(self) -> Result<Self> {
        if self.bytes != PACK_BYTES {
            return Err(Error::Request(
                "MiniCPM5 pack byte count does not match the pinned publisher GGUF",
            ));
        }
        if self.sha256 != PACK_SHA256 {
            return Err(Error::Request(
                "MiniCPM5 pack SHA-256 does not match the pinned publisher GGUF",
            ));
        }
        Ok(self)
    }
}

/// Verify a pack path against the pinned identity before any graph binds.
pub fn verify_identity(path: &std::path::Path) -> Result<Identity> {
    Identity::measure(path)?.require_pinned()
}
