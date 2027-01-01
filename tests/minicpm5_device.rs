#![cfg(feature = "gguf")]
//! The MiniCPM5 device lane's proof: the routed-layer transform the graph runs
//! on the device, compared against an independent oracle that reads the same
//! GGUF with its own reader.
//!
//! The oracle is `scripts/minicpm5-device-oracle.py`: stdlib only, no engine
//! import, its own tensor table and its own Q4_K/Q6_K/F32 block decoders. It
//! emits one case per point of the named (layer, position) grid. This file
//! derives the same case input, runs the same layer on the selected cell, and
//! compares every named output. The CPU run is the test-phase control beside it,
//! not the proof.
use rustilio_engine::{
    Backend, Cpu, check_parity, gguf::Index, minicpm5::PackedMoe, minicpm5_device::WeightPath,
    oracle::ENGINE_PARITY_PEAK_FRACTION,
};
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::Path,
};

const SEED: u64 = 0x2545_F491_4F6C_DD1D;
const HIDDEN: usize = 2048;

/// The case grid, in the oracle's order.
const CASES: [(u32, u32); 6] = [(1, 0), (1, 1), (1, 2), (27, 0), (27, 1), (27, 2)];

/// The case input, derived only from the case name. The oracle derives it the
/// same way: a xorshift64 stream seeded from (layer, position), mapped to
/// [-2.5, 2.5) in f64 and rounded once to f32.
fn fixture(layer: u32, position: u32, width: usize) -> Vec<f32> {
    let mut state = SEED ^ ((u64::from(layer) << 32) | u64::from(position));
    let mut out = Vec::with_capacity(width);
    for _ in 0..width {
        state ^= state >> 12;
        state ^= state << 25;
        state ^= state >> 27;
        let raw = state.wrapping_mul(SEED);
        out.push(((raw as f64 / 2f64.powi(64) - 0.5) * 5.0) as f32);
    }
    out
}

#[derive(Deserialize)]
struct Case {
    layer: u32,
    position: u32,
    input: Vec<f32>,
    logits: Vec<f32>,
    ids: Vec<usize>,
    weights: Vec<f32>,
    values: Vec<f32>,
}

#[derive(Deserialize)]
struct Oracle {
    tensors: BTreeMap<String, (Vec<u64>, u32, u64, u64)>,
    data_offset: u64,
    ranges: Vec<(u64, u64)>,
    cases: Vec<Case>,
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

/// The two derivations must agree before either side's numbers mean anything.
/// These are the oracle's own first five f32 values for five grid points,
/// printed by the oracle's fixture function and pinned here.
#[test]
fn the_case_input_is_the_oracle_fixture() {
    let pinned = [
        (
            1,
            0,
            [-2.3685362, 2.0260325, -1.8563467, -1.4406074, -0.19396049],
        ),
        (
            1,
            1,
            [-2.3167245, 1.5275463, -1.368568, 1.2257133, 1.9690503],
        ),
        (
            1,
            2,
            [-2.264913, 0.99084187, 1.3959598, 1.8543414, 0.86363643],
        ),
        (
            27,
            0,
            [1.6150727, 0.19261026, -2.0632303, 1.8344032, -1.9506599],
        ),
        (
            27,
            2,
            [1.7186959, -2.1204915, 1.834948, 1.6359019, -0.1796961],
        ),
    ];
    for (layer, position, want) in pinned {
        let got = fixture(layer, position, want.len());
        assert_eq!(got, want, "cell {layer}/{position}");
    }
    // A named grid, so the six cases are six inputs and not one repeated.
    let mut seen = std::collections::BTreeSet::new();
    for (layer, position) in CASES {
        let head = fixture(layer, position, HIDDEN);
        let bits: [u32; 4] = [
            head[0].to_bits(),
            head[1].to_bits(),
            head[2].to_bits(),
            head[3].to_bits(),
        ];
        assert!(seen.insert(bits), "{layer}/{position} repeats");
    }
    assert_eq!(seen.len(), CASES.len());
}

fn packed_fraction(reference: &[f32], actual: &[f32]) -> Option<f64> {
    if reference.len() != actual.len() || !reference.iter().chain(actual).all(|v| v.is_finite()) {
        return None;
    }
    let peak = reference.iter().map(|v| v.abs()).fold(0.0f32, f32::max);
    if peak <= 0.0 {
        return None;
    }
    let worst = reference
        .iter()
        .zip(actual)
        .map(|(&a, &b)| (f64::from(a) - f64::from(b)).abs())
        .fold(0.0f64, f64::max);
    Some(worst / f64::from(peak))
}

#[test]
fn packed_comparison_requires_complete_finite_signal() {
    assert_eq!(packed_fraction(&[2.0, -4.0], &[1.0, -4.0]), Some(0.25));
    assert_eq!(packed_fraction(&[], &[]), None);
    assert_eq!(packed_fraction(&[0.0], &[0.0]), None);
    assert_eq!(packed_fraction(&[1.0, 2.0], &[1.0]), None);
    assert_eq!(packed_fraction(&[1.0], &[1.0, 2.0]), None);
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(packed_fraction(&[1.0, bad], &[1.0, 2.0]), None);
        assert_eq!(packed_fraction(&[1.0, 2.0], &[1.0, bad]), None);
    }
}

/// The proof. Requires the pinned 9.1 GB publisher pack and the oracle's case
/// file; the cell comes from `RUSTILIO_MINICPM5_CELL` and this test never
/// chooses one by default.
#[cfg(feature = "cuda")]
#[test]
#[ignore = "live-lane LQ-026 requires the pinned 9.1 GB MiniCPM5 pack, the independent oracle and a device cell"]
fn real_minicpm5_layer_cases_match_the_independent_oracle_on_the_device() {
    use rustilio_engine::cuda::Cuda;
    let pack = std::env::var_os("RUSTILIO_MINICPM5_MODEL").expect("the pinned pack path");
    let pack = Path::new(&pack);
    let dir = pack.parent().expect("the pack has a directory");
    let cell: usize = std::env::var("RUSTILIO_MINICPM5_CELL")
        .expect("an explicit cell: this test never picks one")
        .parse()
        .expect("cell ordinal");
    let oracle: Oracle =
        serde_json::from_reader(File::open(dir.join("oracle.json")).unwrap()).unwrap();
    let index = Index::inspect(pack).unwrap();
    assert_eq!(index.architecture(), Some("minicpm5_moe"));
    assert_eq!(index.data_offset, oracle.data_offset);
    for (name, (shape, kind, offset, nbytes)) in &oracle.tensors {
        let t = &index.tensors[name];
        assert_eq!(
            (t.shape(), t.kind() as u32, t.offset(), t.nbytes()),
            (shape.as_slice(), *kind, *offset, *nbytes),
            "{name}"
        );
    }
    let gpu = Cuda::new(cell).expect("the selected cell opens");
    // The backend's own answer, before any row is read off it. The trait default
    // is `Host`; a device backend that keeps it prints a host projection row for
    // work the kernel did on the cell, which is the failure this run exists to
    // stop. The double in `minicpm5_device`'s unit tests answers `Device` by
    // construction and cannot prove this.
    assert_eq!(
        gpu.kind(),
        rustilio_engine::BackendKind::Device,
        "the real backend does not declare the device kind"
    );
    let decoded_row = rustilio_engine::minicpm5_device::operator_line(&gpu, WeightPath::Decoded);
    let packed_row = rustilio_engine::minicpm5_device::operator_line(&gpu, WeightPath::Packed);
    // Before any case runs: which steps this backend puts on the cell on each of
    // the two declared paths, read off the backend itself.
    println!("{decoded_row}");
    println!("{packed_row}");
    // Both rows name the cell as where the projection ran, and neither can be
    // read as a host projection.
    for row in [&decoded_row, &packed_row] {
        assert!(row.contains("projection=device"), "{row}");
        assert!(!row.contains("projection=host"), "{row}");
    }
    for kind in ["q4k_weights=device", "q6k_weights=device"] {
        assert!(packed_row.contains(kind), "{packed_row}");
    }
    assert!(
        decoded_row.contains("q4k_weights=host_dequant"),
        "{decoded_row}"
    );
    assert!(packed_row.contains("routing=host"), "{packed_row}");
    let mut file = Covered {
        file: File::open(pack).unwrap(),
        ranges: oracle.ranges.clone(),
    };
    assert_eq!(oracle.cases.len(), CASES.len());
    // The declared bounds, as PT-0022 measured them on this transform: the
    // selection is identical, the mixture weights sit inside 2e-4/2e-4, and the
    // 2048-wide routed output inside 1e-3/1e-4. The measured worst value is what
    // the run prints; an operator outside a bound is a finding, not a licence to
    // widen the number here.
    let (selection_atol, selection_rtol) = (2e-4f32, 2e-4f32);
    let (atol, rtol) = (1e-3f32, 1e-4f32);
    let mut worst = 0.0f32;
    let mut weights_worst = 0.0f32;
    let mut logits_worst = 0.0f32;
    for (case, want) in oracle.cases.iter().zip(CASES) {
        assert_eq!((case.layer, case.position), want);
        let input = fixture(case.layer, case.position, HIDDEN);
        assert_eq!(input[..8], case.input[..8], "{want:?} input");
        let moe = PackedMoe::bind(&index, case.layer).unwrap();
        let got = moe.forward(&mut file, &gpu, &case.input).unwrap();
        assert_eq!(got.expert_ids, case.ids, "{want:?} selection");
        weights_worst = weights_worst.max(
            check_parity(
                &case.weights,
                &got.expert_weights,
                selection_atol,
                selection_rtol,
            )
            .unwrap_or_else(|e| panic!("{want:?} weights: {e}")),
        );
        logits_worst = logits_worst
            .max(check_parity(&case.logits, &got.logits, selection_atol, selection_rtol).unwrap());
        worst = worst.max(check_parity(&case.values, &got.values, atol, rtol).unwrap());
        let largest = case.values.iter().map(|v| v.abs()).fold(0.0f32, f32::max);
        assert!(largest > 1e-2, "{want:?} has no signal: {largest:e}");
        println!(
            "case layer={} position={} largest_value {largest:e}",
            case.layer, case.position
        );
    }
    // The measured agreement, quoted as measured: the class is read off this
    // run, never rounded up to a friendlier figure.
    println!(
        "MINICPM5_DEVICE_ORACLE cell={cell} cases={} logits_worst={logits_worst:e} weights_worst={weights_worst:e} values_worst={worst:e} pair={selection_atol:e}/{selection_rtol:e} values_pair={atol:e}/{rtol:e}",
        oracle.cases.len()
    );

    // The packed path is a different operator: the stored blocks go to the
    // device kernel and the projection input is quantized to Q8_K. It is judged
    // under the declared engine-parity class, not the F32 pair above, and its
    // measured fraction is printed per case.
    assert!(gpu.supports_q4k_q8k(), "missing Q4_K x Q8_K device kernel");
    assert!(gpu.supports_q6k_q8k(), "missing Q6_K x Q8_K device kernel");
    let mut packed_worst = 0.0f64;
    for (case, want) in oracle.cases.iter().zip(CASES) {
        let moe = PackedMoe::bind(&index, case.layer).unwrap();
        let got = moe.forward_packed(&mut file, &gpu, &case.input).unwrap();
        assert_eq!(got.expert_ids, case.ids, "{want:?} packed selection");
        assert_eq!(case.values.len(), HIDDEN, "{want:?} oracle output width");
        let fraction = packed_fraction(&case.values, &got.values)
            .expect("packed comparison requires complete finite vectors with nonzero signal");
        assert!(
            fraction <= ENGINE_PARITY_PEAK_FRACTION,
            "{want:?} packed fraction {fraction:e} outside the declared class {ENGINE_PARITY_PEAK_FRACTION:e}"
        );
        packed_worst = packed_worst.max(fraction);
        println!(
            "packed case layer={} position={} peak_fraction {fraction:e}",
            case.layer, case.position
        );
    }
    println!(
        "MINICPM5_DEVICE_PACKED cell={cell} cases={} worst_peak_fraction={packed_worst:e} class={ENGINE_PARITY_PEAK_FRACTION:e}",
        oracle.cases.len()
    );
}

/// The same transform on the CPU backend, for the end-of-change drift control.
/// It is not the proof and does not stand in for the device run.
#[test]
#[ignore = "live-lane LQ-025 CPU drift control; needs the pinned pack and the oracle case file"]
fn real_minicpm5_layer_cases_match_the_oracle_on_the_cpu_control() {
    let pack = std::env::var_os("RUSTILIO_MINICPM5_MODEL").expect("the pinned pack path");
    let pack = Path::new(&pack);
    let dir = pack.parent().expect("the pack has a directory");
    let oracle: Oracle =
        serde_json::from_reader(File::open(dir.join("oracle.json")).unwrap()).unwrap();
    let index = Index::inspect(pack).unwrap();
    let mut file = Covered {
        file: File::open(pack).unwrap(),
        ranges: oracle.ranges.clone(),
    };
    // The control prints its own row, so a reader can see the two runs differ in
    // where the work happened and not only in the numbers.
    println!(
        "{}",
        rustilio_engine::minicpm5_device::operator_line(&Cpu, WeightPath::Decoded)
    );
    for case in &oracle.cases {
        let moe = PackedMoe::bind(&index, case.layer).unwrap();
        let got = moe.forward(&mut file, &Cpu, &case.input).unwrap();
        assert_eq!(got.expert_ids, case.ids);
        check_parity(&case.values, &got.values, 1e-3, 1e-4).unwrap();
    }
}

/// A cell the run did not select is refused with its own number: the lane never
/// slides to cell 0. The rule is the lane's, and it is exercised without a
/// device because the message is the whole contract.
#[test]
fn an_absent_cell_refuses_before_any_graph_binds() {
    let error = rustilio_engine::minicpm5_device::absent_cell(7, &"out of range").to_string();
    assert!(error.contains("device cell 7 is not available"), "{error}");
    assert!(!error.contains("cell 0"), "{error}");
}

/// The declared placement the lane prints: every weight tensor on the RAM tier,
/// none on the device. This is the composition claim in numbers, and it is
/// checked against the same set the lane admits rather than restated here.
#[test]
fn the_device_lane_declares_every_tensor_streamed_and_no_resident_weight() {
    use rustilio_engine::graph_state::admission::Tier;
    use rustilio_engine::residency::PlacementSet;

    let index = moe_header(12);
    let candidates: Vec<(&str, u64)> = index
        .tensors
        .iter()
        .map(|(name, span)| (name.as_str(), span.nbytes()))
        .collect();
    let placement = PlacementSet::admit_within(&candidates, 0);
    assert_eq!(placement.names_on(Tier::Gpu).count(), 0);
    assert_eq!(placement.names_on(Tier::Ram).count(), index.tensors.len());
    assert_eq!(placement.gpu_bytes(&index).unwrap(), 0);
    let streamed = placement.streamed_bytes(&index).unwrap();
    assert!(streamed > 0, "a lane that streams nothing is not streaming");
    assert_eq!(
        streamed,
        index.tensors.values().map(|t| t.nbytes()).sum::<u64>()
    );
    let line = placement.line(&index).unwrap();
    assert!(line.contains("device_tensors=0 device_bytes=0"), "{line}");
    assert!(
        line.contains(&format!("streamed_tensors={}", index.tensors.len())),
        "{line}"
    );
    assert!(
        line.contains(&format!("streamed_bytes={streamed}")),
        "{line}"
    );
    // The lane keeps nothing resident, and says so as a count, not as unknown.
    assert_eq!(
        rustilio_engine::minicpm5_device::admitted_device_tensors(&Cpu),
        0
    );
}

/// A layer the file does not route is refused by name rather than bound: the
/// device lane never runs a dense block through the routed transform.
#[test]
fn a_dense_or_out_of_range_layer_is_refused_by_name() {
    let index = moe_header(12);
    for layer in [0u32, 28u32] {
        let error = match PackedMoe::bind(&index, layer) {
            Err(error) => error.to_string(),
            Ok(_) => panic!("layer {layer} must not bind"),
        };
        assert!(
            error.contains("dense block") || error.contains("out of range"),
            "layer {layer}: {error}"
        );
    }
}

/// A header with the metadata `PackedMoe::bind` reads and layer 1's routed
/// tensors, shaped like the pinned pack's own declarations.
fn moe_header(down_kind: u32) -> Index {
    fn geometry(kind: u32) -> (u64, u64) {
        match kind {
            0 => (1, 4),
            12 => (256, 144),
            14 => (256, 210),
            _ => panic!("unsupported kind in the test"),
        }
    }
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
    b.extend_from_slice(&(tensors.len() as u64).to_le_bytes());
    b.extend_from_slice(&11u64.to_le_bytes());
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

/// The row contract a device request earns: its own `scope=request` row under
/// the id the listener admitted, then the process-cumulative row with no `req=`
/// on it, and the served row naming the backend that actually ran.
#[cfg(feature = "local-chat-api")]
#[test]
fn a_device_request_prints_its_own_row_and_the_cumulative_row_beside_it() {
    use rustilio_engine::local_chat_api::served::{BackendName, ServedFacts, request_cache_rows};
    use rustilio_engine::residency::CacheStats;

    let before = CacheStats {
        hits: 1,
        misses: 4,
        // The byte totals the delta row subtracts: the same anchors the shared
        // formatter's own unit test uses, so the pair here is one interval and
        // not a synthetic ratio.
        hit_bytes: 4096,
        miss_bytes: 32_768,
        bytes_read: 32_768,
        ..CacheStats::default()
    };
    let now = CacheStats {
        hits: 3,
        misses: 6,
        hit_bytes: 12_288,
        miss_bytes: 49_152,
        bytes_read: 40_960,
        ..CacheStats::default()
    };
    let admitted = "chatcmpl-minicpm5-device";
    let (request, cumulative) =
        request_cache_rows(&now, &before, admitted, true).expect("a recording run prints the pair");
    assert!(
        request.starts_with(&format!(
            "residency-request: scope=request req={admitted} hits=2 misses=2 hit_bytes=8192 miss_bytes=16384 bytes_read=8192"
        )),
        "{request}"
    );
    assert!(!request.contains("req=-"), "{request}");
    assert!(
        cumulative.starts_with("residency: scope=cumulative hits=3 misses=6"),
        "{cumulative}"
    );
    assert!(!cumulative.contains("req="), "{cumulative}");
    // The two rows are the delta and the totals, never the delta twice.
    assert_ne!(request, cumulative);
    let facts = ServedFacts::default().declared_on(BackendName::Cuda);
    assert_eq!(facts.backend.map(BackendName::name), Some("cuda"));
    assert_eq!(
        ServedFacts::default()
            .declared_on(BackendName::Cpu)
            .backend
            .map(BackendName::name),
        Some("cpu")
    );
    // An adapter that declared nothing claims nothing.
    assert_eq!(ServedFacts::default().backend.map(BackendName::name), None);
}

/// Binding is refused by name before a byte is read: another architecture, and
/// a routed set the transform does not implement.
#[test]
fn the_routed_transform_refuses_a_foreign_architecture_and_an_unsupported_set() {
    let error = match PackedMoe::bind(&moe_header(12), 0) {
        Err(error) => error.to_string(),
        Ok(_) => panic!("a dense block must not bind as routed"),
    };
    assert!(error.contains("dense block"), "{error}");
    // A header that is not the architecture at all is refused before any span.
    // The index requires at least one declared tensor, so this carries one: the
    // refusal under test is the architecture, not an empty tensor table.
    let mut b = b"GGUF\x03\0\0\0".to_vec();
    let mut metadata: Vec<u8> = Vec::new();
    let k = "general.architecture";
    metadata.extend_from_slice(&(k.len() as u64).to_le_bytes());
    metadata.extend_from_slice(k.as_bytes());
    metadata.extend_from_slice(&8u32.to_le_bytes());
    metadata.extend_from_slice(&5u64.to_le_bytes());
    metadata.extend_from_slice(b"other");
    b.extend_from_slice(&1u64.to_le_bytes());
    b.extend_from_slice(&1u64.to_le_bytes());
    b.extend_from_slice(&metadata);
    let name = "other.weight";
    b.extend_from_slice(&(name.len() as u64).to_le_bytes());
    b.extend_from_slice(name.as_bytes());
    b.extend_from_slice(&1u32.to_le_bytes());
    b.extend_from_slice(&32u64.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(&0u64.to_le_bytes());
    let pad = b.len().div_ceil(32) * 32 - b.len();
    b.extend(std::iter::repeat_n(0, pad));
    let index = Index::parse_prefix(&b, b.len() as u64 + 128 + 32).expect("the header parses");
    let error = match PackedMoe::bind(&index, 1) {
        Err(error) => error.to_string(),
        Ok(_) => panic!("a foreign architecture must not bind"),
    };
    assert!(error.contains("minicpm5_moe"), "{error}");
}

/// The proof's grid names both endpoints of the routed range, so a run cannot
/// pass by exercising one layer twice.
#[test]
fn the_case_grid_covers_the_first_and_last_routed_layer() {
    let layers: std::collections::BTreeSet<u32> = CASES.iter().map(|(l, _)| *l).collect();
    assert_eq!(layers, [1, 27].into_iter().collect());
    let positions: std::collections::BTreeSet<u32> = CASES.iter().map(|(_, p)| *p).collect();
    assert_eq!(positions, [0, 1, 2].into_iter().collect());
    assert_eq!(CASES.len(), layers.len() * positions.len());
}

/// The comparison's bound is the f32 accumulation class and nothing wider. The
/// measured class is what a device run prints; this bound is the gate it must
/// clear, and an operator that misses it is a finding rather than a licence to
/// widen the number here.
#[test]
fn the_comparison_bound_is_the_f32_class() {
    // The pair PT-0022 measured for this transform: the selection and the
    // mixture weights are held to 2e-4/2e-4, the 2048-wide routed output to
    // 1e-3/1e-4. Both are the declared class, not a run-time choice.
    const SELECTION: (f32, f32) = (2e-4, 2e-4);
    const VALUES: (f32, f32) = (1e-3, 1e-4);
    assert_eq!(SELECTION.0.to_bits(), 2e-4f32.to_bits());
    assert_eq!(SELECTION.1.to_bits(), 2e-4f32.to_bits());
    const ATOL: f32 = VALUES.0;
    const RTOL: f32 = VALUES.1;
    assert_eq!(ATOL.to_bits(), 1e-3f32.to_bits());
    assert_eq!(RTOL.to_bits(), 1e-4f32.to_bits());
    // A single-precision rounded oracle value is inside this class; a
    // half-precision one is not, which is what the class is telling us.
    let want = 1.0f32;
    let near = 1.0 + 5e-5;
    let coarse = 1.0 + 5e-3;
    assert!((near - want).abs() <= ATOL + RTOL * want.abs());
    assert!((coarse - want).abs() > ATOL + RTOL * want.abs());
}
