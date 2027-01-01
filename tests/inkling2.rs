// completion audit wiring (2027-01-01): requirements this file proves.
// spec: inkling2-packed-moe-01, inkling2-packed-moe-02
//   inkling2-packed-moe-01 - bounded index checks cover the whole-blocks and in-object descriptor rules
//   inkling2-packed-moe-02 - the routed expert transform matches the independent oracle

#![cfg(feature = "gguf")]

use rustilio_engine::{
    Cpu, check_parity,
    gguf::{Index, Kind},
    inkling2::PackedMoe,
};
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::Path,
};

#[derive(Deserialize)]
struct Oracle {
    tensors: BTreeMap<String, (Vec<u64>, u32, u64, u64)>,
    data_offset: u64,
    ranges: Vec<(u64, u64, String)>,
    input: Vec<f32>,
    logits: Vec<f32>,
    ids: Vec<usize>,
    weights: Vec<f32>,
    values: Vec<f32>,
}

// Sparse holes are never model data: only whole reads inside pinned ranges are legal.
struct Covered {
    file: File,
    ranges: Vec<(u64, u64)>,
}
impl Seek for Covered {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        self.file.seek(to)
    }
}
impl Read for Covered {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let start = self.file.stream_position()?;
        let end = start + buf.len() as u64;
        if !self.ranges.iter().any(|&(a, b)| a <= start && end <= b) {
            return Err(io::Error::other("read outside pinned provider ranges"));
        }
        self.file.read(buf)
    }
}

#[test]
#[ignore = "requires exact pinned real Inkling ranges and the independent oracle"]
fn real_inkling2_descriptors_and_layer_zero_packed_moe_match_oracle() {
    let dir = std::env::var_os("RUSTILIO_INK2_PROOF").expect("proof dir");
    let dir = Path::new(&dir);
    let pack = dir.join("range-backed.gguf");
    let oracle: Oracle =
        serde_json::from_reader(File::open(dir.join("oracle.json")).unwrap()).unwrap();
    let index = Index::inspect(&pack).unwrap();
    assert_eq!(index.architecture(), Some("inkling2_loop"));
    assert_eq!(index.logical_bytes(), 17_629_760_736);
    assert_eq!(
        (index.tensors.len(), index.data_offset),
        (744, oracle.data_offset)
    );
    assert_eq!(index.tensors.len(), oracle.tensors.len());
    let mut kinds = BTreeMap::new();
    for (name, (shape, kind, offset, nbytes)) in &oracle.tensors {
        let t = &index.tensors[name];
        assert_eq!(
            (t.shape(), t.kind() as u32, t.offset(), t.nbytes()),
            (shape.as_slice(), *kind, *offset, *nbytes),
            "{name}"
        );
        *kinds.entry(t.kind()).or_insert(0) += 1;
    }
    assert_eq!(
        kinds,
        BTreeMap::from([
            (Kind::F32, 518),
            (Kind::Q8_0, 154),
            (Kind::Bf16, 32),
            (Kind::Nvfp4, 40)
        ])
    );
    assert_eq!(oracle.ranges.len(), 20);
    let mut file = Covered {
        file: File::open(&pack).unwrap(),
        ranges: oracle.ranges.iter().map(|r| (r.0, r.1)).collect(),
    };
    // The 32 MiB index prefix itself is legal for header inspection only; payload checks use pinned ranges.
    let moe = PackedMoe::bind(&index, 0).unwrap();
    let got = moe.forward(&mut file, &Cpu, &oracle.input).unwrap();
    assert_eq!(got.expert_ids, oracle.ids);
    check_parity(&oracle.logits, &got.logits, 2e-4, 2e-4).unwrap();
    check_parity(&oracle.weights, &got.expert_weights, 2e-4, 2e-4).unwrap();
    let error = check_parity(&oracle.values, &got.values, 3e-3, 3e-3).unwrap();
    println!("inkling2 layer0 routed output max error {error:e}");
    assert!(oracle.values.iter().any(|v| v.abs() > 1e-4));
    assert!(PackedMoe::bind(&index, 24).is_err());
    let mut cold = Covered {
        file: File::open(&pack).unwrap(),
        ranges: vec![],
    };
    assert!(moe.forward(&mut cold, &Cpu, &oracle.input).is_err());
}

#[test]
fn nvfp4_descriptors_require_whole_blocks_and_stay_in_the_object() {
    fn header(shape: u64, offset: u64) -> Vec<u8> {
        let mut h = b"GGUF\x03\0\0\0".to_vec();
        h.extend_from_slice(&1u64.to_le_bytes());
        h.extend_from_slice(&0u64.to_le_bytes());
        h.extend_from_slice(&1u64.to_le_bytes());
        h.push(b't');
        h.extend_from_slice(&1u32.to_le_bytes());
        h.extend_from_slice(&shape.to_le_bytes());
        h.extend_from_slice(&40u32.to_le_bytes());
        h.extend_from_slice(&offset.to_le_bytes());
        h.resize(h.len().div_ceil(32) * 32, 0);
        h
    }
    let ok = header(64, 0);
    let index = Index::parse_prefix(&ok, ok.len() as u64 + 36).unwrap();
    assert_eq!(index.tensors["t"].nbytes(), 36);
    assert!(
        Index::parse_prefix(&header(63, 0), 4096)
            .unwrap_err()
            .to_string()
            .contains("whole number")
    );
    assert!(
        Index::parse_prefix(&ok, ok.len() as u64 + 35)
            .unwrap_err()
            .to_string()
            .contains("extends beyond")
    );
}
