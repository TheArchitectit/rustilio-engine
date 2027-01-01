// spec: inkling2-packed-moe-01, qwen36-gguf-foundation-01
//! Bounded little-endian GGUF v3 indexing and a small checked GGML row reader.
use crate::{
    Backend, Error, Matrix, PreparedMatvec, Result,
    quant_codecs::{Q2_0_BLOCK_BYTES, QK2_0, decode_q2_0_row, f16_to_f32},
};
use candle_core::quantized::{GgmlDType, ggml_file::qtensor_from_ggml};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
};

pub const MAX_HEADER_BYTES: usize = 32 * 1024 * 1024;
const MAX_METADATA: u64 = 4096;
const MAX_TENSORS: u64 = 32_768;
const MAX_ITEMS: u64 = 1_048_576;
const MAX_STRING: u64 = 2 * 1024 * 1024;
const MAX_NAME: u64 = 1024;
pub const MAX_ROW_ELEMENTS: usize = 1_048_576;

fn problem(msg: impl std::fmt::Display) -> Error {
    Error::Backend(format!("GGUF: {msg}"))
}

#[derive(Debug, PartialEq)]
pub enum Metadata {
    U32(u32),
    F32(f32),
    Text(String),
    Array { element: u32, count: u64 },
    Scalar,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Ord, PartialOrd)]
#[repr(u32)]
pub enum Kind {
    F32 = 0,
    Q5_0 = 6,
    Q8_0 = 8,
    Q4K = 12,
    Q5K = 13,
    Q6K = 14,
    Bf16 = 30,
    Nvfp4 = 40,
    /// GGML tag 42, `block_q2_0`: 18 bytes per 64 columns. Candle has no dtype
    /// for it, so it is decoded by [`crate::quant_codecs::decode_q2_0_row`].
    Q2_0 = 42,
}
impl Kind {
    fn from_tag(tag: u32) -> Result<Self> {
        Ok(match tag {
            0 => Self::F32,
            6 => Self::Q5_0,
            8 => Self::Q8_0,
            12 => Self::Q4K,
            13 => Self::Q5K,
            14 => Self::Q6K,
            30 => Self::Bf16,
            40 => Self::Nvfp4,
            42 => Self::Q2_0,
            _ => return Err(problem(format_args!("unsupported tensor type {tag}"))),
        })
    }
    fn geometry(self) -> (u64, u64) {
        // Q2_0 has no Candle dtype, so it states its own geometry. NVFP4, the
        // other codec without a dtype, keeps the trailing 36-byte fallback; a
        // Q2_0 tensor that fell through to it would read 18-byte blocks as
        // 36-byte blocks and decode plausible garbage, so this arm is required.
        match self {
            Self::Q2_0 => (QK2_0 as u64, Q2_0_BLOCK_BYTES as u64),
            _ => match self.dtype() {
                Some(dtype) => (dtype.block_size() as u64, dtype.type_size() as u64),
                None => (64, 36),
            },
        }
    }

    pub(crate) fn dtype(self) -> Option<GgmlDType> {
        Some(match self {
            Self::F32 => GgmlDType::F32,
            Self::Q5_0 => GgmlDType::Q5_0,
            Self::Q8_0 => GgmlDType::Q8_0,
            Self::Q4K => GgmlDType::Q4K,
            Self::Q5K => GgmlDType::Q5K,
            Self::Q6K => GgmlDType::Q6K,
            Self::Bf16 => GgmlDType::BF16,
            Self::Nvfp4 | Self::Q2_0 => return None,
        })
    }
}

/// `shape` is stored in GGUF order, with the fastest dimension first.
#[derive(Clone, Debug)]
pub struct TensorSpan {
    shape: Vec<u64>,
    kind: Kind,
    offset: u64,
    nbytes: u64,
    row_bytes: u64,
    rows: u64,
}
impl TensorSpan {
    pub fn shape(&self) -> &[u64] {
        &self.shape
    }
    pub fn kind(&self) -> Kind {
        self.kind
    }
    pub fn offset(&self) -> u64 {
        self.offset
    }
    pub fn nbytes(&self) -> u64 {
        self.nbytes
    }
    /// The stored bytes of one row: the artifact bytes a `count`-row request
    /// asks the RAM tier for, packed or decoded.
    pub fn row_bytes(&self) -> u64 {
        self.row_bytes
    }
    pub fn rows(&self) -> u64 {
        self.rows
    }

    /// Read checked contiguous flattened rows. The same indexed file must supply the bytes.
    /// Local index validation alone does not authenticate the original checkpoint.
    pub fn read_rows(
        &self,
        source: &mut (impl Read + Seek + ?Sized),
        first: u64,
        count: u32,
    ) -> Result<Rows> {
        self.read_checked(source, first, count, None)
    }

    /// Read checked Q6_K blocks without dequantizing them. This retains the
    /// integer weights required by the GGML Q6_K x Q8_K projection.
    pub fn read_packed_q6k_rows(
        &self,
        source: &mut (impl Read + Seek + ?Sized),
        first: u64,
        count: u32,
    ) -> Result<Vec<u8>> {
        if self.kind != Kind::Q6K || !self.shape[0].is_multiple_of(256) {
            return Err(problem(
                "packed Q6_K projection requires whole 256-value blocks",
            ));
        }
        if count == 0 || first >= self.rows || u64::from(count) > self.rows - first {
            return Err(problem("requested rows do not fit tensor"));
        }
        let elems = usize::try_from(self.shape[0] * u64::from(count)).map_err(problem)?;
        if elems > MAX_ROW_ELEMENTS {
            return Err(problem("row request exceeds decode limit"));
        }
        let used = usize::try_from(u64::from(count) * self.row_bytes).map_err(problem)?;
        let mut raw = vec![0u8; used];
        source
            .seek(SeekFrom::Start(self.offset + first * self.row_bytes))
            .map_err(problem)?;
        source.read_exact(&mut raw).map_err(problem)?;
        Ok(raw)
    }

    /// Read checked Q4_K blocks without dequantizing them. This retains the
    /// integer weights required by the GGML Q4_K x Q8_K projection.
    pub fn read_packed_q4k_rows(
        &self,
        source: &mut (impl Read + Seek + ?Sized),
        first: u64,
        count: u32,
    ) -> Result<Vec<u8>> {
        if self.kind != Kind::Q4K || !self.shape[0].is_multiple_of(256) {
            return Err(problem(
                "packed Q4_K projection requires whole 256-value blocks",
            ));
        }
        if count == 0 || first >= self.rows || u64::from(count) > self.rows - first {
            return Err(problem("requested rows do not fit tensor"));
        }
        let elems = usize::try_from(self.shape[0] * u64::from(count)).map_err(problem)?;
        if elems > MAX_ROW_ELEMENTS {
            return Err(problem("row request exceeds decode limit"));
        }
        let used = usize::try_from(u64::from(count) * self.row_bytes).map_err(problem)?;
        let mut raw = vec![0u8; used];
        source
            .seek(SeekFrom::Start(self.offset + first * self.row_bytes))
            .map_err(problem)?;
        source.read_exact(&mut raw).map_err(problem)?;
        Ok(raw)
    }

    /// Decode only if the actual slice matches a digest from a pinned reference.
    pub fn read_verified_rows(
        &self,
        source: &mut (impl Read + Seek + ?Sized),
        first: u64,
        count: u32,
        sha256: &str,
    ) -> Result<Rows> {
        self.read_checked(source, first, count, Some(sha256))
    }

    fn read_checked(
        &self,
        source: &mut (impl Read + Seek + ?Sized),
        first: u64,
        count: u32,
        digest: Option<&str>,
    ) -> Result<Rows> {
        if count == 0 || first >= self.rows || u64::from(count) > self.rows - first {
            return Err(problem("requested rows do not fit tensor"));
        }
        let columns = u32::try_from(self.shape[0]).map_err(problem)?;
        let elems = usize::try_from(u64::from(columns) * u64::from(count)).map_err(problem)?;
        if elems > MAX_ROW_ELEMENTS {
            return Err(problem("row request exceeds decode limit"));
        }
        let cursor = self.offset + first * self.row_bytes;
        let used = usize::try_from(u64::from(count) * self.row_bytes).map_err(problem)?;
        // The dependency interprets its storage as typed blocks. Supply an aligned backing
        // buffer and exactly the shape's byte length on supported little-endian hosts.
        if cfg!(target_endian = "big") {
            return Err(problem("row decoding requires a little-endian host"));
        }
        let mut backing = vec![0u64; used.div_ceil(8)];
        let raw = &mut bytemuck::cast_slice_mut(&mut backing)[..used];
        source.seek(SeekFrom::Start(cursor)).map_err(problem)?;
        source.read_exact(raw).map_err(problem)?;
        if let Some(expected) = digest
            && format!("{:x}", Sha256::digest(&*raw)) != expected
        {
            return Err(problem("row range does not match the pinned SHA-256"));
        }
        let weights = match self.kind {
            Kind::Q2_0 => decode_q2_0_row(raw)?,
            Kind::Nvfp4 => decode_nvfp4(raw, elems)?,
            kind => {
                let dtype = kind
                    .dtype()
                    .ok_or_else(|| problem("tensor type has no decoder"))?;
                let cpu = candle_core::Device::Cpu;
                qtensor_from_ggml(dtype, raw, vec![elems], &cpu)
                    .and_then(|q| q.dequantize(&cpu))
                    .and_then(|v| v.to_vec1::<f32>())
                    .map_err(problem)?
            }
        };
        if weights.len() != elems || weights.iter().any(|x| !x.is_finite()) {
            return Err(problem("decoded row has invalid values"));
        }
        Ok(Rows {
            columns,
            count,
            weights,
        })
    }
}

const QK_K: usize = 256;
const Q6K_BLOCK_BYTES: usize = 210;

/// Scalar GGML `ggml_vec_dot_q6_K_q8_K_generic`, including its eight FP32
/// accumulation lanes. The AVX2 reference may differ only in FP32 reduction.
/// The whole-block count both the packed surface and its kernels require.
pub fn packed_blocks(rows: u32, cols: u32, packed_len: usize) -> Result<usize> {
    if cols == 0
        || !(cols as usize).is_multiple_of(QK_K)
        || !packed_len.is_multiple_of(Q6K_BLOCK_BYTES)
        || packed_len != rows as usize * (cols as usize / QK_K) * Q6K_BLOCK_BYTES
    {
        return Err(problem(
            "Q6_K projection requires whole 256-value blocks and a packed length that matches the declared shape",
        ));
    }
    Ok(cols as usize / QK_K)
}

pub fn matvec_q6k_q8k(rows: u32, cols: u32, packed: &[u8], input: &[f32]) -> Result<Vec<f32>> {
    if rows == 0 || cols == 0 || !(cols as usize).is_multiple_of(QK_K) {
        return Err(problem(
            "Q6_K projection requires a nonzero whole-block matrix",
        ));
    }
    if input.len() != cols as usize || input.iter().any(|x| !x.is_finite()) {
        return Err(problem("Q6_K projection requires finite declared inputs"));
    }
    let blocks = cols as usize / QK_K;
    let expected = (rows as usize)
        .checked_mul(blocks)
        .and_then(|n| n.checked_mul(Q6K_BLOCK_BYTES))
        .ok_or_else(|| problem("Q6_K packed length overflow"))?;
    if packed.len() != expected {
        return Err(problem("Q6_K packed length does not match matrix shape"));
    }
    let activations: Vec<_> = input
        .as_chunks::<QK_K>()
        .0
        .iter()
        .map(|chunk| quantize_q8k(chunk))
        .collect();
    let output: Vec<f32> = packed
        .chunks_exact(blocks * Q6K_BLOCK_BYTES)
        .map(|row| {
            let mut sums = [0.0f32; 8];
            for (weights, activation) in row
                .as_chunks::<Q6K_BLOCK_BYTES>()
                .0
                .iter()
                .zip(&activations)
            {
                accumulate_q6k_q8k(weights, activation, &mut sums);
            }
            sums.into_iter().fold(0.0, |sum, x| sum + x)
        })
        .collect();
    if output.len() != rows as usize || output.iter().any(|x| !x.is_finite()) {
        return Err(Error::InvalidLogits);
    }
    Ok(output)
}

pub fn quantize_q8k(input: &[f32]) -> (f32, [i8; QK_K]) {
    let mut signed_max = 0.0f32;
    let mut abs_max = 0.0f32;
    for &x in input {
        if x.abs() > abs_max {
            abs_max = x.abs();
            signed_max = x;
        }
    }
    let mut qs = [0i8; QK_K];
    if abs_max == 0.0 {
        return (0.0, qs);
    }
    let inverse_scale = -127.0 / signed_max;
    for (q, &x) in qs.iter_mut().zip(input) {
        *q = (inverse_scale * x).round().min(127.0) as i8;
    }
    (1.0 / inverse_scale, qs)
}

fn accumulate_q6k_q8k(block: &[u8], activation: &(f32, [i8; QK_K]), sums: &mut [f32; 8]) {
    let mut a = [0i8; QK_K];
    for half in 0..2 {
        let ql = half * 64;
        let qh = 128 + half * 32;
        let y = half * 128;
        for l in 0..32 {
            let low = block[ql + l];
            let high = block[ql + l + 32];
            let high_bits = block[qh + l];
            a[y + l] = ((low & 0x0f) | ((high_bits & 3) << 4)) as i8 - 32;
            a[y + l + 32] = ((high & 0x0f) | (((high_bits >> 2) & 3) << 4)) as i8 - 32;
            a[y + l + 64] = ((low >> 4) | (((high_bits >> 4) & 3) << 4)) as i8 - 32;
            a[y + l + 96] = ((high >> 4) | (((high_bits >> 6) & 3) << 4)) as i8 - 32;
        }
    }
    let mut accum = [0i32; 8];
    for group in 0..16 {
        let scale = i32::from(block[192 + group] as i8);
        for (lane, slot) in accum.iter_mut().enumerate() {
            let index = group * 16 + lane;
            let pair = i32::from(activation.1[index]) * i32::from(a[index])
                + i32::from(activation.1[index + 8]) * i32::from(a[index + 8]);
            *slot += scale * pair;
        }
    }
    let d = f16_to_f32(u16::from_le_bytes([block[208], block[209]])) * activation.0;
    for (sum, value) in sums.iter_mut().zip(accum) {
        *sum += d * value as f32;
    }
}

const Q4K_BLOCK_BYTES: usize = 144;

/// Scale and offset of one 32-value Q4_K sub-block, or `None` where the block
/// itself is malformed. A block carries eight sub-blocks, packed two per 12-byte
/// scale word; `q4_k_scale_min` is the decoder the row proof already pins to the
/// reference, so the projection and the decoder can never disagree about them.
fn q4k_sub_block(block: &[u8], sub: usize) -> (f32, f32, u8, u8, usize) {
    use crate::quant_codecs::{K_SCALE_SIZE, f16_to_f32, q4_k_scale_min};
    let mut scales = [0u8; K_SCALE_SIZE];
    scales.copy_from_slice(&block[4..16]);
    let (sc, m) = q4_k_scale_min(sub, &scales);
    (
        f16_to_f32(u16::from_le_bytes([block[0], block[1]])),
        f16_to_f32(u16::from_le_bytes([block[2], block[3]])),
        sc,
        m,
        sub / 2 * 32,
    )
}

/// Whole-block count both the packed Q4_K surface and its kernels require.
pub fn packed_blocks_q4k(rows: u32, cols: u32, packed_len: usize) -> Result<usize> {
    if cols == 0
        || !(cols as usize).is_multiple_of(QK_K)
        || !packed_len.is_multiple_of(Q4K_BLOCK_BYTES)
        || packed_len != rows as usize * (cols as usize / QK_K) * Q4K_BLOCK_BYTES
    {
        return Err(problem(
            "Q4_K projection requires whole 256-value blocks and a packed length that matches the declared shape",
        ));
    }
    Ok(cols as usize / QK_K)
}

/// Scalar GGML `ggml_vec_dot_q4_K_q8_K_generic`: each 32-value sub-block
/// contributes `d*sc*sum(q*yq) - dmin*m*sum(yq)` in integer accumulation, scaled
/// once by the activation block scale. The whole-block count and the finite
/// input requirement are checked before any block is read.
pub fn matvec_q4k_q8k(rows: u32, cols: u32, packed: &[u8], input: &[f32]) -> Result<Vec<f32>> {
    if rows == 0 || cols == 0 || !(cols as usize).is_multiple_of(QK_K) {
        return Err(problem(
            "Q4_K projection requires a nonzero whole-block matrix",
        ));
    }
    if input.len() != cols as usize || input.iter().any(|x| !x.is_finite()) {
        return Err(problem("Q4_K projection requires finite declared inputs"));
    }
    let blocks = cols as usize / QK_K;
    let expected = (rows as usize)
        .checked_mul(blocks)
        .and_then(|n| n.checked_mul(Q4K_BLOCK_BYTES))
        .ok_or_else(|| problem("Q4_K packed length overflow"))?;
    if packed.len() != expected {
        return Err(problem("Q4_K packed length does not match matrix shape"));
    }
    let activations: Vec<_> = input
        .as_chunks::<QK_K>()
        .0
        .iter()
        .map(|chunk| quantize_q8k(chunk))
        .collect();
    let row_stride = blocks * Q4K_BLOCK_BYTES;
    let output: Vec<f32> = packed
        .chunks_exact(row_stride)
        .map(|row| {
            row.as_chunks::<Q4K_BLOCK_BYTES>()
                .0
                .iter()
                .zip(&activations)
                .map(|(block, activation)| accumulate_q4k_q8k(block, activation))
                .fold(0.0, |sum, x| sum + x)
        })
        .collect();
    if output.len() != rows as usize || output.iter().any(|x| !x.is_finite()) {
        return Err(Error::InvalidLogits);
    }
    Ok(output)
}

fn accumulate_q4k_q8k(block: &[u8], activation: &(f32, [i8; QK_K])) -> f32 {
    let mut total = 0.0f32;
    for sub in 0..8 {
        let (d, dmin, sc, m, base) = q4k_sub_block(block, sub);
        let mut sum = 0i32;
        let mut bsum = 0i32;
        for l in 0..32 {
            let byte = block[16 + base + l];
            let code = if sub.is_multiple_of(2) {
                byte & 0x0f
            } else {
                byte >> 4
            };
            let yq = i32::from(activation.1[sub * 32 + l]);
            sum += i32::from(code) * yq;
            bsum += yq;
        }
        let scale = d * f32::from(sc);
        let offset = dmin * f32::from(m);
        total += activation.0 * (scale * sum as f32 - offset * bsum as f32);
    }
    total
}

mod nvfp4;
use nvfp4::decode_nvfp4;

#[derive(Debug)]
pub struct Rows {
    columns: u32,
    count: u32,
    weights: Vec<f32>,
}
impl Rows {
    pub fn weights(&self) -> &[f32] {
        &self.weights
    }
    pub fn into_weights(self) -> Vec<f32> {
        self.weights
    }
    pub fn matvec(&self, backend: &dyn Backend, x: &[f32]) -> Result<Vec<f32>> {
        backend.matvec(Matrix::new(self.count, self.columns, &self.weights)?, x)
    }
    pub fn matvec_batch(&self, backend: &dyn Backend, xs: &[&[f32]]) -> Result<Vec<Vec<f32>>> {
        backend.matvec_batch(Matrix::new(self.count, self.columns, &self.weights)?, xs)
    }
    pub fn prepare<'a>(&self, backend: &'a dyn Backend) -> Result<Box<dyn PreparedMatvec + 'a>> {
        backend.prepare_matvec(Matrix::new(self.count, self.columns, &self.weights)?)
    }
}

#[derive(Debug)]
pub struct Index {
    logical_bytes: u64,
    pub alignment: u64,
    pub data_offset: u64,
    pub metadata: BTreeMap<String, Metadata>,
    bool_arrays: BTreeMap<String, Box<[bool]>>,
    pub tensors: BTreeMap<String, TensorSpan>,
}

struct Input<'a> {
    all: &'a [u8],
    at: usize,
}
impl<'a> Input<'a> {
    fn bytes(&mut self, n: usize) -> Result<&'a [u8]> {
        let end = self
            .at
            .checked_add(n)
            .ok_or_else(|| problem("header position overflow"))?;
        let data = self
            .all
            .get(self.at..end)
            .ok_or_else(|| problem("truncated index or header byte limit reached"))?;
        self.at = end;
        Ok(data)
    }
    fn u32(&mut self) -> Result<u32> {
        let mut bytes = [0; 4];
        bytes.copy_from_slice(self.bytes(4)?);
        Ok(u32::from_le_bytes(bytes))
    }
    fn u64(&mut self) -> Result<u64> {
        let mut bytes = [0; 8];
        bytes.copy_from_slice(self.bytes(8)?);
        Ok(u64::from_le_bytes(bytes))
    }
    fn string(&mut self, limit: u64) -> Result<&'a str> {
        let n = self.u64()?;
        if n > limit {
            return Err(problem("string length exceeds limit"));
        }
        std::str::from_utf8(self.bytes(n as usize)?).map_err(problem)
    }
    fn scalar_width(kind: u32) -> Result<usize> {
        match kind {
            0 | 1 | 7 => Ok(1),
            2 | 3 => Ok(2),
            4..=6 => Ok(4),
            10..=12 => Ok(8),
            _ => Err(problem("unknown or nested metadata type")),
        }
    }
    fn meta(&mut self, kind: u32) -> Result<(Metadata, Option<&'a [u8]>)> {
        let mut boolean = None;
        let value = match kind {
            4 => Metadata::U32(self.u32()?),
            6 => Metadata::F32(f32::from_bits(self.u32()?)),
            8 => Metadata::Text(self.string(MAX_STRING)?.to_owned()),
            9 => {
                let element = self.u32()?;
                let count = self.u64()?;
                if count > MAX_ITEMS {
                    return Err(problem("array length exceeds limit"));
                }
                if element == 8 {
                    for _ in 0..count {
                        self.string(MAX_STRING)?;
                    }
                } else {
                    let width = Self::scalar_width(element)?;
                    let values = self.bytes(width * count as usize)?;
                    if element == 7 {
                        if values.iter().any(|&x| x > 1) {
                            return Err(problem("invalid boolean array"));
                        }
                        boolean = Some(values);
                    }
                }
                Metadata::Array { element, count }
            }
            _ => {
                let width = Self::scalar_width(kind)?;
                let value = self.bytes(width)?;
                if kind == 7 && value[0] > 1 {
                    return Err(problem("invalid boolean value"));
                }
                Metadata::Scalar
            }
        };
        Ok((value, boolean))
    }
}

impl Index {
    /// Parse only the supplied prefix; `logical_bytes` is the declared total size of this file.
    /// Complete file SHA-256 and every unfetched byte are outside this check.
    pub fn parse_prefix(prefix: &[u8], logical_bytes: u64) -> Result<Self> {
        if prefix.len() as u64 > logical_bytes {
            return Err(problem("prefix exceeds file size"));
        }
        let mut input = Input {
            all: &prefix[..prefix.len().min(MAX_HEADER_BYTES)],
            at: 0,
        };
        if input.bytes(4)? != b"GGUF" || input.u32()? != 3 {
            return Err(problem("only little-endian GGUF v3 is supported"));
        }
        let tensor_count = input.u64()?;
        let metadata_count = input.u64()?;
        if tensor_count == 0 || tensor_count > MAX_TENSORS || metadata_count > MAX_METADATA {
            return Err(problem("index counts exceed limits or no tensors declared"));
        }
        let mut metadata = BTreeMap::new();
        let mut bool_arrays = BTreeMap::new();
        for _ in 0..metadata_count {
            let key = input.string(MAX_NAME)?;
            if key.is_empty() || metadata.contains_key(key) {
                return Err(problem("duplicate or empty metadata key"));
            }
            let kind = input.u32()?;
            let (value, boolean) = input.meta(kind)?;
            metadata.insert(key.to_owned(), value);
            if let Some(values) = boolean {
                bool_arrays.insert(key.to_owned(), values.iter().map(|&v| v != 0).collect());
            }
        }
        let alignment = match metadata.get("general.alignment") {
            None => 32,
            Some(Metadata::U32(n)) if *n >= 8 && n.is_multiple_of(8) => u64::from(*n),
            _ => return Err(problem("invalid tensor alignment")),
        };
        let mut tensors = BTreeMap::new();
        for _ in 0..tensor_count {
            let name = input.string(MAX_NAME)?;
            if name.is_empty() || tensors.contains_key(name) {
                return Err(problem("duplicate or empty tensor name"));
            }
            let dims = input.u32()?;
            if !(1..=4).contains(&dims) {
                return Err(problem("invalid number of tensor dimensions"));
            }
            let mut shape = Vec::with_capacity(dims as usize);
            for _ in 0..dims {
                let width = input.u64()?;
                if width == 0 {
                    return Err(problem("tensor has a zero dimension"));
                }
                shape.push(width);
            }
            let kind = Kind::from_tag(input.u32()?)?;
            let offset = input.u64()?;
            if !offset.is_multiple_of(alignment) {
                return Err(problem("unaligned tensor offset"));
            }
            let (per_block, block_bytes) = kind.geometry();
            if !shape[0].is_multiple_of(per_block) {
                return Err(problem("quantized row is not a whole number of blocks"));
            }
            let row_bytes = (shape[0] / per_block)
                .checked_mul(block_bytes)
                .ok_or_else(|| problem("tensor row byte count overflow"))?;
            let rows = shape[1..]
                .iter()
                .try_fold(1u64, |n, &dim| n.checked_mul(dim))
                .ok_or_else(|| problem("tensor row count overflow"))?;
            let nbytes = row_bytes
                .checked_mul(rows)
                .ok_or_else(|| problem("tensor extent overflow"))?;
            tensors.insert(
                name.to_owned(),
                TensorSpan {
                    shape,
                    kind,
                    offset,
                    nbytes,
                    row_bytes,
                    rows,
                },
            );
        }
        let base = input.at as u64;
        let padding = (alignment - base % alignment) % alignment;
        let pad = input.bytes(usize::try_from(padding).map_err(problem)?)?;
        if pad.iter().any(|&b| b != 0) {
            return Err(problem("nonzero index alignment padding"));
        }
        let data_offset = input.at as u64;
        let mut intervals = Vec::with_capacity(tensors.len());
        for t in tensors.values_mut() {
            t.offset = data_offset
                .checked_add(t.offset)
                .ok_or_else(|| problem("tensor start overflow"))?;
            let end = t
                .offset
                .checked_add(t.nbytes)
                .ok_or_else(|| problem("tensor end overflow"))?;
            if end > logical_bytes {
                return Err(problem("tensor extends beyond logical file"));
            }
            intervals.push((t.offset, end));
        }
        intervals.sort_unstable();
        if intervals.windows(2).any(|pair| pair[0].1 > pair[1].0) {
            return Err(problem("overlapping tensor spans"));
        }
        Ok(Self {
            logical_bytes,
            alignment,
            data_offset,
            metadata,
            bool_arrays,
            tensors,
        })
    }

    /// Return the validated values of a boolean metadata array, if present.
    /// Other array element types still retain only the metadata summary.
    pub fn metadata_bool_array(&self, key: &str) -> Option<&[bool]> {
        let Metadata::Array { element: 7, count } = self.metadata.get(key)? else {
            return None;
        };
        let values = self.bool_arrays.get(key)?;
        (values.len() as u64 == *count).then_some(values.as_ref())
    }

    pub fn inspect(path: &Path) -> Result<Self> {
        let meta = std::fs::metadata(path).map_err(problem)?;
        if !meta.is_file() {
            return Err(problem("expected a regular GGUF file"));
        }
        let file = File::open(path).map_err(problem)?;
        Self::inspect_open(&file)
    }

    /// Inspect a GGUF through an already-open, already-authorized handle. The
    /// handle's inode is the authority; the path is never reopened here. The
    /// handle's file offset advances past the header prefix.
    pub fn inspect_open(file: &File) -> Result<Self> {
        let actual = file.metadata().map_err(problem)?;
        if !actual.is_file() {
            return Err(problem("expected a regular GGUF file"));
        }
        let mut prefix = Vec::new();
        file.try_clone()
            .map_err(problem)?
            .take(MAX_HEADER_BYTES as u64)
            .read_to_end(&mut prefix)
            .map_err(problem)?;
        Self::parse_prefix(&prefix, actual.len())
    }

    pub fn logical_bytes(&self) -> u64 {
        self.logical_bytes
    }

    pub fn architecture(&self) -> Option<&str> {
        match self.metadata.get("general.architecture") {
            Some(Metadata::Text(s)) => Some(s),
            _ => None,
        }
    }
}
