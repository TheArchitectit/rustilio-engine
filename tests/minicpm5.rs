// completion audit wiring (2027-01-01): requirements this file proves.
// spec: minicpm5-packed-moe-01, minicpm5-packed-moe-02, minicpm5-packed-moe-04
//   minicpm5-packed-moe-01 - Bounded MiniCPM5 GGUF indexing
//   minicpm5-packed-moe-02 - Checked MiniCPM5 routed expert transform
//   minicpm5-packed-moe-04 - A MiniCPM5 layer is read at the quantization type its tensors store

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

/// minicpm5-packed-moe Sec. 1.3: the routed transform over the separate Q4_K
/// gate/up and Q6_K down expert spans through the backend's packed kernels.
///
/// The pack here is synthetic but its expert spans are real Q4_K and Q6_K
/// blocks, so the packed arm decodes exactly what it would decode from the
/// pinned publisher file. The reference arm is the declared F32 path.
#[test]
fn the_routed_transform_reduces_real_q4k_gate_up_and_q6k_down_spans_when_packed() {
    use rustilio_engine::{
        Backend,
        gguf::{Index, Kind},
    };

    const HIDDEN: u64 = 256;
    const INNER: u64 = 256;
    const EXPERTS: u64 = 4;
    const USED: u32 = 2;

    /// A deterministic byte stream, so the case reproduces without a fixture.
    struct Stream(u32);
    impl Stream {
        fn next(&mut self) -> f32 {
            self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            ((self.0 >> 8) as f32 / (1 << 24) as f32) - 0.5
        }
        fn bytes(&mut self, len: usize) -> Vec<u8> {
            (0..len)
                .map(|_| ((self.next() + 0.5) * 256.0) as u8)
                .collect()
        }
    }

    /// `rows` rows of real Q4_K/Q6_K blocks with a small finite scale and free
    /// codes: what the pinned file stores, with magnitudes a real pack produces
    /// instead of a scale that saturates the type.
    fn blocks(stream: &mut Stream, kind: Kind, rows: u64) -> Vec<u8> {
        let (block, bytes) = match kind {
            Kind::Q4K => (256, 144),
            Kind::Q6K => (256, 210),
            other => panic!("{other:?}"),
        };
        let mut out = stream.bytes(rows as usize / block * bytes);
        for chunk in out.chunks_mut(bytes) {
            match kind {
                // 0x1400 is a finite half-precision 2^-13 and 0x0000 a zero
                // min: weights stay at the codes' own magnitude. Every six-bit
                // scale is 1 and every min is 0.
                Kind::Q4K => {
                    chunk[..4].copy_from_slice(&[0x00, 0x14, 0x00, 0x00]);
                    chunk[4..16].fill(0x01);
                }
                // Q6_K keeps one half scale last, after the codes and sixteen
                // signed scale bytes.
                Kind::Q6K => {
                    chunk[208..].copy_from_slice(&[0x00, 0x14]);
                    chunk[192..208].fill(0x01);
                }
                other => panic!("{other:?}"),
            }
        }
        out
    }

    /// One GGML type's block geometry, for the span arithmetic.
    fn span_bytes(shape: &[u64], kind: &u32) -> u64 {
        let (block, bytes) = match kind {
            0 => (1u64, 4u64), // F32
            12 => (256, 144),  // Q4_K
            14 => (256, 210),  // Q6_K
            other => panic!("type {other} in the test"),
        };
        shape[0] / block * bytes * shape[1..].iter().product::<u64>()
    }

    // The header carries the metadata the bind reads and layer 1's tensors, with
    // the down-projections at the type the pinned file stores for that layer.
    let tensors: Vec<(&str, Vec<u64>, u32, &str)> = vec![
        ("blk.1.ffn_gate_inp.weight", vec![HIDDEN, EXPERTS], 0, "f32"),
        ("blk.1.exp_probs_b.bias", vec![EXPERTS], 0, "f32"),
        (
            "blk.1.ffn_gate_exps.weight",
            vec![HIDDEN, INNER, EXPERTS],
            12,
            "q4k",
        ),
        (
            "blk.1.ffn_up_exps.weight",
            vec![HIDDEN, INNER, EXPERTS],
            12,
            "q4k",
        ),
        (
            "blk.1.ffn_down_exps.weight",
            vec![INNER, HIDDEN, EXPERTS],
            14,
            "q6k",
        ),
        (
            "blk.1.ffn_gate_shexp.weight",
            vec![HIDDEN, INNER],
            12,
            "q4k",
        ),
        ("blk.1.ffn_up_shexp.weight", vec![HIDDEN, INNER], 12, "q4k"),
        (
            "blk.1.ffn_down_shexp.weight",
            vec![INNER, HIDDEN],
            12,
            "q4k",
        ),
    ];
    let mut header: Vec<u8> = b"GGUF\x03\0\0\0".to_vec();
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
        ("minicpm5_moe.expert_gating_func", 2u32),
        ("minicpm5_moe.embedding_length", HIDDEN as u32),
        ("minicpm5_moe.expert_feed_forward_length", INNER as u32),
        ("minicpm5_moe.expert_count", EXPERTS as u32),
        ("minicpm5_moe.expert_used_count", USED),
        ("general.alignment", 32u32),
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
    header.extend_from_slice(&(tensors.len() as u64).to_le_bytes());
    header.extend_from_slice(&11u64.to_le_bytes());
    header.extend_from_slice(&metadata);
    let mut offsets = Vec::new();
    let mut offset = 0u64;
    for (name, shape, kind, _) in &tensors {
        offset = offset.div_ceil(32) * 32;
        header.extend_from_slice(&(name.len() as u64).to_le_bytes());
        header.extend_from_slice(name.as_bytes());
        header.extend_from_slice(&(shape.len() as u32).to_le_bytes());
        for d in shape {
            header.extend_from_slice(&d.to_le_bytes());
        }
        header.extend_from_slice(&kind.to_le_bytes());
        header.extend_from_slice(&offset.to_le_bytes());
        offsets.push(offset);
        offset += span_bytes(shape, kind);
    }
    let pad = header.len().div_ceil(32) * 32 - header.len();
    header.extend(std::iter::repeat_n(0, pad));
    let data_offset = header.len() as u64;
    let logical = data_offset + offset;
    Index::parse_prefix(&header, logical).expect("the header parses");

    let mut stream = Stream(20_240_101);
    let mut payload = Vec::new();
    for (_, shape, kind, label) in &tensors {
        let at = payload.len() as u64;
        payload.extend(std::iter::repeat_n(
            0u8,
            (at.div_ceil(32) * 32 - at) as usize,
        ));
        let rows: u64 = shape.iter().product();
        let data = match *label {
            "f32" => {
                let mut data = Vec::with_capacity(rows as usize * 4);
                for _ in 0..rows {
                    data.extend_from_slice(&(stream.next() * 4.0).to_le_bytes());
                }
                data
            }
            _ => blocks(
                &mut stream,
                if *kind == 14 { Kind::Q6K } else { Kind::Q4K },
                rows,
            ),
        };
        payload.extend_from_slice(&data);
    }
    assert_eq!(offsets[0], 0);
    let dir = std::env::temp_dir().join(format!("rustilio-minicpm5-packed-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("packed-expert-spans.gguf");
    let mut file = Vec::with_capacity(logical as usize);
    file.extend_from_slice(&header);
    file.extend_from_slice(&payload);
    assert_eq!(file.len() as u64, logical);
    std::fs::write(&path, &file).unwrap();

    let index = Index::inspect(&path).unwrap();
    let moe = PackedMoe::bind(&index, 1).expect("both stored types bind");
    let input: Vec<f32> = (0..HIDDEN).map(|_| stream.next() * 3.0).collect();

    let mut reference = File::open(&path).unwrap();
    let want = moe.forward(&mut reference, &Cpu, &input).unwrap();
    assert!(Cpu.supports_q4k_q8k() && Cpu.supports_q6k_q8k());
    let mut packed = File::open(&path).unwrap();
    let got = moe.forward_packed(&mut packed, &Cpu, &input).unwrap();

    // Routing reads the F32 router, so the selection and the weights are the
    // same values in both arms: the packed class may only move the products.
    assert_eq!(got.expert_ids, want.expert_ids);
    assert_eq!(got.expert_weights, want.expert_weights);
    let largest = want.values.iter().map(|v| v.abs()).fold(0.0f32, f32::max);
    assert!(
        largest > 1e-3,
        "the case must not be degenerate: {largest:e}"
    );
    // Q8_K activations are the only difference between the arms; the declared
    // tolerance is 1e-6 atol and 3e-2 rtol of the largest reference value, fixed
    // before the first run.
    let mut worst = 0.0f32;
    for (packed, reference) in got.values.iter().zip(&want.values) {
        let error = (packed - reference).abs();
        worst = worst.max(error);
        assert!(
            error <= 1e-6 + 3e-2 * reference.abs(),
            "packed {packed} vs reference {reference}"
        );
    }
    println!("minicpm5 packed vs f32 worst absolute error {worst:e} largest {largest:e}");
    println!("relative {:.3e}", worst / largest);

    // A backend with no packed Q4_K or Q6_K kernel is refused by the type it was
    // handed, not quietly given the F32 arithmetic.
    struct F32Only;
    impl Backend for F32Only {
        fn matvec(
            &self,
            weights: rustilio_engine::Matrix<'_>,
            input: &[f32],
        ) -> rustilio_engine::Result<Vec<f32>> {
            Cpu.matvec(weights, input)
        }
    }
    let mut refused = File::open(&path).unwrap();
    let error = match moe.forward_packed(&mut refused, &F32Only, &input) {
        Err(error) => error.to_string(),
        Ok(_) => panic!("a backend with no packed kernel must refuse"),
    };
    assert!(error.contains("Q4K"), "{error}");
    std::fs::remove_dir_all(&dir).ok();
}
