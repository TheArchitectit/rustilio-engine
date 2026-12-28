// spec: product-core-02, product-core-03, product-core-04
//! Bounded GGUF v3 directory adapter.
//!
//! Reads a bounded prefix from offset 0 through the held descriptor (a 64 KiB
//! window, growing in steps to 32 MiB when the directory is larger), and
//! derives the metadata, the declared tensor table and the absolute byte spans
//! from it. When the header is smaller than the window the prefix can overlap
//! the first body bytes; no tensor body is decoded, hashed or interpreted, and
//! the evidence stays `SparseHeader` until an explicit whole-file stream. The
//! result is the container-neutral `ArtifactView`.

use super::{
    ArtifactAdapter, ArtifactView, DType, FileLabel, HeldArtifact, IngestError, LabelReport,
    MAX_HEADER_BYTES, MetaValue, SidecarRef, TensorView, check_labels,
};
use std::collections::{BTreeMap, BTreeSet};

const MAX_METADATA: u64 = 4096;
const MAX_TENSORS: u64 = 32_768;
const MAX_ITEMS: u64 = 1_048_576;
const MAX_NAME_BYTES: u64 = 1024;
const MAX_STRING_BYTES: u64 = 2 * 1024 * 1024;

fn container(detail: impl Into<String>) -> IngestError {
    IngestError::Container {
        detail: detail.into(),
    }
}

/// The default GGUF adapter. The file name is read only to report a misleading
/// advisory label; it never decides a tensor fact.
#[derive(Clone, Debug, Default)]
pub struct GgufAdapter;

impl ArtifactAdapter for GgufAdapter {
    fn read(&self, held: &HeldArtifact) -> Result<ArtifactView, IngestError> {
        let directory = read_directory(held)?;
        let mut tensors = Vec::with_capacity(directory.tensors.len());
        for raw in directory.tensors {
            let tensor = TensorView::new(raw.name, raw.dtype, raw.shape, raw.offset, raw.span)?;
            tensor.check_geometry()?;
            tensors.push(tensor);
        }
        tensors.sort_by(|a, b| a.name.cmp(&b.name));
        check_overlaps(&tensors)?;

        let declared_file_type = directory
            .file_type
            .and_then(DType::from_gguf_file_type)
            .map(str::to_owned);
        let label = FileLabel {
            filename: held
                .path()
                .file_name()
                .map(|name| name.to_string_lossy().into_owned()),
            declared_file_type,
        };
        let labels: LabelReport = check_labels(&label, &tensors);

        let mut tokenizer = None;
        let mut templates = BTreeMap::new();
        let mut sidecars = BTreeSet::new();
        if let Some(MetaValue::Text(model)) = directory.metadata.get("tokenizer.ggml.model") {
            tokenizer = Some(SidecarRef::new("tokenizer", model.clone()));
            sidecars.insert(("tokenizer", model.clone()));
        }
        if let Some(MetaValue::Text(template)) = directory.metadata.get("tokenizer.chat_template") {
            templates.insert(
                "chat_template".to_owned(),
                SidecarRef::new("chat_template", template.clone()),
            );
            sidecars.insert(("chat_template", template.clone()));
        }
        let sidecars = sidecars
            .into_iter()
            .map(|(kind, value)| SidecarRef::new(kind, value))
            .collect();

        Ok(ArtifactView {
            identity: held.identity().clone(),
            tensors,
            metadata: directory.metadata,
            tokenizer,
            templates,
            sidecars,
            labels,
        })
    }
}

/// Grow the header window only while the prefix is genuinely truncated. Bytes
/// beyond the bounded prefix are not read; the prefix itself may include the
/// first body bytes when the header is smaller than the window.
fn read_directory(held: &HeldArtifact) -> Result<Directory, IngestError> {
    let mut window = 64 * 1024usize;
    loop {
        let want = held.identity().len.min(window as u64) as usize;
        let mut prefix = vec![0u8; want];
        held.read_at(0, &mut prefix)?;
        match Directory::parse(&prefix, held.identity().len) {
            Ok(directory) => return Ok(directory),
            Err(IngestError::Container { detail })
                if detail == "truncated GGUF header"
                    && want < held.identity().len as usize
                    && window < MAX_HEADER_BYTES =>
            {
                window = (window * 4).min(MAX_HEADER_BYTES);
            }
            Err(error) => return Err(error),
        }
    }
}

fn check_overlaps(tensors: &[TensorView]) -> Result<(), IngestError> {
    let mut intervals: Vec<(u64, u64)> = tensors
        .iter()
        .map(|tensor| (tensor.offset, tensor.offset + tensor.span))
        .collect();
    intervals.sort_unstable();
    if intervals.windows(2).any(|pair| pair[0].1 > pair[1].0) {
        return Err(container("overlapping tensor spans"));
    }
    Ok(())
}

struct RawTensor {
    name: String,
    dtype: DType,
    shape: Vec<u64>,
    offset: u64,
    span: u64,
}

struct Directory {
    metadata: BTreeMap<String, MetaValue>,
    tensors: Vec<RawTensor>,
    file_type: Option<u32>,
}

struct Input<'a> {
    all: &'a [u8],
    at: usize,
}

impl<'a> Input<'a> {
    fn bytes(&mut self, count: usize) -> Result<&'a [u8], IngestError> {
        let end = self
            .at
            .checked_add(count)
            .ok_or_else(|| container("header position overflow"))?;
        let data = self
            .all
            .get(self.at..end)
            .ok_or_else(|| container("truncated GGUF header"))?;
        self.at = end;
        Ok(data)
    }

    fn u32(&mut self) -> Result<u32, IngestError> {
        let mut bytes = [0u8; 4];
        bytes.copy_from_slice(self.bytes(4)?);
        Ok(u32::from_le_bytes(bytes))
    }

    fn u64(&mut self) -> Result<u64, IngestError> {
        let mut bytes = [0u8; 8];
        bytes.copy_from_slice(self.bytes(8)?);
        Ok(u64::from_le_bytes(bytes))
    }

    fn string(&mut self, limit: u64) -> Result<&'a str, IngestError> {
        let len = self.u64()?;
        if len > limit {
            return Err(container("GGUF string exceeds its limit"));
        }
        let count = usize::try_from(len).map_err(|_| container("GGUF string length overflow"))?;
        std::str::from_utf8(self.bytes(count)?).map_err(|_| container("GGUF string is not UTF-8"))
    }

    fn scalar_width(kind: u32) -> Option<usize> {
        Some(match kind {
            0 | 1 | 7 => 1,
            2 | 3 => 2,
            4..=6 => 4,
            10..=12 => 8,
            _ => return None,
        })
    }
}

impl Directory {
    fn parse(prefix: &[u8], file_len: u64) -> Result<Self, IngestError> {
        let mut input = Input {
            all: &prefix[..prefix.len().min(MAX_HEADER_BYTES)],
            at: 0,
        };
        if input.bytes(4)? != b"GGUF" {
            return Err(container("not a GGUF container"));
        }
        if input.u32()? != 3 {
            return Err(container("only little-endian GGUF v3 is supported"));
        }
        let tensor_count = input.u64()?;
        let metadata_count = input.u64()?;
        if tensor_count == 0 || tensor_count > MAX_TENSORS {
            return Err(container("GGUF tensor count is empty or exceeds its limit"));
        }
        if metadata_count > MAX_METADATA {
            return Err(container("GGUF metadata count exceeds its limit"));
        }
        let mut metadata = BTreeMap::new();
        let mut file_type = None;
        for _ in 0..metadata_count {
            let key = input.string(MAX_NAME_BYTES)?;
            if key.is_empty() || metadata.contains_key(key) {
                return Err(container("GGUF metadata key is empty or duplicated"));
            }
            let value = read_metadata_value(&mut input)?;
            if key == "general.file_type"
                && let MetaValue::Unsigned(number) = value
            {
                file_type = u32::try_from(number).ok();
            }
            metadata.insert(key.to_owned(), value);
        }
        let alignment = match metadata.get("general.alignment") {
            None => 32,
            Some(MetaValue::Unsigned(value)) if *value >= 8 && value.is_multiple_of(8) => *value,
            _ => return Err(container("invalid GGUF tensor alignment")),
        };
        let mut raw_tensors = Vec::with_capacity(tensor_count as usize);
        let mut seen = BTreeSet::new();
        for _ in 0..tensor_count {
            let name = input.string(MAX_NAME_BYTES)?.to_owned();
            if name.is_empty() || !seen.insert(name.clone()) {
                return Err(container("GGUF tensor name is empty or duplicated"));
            }
            let dims = input.u32()?;
            if !(1..=8).contains(&dims) {
                return Err(container("invalid GGUF tensor dimension count"));
            }
            let mut shape = Vec::with_capacity(dims as usize);
            for _ in 0..dims {
                let width = input.u64()?;
                if width == 0 {
                    return Err(container("GGUF tensor has a zero dimension"));
                }
                shape.push(width);
            }
            let tag = input.u32()?;
            let dtype = DType::from_gguf_tag(tag).ok_or_else(|| IngestError::UnsupportedDtype {
                tensor: name.clone(),
                dtype: tag.to_string(),
            })?;
            let relative = input.u64()?;
            if !relative.is_multiple_of(alignment) {
                return Err(container("unaligned GGUF tensor offset"));
            }
            let (block, block_bytes) = dtype
                .geometry()
                .ok_or_else(|| container("GGUF tensor type has no geometry"))?;
            let elements = shape
                .iter()
                .try_fold(1u64, |total, &dim| total.checked_mul(dim));
            let Some(elements) = elements else {
                return Err(container("GGUF tensor element count overflow"));
            };
            if !elements.is_multiple_of(block) {
                return Err(container("GGUF row is not a whole number of blocks"));
            }
            let span = (elements / block)
                .checked_mul(block_bytes)
                .ok_or_else(|| container("GGUF tensor byte length overflow"))?;
            raw_tensors.push(RawTensor {
                name,
                dtype,
                shape,
                offset: relative,
                span,
            });
        }
        let base = input.at as u64;
        let padding = (alignment - base % alignment) % alignment;
        let pad_len = usize::try_from(padding).map_err(|_| container("padding overflow"))?;
        if input.bytes(pad_len)?.iter().any(|&byte| byte != 0) {
            return Err(container("nonzero GGUF index padding"));
        }
        let data_offset = input.at as u64;
        for tensor in &mut raw_tensors {
            tensor.offset = data_offset
                .checked_add(tensor.offset)
                .ok_or_else(|| container("GGUF tensor start overflow"))?;
            let end = tensor
                .offset
                .checked_add(tensor.span)
                .ok_or_else(|| container("GGUF tensor end overflow"))?;
            if end > file_len {
                return Err(container("GGUF tensor extends beyond the file"));
            }
        }
        Ok(Self {
            metadata,
            tensors: raw_tensors,
            file_type,
        })
    }
}

fn read_metadata_value(input: &mut Input<'_>) -> Result<MetaValue, IngestError> {
    fn scalar(input: &mut Input<'_>, kind: u32) -> Result<MetaValue, IngestError> {
        let width = Input::scalar_width(kind)
            .ok_or_else(|| container("unknown or nested GGUF metadata type"))?;
        let bytes = input.bytes(width)?;
        Ok(match kind {
            0 => MetaValue::Unsigned(u64::from(bytes[0])),
            1 => MetaValue::Signed(i64::from(bytes[0] as i8)),
            2 => MetaValue::Unsigned(u64::from(u16::from_le_bytes(
                bytes.try_into().expect("2-byte scalar"),
            ))),
            3 => MetaValue::Signed(i64::from(i16::from_le_bytes(
                bytes.try_into().expect("2-byte scalar"),
            ))),
            4 => MetaValue::Unsigned(u64::from(u32::from_le_bytes(
                bytes.try_into().expect("4-byte scalar"),
            ))),
            5 => MetaValue::Signed(i64::from(i32::from_le_bytes(
                bytes.try_into().expect("4-byte scalar"),
            ))),
            6 => MetaValue::Float(f64::from(f32::from_le_bytes(
                bytes.try_into().expect("4-byte scalar"),
            ))),
            7 => {
                if bytes[0] > 1 {
                    return Err(container("invalid GGUF boolean"));
                }
                MetaValue::Bool(bytes[0] != 0)
            }
            10 => MetaValue::Unsigned(u64::from_le_bytes(bytes.try_into().expect("8-byte scalar"))),
            11 => MetaValue::Signed(i64::from_le_bytes(bytes.try_into().expect("8-byte scalar"))),
            12 => MetaValue::Float(f64::from_le_bytes(bytes.try_into().expect("8-byte scalar"))),
            _ => return Err(container("unknown GGUF metadata scalar")),
        })
    }

    let kind = input.u32()?;
    match kind {
        8 => Ok(MetaValue::Text(input.string(MAX_STRING_BYTES)?.to_owned())),
        9 => {
            let element = input.u32()?;
            let count = input.u64()?;
            if count > MAX_ITEMS {
                return Err(container("GGUF array length exceeds its limit"));
            }
            if element == 8 {
                for _ in 0..count {
                    input.string(MAX_STRING_BYTES)?;
                }
            } else {
                let width = Input::scalar_width(element)
                    .ok_or_else(|| container("unknown GGUF array element type"))?;
                let count =
                    usize::try_from(count).map_err(|_| container("GGUF array length overflow"))?;
                let total = width
                    .checked_mul(count)
                    .ok_or_else(|| container("GGUF array byte length overflow"))?;
                input.bytes(total)?;
            }
            Ok(MetaValue::Array { element, count })
        }
        other => scalar(input, other),
    }
}
