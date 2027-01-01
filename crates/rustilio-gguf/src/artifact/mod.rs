// spec: product-core-02, product-core-03, product-core-04, product-core-05, product-evidence-04, product-evidence-09
//! Checked artifact lifecycle (P1.1).
//!
//! One owned file or shard set becomes a `CheckedArtifact`: an identity tuple
//! with a held descriptor, a joined tensor directory, per-tensor dtype/shape/
//! offset/span facts, declared component dependencies, and a complete-versus-
//! partial evidence label. GGUF and native adapters produce the same view; the
//! runtime only sees that view, never a container or family branch.
//!
//! Nothing here reads weight bytes for identity, shard joining, tensor truth or
//! evidence labelling: those use the held descriptor's metadata and the bounded
//! header. `HeldArtifact::measure_whole_file` streams the bytes explicitly, and
//! only for a candidate already labelled complete. `ArtifactStore::load` stages
//! payloads into unregistered storage and publishes only after every check.

use sha2::{Digest, Sha256};
use std::{
    cell::Cell,
    collections::{BTreeMap, BTreeSet},
    fmt,
    fs::File,
    io,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

pub mod gguf;
pub mod native;

pub use gguf::GgufAdapter;
pub use native::{NativeAdapter, NativeDirectory, NativeTensorDecl};

/// Largest header prefix an adapter may read for identity and tensor truth.
pub const MAX_HEADER_BYTES: usize = 32 * 1024 * 1024;
const HASH_CHUNK_BYTES: usize = 1 << 20;
const MAX_TENSOR_DIMS: u32 = 8;

// ---------------------------------------------------------------------------
// Typed failures
// ---------------------------------------------------------------------------

/// Typed ingest failure. Every variant names the fact that failed; no variant
/// silently clamps, reinterprets or dequantizes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IngestError {
    Io {
        op: &'static str,
        detail: String,
    },
    NotRegularFile,
    Container {
        detail: String,
    },
    Identity {
        field: IdentityField,
    },
    DigestOnPartial,
    ShardCount {
        declared: u32,
        observed: usize,
    },
    MissingShard {
        index: u32,
    },
    DuplicateShard {
        index: u32,
    },
    ShardIndexOutOfRange {
        index: u32,
        declared: u32,
    },
    DuplicateTensor {
        name: String,
        first_shard: u32,
        second_shard: u32,
    },
    ConflictingTensor {
        name: String,
        field: &'static str,
        first: String,
        second: String,
    },
    TensorTable {
        tensor: String,
        detail: &'static str,
    },
    UnsupportedDtype {
        tensor: String,
        dtype: String,
    },
    BindingContradiction {
        name: String,
        field: &'static str,
        declared: String,
        observed: String,
    },
    MissingComponents {
        components: Vec<String>,
    },
    UnprovenCompanion {
        detail: String,
    },
    NotBase {
        detail: String,
    },
    BudgetExceeded {
        budget: u64,
        required: u64,
    },
    AlreadyRegistered {
        name: String,
    },
    DigestUnmeasured {
        expected: String,
    },
    DigestMismatch {
        expected: String,
        measured: String,
    },
    Staging {
        tensor: String,
        detail: String,
    },
    Manifest {
        detail: String,
    },
}

/// Identity fields are checked in this order; the inode wins even when size and
/// both timestamps agree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdentityField {
    Device,
    Inode,
    Length,
    Modified,
    Changed,
    Digest,
}

impl fmt::Display for IdentityField {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(match self {
            Self::Device => "device",
            Self::Inode => "inode",
            Self::Length => "length",
            Self::Modified => "mtime",
            Self::Changed => "ctime",
            Self::Digest => "whole-file digest",
        })
    }
}

impl fmt::Display for IngestError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { op, detail } => write!(out, "artifact io during {op}: {detail}"),
            Self::NotRegularFile => out.write_str("artifact is not a regular file"),
            Self::Container { detail } => write!(out, "artifact container: {detail}"),
            Self::Identity { field } => write!(out, "artifact identity changed: {field}"),
            Self::DigestOnPartial => {
                out.write_str("whole-file digest refused: the candidate is not complete")
            }
            Self::ShardCount { declared, observed } => write!(
                out,
                "shard set declares {declared} shards but {observed} were offered"
            ),
            Self::MissingShard { index } => write!(out, "shard {index} is missing"),
            Self::DuplicateShard { index } => write!(out, "shard {index} is duplicated"),
            Self::ShardIndexOutOfRange { index, declared } => {
                write!(
                    out,
                    "shard index {index} is outside declared count {declared}"
                )
            }
            Self::DuplicateTensor {
                name,
                first_shard,
                second_shard,
            } => write!(
                out,
                "tensor {name} is declared twice (shards {first_shard} and {second_shard})"
            ),
            Self::ConflictingTensor {
                name,
                field,
                first,
                second,
            } => write!(
                out,
                "tensor {name} contradicts across shards: {field} {first} versus {second}"
            ),
            Self::TensorTable { tensor, detail } => {
                write!(out, "tensor {tensor} has an invalid table entry: {detail}")
            }
            Self::UnsupportedDtype { tensor, dtype } => {
                write!(out, "tensor {tensor} declares unsupported dtype {dtype}")
            }
            Self::BindingContradiction {
                name,
                field,
                declared,
                observed,
            } => write!(
                out,
                "binding declaration for {name} contradicts the tensor table: {field} is {declared} declared, {observed} observed"
            ),
            Self::MissingComponents { components } => write!(
                out,
                "required component(s) absent: {}",
                components.join(", ")
            ),
            Self::UnprovenCompanion { detail } => {
                write!(out, "companion is not proven against the base: {detail}")
            }
            Self::NotBase { detail } => write!(out, "artifact is not a complete base: {detail}"),
            Self::BudgetExceeded { budget, required } => {
                write!(out, "load budget {budget} B is below required {required} B")
            }
            Self::AlreadyRegistered { name } => {
                write!(out, "artifact {name} is already registered")
            }
            Self::DigestUnmeasured { expected } => write!(
                out,
                "expected whole-file digest {expected} cannot be checked: the held artifact has no measured digest"
            ),
            Self::DigestMismatch { expected, measured } => write!(
                out,
                "whole-file digest mismatch: expected {expected}, measured {measured}"
            ),
            Self::Staging { tensor, detail } => {
                write!(out, "staging tensor {tensor} failed: {detail}")
            }
            Self::Manifest { detail } => write!(out, "artifact manifest: {detail}"),
        }
    }
}

impl std::error::Error for IngestError {}

impl From<io::Error> for IngestError {
    fn from(error: io::Error) -> Self {
        Self::Io {
            op: "operate",
            detail: error.to_string(),
        }
    }
}

fn io_error(op: &'static str, error: io::Error) -> IngestError {
    IngestError::Io {
        op,
        detail: error.to_string(),
    }
}

// ---------------------------------------------------------------------------
// Identity and the held descriptor
// ---------------------------------------------------------------------------

/// One filesystem timestamp at full recorded precision.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Timestamp {
    pub seconds: i64,
    pub nanos: i64,
}

/// Whole-file digest state. `NotMeasured` is the honest sparse label; only a
/// completed full-file stream may set `WholeFile`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DigestState {
    NotMeasured,
    WholeFile([u8; 32]),
}

impl DigestState {
    pub fn hex(&self) -> Option<String> {
        match self {
            Self::NotMeasured => None,
            Self::WholeFile(digest) => Some(hex(digest)),
        }
    }
}

/// Evidence coverage of the bytes behind an identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Coverage {
    /// Only the header prefix was inspected; the weight body is unproven.
    SparseHeader,
    /// Every byte was streamed once to establish the whole-file digest.
    WholeFile,
}

/// `(dev, ino, len, mtime, ctime, whole-file SHA-256, coverage)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileIdentity {
    pub dev: u64,
    pub ino: u64,
    pub len: u64,
    pub mtime: Timestamp,
    pub ctime: Timestamp,
    pub digest: DigestState,
    pub coverage: Coverage,
}

impl FileIdentity {
    #[cfg(unix)]
    fn from_metadata(meta: &std::fs::Metadata) -> Self {
        use std::os::unix::fs::MetadataExt;
        Self {
            dev: meta.dev(),
            ino: meta.ino(),
            len: meta.len(),
            mtime: Timestamp {
                seconds: meta.mtime(),
                nanos: meta.mtime_nsec(),
            },
            ctime: Timestamp {
                seconds: meta.ctime(),
                nanos: meta.ctime_nsec(),
            },
            digest: DigestState::NotMeasured,
            coverage: Coverage::SparseHeader,
        }
    }

    pub fn residency(&self) -> (u64, u64) {
        (self.dev, self.ino)
    }

    /// The inode is checked first, so a same-size, same-time replacement is a
    /// different artifact rather than a match.
    pub fn verify_same(&self, other: &FileIdentity) -> Result<(), IngestError> {
        let field = if self.dev != other.dev {
            IdentityField::Device
        } else if self.ino != other.ino {
            IdentityField::Inode
        } else if self.len != other.len {
            IdentityField::Length
        } else if self.mtime != other.mtime {
            IdentityField::Modified
        } else if self.ctime != other.ctime {
            IdentityField::Changed
        } else if let (DigestState::WholeFile(left), DigestState::WholeFile(right)) =
            (self.digest, other.digest)
            && left != right
        {
            IdentityField::Digest
        } else {
            return Ok(());
        };
        Err(IngestError::Identity { field })
    }

    /// Enforce D-LI-03's expected whole-file SHA-256. An unmeasured artifact is
    /// refused rather than treated as a match.
    pub fn require_digest(&self, expected: [u8; 32]) -> Result<(), IngestError> {
        match self.digest {
            DigestState::NotMeasured => Err(IngestError::DigestUnmeasured {
                expected: hex(&expected),
            }),
            DigestState::WholeFile(measured) if measured != expected => {
                Err(IngestError::DigestMismatch {
                    expected: hex(&expected),
                    measured: hex(&measured),
                })
            }
            DigestState::WholeFile(_) => Ok(()),
        }
    }
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use fmt::Write as _;
        write!(out, "{byte:02x}").expect("writing to a String cannot fail");
    }
    out
}

/// A regular file whose descriptor was verified at ingest and is held for every
/// later read. The path is retained for diagnostics and re-open checks only; a
/// path is never trusted over the descriptor.
pub struct HeldArtifact {
    file: File,
    path: PathBuf,
    identity: FileIdentity,
    bytes_read: Cell<u64>,
}

impl fmt::Debug for HeldArtifact {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct("HeldArtifact")
            .field("path", &self.path)
            .field("identity", &self.identity)
            .field("bytes_read", &self.bytes_read.get())
            .finish()
    }
}

impl HeldArtifact {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, IngestError> {
        let path = path.as_ref().to_path_buf();
        let file = File::open(&path).map_err(|error| io_error("open", error))?;
        let meta = file
            .metadata()
            .map_err(|error| io_error("stat held descriptor", error))?;
        if !meta.is_file() {
            return Err(IngestError::NotRegularFile);
        }
        Ok(Self {
            file,
            path,
            identity: FileIdentity::from_metadata(&meta),
            bytes_read: Cell::new(0),
        })
    }

    pub fn identity(&self) -> &FileIdentity {
        &self.identity
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Bytes served through the held descriptor so far. Header-only checks stay
    /// far below the file length; only an explicit whole-file digest reaches it.
    pub fn bytes_read(&self) -> u64 {
        self.bytes_read.get()
    }

    /// Re-stat the held descriptor. A path swap cannot move this check; an
    /// in-place rewrite that moved mtime or ctime fails here.
    pub fn verify_held(&self) -> Result<(), IngestError> {
        let meta = self
            .file
            .metadata()
            .map_err(|error| io_error("stat held descriptor", error))?;
        self.identity
            .verify_same(&FileIdentity::from_metadata(&meta))
    }

    /// A path reopen must resolve to the recorded inode. Size and timestamps
    /// are never sufficient.
    pub fn verify_reopen(&self, path: impl AsRef<Path>) -> Result<(), IngestError> {
        let file = File::open(path).map_err(|error| io_error("reopen path", error))?;
        let meta = file
            .metadata()
            .map_err(|error| io_error("stat reopened path", error))?;
        self.identity
            .verify_same(&FileIdentity::from_metadata(&meta))
    }

    /// A `Read + Seek` cursor over the held descriptor, for container parsers
    /// that expect a reader. It never reopens the path.
    pub fn reader(&self) -> HeldReader<'_> {
        HeldReader { held: self, pos: 0 }
    }

    /// Positional read through the held descriptor.
    pub fn read_at(&self, offset: u64, buf: &mut [u8]) -> Result<(), IngestError> {
        use std::os::unix::fs::FileExt;
        let end = offset
            .checked_add(buf.len() as u64)
            .ok_or(IngestError::Container {
                detail: "read offset overflow".to_owned(),
            })?;
        if end > self.identity.len {
            return Err(IngestError::Container {
                detail: "read extends beyond the held artifact".to_owned(),
            });
        }
        self.file
            .read_exact_at(buf, offset)
            .map_err(|error| io_error("read held descriptor", error))?;
        self.bytes_read
            .set(self.bytes_read.get() + buf.len() as u64);
        Ok(())
    }

    /// Stream every byte once and record the whole-file SHA-256. Refused for a
    /// partial candidate: a digest is never evidence for a set that is missing
    /// a shard or a required component.
    pub fn measure_whole_file(&mut self, label: &CandidateLabel) -> Result<[u8; 32], IngestError> {
        self.measure_whole_file_with(label, || {})
    }

    /// The streaming body with a between-chunks hook. The hook exists so the
    /// unit fixture can mutate the inode mid-stream and prove the post-stream
    /// verification; production callers pass a no-op.
    fn measure_whole_file_with(
        &mut self,
        label: &CandidateLabel,
        mut between_chunks: impl FnMut(),
    ) -> Result<[u8; 32], IngestError> {
        if label.completeness != Completeness::Complete {
            return Err(IngestError::DigestOnPartial);
        }
        self.verify_held()?;
        let digest = self.stream_digest(&mut between_chunks)?;
        self.verify_held()?;
        self.identity.digest = DigestState::WholeFile(digest);
        self.identity.coverage = Coverage::WholeFile;
        Ok(digest)
    }

    fn stream_digest(
        &mut self,
        between_chunks: &mut impl FnMut(),
    ) -> Result<[u8; 32], IngestError> {
        let mut hasher = Sha256::new();
        let mut offset = 0u64;
        let mut buf = vec![0u8; HASH_CHUNK_BYTES];
        while offset < self.identity.len {
            let want = (self.identity.len - offset).min(HASH_CHUNK_BYTES as u64) as usize;
            self.read_at(offset, &mut buf[..want])?;
            hasher.update(&buf[..want]);
            offset += want as u64;
            between_chunks();
        }
        Ok(hasher.finalize().into())
    }
}

/// A cursor over a held descriptor. Reads are positional and bounded by the
/// recorded length.
pub struct HeldReader<'a> {
    held: &'a HeldArtifact,
    pos: u64,
}

impl std::io::Read for HeldReader<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let remaining = self.held.identity.len.saturating_sub(self.pos);
        let count = (buf.len() as u64).min(remaining) as usize;
        if count == 0 {
            return Ok(0);
        }
        self.held
            .read_at(self.pos, &mut buf[..count])
            .map_err(io::Error::other)?;
        self.pos += count as u64;
        Ok(count)
    }
}

impl std::io::Seek for HeldReader<'_> {
    fn seek(&mut self, from: io::SeekFrom) -> io::Result<u64> {
        let base = match from {
            io::SeekFrom::Start(_) => 0,
            io::SeekFrom::Current(_) => self.pos,
            io::SeekFrom::End(_) => self.held.identity.len,
        };
        let delta = match from {
            io::SeekFrom::Start(value) => value as i128,
            io::SeekFrom::Current(value) | io::SeekFrom::End(value) => i128::from(value),
        };
        let next = base as i128 + delta;
        if next < 0 || next > u64::MAX as i128 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "seek outside the held artifact",
            ));
        }
        self.pos = next as u64;
        Ok(self.pos)
    }
}

// ---------------------------------------------------------------------------
// Tensor truth
// ---------------------------------------------------------------------------

/// Storage dtype exactly as declared by a container table. The engine never
/// reinterprets or silently dequantizes to make a tensor fit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DType {
    F32,
    F16,
    Bf16,
    Q4_0,
    Q4_1,
    Q5_0,
    Q5_1,
    Q8_0,
    Q8_1,
    Q2K,
    Q3K,
    Q4K,
    Q5K,
    Q6K,
    Q8K,
    Nvfp4,
    NativeS6K,
    NativeQ8Row,
}

impl DType {
    pub fn label(self) -> &'static str {
        match self {
            Self::F32 => "F32",
            Self::F16 => "F16",
            Self::Bf16 => "BF16",
            Self::Q4_0 => "Q4_0",
            Self::Q4_1 => "Q4_1",
            Self::Q5_0 => "Q5_0",
            Self::Q5_1 => "Q5_1",
            Self::Q8_0 => "Q8_0",
            Self::Q8_1 => "Q8_1",
            Self::Q2K => "Q2_K",
            Self::Q3K => "Q3_K",
            Self::Q4K => "Q4_K",
            Self::Q5K => "Q5_K",
            Self::Q6K => "Q6_K",
            Self::Q8K => "Q8_K",
            Self::Nvfp4 => "NVFP4",
            Self::NativeS6K => "S6_K",
            Self::NativeQ8Row => "Q8_ROW",
        }
    }

    /// `(elements per block, stored bytes per block)` for GGML-family layouts.
    pub fn geometry(self) -> Option<(u64, u64)> {
        Some(match self {
            Self::F32 => (1, 4),
            Self::F16 | Self::Bf16 => (1, 2),
            Self::Q4_0 => (32, 18),
            Self::Q4_1 => (32, 20),
            Self::Q5_0 => (32, 22),
            Self::Q5_1 => (32, 24),
            Self::Q8_0 => (32, 34),
            Self::Q8_1 => (32, 36),
            Self::Q2K => (256, 84),
            Self::Q3K => (256, 110),
            Self::Q4K => (256, 144),
            Self::Q5K => (256, 176),
            Self::Q6K => (256, 210),
            Self::Q8K => (256, 292),
            Self::Nvfp4 => (64, 36),
            Self::NativeS6K | Self::NativeQ8Row => return None,
        })
    }

    pub fn from_gguf_tag(tag: u32) -> Option<Self> {
        Some(match tag {
            0 => Self::F32,
            1 => Self::F16,
            2 => Self::Q4_0,
            3 => Self::Q4_1,
            6 => Self::Q5_0,
            7 => Self::Q5_1,
            8 => Self::Q8_0,
            9 => Self::Q8_1,
            10 => Self::Q2K,
            11 => Self::Q3K,
            12 => Self::Q4K,
            13 => Self::Q5K,
            14 => Self::Q6K,
            15 => Self::Q8K,
            30 => Self::Bf16,
            40 => Self::Nvfp4,
            _ => return None,
        })
    }

    pub fn from_native_format(format: &str) -> Option<Self> {
        Some(match format {
            "F32" => Self::F32,
            "F16" => Self::F16,
            "BF16" | "bfloat16" => Self::Bf16,
            "Q4_0" => Self::Q4_0,
            "Q5_0" => Self::Q5_0,
            "Q6_K" => Self::Q6K,
            "Q8_0" => Self::Q8_0,
            "S6_K" => Self::NativeS6K,
            "Q8_ROW" => Self::NativeQ8Row,
            _ => return None,
        })
    }

    pub fn from_label(label: &str) -> Option<Self> {
        Some(match label {
            "F32" => Self::F32,
            "F16" => Self::F16,
            "BF16" => Self::Bf16,
            "Q4_0" => Self::Q4_0,
            "Q4_1" => Self::Q4_1,
            "Q5_0" => Self::Q5_0,
            "Q5_1" => Self::Q5_1,
            "Q8_0" => Self::Q8_0,
            "Q8_1" => Self::Q8_1,
            "Q2_K" => Self::Q2K,
            "Q3_K" => Self::Q3K,
            "Q4_K" => Self::Q4K,
            "Q5_K" => Self::Q5K,
            "Q6_K" => Self::Q6K,
            "Q8_K" => Self::Q8K,
            "NVFP4" => Self::Nvfp4,
            "S6_K" => Self::NativeS6K,
            "Q8_ROW" => Self::NativeQ8Row,
            _ => return None,
        })
    }

    /// GGUF `general.file_type` label, advisory only.
    pub fn from_gguf_file_type(value: u32) -> Option<&'static str> {
        Some(match value {
            0 => "F32",
            1 => "F16",
            2 => "Q4_0",
            3 => "Q4_1",
            7 => "Q8_0",
            8 => "Q5_0",
            9 => "Q5_1",
            10 => "Q2_K",
            11 => "Q3_K",
            12 => "Q4_K",
            13 => "Q5_K",
            14 => "Q6_K",
            15 => "Q8_K",
            30 => "BF16",
            _ => return None,
        })
    }
}

/// One checked tensor directory entry. `shape` is in container order with the
/// fastest dimension first; `offset` is absolute in the artifact; `span` is the
/// declared stored byte length.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TensorView {
    pub name: String,
    pub dtype: DType,
    pub shape: Vec<u64>,
    pub offset: u64,
    pub span: u64,
}

impl TensorView {
    pub fn new(
        name: impl Into<String>,
        dtype: DType,
        shape: Vec<u64>,
        offset: u64,
        span: u64,
    ) -> Result<Self, IngestError> {
        let name = name.into();
        if name.is_empty() {
            return Err(IngestError::TensorTable {
                tensor: name,
                detail: "empty tensor name",
            });
        }
        if shape.is_empty() || shape.len() > MAX_TENSOR_DIMS as usize {
            return Err(IngestError::TensorTable {
                tensor: name,
                detail: "invalid number of dimensions",
            });
        }
        if shape.contains(&0) {
            return Err(IngestError::TensorTable {
                tensor: name,
                detail: "zero tensor dimension",
            });
        }
        if span == 0 {
            return Err(IngestError::TensorTable {
                tensor: name,
                detail: "zero tensor span",
            });
        }
        offset.checked_add(span).ok_or(IngestError::TensorTable {
            tensor: name.clone(),
            detail: "tensor end overflow",
        })?;
        Ok(Self {
            name,
            dtype,
            shape,
            offset,
            span,
        })
    }

    pub fn elements(&self) -> Option<u64> {
        self.shape
            .iter()
            .try_fold(1u64, |total, &dim| total.checked_mul(dim))
    }

    pub fn shape_text(&self) -> String {
        let dims: Vec<String> = self.shape.iter().map(u64::to_string).collect();
        format!("[{}]", dims.join("x"))
    }

    /// Check a GGML-family table's declared span against its own shape. Native
    /// quantized formats carry an explicit range instead.
    pub fn check_geometry(&self) -> Result<(), IngestError> {
        let Some((block, block_bytes)) = self.dtype.geometry() else {
            return Ok(());
        };
        let Some(elements) = self.elements() else {
            return Err(IngestError::TensorTable {
                tensor: self.name.clone(),
                detail: "tensor element count overflow",
            });
        };
        if !elements.is_multiple_of(block) {
            return Err(IngestError::TensorTable {
                tensor: self.name.clone(),
                detail: "row is not a whole number of blocks",
            });
        }
        let expected =
            (elements / block)
                .checked_mul(block_bytes)
                .ok_or(IngestError::TensorTable {
                    tensor: self.name.clone(),
                    detail: "tensor byte length overflow",
                })?;
        if expected != self.span {
            return Err(IngestError::TensorTable {
                tensor: self.name.clone(),
                detail: "tensor shape and byte span disagree",
            });
        }
        Ok(())
    }
}

/// Advisory container labels. They are recorded and reported, never trusted.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileLabel {
    pub filename: Option<String>,
    pub declared_file_type: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LabelKind {
    FilenameMismatch,
    AggregateMismatch,
    MixedTypes,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LabelFinding {
    pub kind: LabelKind,
    pub label: String,
    pub actual: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LabelReport {
    pub findings: Vec<LabelFinding>,
}

impl LabelReport {
    pub fn has(&self, kind: LabelKind) -> bool {
        self.findings.iter().any(|finding| finding.kind == kind)
    }
}

fn filename_type(filename: &str) -> Option<&'static str> {
    let upper = filename.to_ascii_uppercase();
    // Longest first so `Q4_K_M` is not read as `Q4_0`-style noise.
    for label in [
        "Q4_K_M", "Q4_K_S", "Q5_K_M", "Q5_K_S", "Q3_K_M", "Q3_K_S", "Q2_K", "Q6_K", "Q8_0", "Q5_1",
        "Q5_0", "Q4_1", "Q4_0", "BF16", "F16", "F32", "Q4_K", "Q5_K", "Q3_K",
    ] {
        if upper.contains(label) {
            return Some(match label {
                "Q4_K_M" | "Q4_K_S" | "Q4_K" => "Q4_K",
                "Q5_K_M" | "Q5_K_S" | "Q5_K" => "Q5_K",
                "Q3_K_M" | "Q3_K_S" | "Q3_K" => "Q3_K",
                other => other,
            });
        }
    }
    None
}

/// Compare advisory labels with the tensor table. Mixed dtypes are normal and
/// are reported, not rejected; a label no tensor matches is reported as
/// misleading. The table always wins.
pub fn check_labels(label: &FileLabel, tensors: &[TensorView]) -> LabelReport {
    let mut report = LabelReport::default();
    let declared = label.declared_file_type.as_deref();
    if let (Some(filename), Some(declared)) = (label.filename.as_deref(), declared)
        && let Some(in_filename) = filename_type(filename)
        && in_filename != declared
    {
        report.findings.push(LabelFinding {
            kind: LabelKind::FilenameMismatch,
            label: filename.to_owned(),
            actual: declared.to_owned(),
        });
    }
    let mut counts: BTreeMap<&'static str, usize> = BTreeMap::new();
    for tensor in tensors {
        *counts.entry(tensor.dtype.label()).or_default() += 1;
    }
    if counts.len() > 1 {
        let actual = counts.keys().copied().collect::<Vec<_>>().join(", ");
        report.findings.push(LabelFinding {
            kind: LabelKind::MixedTypes,
            label: declared.unwrap_or("unlabelled").to_owned(),
            actual,
        });
    }
    if let Some(declared) = declared
        && let Some(expected) = DType::from_label(declared)
        && !counts.contains_key(expected.label())
    {
        let actual = match counts.len() {
            0 => "no tensors".to_owned(),
            1 => counts.keys().next().copied().unwrap_or("-").to_owned(),
            _ => counts.keys().copied().collect::<Vec<_>>().join(", "),
        };
        report.findings.push(LabelFinding {
            kind: LabelKind::AggregateMismatch,
            label: declared.to_owned(),
            actual,
        });
    }
    report
}

// ---------------------------------------------------------------------------
// Component dependencies and companions
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Requirement {
    Required,
    Optional,
    /// Present in an adjacent set with no proving manifest: neither optional
    /// nor scrap. It cannot make a set a base.
    Unproven,
}

/// A component declared by the workload manifest, identified by the tensor-name
/// prefix its tables carry (for example `engram_embd`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComponentDecl {
    pub name: String,
    pub prefix: String,
    pub requirement: Requirement,
    /// Companion shard indices the base requires for this component, when the
    /// manifest names them. `None` means any proven part set is acceptable.
    pub expected_parts: Option<Vec<u32>>,
}

impl ComponentDecl {
    pub fn new(
        name: impl Into<String>,
        prefix: impl Into<String>,
        requirement: Requirement,
    ) -> Self {
        Self {
            name: name.into(),
            prefix: prefix.into(),
            requirement,
            expected_parts: None,
        }
    }

    pub fn with_expected_parts(mut self, parts: impl IntoIterator<Item = u32>) -> Self {
        self.expected_parts = Some(parts.into_iter().collect());
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComponentEntry {
    pub requirement: Requirement,
    pub present: bool,
    pub bound_external: bool,
    pub expected_parts: Option<Vec<u32>>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ComponentTable {
    pub entries: BTreeMap<String, ComponentEntry>,
}

/// The explicit state of a component dependency. Nothing is inferred from
/// directory proximity or a filename.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DependencyState {
    Complete,
    MissingRequired(Vec<String>),
    Unknown(Vec<String>),
    NotBase(Vec<String>),
}

impl DependencyState {
    pub fn is_complete(&self) -> bool {
        matches!(self, Self::Complete)
    }
}

fn tensor_has_prefix(name: &str, prefix: &str) -> bool {
    name == prefix
        || name
            .strip_prefix(prefix)
            .is_some_and(|rest| rest.starts_with('.') || rest.starts_with('/'))
}

impl ComponentTable {
    pub fn resolve<'a>(
        decls: &[ComponentDecl],
        tensor_names: impl Iterator<Item = &'a str>,
    ) -> Result<Self, IngestError> {
        let names: Vec<&str> = tensor_names.collect();
        let mut entries = BTreeMap::new();
        for decl in decls {
            if decl.name.is_empty() || decl.prefix.is_empty() {
                return Err(IngestError::Manifest {
                    detail: "empty component name or prefix".to_owned(),
                });
            }
            if entries.contains_key(&decl.name) {
                return Err(IngestError::Manifest {
                    detail: format!("component {} is declared twice", decl.name),
                });
            }
            let present = names
                .iter()
                .any(|name| tensor_has_prefix(name, &decl.prefix));
            entries.insert(
                decl.name.clone(),
                ComponentEntry {
                    requirement: decl.requirement,
                    present,
                    bound_external: false,
                    expected_parts: decl.expected_parts.clone(),
                },
            );
        }
        Ok(Self { entries })
    }

    pub fn dependency_state(&self) -> DependencyState {
        let missing: Vec<String> = self
            .entries
            .iter()
            .filter(|(_, entry)| {
                entry.requirement == Requirement::Required
                    && !entry.present
                    && !entry.bound_external
            })
            .map(|(name, _)| name.clone())
            .collect();
        if !missing.is_empty() {
            return DependencyState::MissingRequired(missing);
        }
        let unknown: Vec<String> = self
            .entries
            .iter()
            .filter(|(_, entry)| {
                entry.requirement == Requirement::Unproven && entry.present && !entry.bound_external
            })
            .map(|(name, _)| name.clone())
            .collect();
        if !unknown.is_empty() {
            return DependencyState::Unknown(unknown);
        }
        if !self.entries.is_empty()
            && !self.entries.values().any(|entry| {
                entry.requirement == Requirement::Required
                    && (entry.present || entry.bound_external)
            })
        {
            return DependencyState::NotBase(self.entries.keys().cloned().collect::<Vec<_>>());
        }
        DependencyState::Complete
    }

    pub fn bound(&self, names: &[String]) -> Result<Self, IngestError> {
        let mut next = self.clone();
        for name in names {
            let some =
                next.entries
                    .get_mut(name)
                    .ok_or_else(|| IngestError::UnprovenCompanion {
                        detail: format!("manifest binds undeclared component {name}"),
                    })?;
            some.bound_external = true;
        }
        Ok(next)
    }
}

impl fmt::Display for DependencyState {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Complete => out.write_str("complete"),
            Self::MissingRequired(names) => {
                write!(out, "missing required {}", names.join(", "))
            }
            Self::Unknown(names) => write!(out, "unproven {}", names.join(", ")),
            Self::NotBase(names) => write!(out, "not a base: {}", names.join(", ")),
        }
    }
}

/// A per-tensor declaration from a proving manifest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TensorBinding {
    pub name: String,
    pub dtype: DType,
    pub shape: Vec<u64>,
}

impl TensorBinding {
    pub fn new(name: impl Into<String>, dtype: DType, shape: Vec<u64>) -> Self {
        Self {
            name: name.into(),
            dtype,
            shape,
        }
    }
}

/// Check every declared binding against the tensor table. The first
/// contradiction carries the tensor name and both facts; no tensor is
/// reinterpreted to satisfy the manifest.
pub fn check_bindings(
    tensors: &[TensorView],
    bindings: &[TensorBinding],
) -> Result<(), IngestError> {
    for binding in bindings {
        let Some(tensor) = tensors.iter().find(|tensor| tensor.name == binding.name) else {
            return Err(IngestError::BindingContradiction {
                name: binding.name.clone(),
                field: "presence",
                declared: "bound".to_owned(),
                observed: "absent".to_owned(),
            });
        };
        if tensor.dtype != binding.dtype {
            return Err(IngestError::BindingContradiction {
                name: binding.name.clone(),
                field: "dtype",
                declared: binding.dtype.label().to_owned(),
                observed: tensor.dtype.label().to_owned(),
            });
        }
        if tensor.shape != binding.shape {
            return Err(IngestError::BindingContradiction {
                name: binding.name.clone(),
                field: "shape",
                declared: format_shape(&binding.shape),
                observed: tensor.shape_text(),
            });
        }
    }
    Ok(())
}

fn format_shape(shape: &[u64]) -> String {
    let dims: Vec<String> = shape.iter().map(u64::to_string).collect();
    format!("[{}]", dims.join("x"))
}

/// One shard's offered facts.
#[derive(Clone, Debug, PartialEq)]
pub struct ShardDescriptor {
    pub declared_index: u32,
    pub view: ArtifactView,
}

impl ShardDescriptor {
    pub fn new(declared_index: u32, view: ArtifactView) -> Self {
        Self {
            declared_index,
            view,
        }
    }
}

/// The declared shard set, before any tensor byte is read.
#[derive(Clone, Debug, PartialEq)]
pub struct ShardSet {
    pub declared_count: u32,
    pub shards: Vec<ShardDescriptor>,
}

impl ShardSet {
    pub fn new(declared_count: u32, shards: Vec<ShardDescriptor>) -> Self {
        Self {
            declared_count,
            shards,
        }
    }

    /// Join by declared shard index and tensor name. Missing, duplicated,
    /// out-of-range and conflicting shards are typed failures.
    pub fn join(&self) -> Result<JoinedSet, IngestError> {
        if self.declared_count == 0 {
            return Err(IngestError::Manifest {
                detail: "declared shard count must be nonzero".to_owned(),
            });
        }
        if self.shards.len() > self.declared_count as usize {
            return Err(IngestError::ShardCount {
                declared: self.declared_count,
                observed: self.shards.len(),
            });
        }
        let mut by_index: BTreeMap<u32, &ShardDescriptor> = BTreeMap::new();
        for shard in &self.shards {
            if shard.declared_index >= self.declared_count {
                return Err(IngestError::ShardIndexOutOfRange {
                    index: shard.declared_index,
                    declared: self.declared_count,
                });
            }
            if by_index.insert(shard.declared_index, shard).is_some() {
                return Err(IngestError::DuplicateShard {
                    index: shard.declared_index,
                });
            }
        }
        for index in 0..self.declared_count {
            if !by_index.contains_key(&index) {
                return Err(IngestError::MissingShard { index });
            }
        }
        if self.shards.len() != self.declared_count as usize {
            return Err(IngestError::ShardCount {
                declared: self.declared_count,
                observed: self.shards.len(),
            });
        }
        let mut tensors: BTreeMap<String, (u32, TensorView)> = BTreeMap::new();
        for (&index, shard) in &by_index {
            for tensor in &shard.view.tensors {
                if let Some((first_shard, existing)) = tensors.get(&tensor.name) {
                    if existing == tensor {
                        return Err(IngestError::DuplicateTensor {
                            name: tensor.name.clone(),
                            first_shard: *first_shard,
                            second_shard: index,
                        });
                    }
                    let (field, first, second) = if existing.dtype != tensor.dtype {
                        (
                            "dtype",
                            existing.dtype.label().to_owned(),
                            tensor.dtype.label().to_owned(),
                        )
                    } else if existing.shape != tensor.shape {
                        ("shape", existing.shape_text(), tensor.shape_text())
                    } else if existing.offset != tensor.offset {
                        (
                            "offset",
                            existing.offset.to_string(),
                            tensor.offset.to_string(),
                        )
                    } else {
                        ("span", existing.span.to_string(), tensor.span.to_string())
                    };
                    return Err(IngestError::ConflictingTensor {
                        name: tensor.name.clone(),
                        field,
                        first,
                        second,
                    });
                }
                tensors.insert(tensor.name.clone(), (index, tensor.clone()));
            }
        }
        Ok(JoinedSet {
            shards: by_index.into_values().cloned().collect(),
            tensor_shards: tensors
                .iter()
                .map(|(name, (index, _))| (name.clone(), *index))
                .collect(),
            tensors: tensors.into_values().map(|(_, tensor)| tensor).collect(),
        })
    }

    pub fn label(&self, decls: &[ComponentDecl]) -> CandidateLabel {
        let evidence = if self
            .shards
            .iter()
            .all(|shard| shard.view.identity.coverage == Coverage::WholeFile)
        {
            EvidenceState::WholeFile
        } else {
            EvidenceState::SparseHeader
        };
        let mut reasons = Vec::new();
        let tensors = match self.join() {
            Ok(joined) => joined.tensors,
            Err(error) => {
                reasons.extend(reason_from_error(&error));
                Vec::new()
            }
        };
        let components =
            match ComponentTable::resolve(decls, tensors.iter().map(|t| t.name.as_str())) {
                Ok(components) => components,
                Err(_) => {
                    reasons.push(PartialReason::Manifest);
                    ComponentTable::default()
                }
            };
        let dependency = components.dependency_state();
        if !dependency.is_complete() {
            reasons.push(PartialReason::Dependency(dependency.clone()));
        }
        if tensors.is_empty() && reasons.is_empty() {
            reasons.push(PartialReason::NoTensors);
        }
        CandidateLabel {
            completeness: if reasons.is_empty() {
                Completeness::Complete
            } else {
                Completeness::Partial
            },
            reasons,
            evidence,
            dependency,
        }
    }
}

fn reason_from_error(error: &IngestError) -> Vec<PartialReason> {
    match error {
        IngestError::ShardCount { declared, observed } => vec![PartialReason::ShardCount {
            declared: *declared,
            observed: *observed,
        }],
        IngestError::MissingShard { index } => vec![PartialReason::MissingShard(*index)],
        IngestError::DuplicateShard { index } => vec![PartialReason::DuplicateShard(*index)],
        IngestError::ShardIndexOutOfRange { index, declared } => {
            vec![PartialReason::ShardIndex {
                index: *index,
                declared: *declared,
            }]
        }
        IngestError::DuplicateTensor { name, .. } | IngestError::ConflictingTensor { name, .. } => {
            vec![PartialReason::ConflictingShardTensor(name.clone())]
        }
        IngestError::Manifest { .. } => vec![PartialReason::Manifest],
        _ => vec![PartialReason::Manifest],
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct JoinedSet {
    pub shards: Vec<ShardDescriptor>,
    pub tensors: Vec<TensorView>,
    /// Tensor name -> declared shard index that supplies it.
    pub tensor_shards: BTreeMap<String, u32>,
}

// ---------------------------------------------------------------------------
// Evidence labels
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Completeness {
    Complete,
    Partial,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvidenceState {
    SparseHeader,
    WholeFile,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PartialReason {
    ShardCount { declared: u32, observed: usize },
    MissingShard(u32),
    DuplicateShard(u32),
    ShardIndex { index: u32, declared: u32 },
    ConflictingShardTensor(String),
    Dependency(DependencyState),
    NoTensors,
    Manifest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CandidateLabel {
    pub completeness: Completeness,
    pub reasons: Vec<PartialReason>,
    pub evidence: EvidenceState,
    pub dependency: DependencyState,
}

// ---------------------------------------------------------------------------
// Adapter contract and the checked view
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub enum MetaValue {
    Text(String),
    Unsigned(u64),
    Signed(i64),
    Float(f64),
    Bool(bool),
    Array { element: u32, count: u64 },
    Other { tag: u32 },
}

/// A sidecar reference carried in the view but never opened by the runtime.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SidecarRef {
    pub kind: String,
    pub label: String,
    pub digest: Option<[u8; 32]>,
}

impl SidecarRef {
    pub fn new(kind: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            kind: kind.into(),
            label: label.into(),
            digest: None,
        }
    }
}

/// The one schema both adapters produce. It carries no container tag, so a
/// runtime cannot branch on GGUF versus native.
#[derive(Clone, Debug, PartialEq)]
pub struct ArtifactView {
    pub identity: FileIdentity,
    pub tensors: Vec<TensorView>,
    pub metadata: BTreeMap<String, MetaValue>,
    pub tokenizer: Option<SidecarRef>,
    pub templates: BTreeMap<String, SidecarRef>,
    pub sidecars: Vec<SidecarRef>,
    pub labels: LabelReport,
}

impl ArtifactView {
    pub fn empty(identity: FileIdentity) -> Self {
        Self {
            identity,
            tensors: Vec::new(),
            metadata: BTreeMap::new(),
            tokenizer: None,
            templates: BTreeMap::new(),
            sidecars: Vec::new(),
            labels: LabelReport::default(),
        }
    }

    pub fn tensor_bytes(&self) -> Result<u64, IngestError> {
        self.tensors
            .iter()
            .try_fold(0u64, |total, tensor| total.checked_add(tensor.span))
            .ok_or(IngestError::Container {
                detail: "tensor byte total overflow".to_owned(),
            })
    }

    pub fn tensor(&self, name: &str) -> Option<&TensorView> {
        self.tensors.iter().find(|tensor| tensor.name == name)
    }
}

/// Container adapter boundary: parsing stays here, the runtime sees only
/// `ArtifactView`.
pub trait ArtifactAdapter {
    fn read(&self, held: &HeldArtifact) -> Result<ArtifactView, IngestError>;
}

/// A view plus its declared component dependencies.
#[derive(Clone, Debug, PartialEq)]
pub struct CheckedArtifact {
    pub view: ArtifactView,
    pub components: ComponentTable,
}

/// Resolve component declarations and fail closed unless the dependency state
/// is complete. An unproven component is never treated as optional or scrap.
pub fn check_artifact(
    view: ArtifactView,
    decls: &[ComponentDecl],
) -> Result<CheckedArtifact, IngestError> {
    let components = resolve_components(decls, view.tensors.iter().map(|t| t.name.as_str()))?;
    ensure_complete(&components)?;
    Ok(CheckedArtifact { view, components })
}

/// Metadata-only candidate label. Reads no weight body and records the honest
/// whole-file-versus-sparse evidence state.
pub fn label_artifact(view: &ArtifactView, decls: &[ComponentDecl]) -> CandidateLabel {
    let components = ComponentTable::resolve(decls, view.tensors.iter().map(|t| t.name.as_str()))
        .unwrap_or_default();
    let dependency = components.dependency_state();
    let mut reasons = Vec::new();
    if !dependency.is_complete() {
        reasons.push(PartialReason::Dependency(dependency.clone()));
    }
    if view.tensors.is_empty() {
        reasons.push(PartialReason::NoTensors);
    }
    CandidateLabel {
        completeness: if reasons.is_empty() {
            Completeness::Complete
        } else {
            Completeness::Partial
        },
        reasons,
        evidence: match view.identity.coverage {
            Coverage::WholeFile => EvidenceState::WholeFile,
            Coverage::SparseHeader => EvidenceState::SparseHeader,
        },
        dependency,
    }
}

// ---------------------------------------------------------------------------
// Component resolution and proving companion manifests
// ---------------------------------------------------------------------------

/// Resolve declared components against the offered tensor names.
pub fn resolve_components<'a>(
    decls: &[ComponentDecl],
    tensor_names: impl Iterator<Item = &'a str>,
) -> Result<ComponentTable, IngestError> {
    ComponentTable::resolve(decls, tensor_names)
}

/// Fail closed unless the dependency state is complete. An unproven component
/// is never treated as optional or scrap.
pub fn ensure_complete(components: &ComponentTable) -> Result<(), IngestError> {
    match components.dependency_state() {
        DependencyState::Complete => Ok(()),
        DependencyState::MissingRequired(components) => {
            Err(IngestError::MissingComponents { components })
        }
        DependencyState::Unknown(names) => Err(IngestError::NotBase {
            detail: format!("unproven component(s): {}", names.join(", ")),
        }),
        DependencyState::NotBase(names) => Err(IngestError::NotBase {
            detail: format!(
                "only unproven or optional component(s): {}",
                names.join(", ")
            ),
        }),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompanionPart {
    pub declared_index: u32,
    pub identity: FileIdentity,
    pub tensors: Vec<TensorBinding>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompanionManifest {
    pub base: FileIdentity,
    pub components: Vec<String>,
    pub parts: Vec<CompanionPart>,
}

/// One offered companion view, bound to the shard index the base expects.
#[derive(Clone, Debug, PartialEq)]
pub struct CompanionPartView {
    pub declared_index: u32,
    pub view: ArtifactView,
}

impl CompanionPartView {
    pub fn new(declared_index: u32, view: ArtifactView) -> Self {
        Self {
            declared_index,
            view,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CompanionBoundPart {
    pub declared_index: u32,
    pub identity: FileIdentity,
    pub tensors: Vec<TensorView>,
    pub sidecars: Vec<SidecarRef>,
}

/// A proven companion set. Every tensor keeps its offset in its own part file;
/// nothing is rebased into the base's frame.
#[derive(Clone, Debug, PartialEq)]
pub struct CompanionBinding {
    pub components: Vec<String>,
    pub parts: Vec<CompanionBoundPart>,
}

impl CompanionBinding {
    pub fn declared_indexes(&self) -> Vec<u32> {
        self.parts.iter().map(|part| part.declared_index).collect()
    }

    pub fn tensor_count(&self) -> usize {
        self.parts.iter().map(|part| part.tensors.len()).sum()
    }

    pub fn tensors(&self) -> impl Iterator<Item = &TensorView> {
        self.parts.iter().flat_map(|part| part.tensors.iter())
    }

    pub fn part_for(&self, component: &str) -> Option<u32> {
        self.parts.iter().find_map(|part| {
            part.tensors
                .iter()
                .any(|tensor| tensor_has_prefix(&tensor.name, component))
                .then_some(part.declared_index)
        })
    }
}

/// One-part convenience wrapper over `bind_companion_parts`.
pub fn bind_companion(
    base: &ArtifactView,
    companion: &ArtifactView,
    manifest: &CompanionManifest,
) -> Result<CompanionBinding, IngestError> {
    let table = ComponentTable::default();
    bind_companion_parts(
        base,
        &[CompanionPartView::new(
            manifest
                .parts
                .first()
                .map(|part| part.declared_index)
                .unwrap_or(0),
            companion.clone(),
        )],
        manifest,
        &table,
    )
}

fn verify_manifest_identity(
    offered: &FileIdentity,
    manifest: &FileIdentity,
    label: &str,
) -> Result<(), IngestError> {
    offered
        .verify_same(manifest)
        .map_err(|error| IngestError::UnprovenCompanion {
            detail: format!("{label} identity does not match the manifest: {error}"),
        })?;
    if let DigestState::WholeFile(expected) = manifest.digest {
        offered
            .require_digest(expected)
            .map_err(|error| IngestError::UnprovenCompanion {
                detail: format!("{label} digest is not proven: {error}"),
            })?;
    }
    Ok(())
}

/// Bind every companion part only when the manifest proves its index, tensor
/// names, shapes, dtypes and identity, and when the base's component
/// declarations name the expected part indices. Multi-part sets (the 2-of-5
/// case) are admitted as one binding with each part keeping its own frame.
pub fn bind_companion_parts(
    base: &ArtifactView,
    companions: &[CompanionPartView],
    manifest: &CompanionManifest,
    expected: &ComponentTable,
) -> Result<CompanionBinding, IngestError> {
    verify_manifest_identity(&base.identity, &manifest.base, "base")?;
    if manifest.parts.is_empty() || manifest.parts.len() != companions.len() {
        return Err(IngestError::UnprovenCompanion {
            detail: format!(
                "manifest declares {} companion part(s) but {} were offered",
                manifest.parts.len(),
                companions.len()
            ),
        });
    }
    let mut by_index: BTreeMap<u32, &CompanionPart> = BTreeMap::new();
    for part in &manifest.parts {
        if by_index.insert(part.declared_index, part).is_some() {
            return Err(IngestError::UnprovenCompanion {
                detail: format!("manifest part index {} is duplicated", part.declared_index),
            });
        }
    }
    let mut bound_parts = Vec::with_capacity(companions.len());
    let mut offered_indices = BTreeSet::new();
    for offered in companions {
        if !offered_indices.insert(offered.declared_index) {
            return Err(IngestError::UnprovenCompanion {
                detail: format!(
                    "companion part index {} is duplicated",
                    offered.declared_index
                ),
            });
        }
        let part = by_index.get(&offered.declared_index).ok_or_else(|| {
            IngestError::UnprovenCompanion {
                detail: format!(
                    "offered companion index {} is not declared by the manifest",
                    offered.declared_index
                ),
            }
        })?;
        verify_manifest_identity(
            &offered.view.identity,
            &part.identity,
            &format!("companion part {}", offered.declared_index),
        )?;
        check_bindings(&offered.view.tensors, &part.tensors).map_err(|error| {
            IngestError::UnprovenCompanion {
                detail: format!("part {}: {error}", offered.declared_index),
            }
        })?;
        if let Some(collision) = offered
            .view
            .tensors
            .iter()
            .find(|tensor| base.tensor(&tensor.name).is_some())
        {
            return Err(IngestError::UnprovenCompanion {
                detail: format!(
                    "companion part {} tensor {} already exists in the base",
                    offered.declared_index, collision.name
                ),
            });
        }
        if offered.view.tensors.len() != part.tensors.len() {
            let bound: BTreeSet<&str> = part.tensors.iter().map(|b| b.name.as_str()).collect();
            let unbound = offered
                .view
                .tensors
                .iter()
                .find(|tensor| !bound.contains(tensor.name.as_str()))
                .map(|tensor| tensor.name.clone())
                .unwrap_or_else(|| "unknown".to_owned());
            return Err(IngestError::UnprovenCompanion {
                detail: format!(
                    "part {} tensor {unbound} is not bound by the manifest",
                    offered.declared_index
                ),
            });
        }
        bound_parts.push(CompanionBoundPart {
            declared_index: offered.declared_index,
            identity: offered.view.identity.clone(),
            tensors: offered.view.tensors.clone(),
            sidecars: offered.view.sidecars.clone(),
        });
    }
    bound_parts.sort_by_key(|part| part.declared_index);

    if !manifest.components.is_empty() {
        for component in &manifest.components {
            let entry =
                expected
                    .entries
                    .get(component)
                    .ok_or_else(|| IngestError::UnprovenCompanion {
                        detail: format!("manifest binds undeclared component {component}"),
                    })?;
            let supplied: BTreeSet<u32> = bound_parts
                .iter()
                .filter(|part| {
                    part.tensors
                        .iter()
                        .any(|tensor| tensor_has_prefix(&tensor.name, component))
                })
                .map(|part| part.declared_index)
                .collect();
            if supplied.is_empty() {
                return Err(IngestError::UnprovenCompanion {
                    detail: format!("component {component} is not supplied by any offered part"),
                });
            }
            if let Some(expected_parts) = &entry.expected_parts {
                let expected_set: BTreeSet<u32> = expected_parts.iter().copied().collect();
                if supplied != expected_set {
                    return Err(IngestError::UnprovenCompanion {
                        detail: format!(
                            "component {component} expects parts {expected_set:?} but the companion supplies {supplied:?}"
                        ),
                    });
                }
            }
        }
        // Every offered part must contribute a declared component; an extra part is
        // unproven, not scrap.
        for part in &bound_parts {
            let declared = manifest.components.iter().any(|component| {
                part.tensors
                    .iter()
                    .any(|tensor| tensor_has_prefix(&tensor.name, component))
            });
            if !declared {
                return Err(IngestError::UnprovenCompanion {
                    detail: format!(
                        "companion part {} supplies no declared component",
                        part.declared_index
                    ),
                });
            }
        }
    }
    Ok(CompanionBinding {
        components: manifest.components.clone(),
        parts: bound_parts,
    })
}

// ---------------------------------------------------------------------------
// Staged load transaction
// ---------------------------------------------------------------------------

/// Bytes held in unregistered staging storage. Dropping this value is the
/// rollback: it releases the staged buffer and records the drop for tests.
pub struct StagedBytes {
    bytes: Vec<u8>,
    dropped: Option<Arc<AtomicUsize>>,
}

impl StagedBytes {
    pub fn new(bytes: Vec<u8>) -> Self {
        Self {
            bytes,
            dropped: None,
        }
    }

    /// Attach a drop counter so a failed transaction can prove every staged
    /// buffer was released.
    pub fn with_drop_counter(bytes: Vec<u8>, dropped: Arc<AtomicUsize>) -> Self {
        Self {
            bytes,
            dropped: Some(dropped),
        }
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }
}

impl Drop for StagedBytes {
    fn drop(&mut self) {
        if let Some(counter) = &self.dropped {
            counter.fetch_add(1, Ordering::SeqCst);
        }
    }
}

/// Where a checked load stages tensor payloads.
pub trait Stager {
    fn stage(
        &mut self,
        tensor: &TensorView,
        held: &HeldArtifact,
    ) -> Result<StagedBytes, IngestError>;
}

/// The production stager: positional reads through the held descriptor.
pub struct DescriptorStager;

impl Stager for DescriptorStager {
    fn stage(
        &mut self,
        tensor: &TensorView,
        held: &HeldArtifact,
    ) -> Result<StagedBytes, IngestError> {
        let mut bytes = vec![0u8; tensor.span as usize];
        held.read_at(tensor.offset, &mut bytes)
            .map_err(|error| IngestError::Staging {
                tensor: tensor.name.clone(),
                detail: error.to_string(),
            })?;
        Ok(StagedBytes::new(bytes))
    }
}

pub struct LoadRequest<'a> {
    pub name: &'a str,
    pub adapter: &'a dyn ArtifactAdapter,
    pub bindings: &'a [TensorBinding],
    pub components: &'a [ComponentDecl],
    pub budget: Option<u64>,
    /// D-LI-03's expected whole-file SHA-256. When set, the held artifact must
    /// already carry a measured matching digest; unmeasured fails closed.
    pub expected_digest: Option<[u8; 32]>,
    /// Offered companion parts, each read through its own held descriptor.
    pub companions: &'a [CompanionInput<'a>],
    /// The proving manifest for the offered companion parts.
    pub companion_manifest: Option<&'a CompanionManifest>,
}

impl<'a> LoadRequest<'a> {
    pub fn single(name: &'a str, adapter: &'a dyn ArtifactAdapter) -> Self {
        Self {
            name,
            adapter,
            bindings: &[],
            components: &[],
            budget: None,
            expected_digest: None,
            companions: &[],
            companion_manifest: None,
        }
    }
}

/// One offered companion part. The adapter reads only that part's held file.
#[derive(Clone, Copy)]
pub struct CompanionInput<'a> {
    pub declared_index: u32,
    pub held: &'a HeldArtifact,
    pub adapter: &'a dyn ArtifactAdapter,
    pub expected_digest: Option<[u8; 32]>,
}

pub struct ShardInput<'a> {
    pub declared_index: u32,
    pub held: &'a HeldArtifact,
}

pub struct ShardLoadRequest<'a> {
    pub name: &'a str,
    pub declared_count: u32,
    pub adapter: &'a dyn ArtifactAdapter,
    pub bindings: &'a [TensorBinding],
    pub components: &'a [ComponentDecl],
    pub budget: Option<u64>,
    /// Expected per-shard whole-file digests; an offered shard without a
    /// matching measured digest fails closed.
    pub expected_digests: &'a [(u32, [u8; 32])],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartRole {
    Base,
    Shard,
    Companion,
}

/// One admitted file and the tensors it supplies. Offsets are always in that
/// file's own frame; nothing is rebased into another part.
#[derive(Clone, Debug, PartialEq)]
pub struct AdmittedPart {
    pub role: PartRole,
    pub declared_index: u32,
    pub identity: FileIdentity,
    pub tensors: Vec<TensorView>,
}

/// The admitted artifact's identity: one file, a declared shard set, or one
/// base file plus manifest-proven companion parts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AdmittedIdentity {
    Single(FileIdentity),
    Shards {
        declared_count: u32,
        parts: Vec<(u32, FileIdentity)>,
    },
    WithCompanion {
        base: FileIdentity,
        companions: Vec<(u32, FileIdentity)>,
    },
}

/// A published artifact: checked identity, admitted parts and staged payload.
/// The store holds it only after every fallible check passed.
pub struct PreparedArtifact {
    name: String,
    identity: AdmittedIdentity,
    components: ComponentTable,
    parts: Vec<AdmittedPart>,
    view: Option<ArtifactView>,
    payload: BTreeMap<String, StagedBytes>,
}

impl fmt::Debug for PreparedArtifact {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct("PreparedArtifact")
            .field("name", &self.name)
            .field("identity", &self.identity)
            .field("parts", &self.parts.len())
            .field("staged_tensors", &self.payload.len())
            .finish()
    }
}

impl PreparedArtifact {
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The base view for a single-file artifact. A sharded set has no single
    /// file view; use `parts()` and `identity()`.
    pub fn view(&self) -> Option<&ArtifactView> {
        self.view.as_ref()
    }

    pub fn identity(&self) -> &AdmittedIdentity {
        &self.identity
    }

    pub fn components(&self) -> &ComponentTable {
        &self.components
    }

    pub fn parts(&self) -> &[AdmittedPart] {
        &self.parts
    }

    pub fn tensors(&self) -> impl Iterator<Item = &TensorView> {
        self.parts.iter().flat_map(|part| part.tensors.iter())
    }

    pub fn tensor(&self, name: &str) -> Option<(&TensorView, &AdmittedPart)> {
        self.parts.iter().find_map(|part| {
            part.tensors
                .iter()
                .find(|tensor| tensor.name == name)
                .map(|tensor| (tensor, part))
        })
    }

    pub fn payload(&self, tensor: &str) -> Option<&[u8]> {
        self.payload.get(tensor).map(StagedBytes::bytes)
    }

    pub fn staged_len(&self) -> usize {
        self.payload.values().map(StagedBytes::len).sum()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CandidateIdentity {
    Single(FileIdentity),
    Set(Vec<(u32, FileIdentity)>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CandidateRecord {
    pub identity: CandidateIdentity,
    pub label: CandidateLabel,
    pub tensor_count: usize,
}

#[derive(Clone, Debug)]
pub struct CompanionRecord {
    pub view: ArtifactView,
    pub bound_to: Option<String>,
}

/// Registry of published artifacts plus metadata-only candidate and companion
/// records. Candidates and companions are never executable.
#[derive(Default)]
pub struct ArtifactStore {
    published: BTreeMap<String, Arc<PreparedArtifact>>,
    candidates: BTreeMap<String, CandidateRecord>,
    companions: BTreeMap<String, CompanionRecord>,
    identities: BTreeMap<(u64, u64), FileIdentity>,
    bindings: Vec<(String, CompanionBinding)>,
}

impl ArtifactStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn published(&self, name: &str) -> Option<&Arc<PreparedArtifact>> {
        self.published.get(name)
    }

    pub fn published_names(&self) -> impl Iterator<Item = &str> {
        self.published.keys().map(String::as_str)
    }

    pub fn is_empty(&self) -> bool {
        self.published.is_empty()
    }

    /// Record an observed identity once per inode. Hardlink aliases collapse to
    /// one entry, and a digest measured through any alias is retained for the
    /// inode even when another alias opened before the measurement.
    pub fn record_identity(&mut self, held: &HeldArtifact) -> Result<(), IngestError> {
        let key = held.identity().residency();
        match self.identities.get_mut(&key) {
            Some(existing) => {
                existing.verify_same(held.identity())?;
                if existing.digest != DigestState::NotMeasured
                    && held.identity().digest != DigestState::NotMeasured
                    && existing.digest != held.identity().digest
                {
                    return Err(IngestError::Identity {
                        field: IdentityField::Digest,
                    });
                }
                if existing.digest == DigestState::NotMeasured
                    && held.identity().digest != DigestState::NotMeasured
                {
                    existing.digest = held.identity().digest;
                    existing.coverage = held.identity().coverage;
                }
            }
            None => {
                self.identities.insert(key, held.identity().clone());
            }
        }
        Ok(())
    }

    pub fn identity(&self, dev: u64, ino: u64) -> Option<&FileIdentity> {
        self.identities.get(&(dev, ino))
    }

    pub fn recorded_identities(&self) -> usize {
        self.identities.len()
    }

    /// Record a candidate's label and its full identity tuple without admitting
    /// it. This is what carries a `dependency-unknown` base record.
    pub fn observe(
        &mut self,
        name: &str,
        view: &ArtifactView,
        decls: &[ComponentDecl],
    ) -> CandidateRecord {
        let record = CandidateRecord {
            identity: CandidateIdentity::Single(view.identity.clone()),
            label: label_artifact(view, decls),
            tensor_count: view.tensors.len(),
        };
        self.candidates.insert(name.to_owned(), record.clone());
        record
    }

    /// Label a shard set with its component declarations and record every
    /// offered shard identity, whether or not the set is complete.
    pub fn observe_set(
        &mut self,
        name: &str,
        set: &ShardSet,
        decls: &[ComponentDecl],
    ) -> CandidateRecord {
        let record = CandidateRecord {
            identity: CandidateIdentity::Set(
                set.shards
                    .iter()
                    .map(|shard| (shard.declared_index, shard.view.identity.clone()))
                    .collect(),
            ),
            label: set.label(decls),
            tensor_count: set.join().map(|joined| joined.tensors.len()).unwrap_or(0),
        };
        self.candidates.insert(name.to_owned(), record.clone());
        record
    }

    pub fn candidate(&self, name: &str) -> Option<&CandidateRecord> {
        self.candidates.get(name)
    }

    /// Keep an unpaired companion. It is not a base and is never discarded as
    /// scrap; only a proving manifest binds it.
    pub fn retain_companion(&mut self, name: &str, view: ArtifactView) {
        self.companions.insert(
            name.to_owned(),
            CompanionRecord {
                view,
                bound_to: None,
            },
        );
    }

    pub fn companion(&self, name: &str) -> Option<&CompanionRecord> {
        self.companions.get(name)
    }

    pub fn bindings(&self) -> &[(String, CompanionBinding)] {
        &self.bindings
    }

    fn note_binding(&mut self, identity: &AdmittedIdentity, binding: &CompanionBinding) {
        let base = match identity {
            AdmittedIdentity::WithCompanion { base, .. } => base.residency(),
            _ => (0, 0),
        };
        let key = binding
            .parts
            .iter()
            .map(|part| format!("{}:{}", part.identity.ino, part.declared_index))
            .collect::<Vec<_>>()
            .join(",");
        self.bindings
            .push((format!("{}:{}:{key}", base.0, base.1), binding.clone()));
    }

    /// Validate, stage, re-verify and publish one file, optionally with
    /// manifest-proven companion parts. Publish is the last step: every fallible
    /// check (including identity bookkeeping) runs before it, so any failure
    /// leaves the store empty and drops every staged buffer.
    pub fn load(
        &mut self,
        held: &HeldArtifact,
        request: &LoadRequest<'_>,
        stager: &mut dyn Stager,
    ) -> Result<Arc<PreparedArtifact>, IngestError> {
        if self.published.contains_key(request.name) {
            return Err(IngestError::AlreadyRegistered {
                name: request.name.to_owned(),
            });
        }
        held.verify_held()?;
        let view = request.adapter.read(held)?;
        view.identity.verify_same(held.identity())?;
        if let Some(expected) = request.expected_digest {
            held.identity().require_digest(expected)?;
        }
        if view.tensors.is_empty() {
            return Err(IngestError::Container {
                detail: "tensor table is empty".to_owned(),
            });
        }
        check_bindings(&view.tensors, request.bindings)?;

        let (components, binding, companions) =
            match (request.companion_manifest, request.companions.is_empty()) {
                (None, true) => (
                    check_artifact(view.clone(), request.components)?.components,
                    None,
                    Vec::new(),
                ),
                (Some(manifest), false) => {
                    let mut offered = Vec::with_capacity(request.companions.len());
                    for input in request.companions {
                        input.held.verify_held()?;
                        let part = input.adapter.read(input.held)?;
                        part.identity.verify_same(input.held.identity())?;
                        if let Some(expected) = input.expected_digest {
                            input.held.identity().require_digest(expected)?;
                        }
                        offered.push(CompanionPartView::new(input.declared_index, part));
                    }
                    let mut table = resolve_components(
                        request.components,
                        view.tensors.iter().map(|tensor| tensor.name.as_str()),
                    )?;
                    let binding = bind_companion_parts(&view, &offered, manifest, &table)?;
                    table = table.bound(&manifest.components)?;
                    ensure_complete(&table)?;
                    (table, Some(binding), request.companions.to_vec())
                }
                _ => {
                    return Err(IngestError::Manifest {
                        detail:
                            "a companion manifest and its offered parts must be supplied together"
                                .to_owned(),
                    });
                }
            };

        let mut required = view.tensor_bytes()?;
        if let Some(binding) = &binding {
            for part in &binding.parts {
                for tensor in &part.tensors {
                    required = required
                        .checked_add(tensor.span)
                        .ok_or(IngestError::Container {
                            detail: "tensor byte total overflow".to_owned(),
                        })?;
                }
            }
        }
        if let Some(budget) = request.budget
            && required > budget
        {
            return Err(IngestError::BudgetExceeded { budget, required });
        }

        let mut payload = BTreeMap::new();
        for tensor in &view.tensors {
            payload.insert(tensor.name.clone(), stager.stage(tensor, held)?);
        }
        if let Some(binding) = &binding {
            for part in &binding.parts {
                let input = companions
                    .iter()
                    .find(|input| input.declared_index == part.declared_index)
                    .ok_or_else(|| IngestError::Manifest {
                        detail: "companion part disappeared during staging".to_owned(),
                    })?;
                for tensor in &part.tensors {
                    if payload.contains_key(&tensor.name) {
                        return Err(IngestError::UnprovenCompanion {
                            detail: format!(
                                "companion tensor {} duplicates a base tensor",
                                tensor.name
                            ),
                        });
                    }
                    payload.insert(tensor.name.clone(), stager.stage(tensor, input.held)?);
                }
            }
        }

        // Publish-on-pass: re-verify every descriptor after staging, and record
        // every identity (the last fallible bookkeeping) before publish.
        held.verify_held()?;
        for input in &companions {
            input.held.verify_held()?;
        }
        self.record_identity(held)?;
        for input in &companions {
            self.record_identity(input.held)?;
        }

        let mut parts = vec![AdmittedPart {
            role: PartRole::Base,
            declared_index: 0,
            identity: view.identity.clone(),
            tensors: view.tensors.clone(),
        }];
        let identity = if let Some(binding) = &binding {
            for part in &binding.parts {
                parts.push(AdmittedPart {
                    role: PartRole::Companion,
                    declared_index: part.declared_index,
                    identity: part.identity.clone(),
                    tensors: part.tensors.clone(),
                });
            }
            AdmittedIdentity::WithCompanion {
                base: view.identity.clone(),
                companions: binding
                    .parts
                    .iter()
                    .map(|part| (part.declared_index, part.identity.clone()))
                    .collect(),
            }
        } else {
            AdmittedIdentity::Single(view.identity.clone())
        };
        let prepared = Arc::new(PreparedArtifact {
            name: request.name.to_owned(),
            identity: identity.clone(),
            components,
            parts,
            view: Some(view),
            payload,
        });
        if let Some(binding) = &binding {
            self.note_binding(&identity, binding);
        }
        self.published
            .insert(request.name.to_owned(), Arc::clone(&prepared));
        Ok(prepared)
    }

    /// Admit a declared shard set as one artifact. The same join that reports
    /// typed missing/duplicate/conflicting failures gates the publish; every
    /// tensor is staged from the shard that declares it.
    pub fn load_shards(
        &mut self,
        inputs: &[ShardInput<'_>],
        request: &ShardLoadRequest<'_>,
        stager: &mut dyn Stager,
    ) -> Result<Arc<PreparedArtifact>, IngestError> {
        if self.published.contains_key(request.name) {
            return Err(IngestError::AlreadyRegistered {
                name: request.name.to_owned(),
            });
        }
        let mut descriptors = Vec::with_capacity(inputs.len());
        let mut helds: BTreeMap<u32, &HeldArtifact> = BTreeMap::new();
        for input in inputs {
            input.held.verify_held()?;
            let view = request.adapter.read(input.held)?;
            view.identity.verify_same(input.held.identity())?;
            if let Some((_, expected)) = request
                .expected_digests
                .iter()
                .find(|(index, _)| *index == input.declared_index)
            {
                input.held.identity().require_digest(*expected)?;
            }
            if helds.insert(input.declared_index, input.held).is_some() {
                return Err(IngestError::DuplicateShard {
                    index: input.declared_index,
                });
            }
            descriptors.push(ShardDescriptor::new(input.declared_index, view));
        }
        let set = ShardSet::new(request.declared_count, descriptors);
        let joined = set.join()?;
        if joined.tensors.is_empty() {
            return Err(IngestError::Container {
                detail: "shard set has an empty tensor table".to_owned(),
            });
        }
        check_bindings(&joined.tensors, request.bindings)?;
        let components = resolve_components(
            request.components,
            joined.tensors.iter().map(|tensor| tensor.name.as_str()),
        )?;
        ensure_complete(&components)?;
        let required = joined
            .tensors
            .iter()
            .try_fold(0u64, |total, tensor| total.checked_add(tensor.span))
            .ok_or(IngestError::Container {
                detail: "tensor byte total overflow".to_owned(),
            })?;
        if let Some(budget) = request.budget
            && required > budget
        {
            return Err(IngestError::BudgetExceeded { budget, required });
        }

        let mut payload = BTreeMap::new();
        for shard in &joined.shards {
            let held = helds
                .get(&shard.declared_index)
                .ok_or_else(|| IngestError::Manifest {
                    detail: "joined shard has no offered handle".to_owned(),
                })?;
            for tensor in &shard.view.tensors {
                payload.insert(tensor.name.clone(), stager.stage(tensor, held)?);
            }
        }
        for held in helds.values() {
            held.verify_held()?;
        }
        for held in helds.values() {
            self.record_identity(held)?;
        }

        let parts: Vec<AdmittedPart> = joined
            .shards
            .iter()
            .map(|shard| AdmittedPart {
                role: PartRole::Shard,
                declared_index: shard.declared_index,
                identity: shard.view.identity.clone(),
                tensors: shard.view.tensors.clone(),
            })
            .collect();
        let identity = AdmittedIdentity::Shards {
            declared_count: request.declared_count,
            parts: parts
                .iter()
                .map(|part| (part.declared_index, part.identity.clone()))
                .collect(),
        };
        let prepared = Arc::new(PreparedArtifact {
            name: request.name.to_owned(),
            identity,
            components,
            parts,
            view: None,
            payload,
        });
        self.published
            .insert(request.name.to_owned(), Arc::clone(&prepared));
        Ok(prepared)
    }
}

/// The runtime-facing entry point. It takes no container and has no family
/// branch; adapters are the only code that knows GGUF from native.
pub fn prepare_view(checked: &CheckedArtifact) -> &ArtifactView {
    &checked.view
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::OpenOptions;
    use std::time::{Duration, SystemTime};

    #[test]
    fn measure_whole_file_verifies_the_descriptor_after_the_stream() {
        let dir = std::env::temp_dir().join(format!(
            "rustilio-artifact-measure-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("measure.bin");
        std::fs::write(&path, vec![0x5au8; 2 * HASH_CHUNK_BYTES + 17]).unwrap();
        let mut held = HeldArtifact::open(&path).unwrap();
        let label = CandidateLabel {
            completeness: Completeness::Complete,
            reasons: Vec::new(),
            evidence: EvidenceState::SparseHeader,
            dependency: DependencyState::Complete,
        };
        let opened = path.clone();
        let mut mutated = false;
        let error = held
            .measure_whole_file_with(&label, || {
                if !mutated {
                    mutated = true;
                    OpenOptions::new()
                        .write(true)
                        .open(&opened)
                        .unwrap()
                        .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000))
                        .unwrap();
                }
            })
            .unwrap_err();
        assert!(
            matches!(error, IngestError::Identity { .. }),
            "post-stream verification must fail closed: {error:?}"
        );
        assert_eq!(held.identity().digest, DigestState::NotMeasured);
        assert_eq!(held.identity().coverage, Coverage::SparseHeader);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
