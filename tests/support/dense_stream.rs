use super::*;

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
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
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
