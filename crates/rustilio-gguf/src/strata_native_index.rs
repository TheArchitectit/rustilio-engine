//! Bounded metadata index for Inkling text and vision native packs. The bound
//! reader offers Section 1 windows, Section 4 scalar SF4/MX8 rows, and bounded
//! scalar SF4/MX8 and S_K expert evaluation, with or without native top-eight
//! routing and one-token reduction. A separate session adds RMS normalization,
//! static MLP ShortConv and residual. No weight digest or model graph runs here.

use std::{
    collections::HashSet,
    io::{Read, Seek, SeekFrom},
    sync::Arc,
};

use ruzstd::decoding::StreamingDecoder;
use serde::Deserialize;
use sha2::{Digest, Sha256};

use rustilio_base::{Error, Result};

mod attention_depth;
pub use attention_depth::{NativeScalarAttentionDepth, NativeScalarCoreMessages};
mod attention_tail;
pub use attention_tail::{NativeScalarAttentionTail, NativeScalarAttentionTailStep};
mod attention_precache;
pub use attention_precache::{NativeScalarPrecacheSession, NativeScalarPrecacheStep};
mod attention_projection;
pub use attention_projection::{NativeAttentionInputs, NativeScalarAttentionProjections};
mod expert_rows;
mod first_local_visit;
pub use first_local_visit::{
    NativeScalarFirstCoreBlockPrefix, NativeScalarFirstCoreBlockPrefixDraft,
    NativeScalarFirstCoreBlockPrefixStep, NativeScalarFirstCorePassPrefix,
    NativeScalarFirstCorePassPrefixDraft, NativeScalarFirstCorePassPrefixStep,
    NativeScalarFirstCorePrefix, NativeScalarFirstCorePrefixDraft, NativeScalarFirstCorePrefixStep,
    NativeScalarFirstLocalDraft, NativeScalarFirstLocalStep, NativeScalarFirstLocalVisit,
    NativeScalarFirstRepeatBlockPrefix, NativeScalarFirstRepeatBlockPrefixDraft,
    NativeScalarFirstRepeatBlockPrefixStep, NativeScalarFirstRepeatInputs,
    NativeScalarFirstRepeatPassPrefix, NativeScalarFirstRepeatPassPrefixDraft,
    NativeScalarFirstRepeatPassPrefixStep, NativeScalarFirstRepeatPrefix,
    NativeScalarFirstRepeatPrefixDraft, NativeScalarFirstRepeatPrefixStep,
    NativeScalarFirstRepeatedDraft, NativeScalarFirstRepeatedStep, NativeScalarFirstRepeatedVisit,
    NativeScalarGreedyText, NativeScalarGreedyTextDraft, NativeScalarLocalPrelude,
    NativeScalarLocalPreludeDraft, NativeScalarLocalPreludeStep, NativeScalarMixedPrelude,
    NativeScalarMixedPreludeDraft, NativeScalarMixedPreludeStep,
    NativeScalarSecondRepeatPassPrefix, NativeScalarSecondRepeatPassPrefixDraft,
    NativeScalarSecondRepeatPassPrefixStep, NativeScalarSecondRepeatPrefix,
    NativeScalarSecondRepeatPrefixDraft, NativeScalarSecondRepeatPrefixStep, NativeScalarTextBody,
    NativeScalarTextBodyDraft, NativeScalarTextBodyStep, NativeScalarTextHeadDraft,
    NativeScalarTextKvPlan, NativeScalarTwoLocalDraft, NativeScalarTwoLocalPrelude,
    NativeScalarTwoLocalStep,
};
mod gqa;
pub use gqa::{NativeScalarGqa, NativeScalarGqaInputs, NativeScalarGqaOutput};
mod kv_fp16;
pub use kv_fp16::{NativeScalarFp16Kv, NativeScalarFp16KvAppend, NativeScalarKvMode};
mod lag_stage;
pub use lag_stage::NativeScalarLagStage;
mod loop_controller;
pub use loop_controller::{NativeScalarControllerKind, NativeScalarLoopController};
mod mlp_boundary;
#[cfg(unix)]
mod positioned_file;
pub use mlp_boundary::{NativeScalarMlpSession, NativeScalarMlpStep};
#[cfg(unix)]
pub use positioned_file::NativePositionedFile;
mod routed_experts;
mod sk_experts;
mod static_read_cache;
use static_read_cache::StaticReadCache;
pub use static_read_cache::{MAX_STATIC_CACHE_PAYLOAD_BYTES, NativeStaticCacheStats};
#[cfg(feature = "inkling2-tokenizer")]
mod text_runtime;
mod token_boundaries;
pub use expert_rows::{MAX_NATIVE_EXPERT_BODY_BYTES, NativeExpertMatrix};
pub use routed_experts::NativeRoutedExpertOutput;
#[cfg(feature = "inkling2-tokenizer")]
pub use text_runtime::NativeScalarTextGeneration;
pub use token_boundaries::{MAX_NATIVE_HEAD_TILE_ROWS, NativeScalarEmbedding, NativeScalarHead};

// This is only a source identity guard, not a digest of the model weights.
#[derive(Debug, Clone, Default)]
struct NativeSourceBinding(Arc<()>);

impl NativeSourceBinding {
    fn check(&self, other: &Self) -> Result<()> {
        if Arc::ptr_eq(&self.0, &other.0) {
            Ok(())
        } else {
            Err(invalid("native operator is bound to a different reader"))
        }
    }
}

const HEADER_BYTES: usize = 4096;
const MAX_METADATA: u64 = 8 * 1024 * 1024;

#[derive(Debug, PartialEq, Eq)]
pub enum Kind {
    Text {
        build: String,
        physical_layers: usize,
        experts_per_layer: usize,
    },
    Vision,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Section {
    pub offset: u64,
    pub bytes: u64,
    pub digest: [u8; 32],
    pub flags: u32,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Header {
    pub flags: u32,
    pub profile: u16,
    pub page_size: u64,
    pub tile_layout_id: u16,
    pub sections: [Section; 6],
    pub engram_digest: [u8; 32],
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
pub struct Tensor {
    pub name: String,
    #[serde(alias = "dtype")]
    pub format: String,
    pub shape: Vec<u64>,
    pub offset: u64,
    pub bytes: u64,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Expert {
    pub expert_id: u16,
    pub gate_up_code: u8,
    pub down_code: u8,
    pub cluster: u16,
    pub flags: u16,
    pub body_offset: u64,
    pub body_bytes: u32,
    pub down_offset: u32,
    pub aux_offsets: [u32; 2],
}

#[derive(Debug)]
pub struct NativeIndex {
    pub header: Header,
    pub kind: Kind,
    /// Text trunk entries or vision entries. Offsets are relative to Section 1.
    pub tensors: Vec<Tensor>,
    /// Original directory order; body offsets are relative to Section 4.
    pub experts: Vec<Expert>,
    /// Optional global directory order, not per-layer expert identifiers.
    pub vram_order: Vec<u16>,
    raw_manifest: Vec<u8>,
    source_binding: NativeSourceBinding,
    expert_geometry: Option<(u64, u64)>,
    scalar_router_profile: bool,
    scalar_mlp_profile: bool,
    scalar_token_profile: Option<token_boundaries::TokenProfile>,
    scalar_attention_profile: Option<attention_projection::AttentionProfile>,
    scalar_precache_profile: bool,
    scalar_gqa_profile: bool,
    scalar_attention_tail_profile: bool,
    scalar_controller_profile: bool,
}

#[derive(Deserialize)]
struct Manifest {
    arch: String,
    format: String,
    build: Option<String>,
    page_alignment_bytes: Option<u64>,
    section1_bytes: Option<u64>,
    section4_bytes: Option<u64>,
    num_physical_layers: Option<usize>,
    num_experts_per_layer: Option<usize>,
    num_tensors: Option<usize>,
    trunk_tensors: Option<Vec<Tensor>>,
    tensors: Option<Vec<Tensor>>,
    config: Option<serde_json::Value>,
}

fn invalid(description: &str) -> Error {
    Error::Backend(format!("native Inkling index: {description}"))
}

fn le<const N: usize>(bytes: &[u8], at: usize) -> [u8; N] {
    // Header/section row lengths are checked before fixed-width field access.
    bytes[at..at + N].try_into().expect("fixed-width field")
}

fn header(raw: &[u8; HEADER_BYTES], file_size: u64) -> Result<Header> {
    if &raw[..8] != b"STRATA\0\x01" || u16::from_le_bytes(le(raw, 14)) != 6 {
        return Err(invalid("unexpected header magic or section count"));
    }
    let flags = u32::from_le_bytes(le(raw, 8));
    if flags & 255 != 1 {
        return Err(invalid("unsupported minor format"));
    }
    let small = probe_layout(raw, file_size, flags, 4096, 16);
    let large = probe_layout(raw, file_size, flags, 16384, 32);
    match (small, large) {
        (Some(header), None) | (None, Some(header)) => Ok(header),
        _ => Err(invalid("expected one non-overlapping in-bounds layout")),
    }
}

fn probe_layout(
    raw: &[u8; HEADER_BYTES],
    file_size: u64,
    flags: u32,
    page: u64,
    table: usize,
) -> Option<Header> {
    let mut sections: [Section; 6] = Default::default();
    let mut ranges = Vec::with_capacity(6);
    for (i, s) in sections.iter_mut().enumerate() {
        let b = &raw[table + i * 64..][..64];
        if u32::from_le_bytes(le(b, 48)) != i as u32 {
            return None;
        }
        *s = Section {
            offset: u64::from_le_bytes(le(b, 0)),
            bytes: u64::from_le_bytes(le(b, 8)),
            digest: le(b, 16),
            flags: u32::from_le_bytes(le(b, 52)),
        };
        if s.bytes != 0 {
            let end = s.offset.checked_add(s.bytes)?;
            if s.offset < page || s.offset % page != 0 || end > file_size {
                return None;
            }
            ranges.push((s.offset, end));
        }
    }
    ranges.sort_unstable();
    if ranges.is_empty() || ranges.windows(2).any(|x| x[0].1 > x[1].0) {
        return None;
    }
    Some(Header {
        flags,
        profile: u16::from_le_bytes(le(raw, 12)),
        page_size: page,
        tile_layout_id: if page == 16384 {
            u16::from_le_bytes(le(raw, 16))
        } else {
            0
        },
        sections,
        engram_digest: le(raw, table + 384),
    })
}

fn read_meta(reader: &mut (impl Read + Seek), section: &Section) -> Result<Vec<u8>> {
    if !(1..=MAX_METADATA).contains(&section.bytes) {
        return Err(invalid("metadata section outside size limit"));
    }
    let mut raw = vec![0; section.bytes as usize];
    reader
        .seek(SeekFrom::Start(section.offset))
        .and_then(|_| reader.read_exact(&mut raw))
        .map_err(|e| invalid(&e.to_string()))?;
    if <[u8; 32]>::from(Sha256::digest(&raw)) != section.digest {
        return Err(invalid("metadata section digest mismatch"));
    }
    Ok(raw)
}

fn decode_manifest(raw: &[u8]) -> Result<Vec<u8>> {
    // RFC 8878 section 3.1.1.1. The decoder exposes the declared size, but
    // returns zero for both a missing field and a field explicitly set to zero.
    let descriptor = raw
        .get(4)
        .copied()
        .ok_or_else(|| invalid("short manifest frame header"))?;
    if descriptor & 0x08 != 0 {
        return Err(invalid("reserved bit in manifest frame descriptor"));
    }
    let declares_size = descriptor & 0xe0 != 0;
    let declares_checksum = descriptor & 0x04 != 0;
    let mut decoder = StreamingDecoder::new_with_max_window_size(raw, MAX_METADATA)
        .map_err(|e| invalid(&e.to_string()))?;
    let declared_size = declares_size.then(|| decoder.decoder.content_size());
    if declared_size.is_some_and(|n| n > MAX_METADATA) {
        return Err(invalid("declared manifest size outside size limit"));
    }
    let mut json = Vec::new();
    (&mut decoder)
        .take(MAX_METADATA + 1)
        .read_to_end(&mut json)
        .map_err(|e| invalid(&e.to_string()))?;
    let size = json.len() as u64;
    if size > MAX_METADATA {
        return Err(invalid("expanded manifest outside size limit"));
    }
    if declared_size.is_some_and(|declared| declared != size) {
        return Err(invalid("manifest frame content size mismatch"));
    }
    let (mut tail, decoder) = decoder.into_parts();
    if !decoder.is_finished() {
        return Err(invalid("incomplete manifest frame"));
    }
    if declares_checksum
        && !decoder
            .get_checksum_from_data()
            .zip(decoder.get_calculated_checksum())
            .is_some_and(|(declared, computed)| declared == computed)
    {
        return Err(invalid("missing or invalid manifest frame checksum"));
    }
    // An alignment frame may follow the single data frame. Refuse a second
    // data frame, arbitrary trailing bytes, and truncated padding.
    while !tail.is_empty() {
        if tail.len() < 8 || !(0x184d2a50..=0x184d2a5f).contains(&u32::from_le_bytes(le(tail, 0))) {
            return Err(invalid("unexpected data after manifest frame"));
        }
        let n = u32::from_le_bytes(le(tail, 4)) as usize;
        if n > tail.len() - 8 {
            return Err(invalid("truncated manifest alignment frame"));
        }
        tail = &tail[8 + n..];
    }
    Ok(json)
}

fn validate_tensors(tensors: &[Tensor], extent: u64) -> Result<()> {
    let mut names = HashSet::with_capacity(tensors.len());
    let mut ranges = Vec::with_capacity(tensors.len());
    if tensors.is_empty() || extent == 0 {
        return Err(invalid("empty tensor index"));
    }
    for t in tensors {
        let n = t
            .shape
            .iter()
            .try_fold(1u64, |n, d| if *d == 0 { None } else { n.checked_mul(*d) });
        let Some(n) = n else {
            return Err(invalid("invalid tensor shape"));
        };
        if t.name.is_empty()
            || !names.insert(&t.name)
            || t.shape.is_empty()
            || t.shape.len() > 8
            || t.bytes == 0
        {
            return Err(invalid("missing or repeated tensor descriptor"));
        }
        let fixed_width = match t.format.as_str() {
            "F32" => 4,
            "BF16" | "bfloat16" => 2,
            // Quantized data is indexed by its explicit range, not decoded.
            "S6_K" | "Q8_ROW" => 0,
            _ => return Err(invalid("unsupported tensor storage format")),
        };
        if fixed_width != 0 && n.checked_mul(fixed_width) != Some(t.bytes) {
            return Err(invalid("tensor shape and byte length disagree"));
        }
        let Some(end) = t.offset.checked_add(t.bytes).filter(|end| *end <= extent) else {
            return Err(invalid("tensor outside Section 1"));
        };
        ranges.push((t.offset, end));
    }
    ranges.sort_unstable();
    if ranges.windows(2).any(|x| x[0].1 > x[1].0) {
        return Err(invalid("overlapping tensor ranges"));
    }
    Ok(())
}

fn parse_experts(
    raw: &[u8],
    header: &Header,
    layers: usize,
    per_layer: usize,
) -> Result<(Vec<Expert>, Vec<u16>)> {
    let section = &header.sections[3];
    let extent = header.sections[4].bytes;
    if extent == 0 || section.flags & !1 != 0 {
        return Err(invalid("invalid expert section flags or extent"));
    }
    let has_order = section.flags & 1 != 0;
    let n = layers
        .checked_mul(per_layer)
        .filter(|n| (1..=65536).contains(n))
        .ok_or_else(|| invalid("unsupported expert directory count"))?;
    let dir_bytes = 32 * n;
    let needed = dir_bytes + if has_order { 2 * n } else { 0 };
    let tail = raw
        .get(needed..)
        .ok_or_else(|| invalid("short expert directory"))?;
    if (header.page_size == 4096 && !tail.is_empty())
        || (header.page_size == 16384 && (tail.len() >= 16384 || tail.iter().any(|&b| b != 0)))
    {
        return Err(invalid("invalid expert directory padding"));
    }
    let mut entries = Vec::with_capacity(n);
    let mut seen = vec![false; per_layer];
    let mut ranges = Vec::with_capacity(n);
    for (i, b) in raw[..dir_bytes].as_chunks::<32>().0.iter().enumerate() {
        if i % per_layer == 0 {
            seen.fill(false);
        }
        let id = u16::from_le_bytes(le(b, 0));
        let Some(mark) = seen.get_mut(usize::from(id)) else {
            return Err(invalid("expert id outside layer"));
        };
        if std::mem::replace(mark, true) {
            return Err(invalid("repeated expert id in layer"));
        }
        let body_offset = u64::from_le_bytes(le(b, 8));
        let body_bytes = u32::from_le_bytes(le(b, 16));
        let down_offset = u32::from_le_bytes(le(b, 20));
        let aux_offsets = [u32::from_le_bytes(le(b, 24)), u32::from_le_bytes(le(b, 28))];
        let Some(end) = body_offset
            .checked_add(u64::from(body_bytes))
            .filter(|end| *end <= extent)
        else {
            return Err(invalid("expert outside Section 4"));
        };
        if body_bytes == 0
            || down_offset == 0
            || down_offset >= body_bytes
            || aux_offsets.iter().any(|a| *a >= body_bytes)
        {
            return Err(invalid("invalid expert body sub-offset"));
        }
        ranges.push((body_offset, end));
        entries.push(Expert {
            expert_id: id,
            gate_up_code: b[2],
            down_code: b[3],
            cluster: u16::from_le_bytes(le(b, 4)),
            flags: u16::from_le_bytes(le(b, 6)),
            body_offset,
            body_bytes,
            down_offset,
            aux_offsets,
        });
    }
    ranges.sort_unstable();
    if ranges.windows(2).any(|x| x[0].1 > x[1].0) {
        return Err(invalid("overlapping expert ranges"));
    }
    let mut order = Vec::new();
    if has_order {
        let mut seen = vec![false; n];
        order.reserve_exact(n);
        for b in raw[dir_bytes..needed].as_chunks::<2>().0 {
            let rank = u16::from_le_bytes(le(b, 0));
            let Some(mark) = seen.get_mut(usize::from(rank)) else {
                return Err(invalid("priority index outside directory"));
            };
            if std::mem::replace(mark, true) {
                return Err(invalid("duplicate priority index"));
            }
            order.push(rank);
        }
    }
    Ok((entries, order))
}

impl NativeIndex {
    /// Read only the leading header, compressed manifest and (for text) expert
    /// directory. Reader must be seekable with the actual full extent. This
    /// checks internal metadata digests, not publisher identity or weight bytes.
    pub fn read(reader: &mut (impl Read + Seek)) -> Result<Self> {
        let mut raw = [0; HEADER_BYTES];
        let extent = reader
            .seek(SeekFrom::End(0))
            .and_then(|end| {
                reader.seek(SeekFrom::Start(0))?;
                reader.read_exact(&mut raw)?;
                Ok(end)
            })
            .map_err(|e| invalid(&e.to_string()))?;
        let header = header(&raw, extent)?;
        let raw_manifest = decode_manifest(&read_meta(reader, &header.sections[0])?)?;
        let manifest: Manifest =
            serde_json::from_slice(&raw_manifest).map_err(|e| invalid(&e.to_string()))?;
        if manifest
            .page_alignment_bytes
            .is_some_and(|v| v != header.page_size)
        {
            return Err(invalid("manifest and header page sizes disagree"));
        }
        let expert_geometry = manifest.config.as_ref().and_then(|c| {
            let tc = c.get("text_config")?;
            Some((
                tc.get("hidden_size")?.as_u64()?,
                tc.get("intermediate_size")?.as_u64()?,
            ))
        });
        let scalar_router_profile =
            routed_experts::supports_router_profile(manifest.config.as_ref());
        let scalar_mlp_profile = mlp_boundary::supports_mlp_profile(manifest.config.as_ref());
        let scalar_token_profile =
            token_boundaries::TokenProfile::from_config(manifest.config.as_ref());
        let scalar_attention_profile =
            attention_projection::AttentionProfile::from_config(manifest.config.as_ref());
        let scalar_precache_profile =
            attention_precache::supports_precache_profile(manifest.config.as_ref());
        let scalar_gqa_profile = gqa::supports_gqa_profile(manifest.config.as_ref());
        let scalar_attention_tail_profile =
            attention_tail::supports_tail_profile(manifest.config.as_ref());
        let scalar_controller_profile =
            loop_controller::supports_controller_profile(manifest.config.as_ref());
        let trunk_extent = header.sections[1].bytes;
        let (kind, tensors, experts, vram_order) =
            match (manifest.arch.as_str(), manifest.format.as_str()) {
                ("inkling2_loop", "strata-v1.1") if matches!(header.profile, 0 | 1) => {
                    if manifest.section1_bytes != Some(trunk_extent)
                        || manifest.section4_bytes != Some(header.sections[4].bytes)
                    {
                        return Err(invalid("manifest section length mismatch"));
                    }
                    let physical_layers = manifest
                        .num_physical_layers
                        .ok_or_else(|| invalid("missing physical layer count"))?;
                    let experts_per_layer = manifest
                        .num_experts_per_layer
                        .ok_or_else(|| invalid("missing per-layer expert count"))?;
                    let build = manifest
                        .build
                        .filter(|b| !b.is_empty())
                        .ok_or_else(|| invalid("missing text build name"))?;
                    let tensors = manifest
                        .trunk_tensors
                        .ok_or_else(|| invalid("missing trunk tensors"))?;
                    validate_tensors(&tensors, trunk_extent)?;
                    let (experts, vram_order) = parse_experts(
                        &read_meta(reader, &header.sections[3])?,
                        &header,
                        physical_layers,
                        experts_per_layer,
                    )?;
                    (
                        Kind::Text {
                            build,
                            physical_layers,
                            experts_per_layer,
                        },
                        tensors,
                        experts,
                        vram_order,
                    )
                }
                ("inkling2_vision", "strata-v1.1-vision") if matches!(header.profile, 2 | 3) => {
                    if header.sections[2..].iter().any(|s| s.bytes != 0) {
                        return Err(invalid("vision shard contains non-vision sections"));
                    }
                    let tensors = manifest
                        .tensors
                        .ok_or_else(|| invalid("missing vision tensors"))?;
                    if manifest.num_tensors != Some(tensors.len()) {
                        return Err(invalid("vision tensor count mismatch"));
                    }
                    validate_tensors(&tensors, trunk_extent)?;
                    (Kind::Vision, tensors, vec![], vec![])
                }
                _ => {
                    return Err(invalid(
                        "unsupported manifest architecture, format or profile",
                    ));
                }
            };
        Ok(Self {
            header,
            kind,
            tensors,
            experts,
            vram_order,
            raw_manifest,
            source_binding: NativeSourceBinding::default(),
            expert_geometry,
            scalar_router_profile,
            scalar_mlp_profile,
            scalar_token_profile,
            scalar_attention_profile,
            scalar_precache_profile,
            scalar_gqa_profile,
            scalar_attention_tail_profile,
            scalar_controller_profile,
        })
    }

    pub fn manifest_bytes(&self) -> &[u8] {
        &self.raw_manifest
    }
}

/// Maximum number of values in a fixed-width or Q8_ROW window, or columns
/// in a decoded expert row. Fixed-width reads use at most 4 MiB raw and
/// 4 MiB decoded; Q8_ROW uses at most 1 MiB of codes plus one four-byte
/// scale and 4 MiB decoded.
pub const MAX_FP32_WINDOW_ELEMENTS: usize = 1024 * 1024;

/// A native index bound to the reader from which it was parsed. Do not change
/// the underlying file between index creation and reads. This adapter hashes
/// neither Section 1 nor Section 4; verify the full artifact separately when
/// weight integrity is needed.
pub struct NativeTensorReader<R> {
    source: R,
    index: NativeIndex,
    static_read_cache: Option<StaticReadCache>,
}

impl NativeTensorReader<std::fs::File> {
    /// Opt into exact-range first-fit retention of native repeated-layer
    /// Section 1 data on this already-open, immutable model file. Zero
    /// disables retention. The cap covers retained raw bytes only, not
    /// working memory, K/V, allocator overhead or the system page cache.
    /// Open a new reader if the file changes; a cache hit does not re-read
    /// the original bytes or advance the underlying file cursor.
    pub fn with_native_static_cache(mut self, max_payload_bytes: usize) -> Result<Self> {
        self.set_static_cache_limit(max_payload_bytes)?;
        Ok(self)
    }

    /// Model-reader-local counters, or `None` if retention is disabled.
    pub fn native_static_cache_stats(&self) -> Option<NativeStaticCacheStats> {
        self.static_read_cache.as_ref().map(StaticReadCache::stats)
    }
}

impl<R: Read + Seek> NativeTensorReader<R> {
    pub fn open(mut source: R) -> Result<Self> {
        let index = NativeIndex::read(&mut source)?;
        Ok(Self {
            source,
            index,
            static_read_cache: None,
        })
    }

    fn set_static_cache_limit(&mut self, max_payload_bytes: usize) -> Result<()> {
        self.static_read_cache = if max_payload_bytes == 0 {
            None
        } else {
            Some(StaticReadCache::from_index(&self.index, max_payload_bytes)?)
        };
        Ok(())
    }

    pub fn index(&self) -> &NativeIndex {
        &self.index
    }

    pub fn into_inner(self) -> R {
        self.source
    }

    fn is_exact_f32_tensor(&self, name: &str, shape: &[u64], elements: usize) -> bool {
        self.index.tensors.iter().any(|t| {
            t.name == name
                && t.format == "F32"
                && t.shape == shape
                && t.bytes == 4 * elements as u64
        })
    }

    /// Request a nonempty contiguous storage-order window from a named
    /// Section 1 tensor through the supplied reader. An adapter may prefetch;
    /// use a non-prefetching source if underlying I/O must match the request.
    /// F32 bit patterns are preserved and BF16 is widened exactly, with its
    /// bits as the high half of the F32 pattern. Quantized descriptors are not
    /// supported here.
    pub fn read_fp32(&mut self, name: &str, start: u64, count: usize) -> Result<Vec<f32>> {
        if !(1..=MAX_FP32_WINDOW_ELEMENTS).contains(&count) {
            return Err(invalid("tensor window outside element limit"));
        }
        let t = self
            .index
            .tensors
            .iter()
            .find(|t| t.name == name)
            .ok_or_else(|| invalid("tensor not in Section 1 index"))?;
        let width = match t.format.as_str() {
            "F32" => 4,
            "BF16" | "bfloat16" => 2,
            _ => return Err(invalid("tensor format does not support fixed-width read")),
        };
        let start_byte = start
            .checked_mul(width)
            .ok_or_else(|| invalid("tensor window start overflows"))?;
        let nbytes = count as u64 * width;
        if !start_byte
            .checked_add(nbytes)
            .is_some_and(|end| end <= t.bytes)
        {
            return Err(invalid("tensor window exceeds indexed tensor extent"));
        }
        // The immutable index already established that the complete tensor
        // lies in Section 1 and the complete section lies inside the file.
        let at = self.index.header.sections[1].offset + t.offset + start_byte;
        let mut raw = vec![0; nbytes as usize];
        self.read_exact_at(at, &mut raw)?;
        let decoded = if width == 4 {
            raw.as_chunks::<4>()
                .0
                .iter()
                .map(|&b| f32::from_le_bytes(b))
                .collect()
        } else {
            raw.as_chunks::<2>()
                .0
                .iter()
                .map(|&b| f32::from_bits(u32::from(u16::from_le_bytes(b)) << 16))
                .collect()
        };
        Ok(decoded)
    }

    /// Request a bounded window within one Q8_ROW text tensor row. Reads the
    /// selected LE F32 scale and the requested signed-byte payload as two
    /// logical read_exact spans. A partial-fill reader may need more calls,
    /// and an adapter may prefetch. Returns IEEE F32 products without a BF16
    /// downcast.
    pub fn read_q8_row_fp32(
        &mut self,
        name: &str,
        row: u64,
        start: u64,
        count: usize,
    ) -> Result<Vec<f32>> {
        if !(1..=MAX_FP32_WINDOW_ELEMENTS).contains(&count) {
            return Err(invalid("Q8_ROW window outside element limit"));
        }
        if !matches!(self.index.kind, Kind::Text { .. }) {
            return Err(invalid("Q8_ROW reads require a text trunk"));
        }
        let t = self
            .index
            .tensors
            .iter()
            .find(|t| t.name == name)
            .ok_or_else(|| invalid("tensor not in Section 1 index"))?;
        if t.format != "Q8_ROW" {
            return Err(invalid("tensor is not Q8_ROW"));
        }
        let &[rows, columns] = t.shape.as_slice() else {
            return Err(invalid("Q8_ROW tensor is not rank two"));
        };
        if columns
            .checked_add(4)
            .and_then(|stride| rows.checked_mul(stride))
            != Some(t.bytes)
        {
            return Err(invalid("Q8_ROW byte length does not match shape"));
        }
        if row >= rows
            || !start
                .checked_add(count as u64)
                .is_some_and(|end| end <= columns)
        {
            return Err(invalid("Q8_ROW window exceeds indexed row extent"));
        }
        // Pack stores all row scales, then all quantized rows. The shape
        // check and bounds prove both requests stay inside the indexed tensor
        // and keep the checked whole Section 1 arithmetic valid.
        let base = self.index.header.sections[1].offset + t.offset;
        let scale_at = base + row * 4;
        let codes_at = base + rows * 4 + row * columns + start;
        let mut scale = [0; 4];
        self.read_exact_at(scale_at, &mut scale)?;
        let scale = f32::from_le_bytes(scale);
        if !scale.is_finite() {
            return Err(invalid("Q8_ROW scale is not finite"));
        }
        let mut raw = vec![0; count];
        self.read_exact_at(codes_at, &mut raw)?;
        Ok(raw
            .iter()
            .map(|&q| f32::from(i8::from_ne_bytes([q])) * scale)
            .collect())
    }

    fn read_exact_at(&mut self, at: u64, raw: &mut [u8]) -> Result<()> {
        if let Some(cache) = self.static_read_cache.as_mut() {
            cache.read_with(at, raw, |at, raw| {
                Self::read_source_at(&mut self.source, at, raw)
            })
        } else {
            Self::read_source_at(&mut self.source, at, raw)
        }
    }

    fn read_source_at(source: &mut R, at: u64, raw: &mut [u8]) -> Result<()> {
        source
            .seek(SeekFrom::Start(at))
            .and_then(|p| {
                if p != at {
                    return Err(std::io::Error::other("unexpected tensor seek position"));
                }
                source.read_exact(raw)
            })
            .map_err(|e| invalid(&e.to_string()))
    }
}

#[cfg(test)]
mod frame_tests {
    use super::*;

    fn last_raw_frame(bytes: &[u8], declared_size: bool) -> Vec<u8> {
        let mut f = vec![0x28, 0xb5, 0x2f, 0xfd];
        if !declared_size {
            f.extend([0, 0]); // no content size; 1 KiB window.
        } else if bytes.len() <= 255 {
            f.extend([0x20, bytes.len() as u8]);
        } else {
            f.push(0x60);
            f.extend(u16::try_from(bytes.len() - 256).unwrap().to_le_bytes());
        }
        f.extend_from_slice(&(((bytes.len() as u32) << 3) | 1).to_le_bytes()[..3]);
        f.extend_from_slice(bytes);
        f
    }

    #[test]
    fn frame_size_present_unknown_and_field_boundary() {
        for n in [0, 1, 255, 256, 257] {
            let data = vec![b' '; n];
            for declared in [false, true] {
                assert_eq!(
                    decode_manifest(&last_raw_frame(&data, declared)).unwrap(),
                    data
                );
            }
        }
        for declared in [0, 4, 6] {
            let mut frame = last_raw_frame(b"hello", true);
            frame[5] = declared;
            assert!(decode_manifest(&frame).is_err());
        }
        let mut frame = last_raw_frame(b"hello", true);
        frame[4] |= 0x08;
        assert!(
            decode_manifest(&frame)
                .unwrap_err()
                .to_string()
                .contains("reserved bit")
        );
        assert!(decode_manifest(&frame[..4]).is_err());
    }

    #[test]
    fn declared_checksum_requires_a_complete_correct_trailer() {
        let mut frame = last_raw_frame(b"hello", true);
        frame[4] |= 0x04;
        // Independent libxxhash test vector, seed zero: 26c7827d889f6da3.
        let checksum = 0x889f6da3u32.to_le_bytes();
        frame.extend_from_slice(&checksum);
        assert_eq!(decode_manifest(&frame).unwrap(), b"hello");
        assert!(decode_manifest(&frame[..frame.len() - 1]).is_err());
        let last = frame.len() - 1;
        frame[last] ^= 1;
        assert!(
            decode_manifest(&frame)
                .unwrap_err()
                .to_string()
                .contains("checksum")
        );
    }

    #[test]
    fn oversized_window_is_rejected_before_frame_data() {
        // Empty, no-size frame whose window descriptor declares 16 MiB.
        let frame = [0x28, 0xb5, 0x2f, 0xfd, 0, 14 << 3, 1, 0, 0];
        let error = decode_manifest(&frame).unwrap_err().to_string();
        assert!(error.to_ascii_lowercase().contains("window"), "{error}");
    }

    #[test]
    fn expanded_size_obeys_limit_even_when_no_size_is_declared() {
        // Non-single-segment frame with 128 KiB window and RLE blocks.
        let block_len = 128 * 1024;
        let blocks = MAX_METADATA as usize / block_len;
        for extra in [0, 1] {
            let mut frame = vec![0x28, 0xb5, 0x2f, 0xfd, 0, 7 << 3];
            for i in 0..blocks {
                let last = i + 1 == blocks && extra == 0;
                let header = ((block_len as u32) << 3) | 2 | u32::from(last);
                frame.extend_from_slice(&header.to_le_bytes()[..3]);
                frame.push(b' ');
            }
            if extra == 0 {
                assert_eq!(
                    decode_manifest(&frame).unwrap().len(),
                    MAX_METADATA as usize
                );
            } else {
                frame.extend_from_slice(&[9, 0, 0, b' ']);
                assert!(
                    decode_manifest(&frame)
                        .unwrap_err()
                        .to_string()
                        .contains("expanded manifest")
                );
            }
        }
        // A known oversize, non-single-segment frame has a small window but
        // a four-byte content size; it must be rejected before reading data.
        let mut frame = vec![0x28, 0xb5, 0x2f, 0xfd, 0x80, 0];
        frame.extend_from_slice(&((MAX_METADATA + 1) as u32).to_le_bytes());
        assert!(
            decode_manifest(&frame)
                .unwrap_err()
                .to_string()
                .contains("declared manifest size")
        );
    }
}
