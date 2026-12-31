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

/// The down-projection type is read per layer: both types the pinned file
/// stores bind, and a type the file never uses is refused by name.
#[test]
fn a_down_projection_binds_at_either_stored_type_and_refuses_any_other() {
    use rustilio_engine::gguf::Index;

    /// One GGML type's block size and block bytes, for the span arithmetic.
    fn geometry(kind: u32) -> (u64, u64) {
        match kind {
            0 => (1, 4),      // F32
            6 => (32, 22),    // Q5_0
            8 => (32, 34),    // Q8_0
            12 => (256, 144), // Q4_K
            14 => (256, 210), // Q6_K
            _ => panic!("unsupported kind in the test"),
        }
    }

    /// A header with the metadata `PackedMoe::bind` reads and layer 1's
    /// expert tensors, with both down-projections at `down_kind`.
    fn index_with(down_kind: u32) -> Index {
        let mut b = b"GGUF\x03\0\0\0".to_vec();
        let (h, f, e) = (2048u64, 512u64, 160u64);
        let tensors: Vec<(&str, Vec<u64>, u32)> = vec![
            ("blk.1.ffn_gate_inp.weight", vec![h, e], 0),
            ("blk.1.exp_probs_b.bias", vec![e], 0),
            ("blk.1.ffn_gate_exps.weight", vec![h, f, e], 12),
            ("blk.1.ffn_up_exps.weight", vec![h, f, e], 12),
            ("blk.1.ffn_down_exps.weight", vec![f, h, e], down_kind),
            ("blk.1.ffn_gate_shexp.weight", vec![h, f], 12),
            ("blk.1.ffn_up_shexp.weight", vec![h, f], 12),
            ("blk.1.ffn_down_shexp.weight", vec![f, h], down_kind),
        ];
        let mut metadata: Vec<u8> = Vec::new();
        fn key(metadata: &mut Vec<u8>, k: &str) {
            metadata.extend_from_slice(&(k.len() as u64).to_le_bytes());
            metadata.extend_from_slice(k.as_bytes());
        }
        key(&mut metadata, "general.architecture");
        metadata.extend_from_slice(&8u32.to_le_bytes());
        metadata.extend_from_slice(&12u64.to_le_bytes());
        metadata.extend_from_slice(b"minicpm5_moe");
        for (k, v) in [
            ("minicpm5_moe.block_count", 28u32),
            ("minicpm5_moe.leading_dense_block_count", 1),
            ("minicpm5_moe.expert_gating_func", 2),
            ("minicpm5_moe.embedding_length", 2048),
            ("minicpm5_moe.expert_feed_forward_length", 512),
            ("minicpm5_moe.expert_count", 160),
            ("minicpm5_moe.expert_used_count", 6),
            ("general.alignment", 32),
        ] {
            key(&mut metadata, k);
            metadata.extend_from_slice(&4u32.to_le_bytes());
            metadata.extend_from_slice(&v.to_le_bytes());
        }
        key(&mut metadata, "minicpm5_moe.expert_weights_scale");
        metadata.extend_from_slice(&6u32.to_le_bytes());
        metadata.extend_from_slice(&1.0f32.to_le_bytes());
        key(&mut metadata, "minicpm5_moe.expert_weights_norm");
        metadata.extend_from_slice(&7u32.to_le_bytes());
        metadata.push(0);
        let metadata_count = 11u64;
        b.extend_from_slice(&(tensors.len() as u64).to_le_bytes());
        b.extend_from_slice(&metadata_count.to_le_bytes());
        b.extend_from_slice(&metadata);
        let mut offset = 0u64;
        for (name, shape, kind) in &tensors {
            b.extend_from_slice(&(name.len() as u64).to_le_bytes());
            b.extend_from_slice(name.as_bytes());
            b.extend_from_slice(&(shape.len() as u32).to_le_bytes());
            for d in shape {
                b.extend_from_slice(&d.to_le_bytes());
            }
            b.extend_from_slice(&kind.to_le_bytes());
            b.extend_from_slice(&offset.to_le_bytes());
            let (block, bytes) = geometry(*kind);
            offset += shape[0] / block * bytes * shape[1..].iter().product::<u64>();
        }
        let pad = b.len().div_ceil(32) * 32 - b.len();
        b.extend(std::iter::repeat_n(0, pad));
        Index::parse_prefix(&b, b.len() as u64 + offset + 32).expect("the header parses")
    }

    // Q4_K and Q6_K both bind at layer 1.
    for kind in [12u32, 14u32] {
        let index = index_with(kind);
        assert!(PackedMoe::bind(&index, 1).is_ok(), "type {kind} must bind");
    }
    // Q8_0 is a type the file never uses: refused by name.
    let index = index_with(8);
    let err = match PackedMoe::bind(&index, 1) {
        Err(e) => e,
        Ok(_) => panic!("Q8_0 must be refused"),
    };
    assert!(err.to_string().contains("ffn_down_exps.weight"), "{err}");
}
