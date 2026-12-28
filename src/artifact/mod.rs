// spec: product-core-02, product-core-03, product-core-04, product-core-05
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
        } else {
            return Ok(());
        };
        Err(IngestError::Identity { field })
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
        if label.completeness != Completeness::Complete {
            return Err(IngestError::DigestOnPartial);
        }
        let mut hasher = Sha256::new();
        let mut offset = 0u64;
        let mut buf = vec![0u8; HASH_CHUNK_BYTES];
        while offset < self.identity.len {
            let want = (self.identity.len - offset).min(HASH_CHUNK_BYTES as u64) as usize;
            self.read_at(offset, &mut buf[..want])?;
            hasher.update(&buf[..want]);
            offset += want as u64;
        }
        let digest: [u8; 32] = hasher.finalize().into();
        self.identity.digest = DigestState::WholeFile(digest);
        self.identity.coverage = Coverage::WholeFile;
        Ok(digest)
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
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComponentEntry {
    pub requirement: Requirement,
    pub present: bool,
    pub bound_external: bool,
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

    pub fn with_companion(&self, binding: &CompanionBinding) -> Result<ArtifactView, IngestError> {
        let mut combined = self.clone();
        for tensor in &binding.tensors {
            if combined.tensor(&tensor.name).is_some() {
                return Err(IngestError::UnprovenCompanion {
                    detail: format!(
                        "companion tensor {} already exists in the base",
                        tensor.name
                    ),
                });
            }
            combined.tensors.push(tensor.clone());
        }
        combined.tensors.sort_by(|a, b| a.name.cmp(&b.name));
        combined.sidecars.extend(binding.sidecars.clone());
        Ok(combined)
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
    let components = ComponentTable::resolve(decls, view.tensors.iter().map(|t| t.name.as_str()))?;
    match components.dependency_state() {
        DependencyState::Complete => Ok(CheckedArtifact { view, components }),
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
// Proving companion manifests
// ---------------------------------------------------------------------------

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

#[derive(Clone, Debug, PartialEq)]
pub struct CompanionBinding {
    pub declared_index: u32,
    pub components: Vec<String>,
    pub tensors: Vec<TensorView>,
    pub sidecars: Vec<SidecarRef>,
    pub identity: FileIdentity,
}

/// Bind a companion set only when a manifest proves its index, tensor names,
/// shapes, dtypes and identity against the base. No directory proximity, no
/// assumed optionality, no scrap.
pub fn bind_companion(
    base: &ArtifactView,
    companion: &ArtifactView,
    manifest: &CompanionManifest,
) -> Result<CompanionBinding, IngestError> {
    base.identity
        .verify_same(&manifest.base)
        .map_err(|_| IngestError::UnprovenCompanion {
            detail: "manifest base identity does not match the base artifact".to_owned(),
        })?;
    let [part] = manifest.parts.as_slice() else {
        return Err(IngestError::UnprovenCompanion {
            detail: "exactly one companion part is required by this contract".to_owned(),
        });
    };
    part.identity
        .verify_same(&companion.identity)
        .map_err(|_| IngestError::UnprovenCompanion {
            detail: "manifest part identity does not match the companion".to_owned(),
        })?;
    check_bindings(&companion.tensors, &part.tensors).map_err(|error| {
        IngestError::UnprovenCompanion {
            detail: error.to_string(),
        }
    })?;
    if companion.tensors.len() != part.tensors.len() {
        let bound: BTreeSet<&str> = part.tensors.iter().map(|b| b.name.as_str()).collect();
        let unbound = companion
            .tensors
            .iter()
            .find(|tensor| !bound.contains(tensor.name.as_str()))
            .map(|tensor| tensor.name.clone())
            .unwrap_or_else(|| "unknown".to_owned());
        return Err(IngestError::UnprovenCompanion {
            detail: format!("companion tensor {unbound} is not bound by the manifest"),
        });
    }
    for component in &manifest.components {
        let proven = companion.tensors.iter().any(|tensor| {
            tensor_has_prefix(&tensor.name, component)
                || part
                    .tensors
                    .iter()
                    .any(|binding| tensor_has_prefix(&binding.name, component))
        });
        if !proven {
            return Err(IngestError::UnprovenCompanion {
                detail: format!("component {component} is not supplied by the companion"),
            });
        }
    }
    Ok(CompanionBinding {
        declared_index: part.declared_index,
        components: manifest.components.clone(),
        tensors: companion.tensors.clone(),
        sidecars: companion.sidecars.clone(),
        identity: companion.identity.clone(),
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
}

/// A published artifact: checked view plus staged payload. The store holds it
/// only after every check passed.
pub struct PreparedArtifact {
    name: String,
    checked: CheckedArtifact,
    payload: BTreeMap<String, StagedBytes>,
}

impl fmt::Debug for PreparedArtifact {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct("PreparedArtifact")
            .field("name", &self.name)
            .field("view", &self.checked.view)
            .field("staged_tensors", &self.payload.len())
            .finish()
    }
}

impl PreparedArtifact {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn view(&self) -> &ArtifactView {
        &self.checked.view
    }

    pub fn components(&self) -> &ComponentTable {
        &self.checked.components
    }

    pub fn payload(&self, tensor: &str) -> Option<&[u8]> {
        self.payload.get(tensor).map(StagedBytes::bytes)
    }

    pub fn staged_len(&self) -> usize {
        self.payload.values().map(StagedBytes::len).sum()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CandidateRecord {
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

    /// Record a candidate's label without admitting it. This is what carries a
    /// `dependency-unknown` base record when a required component is absent.
    pub fn observe(
        &mut self,
        name: &str,
        view: &ArtifactView,
        decls: &[ComponentDecl],
    ) -> CandidateRecord {
        let record = CandidateRecord {
            label: label_artifact(view, decls),
            tensor_count: view.tensors.len(),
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

    pub fn bind_companion(
        &mut self,
        base: &ArtifactView,
        companion_name: &str,
        manifest: &CompanionManifest,
    ) -> Result<CompanionBinding, IngestError> {
        let (binding, key) = {
            let record = self.companions.get_mut(companion_name).ok_or_else(|| {
                IngestError::UnprovenCompanion {
                    detail: format!("no retained companion {companion_name}"),
                }
            })?;
            let binding = bind_companion(base, &record.view, manifest)?;
            let (base_dev, base_ino) = base.identity.residency();
            let (part_dev, part_ino) = record.view.identity.residency();
            record.bound_to = Some(format!("{base_dev}:{base_ino}"));
            let key = format!("{base_ino}:{part_dev}:{part_ino}");
            (binding, key)
        };
        self.bindings.push((key, binding.clone()));
        Ok(binding)
    }

    pub fn bindings(&self) -> &[(String, CompanionBinding)] {
        &self.bindings
    }

    /// Validate, stage, re-verify and publish. Any failure drops staging and
    /// leaves no registered artifact; a retry starts from an empty store entry.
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
        if view.tensors.is_empty() {
            return Err(IngestError::Container {
                detail: "tensor table is empty".to_owned(),
            });
        }
        check_bindings(&view.tensors, request.bindings)?;
        let checked = check_artifact(view, request.components)?;
        let required = checked.view.tensor_bytes()?;
        if let Some(budget) = request.budget
            && required > budget
        {
            return Err(IngestError::BudgetExceeded { budget, required });
        }
        let mut payload = BTreeMap::new();
        for tensor in &checked.view.tensors {
            let bytes = stager.stage(tensor, held)?;
            payload.insert(tensor.name.clone(), bytes);
        }
        // Publish-on-pass: re-verify the descriptor after staging so a
        // replacement or rewrite during the load fails closed.
        held.verify_held()?;
        let prepared = Arc::new(PreparedArtifact {
            name: request.name.to_owned(),
            checked,
            payload,
        });
        self.published
            .insert(request.name.to_owned(), Arc::clone(&prepared));
        self.record_identity(held)?;
        Ok(prepared)
    }
}

/// The runtime-facing entry point. It takes no container and has no family
/// branch; adapters are the only code that knows GGUF from native.
pub fn prepare_view(checked: &CheckedArtifact) -> &ArtifactView {
    &checked.view
}
