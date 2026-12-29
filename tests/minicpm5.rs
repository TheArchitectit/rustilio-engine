#![cfg(feature = "gguf")]

use rustilio_engine::{Cpu, check_parity, gguf::Index, minicpm5::PackedMoe};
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
    ranges: Vec<(u64, u64)>,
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
#[ignore = "requires the pinned 9.1 GB MiniCPM5 pack and the independent oracle"]
fn real_minicpm5_descriptors_and_layer_one_packed_moe_match_oracle() {
    let dir = std::env::var_os("RUSTILIO_MINICPM5_PROOF").expect("proof dir");
    let dir = Path::new(&dir);
    let pack = dir.join("range-backed.gguf");
    let oracle: Oracle =
        serde_json::from_reader(File::open(dir.join("oracle.json")).unwrap()).unwrap();
    let index = Index::inspect(&pack).unwrap();
    assert_eq!(index.architecture(), Some("minicpm5_moe"));
    assert_eq!(index.logical_bytes(), 9_115_883_936);
    assert_eq!(index.data_offset, oracle.data_offset);
    for (name, (shape, kind, offset, nbytes)) in &oracle.tensors {
        let t = &index.tensors[name];
        assert_eq!(
            (t.shape(), t.kind() as u32, t.offset(), t.nbytes()),
            (shape.as_slice(), *kind, *offset, *nbytes),
            "{name}"
        );
    }
    let mut file = Covered {
        file: File::open(&pack).unwrap(),
        ranges: oracle.ranges.clone(),
    };
    assert!(PackedMoe::bind(&index, 0).is_err());
    let moe = PackedMoe::bind(&index, 1).unwrap();
    let got = moe.forward(&mut file, &Cpu, &oracle.input).unwrap();
    assert_eq!(got.expert_ids, oracle.ids);
    check_parity(&oracle.logits, &got.logits, 2e-4, 2e-4).unwrap();
    check_parity(&oracle.weights, &got.expert_weights, 2e-4, 2e-4).unwrap();
    let largest = oracle.values.iter().map(|v| v.abs()).fold(0.0f32, f32::max);
    assert!(largest > 1e-2);
    let error = check_parity(&oracle.values, &got.values, 1e-3, 1e-4).unwrap();
    println!("minicpm5 layer1 routed output max error {error:e} largest {largest:e}");
    let mut cold = Covered {
        file: File::open(&pack).unwrap(),
        ranges: vec![],
    };
    assert!(moe.forward(&mut cold, &Cpu, &oracle.input).is_err());
}
