//! Exact-range reader and streaming pass for the data-gated dense layer-0 FFN.
//!
//! Queue item 37. The dense targets cannot be indexed yet (`src/gguf.rs` has no
//! IQ*/Q2_K/IQ4_XS arm and both inspected packs fail at index time,
//! `docs/research/dense-targets.md`), so this gate never parses a header. The
//! owner supplies the *exact ranges* instead: for each of the three layer-0 FFN
//! tensors, a row range, its absolute byte range in the pack and a SHA-256 pin
//! over exactly those bytes. That manifest is the whole input contract, and
//! without it the gate reports `NOT_RUN` rather than guessing.
//!
//! Three properties are kept apart:
//!
//! - **Authentication.** [`Pack::verify`] streams each pinned byte range through
//!   SHA-256 before a single value is decoded, and [`Pack::open`] refuses a pack
//!   whose length is not the pinned length. Verification and decoding are two
//!   passes over the same open file handle; a file rewritten between them would
//!   not be caught by the hash (the pin is over bytes, not over an inode), which
//!   is recorded in the item log rather than papered over.
//! - **Geometry.** Every slice states rows, columns, first row, row count, byte
//!   offset and byte length, and the parser requires `nbytes` to equal the byte
//!   length implied by the codec geometry. A manifest that disagrees with itself
//!   is rejected with the field named, so a wrong range cannot become a wrong
//!   number.
//! - **Arithmetic.** [`forward`] reproduces the pinned shard operator
//!   ([`rustilio_engine::ffn_shard`]): `gate`/`up` are one left-to-right `Cpu`
//!   projection per row, `silu` is the same function, and `down` sums the covered
//!   intermediate range in ascending column order. It streams instead of
//!   materialising three 350 MB matrices — `down` is `[hidden, intermediate]`, so
//!   its column slice is not contiguous in the pack and is read one full row at a
//!   time. `tests/dense_ffn_slice.rs` shows the streamed pass is bitwise equal to
//!   `Ffn::forward` on the same decoded weights.
//!
//! Codecs: `f32`, `q8_0`, `q4_k`, `q2_0`. `q4_k` and `q2_0` reuse
//! [`rustilio_engine::quant_codecs`] (pinned against GGML in queue items 32 and
//! 33d); `q8_0` is decoded here because the engine only reaches it through
//! Candle. Any other codec is refused by name — an IQ*/Q3_K/Q5_K/Q6_K/BF16 row
//! is a `NOT_RUN` with a named blocker, never a silently wrong value.
//!
//! No pack is opened by this module on its own, no device, driver or service is
//! touched, and no weight is downloaded: every path here is driven by files the
//! caller supplies.

#![allow(dead_code)]

use half::f16;
use rustilio_engine::dense_text::Target;
use rustilio_engine::ffn_shard::silu;
use rustilio_engine::quant_codecs::{
    Q2_0_BLOCK_BYTES, Q4_K_BLOCK_BYTES, QK_K, QK2_0, decode_q2_0, decode_q4_k,
};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// First line of every range manifest.
pub const HEADER: &str = "# rustilio-dense-ffn-slice v1";
/// Intermediate values per GGML bank. Required granularity of a range, because
/// a boundary inside a bank would force two decoders over one block.
pub const BANK: usize = 256;
/// Environment variable that names the range root.
pub const ENV: &str = "RUSTILIO_DENSE_FFN_SLICE";
/// Bytes hashed per read during [`Pack::verify`].
const HASH_CHUNK: usize = 1 << 16;

/// A codec this gate can turn into `f32` without a device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Codec {
    F32,
    Q8_0,
    Q4K,
    Q2_0,
}

impl Codec {
    pub fn parse(name: &str) -> Result<Self, String> {
        Ok(match name {
            "f32" => Self::F32,
            "q8_0" => Self::Q8_0,
            "q4_k" => Self::Q4K,
            "q2_0" => Self::Q2_0,
            other => return Err(format!("unsupported codec {other}")),
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::F32 => "f32",
            Self::Q8_0 => "q8_0",
            Self::Q4K => "q4_k",
            Self::Q2_0 => "q2_0",
        }
    }

    /// Values per block.
    pub fn block(self) -> usize {
        match self {
            Self::F32 => 1,
            Self::Q8_0 => 32,
            Self::Q4K => QK_K,
            Self::Q2_0 => QK2_0,
        }
    }

    /// Bytes per block.
    pub fn block_bytes(self) -> usize {
        match self {
            Self::F32 => 4,
            Self::Q8_0 => 34,
            Self::Q4K => Q4_K_BLOCK_BYTES,
            Self::Q2_0 => Q2_0_BLOCK_BYTES,
        }
    }

    /// Packed length of one row of `cols` values.
    pub fn row_bytes(self, cols: usize) -> Result<u64, String> {
        let block = self.block();
        if cols == 0 || !cols.is_multiple_of(block) {
            return Err(format!(
                "{} columns is not a whole number of {block}-value {} blocks",
                cols,
                self.name()
            ));
        }
        Ok((cols / block * self.block_bytes()) as u64)
    }

    /// Decode one packed row. Refuses a wrong length and any non-finite value.
    pub fn decode_row(self, raw: &[u8], cols: usize) -> Result<Vec<f32>, String> {
        let expected = usize::try_from(self.row_bytes(cols)?)
            .map_err(|_| "row byte length overflows this host".to_string())?;
        if raw.len() != expected {
            return Err(format!(
                "{} row needs {expected} bytes, got {}",
                self.name(),
                raw.len()
            ));
        }
        let values = match self {
            Self::F32 => raw
                .chunks_exact(4)
                .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
                .collect::<Vec<f32>>(),
            Self::Q8_0 => {
                let mut out = Vec::with_capacity(cols);
                for block in raw.as_chunks::<34>().0 {
                    let scale = f16::from_bits(u16::from_le_bytes([block[0], block[1]])).to_f32();
                    out.extend(block[2..].iter().map(|&q| scale * f32::from(q as i8)));
                }
                out
            }
            Self::Q4K | Self::Q2_0 => {
                let mut out = Vec::with_capacity(cols);
                for block in raw.chunks_exact(self.block_bytes()) {
                    let decoded = match self {
                        Self::Q4K => decode_q4_k(block),
                        _ => decode_q2_0(block),
                    };
                    out.extend(decoded.map_err(|e| e.to_string())?);
                }
                out
            }
        };
        if values.len() != cols {
            return Err(format!(
                "{} row decoded to {} values, expected {cols}",
                self.name(),
                values.len()
            ));
        }
        if values.iter().any(|v| !v.is_finite()) {
            return Err(format!("{} row decoded a non-finite value", self.name()));
        }
        Ok(values)
    }
}

/// One exact tensor range: which tensor, which rows, which bytes, which digest.
#[derive(Clone, Debug)]
pub struct Slice {
    pub name: String,
    pub codec: Codec,
    pub rows: usize,
    pub cols: usize,
    pub first: usize,
    pub count: usize,
    pub offset: u64,
    pub nbytes: u64,
    pub row_bytes: u64,
    pub sha256: String,
}

impl Slice {
    /// First intermediate row after this slice.
    pub fn end(&self) -> usize {
        self.first + self.count
    }
}

/// A file pinned by SHA-256, named relative to the range root.
#[derive(Clone, Debug)]
pub struct FileRef {
    pub path: String,
    pub sha256: String,
}

/// The closed range manifest. Eight data lines, in this order, tab separated:
///
/// ```text
/// # rustilio-dense-ffn-slice v1
/// target      qwen3.8-27b
/// layer       0
/// pack        <relative path>  <bytes>
/// activation  <relative path>  <sha256>
/// gate        <tensor> <codec> <rows> <cols> <first> <count> <offset> <nbytes> <sha256>
/// up          <tensor> <codec> <rows> <cols> <first> <count> <offset> <nbytes> <sha256>
/// down        <tensor> <codec> <rows> <cols> <first> <count> <offset> <nbytes> <sha256>
/// oracle      <relative path>  <sha256>
/// ```
///
/// `pack` is the pack file the three ranges address; `activation` is the
/// little-endian `f32` input vector (`hidden` values, no header); `oracle` is the
/// independently produced reference the gate compares against. All three are
/// digest-pinned, so the ranges and the expectation travel together.
#[derive(Clone, Debug)]
pub struct Manifest {
    pub target: String,
    pub layer: usize,
    pub pack: String,
    pub pack_bytes: u64,
    pub activation: FileRef,
    pub gate: Slice,
    pub up: Slice,
    pub down: Slice,
    pub oracle: FileRef,
}

const ORDER: [&str; 8] = [
    "target",
    "layer",
    "pack",
    "activation",
    "gate",
    "up",
    "down",
    "oracle",
];

fn fields<'a>(
    all: &'a BTreeMap<&'static str, Vec<&'a str>>,
    key: &'static str,
    want: usize,
) -> Result<&'a [&'a str], String> {
    let line = all.get(key).ok_or_else(|| format!("missing {key} line"))?;
    if line.len() != want + 1 {
        return Err(format!("{key} needs {want} fields, got {}", line.len() - 1));
    }
    Ok(&line[1..])
}

fn number<T: std::str::FromStr>(key: &str, field: &str, value: &str) -> Result<T, String> {
    value
        .parse::<T>()
        .map_err(|_| format!("{key} field {field} is not a decimal number: {value:?}"))
}

fn digest(key: &str, value: &str) -> Result<String, String> {
    if value.len() != 64
        || !value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(format!("{key} digest is not 64 lowercase hex digits"));
    }
    Ok(value.to_string())
}

fn relative(key: &str, value: &str) -> Result<String, String> {
    if value.is_empty() {
        return Err(format!("{key} path is empty"));
    }
    if value.starts_with('/') || value.contains('\\') {
        return Err(format!("{key} path must be relative to the range root"));
    }
    if value.split('/').any(|part| part == ".." || part.is_empty()) {
        return Err(format!(
            "{key} path must not escape or repeat the range root"
        ));
    }
    Ok(value.to_string())
}

fn slice(
    all: &BTreeMap<&'static str, Vec<&str>>,
    key: &'static str,
    pack_bytes: u64,
) -> Result<Slice, String> {
    let f = fields(all, key, 9)?;
    if f[0].is_empty() {
        return Err(format!("{key} tensor name is empty"));
    }
    let codec = Codec::parse(f[1]).map_err(|e| format!("{key}: {e}"))?;
    let rows: usize = number(key, "rows", f[2])?;
    let cols: usize = number(key, "cols", f[3])?;
    let first: usize = number(key, "first", f[4])?;
    let count: usize = number(key, "count", f[5])?;
    let offset: u64 = number(key, "offset", f[6])?;
    let nbytes: u64 = number(key, "nbytes", f[7])?;
    let sha256 = digest(key, f[8])?;
    let row_bytes = codec.row_bytes(cols).map_err(|e| format!("{key}: {e}"))?;
    if rows == 0 || count == 0 {
        return Err(format!("{key} needs a nonzero row and range"));
    }
    let end = first
        .checked_add(count)
        .ok_or_else(|| format!("{key} range overflows the row count"))?;
    if end > rows {
        return Err(format!(
            "{key} rows {first}..{end} do not fit {} rows",
            rows
        ));
    }
    let implied = row_bytes
        .checked_mul(count as u64)
        .ok_or_else(|| format!("{key} byte length overflows"))?;
    if nbytes != implied {
        return Err(format!(
            "{key} pins {nbytes} bytes but its codec geometry implies {implied}"
        ));
    }
    let limit = offset
        .checked_add(nbytes)
        .ok_or_else(|| format!("{key} byte range overflows"))?;
    if limit > pack_bytes {
        return Err(format!(
            "{key} byte range ends at {limit}, past the pinned pack length {pack_bytes}"
        ));
    }
    Ok(Slice {
        name: f[0].to_string(),
        codec,
        rows,
        cols,
        first,
        count,
        offset,
        nbytes,
        row_bytes,
        sha256,
    })
}

impl Manifest {
    /// Parse and cross-check a manifest. This is the closed structural check:
    /// shapes against the codec geometry, ranges against each other and against
    /// the pinned pack length. [`Manifest::check_target`] adds the pinned target
    /// table, which is a separate claim and is never implied by parsing.
    pub fn parse(text: &str) -> Result<Self, String> {
        if text.contains('\r') {
            return Err("manifest must use LF line endings".to_string());
        }
        let mut lines = text.lines();
        let header = lines
            .next()
            .ok_or_else(|| "manifest is empty".to_string())?;
        if header != HEADER {
            return Err(format!("first line must be {HEADER:?}, got {header:?}"));
        }
        let mut rows = Vec::new();
        for line in lines {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            rows.push(line);
        }
        if rows.len() != ORDER.len() {
            return Err(format!(
                "manifest needs {} data lines, got {}",
                ORDER.len(),
                rows.len()
            ));
        }
        let mut all: BTreeMap<&'static str, Vec<&str>> = BTreeMap::new();
        for (line, key) in rows.iter().zip(ORDER) {
            let cells: Vec<&str> = line.split('\t').collect();
            match cells.first() {
                Some(found) if *found == key => {}
                Some(found) => {
                    return Err(format!("expected {key} at this position, got {found:?}"));
                }
                None => return Err(format!("empty {key} line")),
            }
            if all.insert(key, cells).is_some() {
                return Err(format!("duplicate {key} line"));
            }
        }

        let target_name = fields(&all, "target", 1)?[0];
        let target = Target::from_name(target_name)
            .ok_or_else(|| format!("unknown target {target_name}"))?;
        let layer: usize = number("layer", "value", fields(&all, "layer", 1)?[0])?;
        if layer != 0 {
            return Err(format!("layer must be 0, got {layer}"));
        }
        let pack_fields = fields(&all, "pack", 2)?;
        let pack = relative("pack", pack_fields[0])?;
        let pack_bytes: u64 = number("pack", "bytes", pack_fields[1])?;
        if pack_bytes == 0 {
            return Err("pack length must be nonzero".to_string());
        }
        let activation_fields = fields(&all, "activation", 2)?;
        let activation = FileRef {
            path: relative("activation", activation_fields[0])?,
            sha256: digest("activation", activation_fields[1])?,
        };
        let gate = slice(&all, "gate", pack_bytes)?;
        let up = slice(&all, "up", pack_bytes)?;
        let down = slice(&all, "down", pack_bytes)?;
        let oracle_fields = fields(&all, "oracle", 2)?;
        let oracle = FileRef {
            path: relative("oracle", oracle_fields[0])?,
            sha256: digest("oracle", oracle_fields[1])?,
        };

        // The three ranges belong to three different tensors, so overlapping
        // byte ranges mean the manifest is describing one tensor twice.
        let ranges = [
            (gate.name.as_str(), gate.offset, gate.nbytes),
            (up.name.as_str(), up.offset, up.nbytes),
            (down.name.as_str(), down.offset, down.nbytes),
        ];
        for (index, (name, start, len)) in ranges.iter().enumerate() {
            let end = start + len;
            for (other, other_start, other_len) in &ranges[index + 1..] {
                if *start < other_start + other_len && *other_start < end {
                    return Err(format!(
                        "{name} and {other} byte ranges overlap; three tensors, not two"
                    ));
                }
            }
        }

        // Bank granularity is a property of the *intermediate* axis only: that
        // is gate/up's row count and down's column count. Down's row count is
        // the hidden width (5,120 or 6,656), which is not a bank multiple.
        if !gate.count.is_multiple_of(BANK) {
            return Err(format!(
                "gate covers {} intermediate rows, not a whole number of {BANK}-value banks",
                gate.count
            ));
        }
        if !down.cols.is_multiple_of(BANK) {
            return Err(format!(
                "down covers {} intermediate columns, not a whole number of {BANK}-value banks",
                down.cols
            ));
        }

        if gate.first != up.first || gate.count != up.count {
            return Err(format!(
                "gate {}..{} and up {}..{} must cover the same intermediate rows",
                gate.first,
                gate.end(),
                up.first,
                up.end()
            ));
        }
        if up.rows != gate.rows || up.cols != gate.cols {
            return Err("gate and up must state the same shape".to_string());
        }
        if down.rows != gate.cols || down.cols != gate.rows {
            return Err(format!(
                "down must be hidden x intermediate ({}x{}), got {}x{}",
                gate.cols, gate.rows, down.rows, down.cols
            ));
        }
        if down.first != 0 || down.count != down.rows {
            return Err(format!(
                "down must cover every hidden row, got {}..{} of {}",
                down.first,
                down.end(),
                down.rows
            ));
        }
        if gate.name == up.name || gate.name == down.name || up.name == down.name {
            return Err("gate, up and down must name three distinct tensors".to_string());
        }

        Ok(Self {
            target: target.name().to_string(),
            layer,
            pack,
            pack_bytes,
            activation,
            gate,
            up,
            down,
            oracle,
        })
    }

    /// Assert the parsed geometry against the pinned target table. This is what
    /// makes a manifest for `qwen3.8-27b` impossible to run against 6,656 hidden
    /// values, and it is called by the real gate before any byte is read.
    pub fn check_target(&self, target: Target) -> Result<(), String> {
        if self.target != target.name() {
            return Err(format!(
                "manifest targets {}, not {}",
                self.target,
                target.name()
            ));
        }
        if self.gate.cols != target.hidden() || self.gate.rows != target.intermediate() {
            return Err(format!(
                "gate/up must be intermediate x hidden ({}x{}), got {}x{}",
                target.intermediate(),
                target.hidden(),
                self.gate.rows,
                self.gate.cols
            ));
        }
        if self.down.rows != target.hidden() || self.down.cols != target.intermediate() {
            return Err(format!(
                "down must be hidden x intermediate ({}x{}), got {}x{}",
                target.hidden(),
                target.intermediate(),
                self.down.rows,
                self.down.cols
            ));
        }
        Ok(())
    }

    /// Hidden and intermediate width the manifest implies.
    pub fn shape(&self) -> (usize, usize) {
        (self.gate.cols, self.gate.rows)
    }
}

/// The range root named by `ENV`, or a `NOT_RUN` message naming the blocker.
pub fn root_from_env(value: Option<std::ffi::OsString>) -> Result<PathBuf, String> {
    match value {
        None => Err(format!(
            "NOT_RUN: {ENV} is not set, so no exact layer-0 FFN ranges were supplied"
        )),
        Some(value) if value.is_empty() => Err(format!(
            "NOT_RUN: {ENV} is empty, so no exact layer-0 FFN ranges were supplied"
        )),
        Some(value) => Ok(PathBuf::from(value)),
    }
}

/// Read a digest-pinned file from the range root.
pub fn read_verified(root: &Path, file: &FileRef, limit: u64) -> Result<Vec<u8>, String> {
    let path = root.join(&file.path);
    let bytes = fs::read(&path).map_err(|e| format!("{path:?}: {e}"))?;
    if bytes.len() as u64 > limit {
        return Err(format!("{path:?} exceeds the {limit}-byte limit"));
    }
    let got = format!("{:x}", Sha256::digest(&bytes));
    if got != file.sha256 {
        return Err(format!("{path:?} does not match its pinned SHA-256"));
    }
    Ok(bytes)
}

/// Read the little-endian `f32` activation named by the manifest.
pub fn load_activation(root: &Path, manifest: &Manifest) -> Result<Vec<f32>, String> {
    let hidden = manifest.gate.cols;
    let bytes = read_verified(root, &manifest.activation, (hidden as u64) * 4)?;
    if bytes.len() as u64 != (hidden as u64) * 4 {
        return Err(format!(
            "activation is {} bytes, hidden {hidden} needs {}",
            bytes.len(),
            hidden * 4
        ));
    }
    let values: Vec<f32> = bytes
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .collect();
    if values.iter().any(|v| !v.is_finite()) {
        return Err("activation has a non-finite value".to_string());
    }
    Ok(values)
}

/// An open pack with its length pinned.
#[derive(Debug)]
pub struct Pack {
    file: File,
    len: u64,
}

impl Pack {
    /// Open the pack under `root` and refuse a length that is not pinned.
    pub fn open(root: &Path, manifest: &Manifest) -> Result<Self, String> {
        let path = root.join(&manifest.pack);
        let file = File::open(&path).map_err(|e| format!("{path:?}: {e}"))?;
        let len = file.metadata().map_err(|e| format!("{path:?}: {e}"))?.len();
        if len != manifest.pack_bytes {
            return Err(format!(
                "{path:?} is {len} bytes, manifest pins {}",
                manifest.pack_bytes
            ));
        }
        Ok(Self { file, len })
    }

    /// Stream one pinned range through SHA-256 before any value is decoded.
    pub fn verify(&mut self, slice: &Slice) -> Result<(), String> {
        let limit = slice
            .offset
            .checked_add(slice.nbytes)
            .ok_or_else(|| format!("{} byte range overflows", slice.name))?;
        if limit > self.len {
            return Err(format!(
                "{} byte range ends at {limit}, past the pack length {}",
                slice.name, self.len
            ));
        }
        self.file
            .seek(SeekFrom::Start(slice.offset))
            .map_err(|e| format!("{}: {e}", slice.name))?;
        let mut remaining = slice.nbytes;
        let mut hash = Sha256::new();
        let mut buffer = vec![0u8; HASH_CHUNK];
        while remaining > 0 {
            let take = usize::try_from(remaining.min(HASH_CHUNK as u64))
                .map_err(|_| format!("{}: chunk overflow", slice.name))?;
            self.file
                .read_exact(&mut buffer[..take])
                .map_err(|e| format!("{}: {e}", slice.name))?;
            hash.update(&buffer[..take]);
            remaining -= take as u64;
        }
        let got = format!("{:x}", hash.finalize());
        if got != slice.sha256 {
            return Err(format!(
                "{} range does not match the pinned SHA-256",
                slice.name
            ));
        }
        Ok(())
    }

    fn read_exact_at(&mut self, offset: u64, out: &mut [u8]) -> Result<(), String> {
        let limit = offset
            .checked_add(out.len() as u64)
            .ok_or_else(|| "read offset overflows".to_string())?;
        if limit > self.len {
            return Err(format!(
                "read at {offset} of {} bytes leaves the pack",
                out.len()
            ));
        }
        self.file
            .seek(SeekFrom::Start(offset))
            .map_err(|e| e.to_string())?;
        self.file.read_exact(out).map_err(|e| e.to_string())
    }
}

/// Decode `count` rows starting `first` rows into the slice.
pub fn read_rows(
    pack: &mut Pack,
    slice: &Slice,
    first: usize,
    count: usize,
) -> Result<Vec<f32>, String> {
    if count == 0 {
        return Err("row request must be nonempty".to_string());
    }
    let end = first
        .checked_add(count)
        .ok_or_else(|| format!("row request overflows {}", slice.name))?;
    if end > slice.count {
        return Err(format!(
            "rows {first}..{end} leave the {} pinned rows of {}",
            slice.count, slice.name
        ));
    }
    let bytes = slice
        .row_bytes
        .checked_mul(count as u64)
        .ok_or_else(|| format!("row request overflows {} bytes", slice.name))?;
    let mut raw = vec![
        0u8;
        usize::try_from(bytes)
            .map_err(|_| format!("{} row request is too large", slice.name))?
    ];
    pack.read_exact_at(slice.offset + (first as u64) * slice.row_bytes, &mut raw)?;
    let stride =
        usize::try_from(slice.row_bytes).map_err(|_| format!("{} row is too large", slice.name))?;
    let mut out = Vec::with_capacity(count * slice.cols);
    for row in raw.chunks_exact(stride) {
        out.extend(slice.codec.decode_row(row, slice.cols)?);
    }
    Ok(out)
}

/// One complete FFN pass over the pinned ranges.
#[derive(Clone, Debug)]
pub struct Forward {
    pub gate: Vec<f32>,
    pub up: Vec<f32>,
    /// `silu(gate) * up` over the covered intermediate range.
    pub act: Vec<f32>,
    pub out: Vec<f32>,
}

/// `down(silu(gate(x)) * up(x))` over exactly the pinned rows.
///
/// `gate`/`up` are streamed one bank of rows at a time; `down` is streamed one
/// full row at a time because its column slice is not contiguous. Summation is
/// ascending in both axes, which is what makes this pass bitwise equal to the
/// pinned shard operator on the same decoded weights.
pub fn forward(pack: &mut Pack, manifest: &Manifest, x: &[f32]) -> Result<Forward, String> {
    let (hidden, intermediate) = manifest.shape();
    if x.len() != hidden {
        return Err(format!(
            "activation has {} values, hidden is {hidden}",
            x.len()
        ));
    }
    if x.iter().any(|v| !v.is_finite()) {
        return Err("activation has a non-finite value".to_string());
    }
    let covered = manifest.gate.count;
    let mut gate = vec![0.0f32; covered];
    let mut up = vec![0.0f32; covered];
    let mut at = 0usize;
    while at < covered {
        let take = BANK.min(covered - at);
        let gate_rows = read_rows(pack, &manifest.gate, at, take)?;
        let up_rows = read_rows(pack, &manifest.up, at, take)?;
        for slot in 0..take {
            let row = slot * hidden;
            let gate_dot = gate_rows[row..row + hidden]
                .iter()
                .zip(x)
                .fold(0.0f32, |sum, (w, v)| sum + w * v);
            let up_dot = up_rows[row..row + hidden]
                .iter()
                .zip(x)
                .fold(0.0f32, |sum, (w, v)| sum + w * v);
            gate[at + slot] = gate_dot;
            up[at + slot] = up_dot;
        }
        at += take;
    }
    let act: Vec<f32> = gate
        .iter()
        .zip(&up)
        .map(|(gate, up)| silu(*gate) * up)
        .collect();
    let mut out = vec![0.0f32; manifest.down.rows];
    let first = manifest.gate.first;
    let last = manifest.gate.end();
    for (index, slot) in out.iter_mut().enumerate() {
        let row = read_rows(pack, &manifest.down, index, 1)?;
        if row.len() != intermediate {
            return Err(format!(
                "down row {index} has {} values, intermediate is {intermediate}",
                row.len()
            ));
        }
        *slot = row[first..last]
            .iter()
            .zip(&act)
            .fold(0.0f32, |sum, (w, a)| sum + w * a);
    }
    Ok(Forward { gate, up, act, out })
}

/// The reference vectors a real run compares against, as supplied with the
/// ranges. Produced outside this repository (see the item 37 run log): an oracle
/// written inside the gate would be a second guess, not a reference.
#[derive(Clone, Debug, serde::Deserialize)]
pub struct Oracle {
    pub gate: Vec<f32>,
    pub up: Vec<f32>,
    pub act: Vec<f32>,
    pub out: Vec<f32>,
}

/// Read and parse the pinned oracle JSON.
pub fn load_oracle(root: &Path, manifest: &Manifest) -> Result<Oracle, String> {
    const LIMIT: u64 = 1 << 26;
    let bytes = read_verified(root, &manifest.oracle, LIMIT)?;
    serde_json::from_slice(&bytes).map_err(|e| format!("oracle JSON: {e}"))
}
