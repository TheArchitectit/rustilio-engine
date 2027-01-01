// completion audit wiring (2027-01-01): requirements this file proves.
// spec: qwen36-gguf-foundation-01, qwen36-gguf-foundation-02, qwen36-gguf-foundation-03, qwen36-attention-recurrence-01, qwen36-chat-continuation-01, qwen36-decoder-block-01, qwen36-file-backed-01, qwen36-four-block-stack-01, qwen36-greedy-generation-01, qwen36-local-chat-api-01, qwen36-local-chat-api-03, qwen36-packed-text-chat-02, qwen36-packed-text-chat-01, qwen36-packed-text-chat-03, qwen36-standard-sdk-interop-01, qwen36-streamed-base-01, qwen36-vocabulary-head-01, minicpm5-packed-moe-01, qwen36-local-chat-stream-01
//   qwen36-gguf-foundation-01 - bounded index check plus the qwen36 descriptor/quant-row oracle case
//   qwen36-gguf-foundation-02 - bounded row limits and the qwen36 projection/quant-row oracle case
//   qwen36-gguf-foundation-03 - complete first block: expert ids, route parity and the combined FFN vector
//   qwen36-attention-recurrence-01 - stateful mixers match the independent oracle
//   qwen36-chat-continuation-01 - chat feedback, full logits and the chat prefix share one loop
//   qwen36-decoder-block-01 - the complete first decoder block matches the independent oracle
//   qwen36-file-backed-01 - the four-block stack runs file-backed over indexed categories
//   qwen36-four-block-stack-01 - the four-block stack matches in memory and file-backed
//   qwen36-greedy-generation-01 - raw greedy uses the shared loop, stops at the context bound and rolls back
//   qwen36-local-chat-api-01 - answer-only chat over loopback http matches the independent vocabulary
//   qwen36-local-chat-api-03 - the range-backed harness is the acceptance surface for the served answer
//   qwen36-packed-text-chat-02 - the plain-text chat renders and encodes against the packed jinja
//   qwen36-packed-text-chat-01 - the chat adapter refuses malformed input and keeps the raw path
//   qwen36-packed-text-chat-03 - the chat request drives the shared stop and EOS loop
//   qwen36-standard-sdk-interop-01 - the official python and anthropic SDKs read the real qwen json and sse
//   qwen36-streamed-base-01 - the file-backed base decoder state evolves per token
//   qwen36-vocabulary-head-01 - the real packed head matches the independent vocabulary
//   minicpm5-packed-moe-01 - Bounded MiniCPM5 GGUF indexing
//   qwen36-local-chat-stream-01 - Live local SSE text

#![cfg(feature = "gguf")]

#[cfg(feature = "local-chat-api")]
#[path = "support/loopback.rs"]
mod loopback;

use rustilio_engine::{
    Cpu, check_parity,
    gguf::{Index, Metadata},
};
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    fs::File,
    io::{self, Cursor, Read, Seek, SeekFrom},
    path::Path,
    process::Command,
};

#[derive(Clone, Copy)]
struct Entry<'a> {
    name: &'a str,
    shape: &'a [u64],
    kind: u32,
    offset: u64,
}
fn s(dst: &mut Vec<u8>, text: &str) {
    dst.extend_from_slice(&(text.len() as u64).to_le_bytes());
    dst.extend_from_slice(text.as_bytes());
}
fn header(tensors: &[Entry<'_>], alignment: u32) -> Vec<u8> {
    let mut result = b"GGUF\x03\0\0\0".to_vec();
    result.extend_from_slice(&(tensors.len() as u64).to_le_bytes());
    result.extend_from_slice(&1u64.to_le_bytes());
    s(&mut result, "general.alignment");
    result.extend_from_slice(&4u32.to_le_bytes());
    result.extend_from_slice(&alignment.to_le_bytes());
    for t in tensors {
        s(&mut result, t.name);
        result.extend_from_slice(&(t.shape.len() as u32).to_le_bytes());
        for d in t.shape {
            result.extend_from_slice(&d.to_le_bytes());
        }
        result.extend_from_slice(&t.kind.to_le_bytes());
        result.extend_from_slice(&t.offset.to_le_bytes());
    }
    let pad_to = alignment.max(1) as usize;
    result.resize(result.len().div_ceil(pad_to) * pad_to, 0);
    result
}
const A: Entry<'static> = Entry {
    name: "a",
    shape: &[2048, 2],
    kind: 0,
    offset: 0,
};
const B: Entry<'static> = Entry {
    name: "b",
    shape: &[2048, 2],
    kind: 0,
    offset: 16384,
};

#[test]
fn bounded_index_checks_tensor_alignment_extents_and_types() {
    let valid = header(&[A, B], 32);
    let capacity = valid.len() as u64 + 32768;
    let index = Index::parse_prefix(&valid, capacity).unwrap();
    assert_eq!(index.data_offset, valid.len() as u64);
    assert_eq!(index.tensors["b"].offset(), index.data_offset + 16384);
    let cases = [
        (vec![A, Entry { offset: 32, ..B }], "overlapping"),
        (vec![A, Entry { offset: 1, ..B }], "unaligned"),
        (vec![A, Entry { name: "a", ..B }], "duplicate"),
        (vec![A, Entry { shape: &[0], ..B }], "zero dimension"),
        (
            vec![
                A,
                Entry {
                    shape: &[3],
                    kind: 12,
                    ..B
                },
            ],
            "whole number",
        ),
        (vec![A, Entry { kind: 444, ..B }], "unsupported tensor type"),
        (
            vec![
                A,
                Entry {
                    shape: &[64, 1 << 40, 1 << 40],
                    ..B
                },
            ],
            "row count overflow",
        ),
        (
            vec![
                A,
                Entry {
                    shape: &[u64::MAX],
                    ..B
                },
            ],
            "row byte count overflow",
        ),
        (
            vec![
                A,
                Entry {
                    offset: u64::MAX - 31,
                    ..B
                },
            ],
            "tensor start overflow",
        ),
        (vec![A, Entry { offset: 32768, ..B }], "extends beyond"),
    ];
    for (entries, expected) in cases {
        let err = Index::parse_prefix(&header(&entries, 32), capacity).unwrap_err();
        assert!(
            err.to_string().contains(expected),
            "{err}, expected {expected}"
        );
    }
    assert!(Index::parse_prefix(&header(&[A], 0), capacity).is_err());
    assert!(Index::parse_prefix(&valid[..valid.len() - 1], capacity).is_err());
    let mut nonzero_pad = valid.clone();
    *nonzero_pad.last_mut().unwrap() = 1;
    assert!(
        Index::parse_prefix(&nonzero_pad, capacity)
            .unwrap_err()
            .to_string()
            .contains("padding")
    );
    let mut wrong = valid.clone();
    wrong[4] = 2;
    assert!(Index::parse_prefix(&wrong, capacity).is_err());
    let mut enormous = valid.clone();
    enormous[8..16].copy_from_slice(&u64::MAX.to_le_bytes());
    assert!(Index::parse_prefix(&enormous, capacity).is_err());
}

#[test]
fn row_limits_check_ranges_before_reading_and_reject_nonfinite() {
    let t = Entry {
        name: "sample",
        shape: &[4, 4],
        kind: 0,
        offset: 0,
    };
    let prefix = header(&[t], 32);
    let span = Index::parse_prefix(&prefix, prefix.len() as u64 + 64).unwrap();
    let span = &span.tensors["sample"];
    let mut source = Cursor::new(prefix.clone());
    for (start, len) in [(4, 1), (0, 0), (u64::MAX, 1), (3, 2)] {
        assert!(
            span.read_rows(&mut source, start, len)
                .unwrap_err()
                .to_string()
                .contains("fit tensor")
        );
        assert_eq!(source.position(), 0);
    }
    assert!(span.read_rows(&mut source, 0, 1).is_err());
    let mut bytes = prefix.clone();
    bytes.extend_from_slice(&[0; 64]);
    assert!(
        span.read_verified_rows(&mut Cursor::new(bytes.clone()), 0, 1, "different")
            .unwrap_err()
            .to_string()
            .contains("SHA-256")
    );
    bytes[prefix.len()..prefix.len() + 4].copy_from_slice(&f32::NAN.to_le_bytes());
    assert!(
        span.read_rows(&mut Cursor::new(bytes), 0, 1)
            .unwrap_err()
            .to_string()
            .contains("invalid values")
    );
}

#[derive(Deserialize)]
struct Oracle {
    data_offset: u64,
    alignment: u64,
    metadata_count: usize,
    tensors: BTreeMap<String, Tensor>,
    samples: Vec<Sample>,
    scalar_metadata: BTreeMap<String, serde_json::Value>,
    array_counts: BTreeMap<String, u64>,
    moe: MoeOracle,
    coverage: Vec<(u64, u64)>,
}
#[derive(Deserialize)]
struct Tensor {
    shape: Vec<u64>,
    kind: u32,
    offset: u64,
    nbytes: u64,
}
#[derive(Deserialize)]
struct Sample {
    name: String,
    first: u64,
    rows: u32,
    encoded_sha256: String,
    weights: Vec<f32>,
    input_vector: Vec<f32>,
    results: Vec<Vec<f32>>,
}

#[derive(Deserialize)]
struct MoeOracle {
    input_vector: Vec<f32>,
    logits: Vec<f32>,
    expert_ids: Vec<usize>,
    expert_weights: Vec<f32>,
    shared_gate: f32,
    values: Vec<f32>,
}

// The sparse carrier is a GGUF reader convenience. Never supply its holes as
// model data. Only reads entirely inside individually verified ranges are legal.
struct VerifiedCoverage {
    file: File,
    ranges: Vec<(u64, u64)>,
}
impl Seek for VerifiedCoverage {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        self.file.seek(to)
    }
}
impl Read for VerifiedCoverage {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let start = self.file.stream_position()?;
        let end = start
            .checked_add(buffer.len() as u64)
            .ok_or_else(|| io::Error::other("coverage range overflow"))?;
        if !self.ranges.iter().any(|&(a, b)| a <= start && end <= b) {
            return Err(io::Error::other(
                "read outside the authentic provider byte ranges",
            ));
        }
        self.file.read(buffer)
    }
}

#[test]
#[ignore = "requires exact pinned real-pack ranges and independent gguf oracle"]
fn real_qwen36_all_descriptors_and_quant_rows_match_independent_oracle() {
    let corpus = std::env::var_os("RUSTILIO_Q36_GGUF_PROOF").expect("real pack proof dir");
    let dir = Path::new(&corpus);
    let pack = dir.join("range-backed.gguf");
    let oracle: Oracle =
        serde_json::from_reader(File::open(dir.join("oracle.json")).unwrap()).unwrap();
    let i = Index::inspect(&pack).unwrap();
    assert_eq!(i.metadata.len(), 55);
    assert_eq!(i.metadata.len(), oracle.metadata_count);
    assert_eq!(i.tensors.len(), 753);
    assert_eq!(i.tensors.len(), oracle.tensors.len());
    assert_eq!(i.data_offset, 10_991_392);
    assert_eq!(i.data_offset, oracle.data_offset);
    assert_eq!(i.alignment, oracle.alignment);
    assert_eq!(i.architecture(), Some("qwen35moe"));
    assert_eq!(oracle.scalar_metadata.len(), 16);
    for (key, expected) in &oracle.scalar_metadata {
        let actual = match &i.metadata[key] {
            Metadata::U32(v) => serde_json::json!(v),
            Metadata::Text(v) => serde_json::json!(v),
            _ => panic!("unexpected metadata type for {key}"),
        };
        assert_eq!(&actual, expected, "{key}");
    }
    assert_eq!(oracle.array_counts.len(), 3);
    for (key, count) in &oracle.array_counts {
        if let Metadata::Array { count: got, .. } = i.metadata[key] {
            assert_eq!(&got, count, "{key}");
        } else {
            panic!("array missing: {key}");
        }
    }
    for (name, t) in &oracle.tensors {
        let actual = &i.tensors[name];
        assert_eq!(
            (
                actual.shape(),
                actual.kind() as u32,
                actual.offset(),
                actual.nbytes()
            ),
            (t.shape.as_slice(), t.kind, t.offset, t.nbytes),
            "{name}"
        );
    }
    let mut f = File::open(&pack).unwrap();
    assert_eq!(oracle.samples.len(), 6);
    let mut seen = std::collections::BTreeSet::new();
    for s in oracle.samples {
        let tensor = &i.tensors[&s.name];
        assert!(seen.insert(tensor.kind()));
        let rows = tensor
            .read_verified_rows(&mut f, s.first, s.rows, &s.encoded_sha256)
            .unwrap();
        let weights_error = check_parity(&s.weights, rows.weights(), 1e-6, 1e-6).unwrap();
        let prepared = rows.prepare(&Cpu).unwrap();
        drop(rows); // Our existing backend owns its prepared weights.
        let reverse: Vec<_> = s.input_vector.iter().copied().rev().collect();
        assert_eq!(s.results.len(), 2);
        for (r, (input, expected)) in [(&s.input_vector, &s.results[0]), (&reverse, &s.results[1])]
            .into_iter()
            .enumerate()
        {
            let output = prepared.apply(input).unwrap();
            let projection_error = check_parity(expected, &output, 1e-4, 1e-5).unwrap();
            eprintln!(
                "{} {:?} rows {}..{} pass {r}: weights_delta={weights_error:.8e} projection_delta={projection_error:.8e}",
                s.name,
                tensor.kind(),
                s.first,
                s.first + u64::from(s.rows)
            );
        }
    }
    let mut covered = VerifiedCoverage {
        file: File::open(&pack).unwrap(),
        ranges: oracle.coverage,
    };
    covered.seek(SeekFrom::Start(1_000_000_000)).unwrap();
    assert!(covered.read_exact(&mut [0]).is_err());
    let moe = rustilio_engine::qwen36::BlockMoe::bind(&i, 0).unwrap();
    assert!(rustilio_engine::qwen36::BlockMoe::bind(&i, 41).is_err());
    assert!(moe.forward(&mut covered, &Cpu, &[]).is_err());
    let expected = oracle.moe;
    let result = moe
        .forward(&mut covered, &Cpu, &expected.input_vector)
        .unwrap();
    assert_eq!(result.expert_ids, expected.expert_ids);
    assert_eq!(result.expert_ids, [229, 216, 196, 109, 74, 101, 105, 34]);
    assert_eq!(result.values.len(), 2048);
    let logits = check_parity(&expected.logits, &result.logits, 1e-4, 1e-5).unwrap();
    let route = check_parity(&expected.expert_weights, &result.expert_weights, 1e-6, 1e-5).unwrap();
    let shared = check_parity(&[expected.shared_gate], &[result.shared_gate], 1e-6, 1e-5).unwrap();
    let ffn = check_parity(&expected.values, &result.values, 2e-4, 2e-4).unwrap();
    eprintln!(
        "Qwen3.6 Block 0 MoE max absolute deltas: logits={logits:.8e} route={route:.8e} shared={shared:.8e} ffn={ffn:.8e}"
    );
    let output = Command::new(env!("CARGO_BIN_EXE_rustilio-engine"))
        .arg("inspect-gguf")
        .arg(pack)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let cli: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(cli["scope"], "gguf_v3_index_only");
    assert_eq!(cli["architecture"], "qwen35moe");
    assert_eq!(cli["tensors"], 753);
}

#[derive(Deserialize)]
struct MixerProof {
    coverage: Vec<(u64, u64)>,
    cases: Vec<MixerCase>,
}
#[derive(Deserialize)]
struct MixerCase {
    input: Vec<Vec<f32>>,
    gdn: RecurrentProof,
    attention: AttentionProof,
}
#[derive(Deserialize)]
struct RecurrentProof {
    output: Vec<Vec<f32>>,
    state: Vec<Vec<f32>>,
    history: Vec<Vec<f32>>,
}
#[derive(Deserialize)]
struct AttentionProof {
    output: Vec<Vec<f32>>,
    key: Vec<Vec<f32>>,
    value: Vec<Vec<f32>>,
}

#[test]
#[ignore = "requires exact pinned real-pack tensor ranges and independent NumPy oracle"]
fn real_qwen36_stateful_mixers_match_independent_oracle() {
    use rustilio_engine::qwen36_operators::{PreparedAttention, PreparedGatedDelta};
    let corpus = std::env::var_os("RUSTILIO_Q36_OPERATORS_PROOF").expect("real pack proof dir");
    let dir = Path::new(&corpus);
    let pack = dir.join("range-backed.gguf");
    let proof: MixerProof =
        serde_json::from_reader(File::open(dir.join("oracle.json")).unwrap()).unwrap();
    assert_eq!(
        proof
            .cases
            .iter()
            .map(|c| c.input.len())
            .collect::<Vec<_>>(),
        [5, 3]
    );
    let index = Index::inspect(&pack).unwrap();
    assert_eq!(proof.coverage.len(), 15);
    assert_eq!(
        proof.coverage.iter().map(|(a, b)| b - a).sum::<u64>(),
        65_276_672
    );
    let mut source = VerifiedCoverage {
        file: File::open(&pack).unwrap(),
        ranges: proof.coverage,
    };
    assert!(PreparedAttention::prepare(&index, 0, &mut source, &Cpu).is_err());
    assert!(PreparedGatedDelta::prepare(&index, 3, &mut source, &Cpu).is_err());
    assert!(PreparedGatedDelta::prepare(&index, 40, &mut source, &Cpu).is_err());
    // A valid but unauthenticated layer must not read from sparse carrier holes.
    assert!(PreparedGatedDelta::prepare(&index, 1, &mut source, &Cpu).is_err());
    struct CheckedCpu(std::cell::Cell<bool>);
    impl rustilio_engine::Backend for CheckedCpu {
        fn matvec(
            &self,
            weights: rustilio_engine::Matrix<'_>,
            x: &[f32],
        ) -> rustilio_engine::Result<Vec<f32>> {
            if self.0.get() && x.len() == 4096 {
                return Err(rustilio_engine::Error::Backend(
                    "injected final output projection failure".into(),
                ));
            }
            Cpu.matvec(weights, x)
        }
    }
    let backend = CheckedCpu(std::cell::Cell::new(false));
    let gdn = PreparedGatedDelta::prepare(&index, 0, &mut source, &backend).unwrap();
    let attention = PreparedAttention::prepare(&index, 3, &mut source, &backend).unwrap();
    assert!(attention.start(0).is_err());
    assert!(attention.start(1025).is_err());
    let mut g = [gdn.start(), gdn.start()];
    let mut a = [attention.start(5).unwrap(), attention.start(3).unwrap()];
    let labels = [
        "gdn output",
        "gdn state",
        "gdn history",
        "attention output",
        "attention key",
        "attention value",
    ];
    let abs = [2e-5f32, 2e-6, 8e-6, 2e-5, 2e-5, 8e-6];
    let mut worst = [0.0f32; 6];
    let mut total = [0; 6];
    for t in 0..5 {
        for (i, c) in proof.cases.iter().enumerate() {
            let Some(x) = c.input.get(t) else {
                continue;
            };
            assert_eq!((g[i].len(), a[i].len()), (t, t));
            if t == 1 {
                let before_state = g[i].state().to_vec();
                let before_history = g[i].history().to_vec();
                let (k, v) = a[i].kv_at(0).unwrap();
                let before_kv = (k.to_vec(), v.to_vec());
                backend.0.set(true);
                assert!(
                    g[i].step(x)
                        .unwrap_err()
                        .to_string()
                        .contains("injected final")
                );
                assert!(
                    a[i].step(x)
                        .unwrap_err()
                        .to_string()
                        .contains("injected final")
                );
                backend.0.set(false);
                assert_eq!((g[i].len(), a[i].len()), (1, 1));
                assert_eq!(g[i].state(), before_state);
                assert_eq!(g[i].history(), before_history);
                assert_eq!(
                    a[i].kv_at(0),
                    Some((before_kv.0.as_slice(), before_kv.1.as_slice()))
                );
                assert!(a[i].kv_at(1).is_none());
            }
            let rec_out = g[i].step(x).unwrap();
            let att_out = a[i].step(x).unwrap();
            let state: Vec<_> = g[i]
                .state()
                .iter()
                .skip(731)
                .step_by(2593)
                .copied()
                .collect();
            let history: Vec<_> = g[i]
                .history()
                .iter()
                .skip(113)
                .step_by(357)
                .copied()
                .collect();
            let (key, value) = a[i].kv_at(t).unwrap();
            for (j, (expect, got)) in [
                (c.gdn.output[t].as_slice(), rec_out.as_slice()),
                (&c.gdn.state[t], &state),
                (&c.gdn.history[t], &history),
                (&c.attention.output[t], &att_out),
                (&c.attention.key[t], key),
                (&c.attention.value[t], value),
            ]
            .into_iter()
            .enumerate()
            {
                total[j] += expect.len();
                let e = check_parity(expect, got, abs[j], 2e-5)
                    .unwrap_or_else(|e| panic!("{} session {i} position {t}: {e}", labels[j]));
                worst[j] = worst[j].max(e);
            }
            // Failed calls must leave both state and lengths unchanged, including
            // repeated attempts after the selected session reaches its limit.
            let new_state = g[i].state().to_vec();
            let new_history = g[i].history().to_vec();
            let new_key = key.to_vec();
            let new_value = value.to_vec();
            let mut nonfinite = x.clone();
            nonfinite[3] = f32::NAN;
            assert!(g[i].step(&nonfinite).is_err());
            assert!(g[i].step(&x[..1024]).is_err());
            assert!(a[i].step(&nonfinite).is_err());
            assert!(a[i].step(&x[..1024]).is_err());
            if t + 1 == c.input.len() {
                assert!(a[i].step(x).is_err());
            }
            assert_eq!((g[i].len(), a[i].len()), (t + 1, t + 1));
            assert_eq!(g[i].state(), new_state);
            assert_eq!(g[i].history(), new_history);
            assert_eq!(
                a[i].kv_at(t).unwrap(),
                (new_key.as_slice(), new_value.as_slice())
            );
        }
    }
    assert_eq!(
        (g[0].len(), g[1].len(), a[0].len(), a[1].len()),
        (5, 3, 5, 3)
    );
    assert!(a[1].kv_at(3).is_none());
    for ((label, error), count) in labels.into_iter().zip(worst).zip(total) {
        eprintln!("Qwen3.6 {label}: {count} scalar comparisons, max_abs={error:.8e}");
    }
}

#[derive(Deserialize)]
struct BlockProof {
    coverage: Vec<(u64, u64)>,
    cases: Vec<BlockCase>,
}
#[derive(Deserialize)]
struct BlockCase {
    ids: Vec<u32>,
    steps: Vec<BlockStep>,
}
#[derive(Deserialize)]
struct BlockStep {
    embedding: Vec<f32>,
    norm: Vec<f32>,
    mixer: Vec<f32>,
    residual: Vec<f32>,
    pre_moe: Vec<f32>,
    logits: Vec<f32>,
    expert_ids: Vec<usize>,
    expert_weights: Vec<f32>,
    shared_gate: f32,
    moe: Vec<f32>,
    output: Vec<f32>,
    margin: f64,
    denied: (u64, u64),
}

#[test]
#[ignore = "requires pinned checkpoint embeddings and packed first-block reference ranges"]
fn real_qwen36_complete_first_block_matches_independent_oracle() {
    use rustilio_engine::qwen36_block::PreparedDecoderBlock;
    let dir = std::env::var_os("RUSTILIO_Q36_BLOCK_PROOF").expect("first-block proof directory");
    let dir = Path::new(&dir);
    let pack = dir.join("range-backed.gguf");
    let i = Index::inspect(&pack).unwrap();
    let proof: BlockProof =
        serde_json::from_reader(File::open(dir.join("oracle.json")).unwrap()).unwrap();
    assert_eq!(proof.coverage.len(), 132);
    assert_eq!(
        proof.coverage.iter().map(|(a, b)| b - a).sum::<u64>(),
        112_102_784
    );
    assert_eq!(proof.cases.len(), 2);
    assert_eq!(proof.cases[0].ids, [760, 6511, 314]);
    assert_eq!(proof.cases[1].ids, [2010, 4138]);
    let mut source = VerifiedCoverage {
        file: File::open(&pack).unwrap(),
        ranges: proof.coverage,
    };
    let b = PreparedDecoderBlock::prepare_first(&i, &mut source, &Cpu).unwrap();
    let mut sessions = [b.start(), b.start()];
    assert!(sessions[0].is_empty());
    assert!(sessions[0].step_token(&mut source, 248_320).is_err());
    assert!(sessions[0].step(&mut source, &[0.; 2047]).is_err());
    assert!(
        sessions[1]
            .step(&mut source, &[f32::INFINITY; 2048])
            .is_err()
    );
    assert!(sessions.iter().all(|s| s.is_empty()));
    let names = [
        "embedding",
        "mixer input norm",
        "recurrent mixer",
        "mixer residual",
        "pre-MoE norm",
        "router logits",
        "routing weights",
        "shared gate",
        "MoE output",
        "first-block output",
    ];
    let tolerances = [0.0, 7e-6, 7e-6, 7e-6, 1e-5, 1e-5, 1e-7, 1e-6, 4e-6, 7e-6];
    let mut worst = [0.0f32; 10];
    let mut counts = [0; 10];
    let mut margin = f64::INFINITY;
    let mut distinct = std::collections::BTreeSet::new();
    for t in 0..3 {
        for (n, c) in proof.cases.iter().enumerate() {
            let Some(&id) = c.ids.get(t) else { continue };
            let want = &c.steps[t];
            let s = &mut sessions[n];
            assert_eq!(s.len(), t);
            if t == 1 {
                let before = s.recurrent_state().to_vec();
                let history = s.convolution_history().to_vec();
                assert!(before.iter().any(|&v| v != 0.0));
                let denied = source
                    .ranges
                    .iter()
                    .position(|x| x == &want.denied)
                    .unwrap();
                let range = source.ranges.remove(denied);
                let err = s
                    .step_token(&mut source, id)
                    .err()
                    .expect("denied expert read must fail");
                assert!(
                    err.to_string()
                        .contains("outside the authentic provider byte ranges"),
                    "{err}"
                );
                assert_eq!(s.len(), t);
                assert_eq!(s.recurrent_state(), before);
                assert_eq!(s.convolution_history(), history);
                source.ranges.insert(denied, range);
            }
            let embedding = b.embed(&mut source, id).unwrap();
            let got = s.step_token(&mut source, id).unwrap();
            assert_eq!(s.len(), t + 1);
            assert_eq!(
                got.moe.expert_ids, want.expert_ids,
                "session {n}, position {t}"
            );
            distinct.extend(got.moe.expert_ids.iter().copied());
            margin = margin.min(want.margin);
            let shared_got = [got.moe.shared_gate];
            let shared_want = [want.shared_gate];
            for (slot, (exp, real)) in [
                (want.embedding.as_slice(), embedding.as_slice()),
                (&want.norm, &got.normalized_input),
                (&want.mixer, &got.mixer),
                (&want.residual, &got.mixer_residual),
                (&want.pre_moe, &got.normalized_pre_moe),
                (&want.logits, &got.moe.logits),
                (&want.expert_weights, &got.moe.expert_weights),
                (&shared_want, &shared_got),
                (&want.moe, &got.moe.values),
                (&want.output, &got.values),
            ]
            .into_iter()
            .enumerate()
            {
                counts[slot] += exp.len();
                let rel = if slot == 0 { 0.0 } else { 2e-5 };
                let d = check_parity(exp, real, tolerances[slot], rel)
                    .unwrap_or_else(|e| panic!("{} session {n} position {t}: {e}", names[slot]));
                worst[slot] = worst[slot].max(d);
            }
        }
    }
    assert_eq!((sessions[0].len(), sessions[1].len()), (3, 2));
    assert_eq!(distinct.len(), 37);
    assert!(margin >= 0.05);
    for ((stage, count), error) in names.into_iter().zip(counts).zip(worst) {
        eprintln!("Qwen3.6 complete block {stage}: {count} scalar comparisons max_abs={error:.8e}");
    }
    eprintln!(
        "Qwen3.6 40 exact ordered expert decisions, {} unique experts, minimum route margin {margin:.8e}",
        distinct.len()
    );
}

#[derive(Deserialize)]
struct StackProof {
    coverage: Vec<(u64, u64)>,
    cases: Vec<StackCase>,
    memory: serde_json::Value,
}
#[derive(Deserialize)]
struct StackCase {
    ids: Vec<u32>,
    steps: Vec<[StackStep; 4]>,
}
#[derive(Deserialize)]
struct StackStep {
    output: Vec<f32>,
    mixer: Vec<f32>,
    moe: Vec<f32>,
    ids: Vec<usize>,
    prob: Vec<f32>,
    margin: f64,
    denied: (u64, u64),
    state: Option<Vec<f32>>,
    history: Option<Vec<f32>>,
    key: Option<Vec<f32>>,
    value: Option<Vec<f32>>,
}

#[test]
#[ignore = "requires pinned four-block GGUF spans and independent full prefix oracle"]
fn real_qwen36_four_block_stack_matches_independent_oracle() {
    prove_stack(false);
}

#[test]
#[ignore = "requires pinned four-block GGUF spans and independent full prefix oracle"]
fn real_qwen36_four_block_stack_file_backed_matches_independent_oracle() {
    prove_stack(true);
}

struct CountedCoverage {
    inner: VerifiedCoverage,
    reads: usize,
    bytes: usize,
    largest_read: usize,
}
impl Read for CountedCoverage {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let n = self.inner.read(buffer)?;
        self.reads += 1;
        self.bytes += n;
        self.largest_read = self.largest_read.max(buffer.len());
        Ok(n)
    }
}
impl Seek for CountedCoverage {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        self.inner.seek(to)
    }
}
fn prove_stack(file_backed: bool) {
    use rustilio_engine::{qwen36_block::PreparedDecoderStack, qwen36_memory};
    let root = std::env::var_os("RUSTILIO_Q36_STACK_PROOF").expect("four-block proof directory");
    let root = Path::new(&root);
    let pack = root.join("range-backed.gguf");
    let index = Index::inspect(&pack).unwrap();
    let proof: StackProof =
        serde_json::from_reader(File::open(root.join("oracle.json")).unwrap()).unwrap();
    assert_eq!(proof.coverage.len(), 465);
    assert_eq!(
        proof.coverage.iter().map(|(a, b)| b - a).sum::<u64>(),
        412_531_584
    );
    assert_eq!(proof.cases.len(), 2);
    assert_eq!(proof.cases[0].ids, [760, 6511, 314]);
    assert_eq!(proof.cases[1].ids, [2010, 4138]);
    let memory = qwen36_memory::inspect(&index).unwrap();
    let actual = serde_json::to_value(&memory).unwrap();
    if !file_backed {
        let run = Command::new(env!("CARGO_BIN_EXE_rustilio-engine"))
            .arg("plan-qwen36")
            .arg(&pack)
            .output()
            .unwrap();
        assert!(
            run.status.success(),
            "{}",
            String::from_utf8_lossy(&run.stderr)
        );
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&run.stdout).unwrap(),
            actual
        );
    }
    assert_eq!(
        memory.prefix_dense_mixers.largest_decoded_tile_fp32_bytes,
        4_194_304
    );
    assert_eq!(
        memory.prefix_dense_mixers.largest_packed_tile_bytes,
        1_114_112
    );
    assert_eq!(memory.prefix_file_backed_retained_dense_mixer_fp32_bytes, 0);
    for (field, want) in proof.memory.as_object().unwrap() {
        if field.ends_with("dense_mixers") {
            for (dimension, x) in want.as_object().unwrap() {
                assert_eq!(&actual[field][dimension], x, "{field}/{dimension}");
            }
        } else {
            assert_eq!(&actual[field], want, "{field}");
        }
    }
    // A real source contains the selected packed range; deny it during
    // preparation to distinguish the file-backed plan from eager residency.
    let span = &index.tensors["blk.3.attn_output.weight"];
    let dense_span = (span.offset(), span.offset() + span.nbytes());
    let mut source = CountedCoverage {
        inner: VerifiedCoverage {
            file: File::open(&pack).unwrap(),
            ranges: proof.coverage,
        },
        reads: 0,
        bytes: 0,
        largest_read: 0,
    };
    let offset = source
        .inner
        .ranges
        .iter()
        .position(|x| x == &dense_span)
        .unwrap();
    if file_backed {
        source.inner.ranges.remove(offset);
    }
    let stack = if file_backed {
        PreparedDecoderStack::prepare_file_backed_cpu(&index, &mut source).unwrap()
    } else {
        PreparedDecoderStack::prepare(&index, &mut source, &Cpu).unwrap()
    };
    let prep_bytes = source.bytes;
    let prep_reads = source.reads;
    let expected_prep = memory.prefix_file_backed_static_fp32_bytes
        + if file_backed {
            0
        } else {
            memory.prefix_dense_mixers.encoded_bytes
        };
    assert_eq!(prep_bytes as u64, expected_prep);
    if file_backed {
        let mut denied = stack.start(3).unwrap();
        let error = denied
            .step_token(&mut source, 760)
            .err()
            .expect("dense projection read must fail until its packed range is supplied");
        assert!(
            error
                .to_string()
                .contains("outside the authentic provider byte ranges"),
            "{error}"
        );
        assert_eq!(denied.positions(), [0; 4]);
        assert!(denied.kv_at(0).is_none());
        for l in 0..3 {
            let (s, h) = denied.recurrent_at(l).unwrap();
            assert!(s.iter().chain(h).all(|&v| v == 0.0));
        }
        source.inner.ranges.insert(offset, dense_span);
    }
    // Isolate successful and retry step I/O from preparation and laziness check.
    source.reads = 0;
    source.bytes = 0;
    source.largest_read = 0;
    assert!(stack.start(0).is_err());
    assert!(stack.start(1025).is_err());
    let mut sessions = [stack.start(3).unwrap(), stack.start(2).unwrap()];
    assert!(sessions[0].step_token(&mut source, 248_320).is_err());
    assert!(sessions.iter().all(|s| s.is_empty()));
    assert_eq!(sessions[0].positions(), [0; 4]);
    let names = [
        "complete output",
        "mixer output",
        "MoE output",
        "routing weights",
        "recurrent state or key cache",
        "convolution history or value cache",
    ];
    let abs = [3e-5, 3e-5, 3e-5, 2e-6, 1e-5, 2e-5];
    let mut max = [[0.0f32; 6]; 4];
    let mut counts = [[0; 6]; 4];
    let mut margins = [f64::INFINITY; 4];
    let mut routes: [std::collections::BTreeSet<usize>; 4] =
        std::array::from_fn(|_| std::collections::BTreeSet::new());
    for t in 0..3 {
        for (n, c) in proof.cases.iter().enumerate() {
            let Some(&token) = c.ids.get(t) else { continue };
            let s = &mut sessions[n];
            assert_eq!(s.positions(), [t; 4]);
            if t > 0 {
                let states: Vec<_> = (0..3)
                    .map(|l| {
                        let (state, history) = s.recurrent_at(l).unwrap();
                        (state.to_vec(), history.to_vec())
                    })
                    .collect();
                let cache: Vec<_> = (0..t)
                    .map(|j| {
                        let (k, v) = s.kv_at(j).unwrap();
                        (k.to_vec(), v.to_vec())
                    })
                    .collect();
                let missing = c.steps[t][3].denied;
                let denied = source
                    .inner
                    .ranges
                    .iter()
                    .position(|x| x == &missing)
                    .unwrap();
                let removed = source.inner.ranges.remove(denied);
                assert_eq!(removed, missing);
                let e = s
                    .step_token(&mut source, token)
                    .err()
                    .expect("last block must fail when its selected expert is denied");
                assert!(
                    e.to_string()
                        .contains("outside the authentic provider byte ranges"),
                    "{e}"
                );
                assert_eq!(s.positions(), [t; 4]);
                for (l, (state, history)) in states.iter().enumerate() {
                    assert_eq!(
                        s.recurrent_at(l),
                        Some((state.as_slice(), history.as_slice()))
                    );
                }
                for (j, (k, v)) in cache.iter().enumerate() {
                    assert_eq!(s.kv_at(j), Some((k.as_slice(), v.as_slice())));
                }
                assert!(s.kv_at(t).is_none());
                source.inner.ranges.insert(denied, removed);
            }
            let got = s.step_token(&mut source, token).unwrap();
            assert_eq!(s.positions(), [t + 1; 4]);
            for (l, (got, exp)) in got.iter().zip(&c.steps[t]).enumerate() {
                assert_eq!(
                    got.moe.expert_ids, exp.ids,
                    "block {l} session {n} step {t}"
                );
                routes[l].extend(exp.ids.iter().copied());
                margins[l] = margins[l].min(exp.margin);
                let (want0, got0, want1, got1) = if l < 3 {
                    let (state, history) = s.recurrent_at(l).unwrap();
                    (
                        exp.state.as_ref().unwrap(),
                        state
                            .iter()
                            .skip(731)
                            .step_by(2593)
                            .copied()
                            .collect::<Vec<_>>(),
                        exp.history.as_ref().unwrap(),
                        history
                            .iter()
                            .skip(113)
                            .step_by(357)
                            .copied()
                            .collect::<Vec<_>>(),
                    )
                } else {
                    let (k, v) = s.kv_at(t).unwrap();
                    (
                        exp.key.as_ref().unwrap(),
                        k.to_vec(),
                        exp.value.as_ref().unwrap(),
                        v.to_vec(),
                    )
                };
                for (j, (want, real)) in [
                    (exp.output.as_slice(), got.values.as_slice()),
                    (&exp.mixer, &got.mixer),
                    (&exp.moe, &got.moe.values),
                    (&exp.prob, &got.moe.expert_weights),
                    (want0, &got0),
                    (want1, &got1),
                ]
                .into_iter()
                .enumerate()
                {
                    counts[l][j] += want.len();
                    let err = check_parity(want, real, abs[j], 4e-5).unwrap_or_else(|e| {
                        panic!("block {l} {} session {n} step {t}: {e}", names[j])
                    });
                    max[l][j] = max[l][j].max(err);
                }
            }
            if t + 1 == c.ids.len() {
                assert!(s.step_token(&mut source, token).is_err());
                assert_eq!(s.positions(), [t + 1; 4]);
            }
        }
    }
    assert_eq!(sessions[0].positions(), [3; 4]);
    assert_eq!(sessions[1].positions(), [2; 4]);
    assert_eq!(routes.map(|s| s.len()), [37, 29, 33, 34]);
    assert!(margins.iter().all(|&m| m >= 0.022));
    for l in 0..4 {
        for j in 0..6 {
            eprintln!(
                "Qwen3.6 prefix block {l} {}: {} numbers max_abs={:.8e}",
                names[j], counts[l][j], max[l][j]
            );
        }
    }
    eprintln!("Qwen3.6 prefix 160 exact ordered expert choices; margins {margins:?}");
    eprintln!(
        "Memory evidence: CPU mode={}, prep_reads={prep_reads}, prep_packed_bytes={prep_bytes}, step_reads={}, step_packed_bytes={}, max_step_read_request={}",
        if file_backed {
            "file_backed"
        } else {
            "resident"
        },
        source.reads,
        source.bytes,
        source.largest_read
    );
    if let Ok(proc) = std::fs::read_to_string("/proc/self/status")
        && let Some(peak) = proc.lines().find(|x| x.starts_with("VmHWM:"))
    {
        eprintln!("Process memory evidence: {peak}");
    }
}

#[derive(Deserialize)]
struct BaseProof {
    ids: Vec<u32>,
    blocks: Vec<BaseLayerProof>,
    normalized: Vec<Vec<f32>>,
    coverage: Vec<(u64, u64)>,
}
#[derive(Deserialize)]
struct BaseLayerProof {
    output: Vec<Vec<f32>>,
    ids: Vec<Vec<usize>>,
    weights: Vec<Vec<f32>>,
    margins: Vec<f64>,
    denied: (u64, u64),
}

#[test]
#[ignore = "requires exact pinned two-position base decoder ranges and independent full-base oracle"]
fn real_qwen36_full_base_decoder_matches_independent_oracle() {
    use rustilio_engine::qwen36_block::PreparedBaseDecoder;
    let root = std::env::var_os("RUSTILIO_Q36_BASE_PROOF").expect("full-base proof directory");
    let root = Path::new(&root);
    let pack = root.join("range-backed.gguf");
    let index = Index::inspect(&pack).unwrap();
    let proof: BaseProof =
        serde_json::from_reader(File::open(root.join("oracle.json")).unwrap()).unwrap();
    assert_eq!(proof.ids, [760, 6511]);
    assert_eq!(proof.blocks.len(), 40);
    assert_eq!(proof.normalized.len(), 2);
    let n_ranges = proof.coverage.len();
    let range_bytes = proof.coverage.iter().map(|(a, b)| b - a).sum::<u64>();
    let mut source = CountedCoverage {
        inner: VerifiedCoverage {
            file: File::open(&pack).unwrap(),
            ranges: proof.coverage,
        },
        reads: 0,
        bytes: 0,
        largest_read: 0,
    };
    assert_eq!(n_ranges, 2476);
    assert_eq!(range_bytes, 2_788_334_336);
    for name in ["output.weight", "blk.40.attn_norm.weight"] {
        source
            .seek(SeekFrom::Start(index.tensors[name].offset()))
            .unwrap();
        assert!(
            source.read_exact(&mut [0u8]).is_err(),
            "excluded tensor {name} should not be backed by proof bytes"
        );
    }
    let decoder = PreparedBaseDecoder::prepare_file_backed_cpu(&index, &mut source).unwrap();
    let prep_bytes = source.bytes;
    assert!(prep_bytes < 10_000_000);
    assert!(decoder.start(0).is_err());
    let mut session = decoder.start(2).unwrap();
    assert!(session.is_empty());
    assert!(session.step_token(&mut source, 248_320).is_err());
    assert_eq!(session.positions(), vec![0; 40]);
    let mut layer_errors = [0.0f32; 40];
    let mut exact = 0;
    let max_output_abs = 5e-5;
    let rel = 5e-5;
    let mut last_error = 0.0f32;
    let mut min_rank_gap = f64::INFINITY;
    let mut prob_error = 0.0f32;
    for (t, &token) in proof.ids.iter().enumerate() {
        assert_eq!(session.positions(), vec![t; 40]);
        if t == 1 {
            let (a, b) = proof.blocks[39].denied;
            let idx = source
                .inner
                .ranges
                .iter()
                .position(|r| *r == (a, b))
                .unwrap();
            let range = source.inner.ranges.remove(idx);
            // Snapshot every real state word, not just the independently checked
            // hidden output. The method returns no staged data on error.
            let states: Vec<_> = (0..40)
                .map(|layer| {
                    session
                        .recurrent_at(layer)
                        .or_else(|| session.kv_at(layer, 0))
                        .map(|(one, two)| (one.to_vec(), two.to_vec()))
                        .unwrap()
                })
                .collect();
            let error = session
                .step_token(&mut source, token)
                .err()
                .expect("last layer must fail with selected expert span removed");
            assert!(
                error
                    .to_string()
                    .contains("outside the authentic provider byte ranges"),
                "{error}"
            );
            assert_eq!(session.positions(), vec![1; 40]);
            for (l, (want1, want2)) in states.iter().enumerate() {
                assert_eq!(
                    session.recurrent_at(l).or_else(|| session.kv_at(l, 0)),
                    Some((want1.as_slice(), want2.as_slice())),
                    "layer {l}"
                );
                assert!(session.kv_at(l, 1).is_none());
            }
            source.inner.ranges.insert(idx, range);
        }
        let out = session.step_token(&mut source, token).unwrap();
        assert_eq!(session.positions(), vec![t + 1; 40]);
        assert_eq!(out.layers.len(), 40);
        for (l, (real, want)) in out.layers.iter().zip(&proof.blocks).enumerate() {
            assert_eq!(real.moe.expert_ids, want.ids[t], "position {t}, layer {l}");
            exact += real.moe.expert_ids.len();
            min_rank_gap = min_rank_gap.min(want.margins[t]);
            let d = check_parity(&want.output[t], &real.values, max_output_abs, rel)
                .unwrap_or_else(|e| panic!("position {t}, layer {l}: {e}"));
            layer_errors[l] = layer_errors[l].max(d);
            let d = check_parity(&want.weights[t], &real.moe.expert_weights, 8e-6, rel)
                .unwrap_or_else(|e| panic!("position {t}, route layer {l}: {e}"));
            prob_error = prob_error.max(d);
        }
        last_error =
            last_error.max(check_parity(&proof.normalized[t], &out.hidden, 5e-5, rel).unwrap());
    }
    assert_eq!(exact, 640);
    assert!(min_rank_gap >= 1e-4);
    assert_eq!(session.positions(), vec![2; 40]);
    assert!(session.step_token(&mut source, 6511).is_err());
    assert_eq!(session.positions(), vec![2; 40]);
    for (l, e) in layer_errors.into_iter().enumerate() {
        eprintln!("Qwen3.6 layer {l:02}: 4096 comparisons, max_abs={e:.8e}");
    }
    eprintln!(
        "Qwen3.6 terminal normalized hidden, 4096 comparisons max_abs={last_error:.8e}; 640 ordered experts exact, probability max_abs={prob_error:.8e}, expert margin={min_rank_gap:.8e}"
    );
    eprintln!(
        "Base resource evidence: prep_bytes={prep_bytes} total_reads={} total_packed_bytes={} largest_read={} range_count={n_ranges} pinned_range_bytes={range_bytes}",
        source.reads, source.bytes, source.largest_read
    );
    if let Ok(proc) = std::fs::read_to_string("/proc/self/status")
        && let Some(peak) = proc.lines().find(|x| x.starts_with("VmHWM:"))
    {
        eprintln!("Process memory evidence: {peak}");
    }
}

#[cfg(feature = "qwen-tokenizer")]
#[derive(Deserialize)]
struct HeadProof {
    prompt: String,
    tokens: Vec<u32>,
    ids: Vec<u32>,
    decoded: Vec<String>,
    logits: Vec<Vec<f32>>,
    ranking: Vec<Vec<u32>>,
    gaps: Vec<f64>,
    coverage: Vec<(u64, u64)>,
}

#[cfg(feature = "qwen-tokenizer")]
#[test]
#[ignore = "requires strict full packed vocabulary ranges and the exact official Qwen3.6 tokenizer"]
fn real_qwen36_language_head_matches_independent_vocabulary() {
    use rustilio_engine::{
        qwen_tokenizer::QwenTokenizer, qwen_vocab::QWEN_VOCAB, qwen36_block::PreparedBaseDecoder,
        qwen36_head::PreparedLmHead,
    };
    let root = std::env::var_os("RUSTILIO_Q36_HEAD_PROOF").expect("vocabulary proof folder");
    let root = Path::new(&root);
    let base: BaseProof =
        serde_json::from_reader(File::open(root.join("oracle.json")).unwrap()).unwrap();
    let head: HeadProof =
        serde_json::from_reader(File::open(root.join("head-oracle.json")).unwrap()).unwrap();
    let pack = root.join("range-backed.gguf");
    let index = Index::inspect(&pack).unwrap();
    let tokenizer = QwenTokenizer::load(&root.join("tokenizer.json")).unwrap();
    assert!(QwenTokenizer::load(&root.join("head-oracle.json")).is_err());
    assert_eq!(head.prompt, "The capital");
    let incoming = tokenizer.encode(&head.prompt).unwrap();
    assert_eq!(incoming, [760, 6511]);
    assert_eq!(incoming, head.tokens);
    assert_eq!(incoming, base.ids);
    assert_eq!(tokenizer.decode(&incoming).unwrap(), head.prompt);
    assert_eq!(head.ids, [2614, 314]);
    assert_eq!(head.decoded, [" following", " of"]);
    assert_eq!(head.coverage.len(), 61);
    let tensor = &index.tensors["output.weight"];
    assert_eq!(
        head.coverage.iter().map(|(a, b)| b - a).sum::<u64>(),
        tensor.nbytes()
    );
    assert_eq!(head.coverage[0].0, tensor.offset());
    assert_eq!(
        head.coverage.last().unwrap().1,
        tensor.offset() + tensor.nbytes()
    );
    assert!(head.coverage.windows(2).all(|x| x[0].1 == x[1].0));
    assert!(head.gaps.iter().all(|&g| g > 1.0));
    let absent = *head.coverage.last().unwrap();
    let mut source = CountedCoverage {
        inner: VerifiedCoverage {
            file: File::open(&pack).unwrap(),
            ranges: base.coverage.into_iter().chain(head.coverage).collect(),
        },
        reads: 0,
        bytes: 0,
        largest_read: 0,
    };
    let lm = PreparedLmHead::bind(&index).unwrap();
    let decoder = PreparedBaseDecoder::prepare_file_backed_cpu(&index, &mut source).unwrap();
    let mut s = decoder.start(2).unwrap();
    let mut direct_max = 0.0f32;
    let mut integrated_max = 0.0f32;
    for (t, &token) in incoming.iter().enumerate() {
        let direct = lm.score(&mut source, &base.normalized[t]).unwrap();
        assert_eq!(direct.greedy, head.ids[t]);
        direct_max =
            direct_max.max(check_parity(&head.logits[t], &direct.logits, 2e-4, 2e-5).unwrap());
        if t == 1 {
            let at = source
                .inner
                .ranges
                .iter()
                .position(|x| *x == absent)
                .unwrap();
            let item = source.inner.ranges.remove(at);
            let old: Vec<_> = (0..40)
                .map(|l| {
                    s.recurrent_at(l)
                        .or_else(|| s.kv_at(l, 0))
                        .map(|(a, b)| (a.to_vec(), b.to_vec()))
                        .unwrap()
                })
                .collect();
            let err = lm
                .step(&mut s, &mut source, token)
                .err()
                .expect("missing final vocabulary range must fail");
            assert!(
                err.to_string()
                    .contains("outside the authentic provider byte ranges"),
                "{err}"
            );
            assert_eq!(s.positions(), vec![1; 40]);
            for (l, (a, b)) in old.iter().enumerate() {
                assert_eq!(
                    s.recurrent_at(l).or_else(|| s.kv_at(l, 0)),
                    Some((a.as_slice(), b.as_slice()))
                );
                assert!(s.kv_at(l, 1).is_none());
            }
            source.inner.ranges.insert(at, item);
        }
        let got = lm.step(&mut s, &mut source, token).unwrap();
        assert_eq!(got.base.layers.len(), 40);
        assert_eq!(s.positions(), vec![t + 1; 40]);
        assert_eq!(got.vocab.greedy, head.ids[t]);
        assert_eq!(
            tokenizer.decode(&[got.vocab.greedy]).unwrap(),
            head.decoded[t]
        );
        let mut order: Vec<_> = (0..QWEN_VOCAB).collect();
        order.sort_unstable_by(|&a, &b| {
            got.vocab.logits[b as usize]
                .partial_cmp(&got.vocab.logits[a as usize])
                .unwrap()
                .then(a.cmp(&b))
        });
        assert_eq!(order[..5], head.ranking[t]);
        let e = check_parity(&head.logits[t], &got.vocab.logits, 5e-4, 5e-5).unwrap();
        integrated_max = integrated_max.max(e);
        eprintln!(
            "Qwen3.6 raw prefix position {t}: {QWEN_VOCAB} logits, max_abs={e:.8e}, greedy={} {:?}, winner gap={:.8e}",
            got.vocab.greedy, head.decoded[t], head.gaps[t]
        );
    }
    assert_eq!(s.positions(), vec![2; 40]);
    assert!(lm.step(&mut s, &mut source, 314).is_err());
    assert_eq!(s.positions(), vec![2; 40]);
    eprintln!(
        "Vocabulary evidence: direct_max_abs={direct_max:.8e} integrated_max_abs={integrated_max:.8e}, head_packed_bytes={}, source_reads={} packed_bytes={} largest_read={}",
        tensor.nbytes(),
        source.reads,
        source.bytes,
        source.largest_read
    );
}

#[cfg(feature = "qwen-tokenizer")]
mod qwen36_generation {
    use super::*;
    use rustilio_engine::{
        ModelSession, PreparedModel, Stop, greedy_id, qwen_tokenizer::QwenTokenizer,
        qwen_vocab::QWEN_VOCAB, qwen36_generate::FileBackedQwen36, residency::RangeCache,
    };
    use sha2::{Digest, Sha256};
    use std::{cell::Cell, rc::Rc};

    /// A cache that stores nothing and reads a byte at a time: no read-ahead
    /// reaches past the tile a row asked for.
    fn quiet() -> Rc<std::cell::RefCell<RangeCache>> {
        Rc::new(std::cell::RefCell::new(RangeCache::new(0, 1)))
    }

    const PREFIX: u64 = 16 * 1024 * 1024;
    const LOGICAL: u64 = 22_853_663_008;
    type Row = (u64, u64, u64, String, String); // compact, logical, length, label, digest
    type Map = Vec<(u64, u64, u64, usize)>; // logical start/end, compact start and file index
    #[derive(Deserialize)]
    struct Oracle {
        ids: Vec<u32>,
        tokens: Vec<u32>,
        prompt: String,
        text: String,
        stop: String,
        context_tokens: Vec<u32>,
        context_stop: String,
        logits: Vec<Vec<f32>>,
        gaps: Vec<f64>,
        eos: u32,
    }

    struct Compact {
        files: Vec<File>,
        p: u64,
        covered: Rc<Map>,
        deny: Rc<Cell<bool>>,
        late: (u64, u64),
        fault_count: Rc<Cell<usize>>,
    }
    impl Seek for Compact {
        fn seek(&mut self, at: SeekFrom) -> io::Result<u64> {
            let p = match at {
                SeekFrom::Start(a) => Some(a),
                SeekFrom::Current(a) => self.p.checked_add_signed(a),
                SeekFrom::End(a) => LOGICAL.checked_add_signed(a),
            }
            .filter(|p| *p <= LOGICAL)
            .ok_or_else(|| io::Error::other("invalid logical seek"))?;
            self.p = p;
            Ok(p)
        }
    }
    impl Read for Compact {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if buf.is_empty() || self.p == LOGICAL {
                return Ok(0);
            }
            let i = self.covered.partition_point(|&(a, _, _, _)| a <= self.p);
            let &(a, b, c, file) = self
                .covered
                .get(i.wrapping_sub(1))
                .filter(|&&(_, b, _, _)| self.p < b)
                .ok_or_else(|| io::Error::other("unbacked packed range"))?;
            let bytes = (b - self.p).min(buf.len() as u64) as usize;
            if self.deny.get() && self.p < self.late.1 && self.p + bytes as u64 > self.late.0 {
                self.fault_count.set(self.fault_count.get() + 1);
                return Err(io::Error::other(
                    "deliberately denied final vocabulary tile",
                ));
            }
            self.files[file].seek(SeekFrom::Start(c + self.p - a))?;
            let n = self.files[file].read(&mut buf[..bytes])?;
            self.p += n as u64;
            Ok(n)
        }
    }
    fn proof_root() -> std::path::PathBuf {
        std::env::var_os("RUSTILIO_Q36_GREEDY_PROOF")
            .expect("raw Qwen3.6 greedy proof directory")
            .into()
    }

    enum Gate {
        Generation,
        Limit,
        Rollback,
    }
    #[test]
    #[ignore = "requires exact packed Qwen3.6 greedy continuation ranges and independent oracle"]
    fn real_qwen36_raw_greedy_uses_shared_loop() {
        run(Gate::Generation);
    }

    #[test]
    #[ignore = "requires exact packed Qwen3.6 greedy continuation ranges and independent oracle"]
    fn real_qwen36_raw_greedy_stops_at_context() {
        run(Gate::Limit);
    }

    #[test]
    #[ignore = "requires exact packed Qwen3.6 greedy continuation ranges and independent oracle"]
    fn real_qwen36_raw_greedy_rolls_back() {
        run(Gate::Rollback);
    }

    fn run(gate: Gate) {
        let root = proof_root();
        let packed = root.join("ranges-compact.bin");
        let mut bytes = File::open(&packed).unwrap();
        let mut prefix = vec![0; PREFIX as usize];
        bytes.read_exact(&mut prefix).unwrap();
        assert_eq!(
            format!("{:x}", Sha256::digest(&prefix)),
            "c459e3b583bcc17a3492b19802bc681623b91243e329bc0e864bbd52363ba59f"
        );
        let index = Index::parse_prefix(&prefix, LOGICAL).unwrap();
        let ranges = audit_file(&root.join("ranges-compact.json"), &mut bytes, PREFIX, 0);
        let n_ranges = ranges.len();
        let cursor = bytes.metadata().unwrap().len();
        assert_eq!(n_ranges, 3430);
        assert_eq!(cursor, 3_914_681_344);
        drop(bytes);
        let covered = sorted_checked(ranges);
        let tensor = &index.tensors["output.weight"];
        let end = tensor.offset() + tensor.nbytes();
        let late = (end - 2048_u64 / 32 * 34 * 512, end); // final 512 Q8_0 output rows
        let deny = Rc::new(Cell::new(false));
        let fault_count = Rc::new(Cell::new(0));
        let factory = || {
            Ok(Compact {
                files: vec![File::open(&packed).unwrap()],
                p: 0,
                covered: covered.clone(),
                deny: deny.clone(),
                late,
                fault_count: fault_count.clone(),
            })
        };
        let mut hole = factory().unwrap();
        hole.seek(SeekFrom::Start(
            index.tensors["blk.40.attn_norm.weight"].offset(),
        ))
        .unwrap();
        assert!(hole.read_exact(&mut [0]).is_err());
        let max_context = if matches!(gate, Gate::Limit) { 4 } else { 8 };
        let model =
            FileBackedQwen36::prepare_with_cache(&index, factory, max_context, quiet()).unwrap();
        let tokenizer = QwenTokenizer::load(&root.join("tokenizer.json")).unwrap();
        let oracle: Oracle =
            serde_json::from_reader(File::open(root.join("generation-oracle.json")).unwrap())
                .unwrap();
        assert_eq!(oracle.ids, [760, 6511]);
        assert_eq!(oracle.tokens, [314, 279, 3516]);
        assert_eq!(oracle.text, " of the United");
        assert_eq!(oracle.eos, 248046);
        assert_eq!(model.spec().eos, oracle.eos);
        assert_eq!(tokenizer.encode(&oracle.prompt).unwrap(), oracle.ids);
        assert_eq!(oracle.stop, "TokenLimit");
        assert_eq!(oracle.context_stop, "ContextLimit");
        if matches!(gate, Gate::Generation) {
            let output = model.generate_text(&tokenizer, &oracle.prompt, 3).unwrap();
            assert_eq!(output.generation.tokens, oracle.tokens);
            assert_eq!(output.text, oracle.text);
            assert_eq!(output.generation.stop, Stop::TokenLimit);
            eprintln!(
                "Real shared-loop continuation: {:?}, {:?}",
                output.text, output.generation
            );
            return;
        }
        if matches!(gate, Gate::Limit) {
            let limit = model.generate_text(&tokenizer, &oracle.prompt, 8).unwrap();
            assert_eq!(limit.generation.tokens, oracle.context_tokens);
            assert_eq!(limit.text, " of the");
            assert_eq!(limit.generation.stop, Stop::ContextLimit);
            eprintln!(
                "Real shared-loop context boundary: {:?}, {:?}",
                limit.text, limit.generation
            );
            return;
        }

        let mut retry = model.start_session().unwrap();
        deny.set(true);
        let err = retry.prefill(&oracle.ids).unwrap_err();
        assert!(
            err.to_string()
                .contains("deliberately denied final vocabulary tile"),
            "{err}"
        );
        assert_eq!(fault_count.get(), 1);
        eprintln!("Late prefill fault reached the last head tile");
        assert!(retry.is_empty() && retry.positions().is_none());
        assert!(retry.decode(oracle.tokens[0]).is_err());
        for l in 0..40 {
            assert!(retry.recurrent_at(l).is_none() && retry.kv_at(l, 0).is_none());
        }
        deny.set(false);
        let first = retry.prefill(&oracle.ids).unwrap();
        assert_eq!(retry.positions(), Some(vec![2; 40]));
        assert!(retry.prefill(&oracle.ids).is_err());
        let mut state = Vec::new();
        for l in 0..40 {
            if let Some((a, b)) = retry.recurrent_at(l) {
                state.push((l, None, a.to_vec(), b.to_vec()));
            } else {
                for p in 0..2 {
                    let (a, b) = retry.kv_at(l, p).unwrap();
                    state.push((l, Some(p), a.to_vec(), b.to_vec()));
                }
            }
        }
        assert_eq!(state.len(), 50);
        deny.set(true);
        let err = retry.decode(oracle.tokens[0]).unwrap_err();
        assert!(
            err.to_string()
                .contains("deliberately denied final vocabulary tile"),
            "{err}"
        );
        assert_eq!(fault_count.get(), 2);
        eprintln!("Late decode fault reached the last head tile");
        assert_eq!(retry.positions(), Some(vec![2; 40]));
        for (l, p, a, b) in &state {
            let old = match p {
                None => retry.recurrent_at(*l),
                Some(i) => retry.kv_at(*l, *i),
            };
            assert_eq!(
                old,
                Some((a.as_slice(), b.as_slice())),
                "layer {l}, pos {p:?}"
            );
            assert!(retry.kv_at(*l, 2).is_none());
        }
        deny.set(false);
        let second = retry.decode(oracle.tokens[0]).unwrap();
        let third = retry.decode(oracle.tokens[1]).unwrap();
        assert_eq!(retry.positions(), Some(vec![4; 40]));
        assert_eq!(oracle.logits.len(), 3);
        let mut max = 0.0f32;
        for (i, got) in [first, second, third].iter().enumerate() {
            assert_eq!(greedy_id(got, QWEN_VOCAB).unwrap(), oracle.tokens[i]);
            let e = check_parity(&oracle.logits[i], got, 5e-4, 5e-5).unwrap();
            max = max.max(e);
            assert!(oracle.gaps[i] > 0.02);
            eprintln!(
                "Raw Qwen3.6 prediction {i}: max_abs={e:.8e}, winning margin={:.8e}, token={}",
                oracle.gaps[i], oracle.tokens[i]
            );
        }
        eprintln!(
            "Raw Qwen3.6 CPU: 744960 compared logits, max_abs={max:.8e}; {} spans, {cursor} compact bytes; 2 exact late failures at prompt and decode",
            n_ranges
        );
    }

    fn sorted_checked(mut map: Map) -> Rc<Map> {
        map.sort_unstable();
        assert!(map.windows(2).all(|w| w[0].1 <= w[1].0));
        Rc::new(map)
    }

    fn audit_file(manifest: &Path, bytes: &mut File, start: u64, file: usize) -> Map {
        let rows: Vec<Row> = serde_json::from_reader(File::open(manifest).unwrap()).unwrap();
        let mut ranges = Vec::with_capacity(rows.len());
        let mut cursor = start;
        let mut sh = Sha256::new();
        let mut buf = vec![0u8; 1024 * 1024];
        assert_eq!(bytes.stream_position().unwrap(), start);
        for (c, a, n, label, digest) in rows {
            assert_eq!(c, cursor);
            assert!(n > 0 && n <= LOGICAL && a <= LOGICAL - n);
            let mut remaining = n;
            while remaining > 0 {
                let k = remaining.min(buf.len() as u64) as usize;
                bytes.read_exact(&mut buf[..k]).unwrap();
                sh.update(&buf[..k]);
                remaining -= k as u64;
            }
            assert_eq!(format!("{:x}", sh.finalize_reset()), digest, "{label}");
            ranges.push((a, a + n, c, file));
            cursor += n;
        }
        assert_eq!(cursor, bytes.metadata().unwrap().len());
        ranges
    }

    #[derive(Deserialize)]
    struct ChatOracle {
        ids: Vec<u32>,
        layers: usize,
        winner: u32,
        gap: f64,
        logits: Vec<f32>,
        ranking: Vec<u32>,
        text: String,
        stop: String,
    }

    fn chat_case(check_logits: bool) {
        use rustilio_engine::{
            chat_template::{ChatMessage, ChatOptions},
            qwen36_generate::bind_chat,
        };
        let root = std::env::var_os("RUSTILIO_Q36_CHAT_PROOF").expect("Qwen3.6 packed chat proof");
        let root = Path::new(&root);
        let (index, covered, files) = chat_sources(root, false);
        let factory = || Ok(open_chat_sources(&files, &covered));
        let model = FileBackedQwen36::prepare_with_cache(&index, factory, 16, quiet()).unwrap();
        let tokenizer = QwenTokenizer::load(&root.join("tokenizer.json")).unwrap();
        let messages = [ChatMessage::User("Hi")];
        let options = ChatOptions {
            enable_thinking: true,
            preserve_thinking: false,
        };
        let oracle: ChatOracle =
            serde_json::from_reader(File::open(root.join("chat-prefill-oracle.json")).unwrap())
                .unwrap();
        assert_eq!(oracle.layers, 40);
        assert_eq!(oracle.ids.len(), 11);
        assert!(oracle.gap > 1e-4);
        let prompt = bind_chat(&index)
            .unwrap()
            .prompt(&tokenizer, &messages, options)
            .unwrap();
        assert_eq!(prompt.ids, oracle.ids);
        if check_logits {
            let mut session = model.start_session().unwrap();
            let got = session.prefill(&prompt.ids).unwrap();
            assert_eq!(session.positions(), Some(vec![11; 40]));
            assert_eq!(greedy_id(&got, QWEN_VOCAB).unwrap(), oracle.winner);
            let mut ranked: Vec<_> = (0..QWEN_VOCAB).collect();
            ranked.sort_unstable_by(|&a, &b| {
                got[b as usize]
                    .partial_cmp(&got[a as usize])
                    .unwrap()
                    .then(a.cmp(&b))
            });
            assert_eq!(ranked[..5], oracle.ranking);
            let max = check_parity(&oracle.logits, &got, 5e-4, 5e-5).unwrap();
            eprintln!(
                "Real chat prefill: {} tokens, {} logits, max_abs={max:.8e}, winner={}, gap={:.8e}",
                prompt.ids.len(),
                got.len(),
                oracle.winner,
                oracle.gap
            );
        } else {
            let got = model
                .generate_chat(&tokenizer, &messages, options, 1)
                .unwrap();
            let (stop, expected) = match oracle.stop.as_str() {
                "Eos" => (Stop::Eos, vec![]),
                "TokenLimit" => (Stop::TokenLimit, vec![oracle.winner]),
                other => panic!("unexpected stop {other}"),
            };
            assert_eq!(got.generation.stop, stop);
            assert_eq!(got.generation.tokens, expected);
            assert_eq!(got.text, oracle.text);
            eprintln!("Real Qwen3.6 shared-loop chat result: {got:?}");
        }
    }

    fn chat_sources(root: &Path, feedback: bool) -> (Index, Rc<Map>, Vec<std::path::PathBuf>) {
        let model_pack = root.join("ranges-compact.bin");
        let chat_pack = root.join("ranges-chat.bin");
        let mut prefix = vec![0; PREFIX as usize];
        let mut base = File::open(&model_pack).unwrap();
        base.read_exact(&mut prefix).unwrap();
        assert_eq!(
            format!("{:x}", Sha256::digest(&prefix)),
            "c459e3b583bcc17a3492b19802bc681623b91243e329bc0e864bbd52363ba59f"
        );
        let index = Index::parse_prefix(&prefix, LOGICAL).unwrap();
        drop(prefix);
        let mut map = audit_file(&root.join("ranges-compact.json"), &mut base, PREFIX, 0);
        assert_eq!(map.len(), 3430);
        map.extend(audit_file(
            &root.join("ranges-chat.json"),
            &mut File::open(&chat_pack).unwrap(),
            0,
            1,
        ));
        assert_eq!(map.len(), 7046);
        let mut files = vec![model_pack, chat_pack];
        if feedback {
            let pack = root.join("ranges-chat-feedback.bin");
            map.extend(audit_file(
                &root.join("ranges-chat-feedback.json"),
                &mut File::open(&pack).unwrap(),
                0,
                2,
            ));
            assert_eq!(map.len(), 7363);
            assert_eq!(std::fs::metadata(&pack).unwrap().len(), 203_485_440);
            files.push(pack);
        }
        (index, sorted_checked(map), files)
    }

    fn open_chat_sources(paths: &[std::path::PathBuf], map: &Rc<Map>) -> Compact {
        Compact {
            files: paths.iter().map(|p| File::open(p).unwrap()).collect(),
            p: 0,
            covered: map.clone(),
            deny: Rc::new(Cell::new(false)),
            late: (0, 0),
            fault_count: Rc::new(Cell::new(0)),
        }
    }

    #[derive(Deserialize)]
    struct FeedbackPosition {
        logits: Vec<f32>,
        winner: u32,
        ranking: Vec<u32>,
        gap: f64,
    }
    #[derive(Deserialize)]
    struct ChatFeedback {
        ids: Vec<u32>,
        tokens: Vec<u32>,
        text: String,
        stop: String,
        context_tokens: Vec<u32>,
        context_text: String,
        context_stop: String,
        predictions: Vec<FeedbackPosition>,
        stop_ids: Vec<u32>,
    }

    enum FeedbackGate {
        Shared,
        Context,
        Logits,
    }
    fn chat_feedback(gate: FeedbackGate) {
        use rustilio_engine::{
            chat_template::{ChatMessage, ChatOptions},
            qwen36_generate::bind_chat,
        };
        let root = std::env::var_os("RUSTILIO_Q36_CHAT_PROOF")
            .expect("Qwen3.6 packed chat feedback proof");
        let root = Path::new(&root);
        let oracle: ChatFeedback =
            serde_json::from_reader(File::open(root.join("chat-feedback-oracle.json")).unwrap())
                .unwrap();
        assert_eq!(oracle.ids.len(), 11);
        assert_eq!(oracle.tokens, [8160, 579, 264]);
        assert_eq!(oracle.text, "Here's a");
        assert_eq!(oracle.stop, "TokenLimit");
        assert_eq!(oracle.context_tokens, [8160, 579]);
        assert_eq!(oracle.context_text, "Here's");
        assert_eq!(oracle.context_stop, "ContextLimit");
        assert_eq!(oracle.stop_ids, [248046, 248044]);
        assert_eq!(oracle.predictions.len(), 3);
        let (index, covered, files) = chat_sources(root, true);
        let factory = || Ok(open_chat_sources(&files, &covered));
        let context = if matches!(gate, FeedbackGate::Context) {
            13
        } else {
            16
        };
        let model =
            FileBackedQwen36::prepare_with_cache(&index, factory, context, quiet()).unwrap();
        let tokenizer = QwenTokenizer::load(&root.join("tokenizer.json")).unwrap();
        let messages = [ChatMessage::User("Hi")];
        let options = ChatOptions {
            enable_thinking: true,
            preserve_thinking: false,
        };
        let prompt = bind_chat(&index)
            .unwrap()
            .prompt(&tokenizer, &messages, options)
            .unwrap();
        assert_eq!(prompt.ids, oracle.ids);
        match gate {
            FeedbackGate::Shared | FeedbackGate::Context => {
                let (limit, tokens, text, reason) = if matches!(gate, FeedbackGate::Context) {
                    (
                        8,
                        oracle.context_tokens,
                        oracle.context_text,
                        oracle.context_stop,
                    )
                } else {
                    (3, oracle.tokens, oracle.text, oracle.stop)
                };
                let want = match reason.as_str() {
                    "Eos" => Stop::Eos,
                    "TokenLimit" => Stop::TokenLimit,
                    "ContextLimit" => Stop::ContextLimit,
                    _ => panic!("unexpected independent stop {reason}"),
                };
                let got = model
                    .generate_chat(&tokenizer, &messages, options, limit)
                    .unwrap();
                assert_eq!(got.generation.tokens, tokens);
                assert_eq!(got.generation.stop, want);
                assert_eq!(got.text, text);
                assert!(
                    got.generation
                        .tokens
                        .iter()
                        .all(|t| !oracle.stop_ids.contains(t))
                );
                eprintln!("Real feedback chat shared-loop result: {got:?}");
            }
            FeedbackGate::Logits => {
                let mut state = model.start_session().unwrap();
                let mut current = state.prefill(&prompt.ids).unwrap();
                let mut max = 0.0_f32;
                for (i, want) in oracle.predictions.iter().enumerate() {
                    assert_eq!(state.positions(), Some(vec![prompt.ids.len() + i; 40]));
                    let winner = greedy_id(&current, QWEN_VOCAB).unwrap();
                    assert_eq!(winner, want.winner);
                    let mut ordered: Vec<_> = (0..QWEN_VOCAB).collect();
                    ordered.sort_unstable_by(|&a, &b| {
                        current[b as usize]
                            .partial_cmp(&current[a as usize])
                            .unwrap()
                            .then(a.cmp(&b))
                    });
                    assert_eq!(ordered[..5], want.ranking);
                    let error = check_parity(&want.logits, &current, 5e-4, 5e-5).unwrap();
                    max = max.max(error);
                    assert!(want.gap > 1e-4);
                    eprintln!(
                        "Chat step {i}: {QWEN_VOCAB} logits, max_abs={error:.8e}, winner={winner}, gap={:.8e}",
                        want.gap
                    );
                    if i + 1 < oracle.predictions.len() {
                        assert!(!oracle.stop_ids.contains(&winner));
                        current = state.decode(winner).unwrap();
                    }
                }
                eprintln!(
                    "Chat feedback: {} total logits, max_abs={max:.8e}, {} exact spans",
                    oracle.predictions.len() * QWEN_VOCAB as usize,
                    covered.len()
                );
            }
        }
    }
    #[test]
    #[ignore = "requires the three checked Qwen3.6 packed chat feedback range sources"]
    fn real_chat_feedback_shared_loop() {
        chat_feedback(FeedbackGate::Shared);
    }

    #[test]
    #[ignore = "requires the three checked Qwen3.6 packed chat feedback range sources"]
    fn real_chat_feedback_context_boundary() {
        chat_feedback(FeedbackGate::Context);
    }

    #[test]
    #[ignore = "requires independent Qwen3.6 full-vocabulary chat continuation oracle"]
    fn real_chat_feedback_full_logits() {
        chat_feedback(FeedbackGate::Logits);
    }

    #[test]
    #[ignore = "requires independently selected real Qwen3.6 chat prefix ranges"]
    fn real_chat_prefill_matches_full_vocabulary() {
        chat_case(true);
    }

    #[test]
    #[ignore = "requires independently selected real Qwen3.6 chat prefix ranges"]
    fn real_chat_prefix_uses_shared_generation() {
        chat_case(false);
    }

    #[cfg(feature = "local-chat-api")]
    #[derive(Deserialize)]
    struct AnswerOracle {
        ids: Vec<u32>,
        layers: usize,
        winner: u32,
        text: String,
        gap: f64,
        finish_reason: String,
        completion_tokens: usize,
        logits: Vec<f32>,
        ranking: Vec<u32>,
    }

    #[cfg(feature = "local-chat-api")]
    fn real_answer_case(full_logits: bool, sdk: Option<(crate::loopback::Sdk, &'static str)>) {
        use rustilio_engine::{
            chat_template::{ChatMessage, ChatOptions},
            local_chat_api::{LoopbackChat, MODEL_ID, Qwen36Answer},
            qwen36_generate::bind_chat,
        };
        let root =
            std::env::var_os("RUSTILIO_Q36_CHAT_PROOF").expect("Qwen3.6 packed answer-only proof");
        let root = Path::new(&root);
        let oracle: AnswerOracle =
            serde_json::from_reader(File::open(root.join("answer-oracle.json")).unwrap()).unwrap();
        assert_eq!(oracle.layers, 40);
        assert_eq!(oracle.ids.len(), 13);
        assert_eq!(oracle.winner, 9419);
        assert_eq!(oracle.text, "Hello");
        assert_eq!(oracle.completion_tokens, 1);
        assert_eq!(oracle.finish_reason, "length");
        assert!(oracle.gap > 2.);
        let (index, covered, mut files) = chat_sources(root, true);
        let mut map = Rc::try_unwrap(covered).unwrap();
        let extra = root.join("ranges-answer.bin");
        assert_eq!(std::fs::metadata(&extra).unwrap().len(), 148_369_664);
        map.extend(audit_file(
            &root.join("ranges-answer.json"),
            &mut File::open(&extra).unwrap(),
            0,
            3,
        ));
        assert_eq!(map.len(), 7596);
        files.push(extra);
        let covered = sorted_checked(map);
        let openings = Cell::new(0);
        let factory = || {
            openings.set(openings.get() + 1);
            Ok(open_chat_sources(&files, &covered))
        };
        let model = FileBackedQwen36::prepare_with_cache(&index, factory, 16, quiet()).unwrap();
        let tokenizer = QwenTokenizer::load(&root.join("tokenizer.json")).unwrap();
        let options = ChatOptions {
            enable_thinking: false,
            preserve_thinking: false,
        };
        let msg = [ChatMessage::User("Hi")];
        let prompt = bind_chat(&index)
            .unwrap()
            .prompt(&tokenizer, &msg, options)
            .unwrap();
        assert_eq!(prompt.ids, oracle.ids);
        if let Some((sdk, mode)) = sdk {
            use rustilio_engine::{Stop, local_chat_api::ServeOutcome};
            let server = LoopbackChat::bind(0).unwrap();
            let old = openings.get();
            let anthropic = matches!(sdk, crate::loopback::Sdk::AnthropicPython);
            let child = crate::loopback::sdk_client(
                sdk,
                server.port(),
                mode,
                if anthropic { 2 } else { 1 },
            );
            let backend = Qwen36Answer {
                model: &model,
                tokenizer: &tokenizer,
            };
            let counted = if anthropic {
                Some(server.serve_one(&backend).unwrap())
            } else {
                None
            };
            let count_used_session = openings.get() != old;
            let outcome = server.serve_one(&backend).unwrap();
            crate::loopback::sdk_output(child);
            if anthropic {
                assert_eq!(counted, Some(ServeOutcome::Json(200)));
                assert!(
                    !count_used_session,
                    "Anthropic count_tokens must not open an inference cursor"
                );
            }
            let expected = if mode == "real-json" {
                ServeOutcome::Json(200)
            } else {
                ServeOutcome::StreamComplete(Stop::TokenLimit)
            };
            assert_eq!(outcome, expected);
            assert_eq!(openings.get(), old + 1);
            return;
        }
        if full_logits {
            let mut session = model.start_session().unwrap();
            let got = session.prefill(&prompt.ids).unwrap();
            assert_eq!(session.positions(), Some(vec![13; 40]));
            assert_eq!(greedy_id(&got, QWEN_VOCAB).unwrap(), oracle.winner);
            let mut top: Vec<_> = (0..QWEN_VOCAB).collect();
            top.sort_unstable_by(|&a, &b| {
                got[b as usize]
                    .partial_cmp(&got[a as usize])
                    .unwrap()
                    .then(a.cmp(&b))
            });
            assert_eq!(top[..5], oracle.ranking);
            let max = check_parity(&oracle.logits, &got, 5e-4, 5e-5).unwrap();
            eprintln!(
                "Real answer-only prefix: {} exact logits compared, max_abs={max:.8e}, winner={}, gap={:.8e}",
                got.len(),
                oracle.winner,
                oracle.gap
            );
        } else {
            let server = LoopbackChat::bind(0).unwrap();
            let backend = Qwen36Answer {
                model: &model,
                tokenizer: &tokenizer,
            };
            let req = |messages: serde_json::Value| {
                serde_json::json!({"model":MODEL_ID,"messages":messages,"max_completion_tokens":1,"stream":false,"chat_template_kwargs":{"enable_thinking":false}}).to_string()
            };
            let route = "/v1/chat/completions";
            let post = |b: &str| {
                crate::loopback::roundtrip(
                    &server,
                    &backend,
                    crate::loopback::request("POST", route, server.port(), b, ""),
                )
            };
            let old = openings.get();
            let (status, _, err) = post(&req(
                serde_json::json!([{"role":"user","content":"<|im_start|>"}]),
            ));
            assert_eq!(status, 400);
            assert_eq!(err["error"]["code"], "invalid_messages");
            assert_eq!(openings.get(), old);
            let (status, _, err) = post(&req(
                serde_json::json!([{"role":"user","content":"abc ".repeat(65)}]),
            ));
            assert_eq!(status, 400);
            assert_eq!(err["error"]["code"], "context_length_exceeded");
            assert_eq!(openings.get(), old);
            let (status, headers, result) =
                post(&req(serde_json::json!([{"role":"user","content":"Hi"}])));
            assert_eq!(status, 200, "{result}");
            assert_eq!(result["object"], "chat.completion");
            assert_eq!(result["model"], MODEL_ID);
            assert!(result["id"].as_str().unwrap().starts_with("chatcmpl-"));
            assert!(result["created"].as_u64().is_some_and(|v| v > 0));
            assert_eq!(
                result["choices"][0],
                serde_json::json!({"index":0,"message":{"role":"assistant","content":oracle.text},"finish_reason":oracle.finish_reason})
            );
            assert_eq!(
                result["usage"],
                serde_json::json!({"prompt_tokens":13,"completion_tokens":1,"total_tokens":14})
            );
            assert!(
                headers
                    .to_ascii_lowercase()
                    .contains("x-rustilio-stop-reason: token_limit")
            );
            assert_eq!(openings.get(), old + 1);
            eprintln!("Verified real HTTP response: {headers}\n{result}");
        }
    }

    #[cfg(feature = "local-chat-api")]
    #[test]
    #[ignore = "requires the four exact packed Qwen3.6 answer-only evidence stores"]
    fn real_answer_only_chat_over_loopback_http() {
        real_answer_case(false, None);
    }

    #[cfg(feature = "local-chat-api")]
    #[test]
    #[ignore = "requires the independently verified Qwen3.6 answer-only full vocabulary"]
    fn real_answer_only_matches_independent_vocabulary() {
        real_answer_case(true, None);
    }

    #[cfg(feature = "local-chat-api")]
    #[derive(Deserialize)]
    struct StreamingOracle {
        #[serde(flatten)]
        answer: AnswerOracle,
        input_ids: Vec<u32>,
        tokens: Vec<u32>,
    }

    #[cfg(feature = "local-chat-api")]
    fn real_streaming_answer_case(compare_logits: bool) {
        use rustilio_engine::{
            Stop,
            chat_template::{ChatMessage, ChatOptions},
            local_chat_api::{
                Answer, ChatBackend, Failure, LoopbackChat, MODEL_ID, Qwen36Answer, ServeOutcome,
                StreamAnswer, StreamFailure,
            },
            qwen36_generate::bind_chat,
        };
        let root = std::env::var_os("RUSTILIO_Q36_CHAT_PROOF").expect("Qwen3.6 streaming evidence");
        let root = Path::new(&root);
        let oracle: StreamingOracle =
            serde_json::from_reader(File::open(root.join("answer-stream-oracle.json")).unwrap())
                .unwrap();
        let answer = &oracle.answer;
        assert_eq!(answer.layers, 40);
        assert_eq!(answer.ids.len(), 13);
        assert_eq!(oracle.input_ids, [answer.ids.as_slice(), &[9419]].concat());
        assert_eq!(oracle.tokens, [9419, 0]);
        assert_eq!(answer.winner, 0);
        assert_eq!(answer.text, "Hello!");
        assert_eq!(answer.completion_tokens, 2);
        assert_eq!(answer.finish_reason, "length");
        assert!(answer.gap > 4.);
        let (index, covered, mut files) = chat_sources(root, true);
        let mut map = Rc::try_unwrap(covered).unwrap();
        for (file, size, spans, file_id) in [
            ("answer", 148_369_664, 233, 3),
            ("answer-stream", 100_190_336, 157, 4),
        ] {
            let raw = root.join(format!("ranges-{file}.bin"));
            assert_eq!(std::fs::metadata(&raw).unwrap().len(), size);
            let added = audit_file(
                &root.join(format!("ranges-{file}.json")),
                &mut File::open(&raw).unwrap(),
                0,
                file_id,
            );
            assert_eq!(added.len(), spans);
            map.extend(added);
            files.push(raw);
        }
        assert_eq!(map.len(), 7753);
        let covered = sorted_checked(map);
        let model = FileBackedQwen36::prepare_with_cache(
            &index,
            || Ok(open_chat_sources(&files, &covered)),
            16,
            quiet(),
        )
        .unwrap();
        let tokenizer = QwenTokenizer::load(&root.join("tokenizer.json")).unwrap();
        assert_eq!(tokenizer.decode(&oracle.tokens).unwrap(), answer.text);
        if compare_logits {
            let prompt = bind_chat(&index)
                .unwrap()
                .prompt(
                    &tokenizer,
                    &[ChatMessage::User("Hi")],
                    ChatOptions {
                        enable_thinking: false,
                        preserve_thinking: false,
                    },
                )
                .unwrap();
            assert_eq!(prompt.ids, answer.ids);
            let first: AnswerOracle =
                serde_json::from_reader(File::open(root.join("answer-oracle.json")).unwrap())
                    .unwrap();
            let mut session = model.start_session().unwrap();
            let initial = session.prefill(&prompt.ids).unwrap();
            let first_token = greedy_id(&initial, QWEN_VOCAB).unwrap();
            assert_eq!(first_token, first.winner);
            assert_eq!(first_token, oracle.tokens[0]);
            assert_eq!(session.positions(), Some(vec![13; 40]));
            let continued = session.decode(first_token).unwrap();
            assert_eq!(session.positions(), Some(vec![14; 40]));
            for (i, expected, actual) in [(1, &first, &initial), (2, answer, &continued)] {
                assert_eq!(greedy_id(actual, QWEN_VOCAB).unwrap(), expected.winner);
                let mut top: Vec<_> = (0..QWEN_VOCAB).collect();
                top.sort_unstable_by(|&a, &b| {
                    actual[b as usize]
                        .total_cmp(&actual[a as usize])
                        .then(a.cmp(&b))
                });
                assert_eq!(top[..5], expected.ranking);
                let max = check_parity(&expected.logits, actual, 5e-4, 5e-5).unwrap();
                eprintln!(
                    "Real streaming prediction {i}: {} scores, max_abs={max:.8e}, winner={}, top5={:?}, gap={:.8e}",
                    actual.len(),
                    expected.winner,
                    expected.ranking,
                    expected.gap
                );
            }
            return;
        }
        // The live client must acknowledge the first text to release the actual
        // Qwen token observer. The rest of the model runs only after this gate.
        struct Gate<B> {
            real: B,
            after_first: std::sync::mpsc::Receiver<()>,
        }
        impl<B: ChatBackend> ChatBackend for Gate<B> {
            fn complete(&self, messages: &[ChatMessage<'_>], n: usize) -> Result<Answer, Failure> {
                self.real.complete(messages, n)
            }
            fn stream(
                &self,
                messages: &[ChatMessage<'_>],
                n: usize,
                emit: &mut dyn FnMut(&str) -> std::io::Result<()>,
            ) -> Result<StreamAnswer, StreamFailure> {
                let mut first = true;
                self.real.stream(messages, n, &mut |text| {
                    emit(text)?;
                    if first {
                        first = false;
                        self.after_first
                            .recv_timeout(std::time::Duration::from_secs(12))
                            .map_err(std::io::Error::other)?;
                    }
                    Ok(())
                })
            }
        }
        let (advance, after_first) = std::sync::mpsc::channel();
        let backend = Gate {
            real: Qwen36Answer {
                model: &model,
                tokenizer: &tokenizer,
            },
            after_first,
        };
        let server = LoopbackChat::bind(0).unwrap();
        let port = server.port();
        let client = std::thread::spawn(move || {
            use serde_json::json;
            let request=json!({"model":MODEL_ID,"stream":true,"stream_options":{"include_usage":true},"messages":[{"role":"user","content":"Hi"}],"max_completion_tokens":2}).to_string();
            let mut client = crate::loopback::SseClient::open(
                port,
                crate::loopback::request("POST", "/v1/chat/completions", port, &request, ""),
            );
            assert!(client.headers.contains("Date: "));
            let role = client.json();
            assert_eq!(
                role["choices"],
                json!([{"index":0,"delta":{"role":"assistant","content":""},"finish_reason":null}])
            );
            let first = client.json();
            assert_eq!(
                first["choices"],
                json!([{"index":0,"delta":{"content":"Hello"},"finish_reason":null}])
            );
            eprintln!("Actual SSE first token received before releasing decode: {first}");
            advance.send(()).unwrap();
            let second = client.json();
            assert_eq!(
                second["choices"],
                json!([{"index":0,"delta":{"content":"!"},"finish_reason":null}])
            );
            let finish = client.json();
            assert_eq!(
                finish["choices"],
                json!([{"index":0,"delta":{},"finish_reason":"length"}])
            );
            assert!(finish.get("usage").is_none());
            let footer = client.json();
            assert_eq!(footer["choices"], json!([]));
            assert_eq!(
                footer["usage"],
                json!({"prompt_tokens":13,"completion_tokens":2,"total_tokens":15})
            );
            for frame in [&first, &second, &finish, &footer] {
                for field in ["id", "object", "created", "model"] {
                    assert_eq!(frame[field], role[field]);
                }
            }
            assert_eq!(role["object"], "chat.completion.chunk");
            assert_eq!(role["model"], MODEL_ID);
            client.done();
            eprintln!(
                "Actual SSE continuation: {second}\n{finish}\n{footer}\n[DONE] and HTTP chunk terminator"
            );
        });
        assert_eq!(
            server.serve_one(&backend).unwrap(),
            ServeOutcome::StreamComplete(Stop::TokenLimit)
        );
        client.join().unwrap();
    }

    #[cfg(feature = "local-chat-api")]
    #[test]
    #[ignore = "requires the five exact packed Qwen3.6 answer-only evidence stores"]
    fn real_live_answer_stream_over_loopback_sse() {
        real_streaming_answer_case(false);
    }

    #[cfg(feature = "local-chat-api")]
    #[test]
    #[ignore = "requires independent full-vocabulary scores at both generated positions"]
    fn real_answer_stream_matches_two_independent_vocabularies() {
        real_streaming_answer_case(true);
    }

    #[cfg(feature = "local-chat-api")]
    #[test]
    #[ignore = "requires Python OpenAI SDK and exact packed Qwen3.6 answer-only evidence"]
    fn official_python_sdk_reads_real_qwen_json() {
        real_answer_case(false, Some((crate::loopback::Sdk::Python, "real-json")));
    }

    #[cfg(feature = "local-chat-api")]
    #[test]
    #[ignore = "requires Python OpenAI SDK and exact packed Qwen3.6 answer-only evidence"]
    fn official_python_sdk_reads_real_qwen_sse() {
        real_answer_case(false, Some((crate::loopback::Sdk::Python, "real-sse")));
    }

    #[cfg(feature = "local-chat-api")]
    #[test]
    #[ignore = "requires Anthropic Python SDK and exact packed Qwen3.6 answer-only evidence"]
    fn official_anthropic_sdk_counts_and_reads_real_qwen_json() {
        real_answer_case(
            false,
            Some((crate::loopback::Sdk::AnthropicPython, "real-json")),
        );
    }

    #[cfg(feature = "local-chat-api")]
    #[test]
    #[ignore = "requires Anthropic Python SDK and exact packed Qwen3.6 answer-only evidence"]
    fn official_anthropic_sdk_counts_and_reads_real_qwen_sse() {
        real_answer_case(
            false,
            Some((crate::loopback::Sdk::AnthropicPython, "real-sse")),
        );
    }
}

#[cfg(feature = "qwen-tokenizer")]
#[test]
#[ignore = "requires pinned packed template prefix, tokenizer and independent Jinja output"]
fn real_qwen36_text_chat_matches_packed_jinja() {
    use rustilio_engine::{
        chat_template::{ChatMessage, ChatOptions},
        qwen_tokenizer::QwenTokenizer,
        qwen36_generate::bind_chat,
    };
    #[derive(Deserialize)]
    struct Message {
        role: String,
        content: String,
        reasoning_content: Option<String>,
    }
    #[derive(Deserialize)]
    struct Case {
        name: String,
        messages: Vec<Message>,
        enable_thinking: bool,
        preserve_thinking: bool,
        rendered: String,
        ids: Vec<u32>,
    }
    #[derive(Deserialize)]
    struct Proof {
        cases: Vec<Case>,
        stop_ids: Vec<u32>,
    }
    let dir = std::env::var_os("RUSTILIO_Q36_CHAT_PROOF").expect("packed chat evidence folder");
    let dir = Path::new(&dir);
    let mut prefix = vec![0u8; 16 * 1024 * 1024];
    File::open(dir.join("ranges-compact.bin"))
        .unwrap()
        .read_exact(&mut prefix)
        .unwrap();
    let mut index = Index::parse_prefix(&prefix, 22_853_663_008).unwrap();
    let tokenizer = QwenTokenizer::load(&dir.join("tokenizer.json")).unwrap();
    let chat = bind_chat(&index).unwrap();
    let proof: Proof =
        serde_json::from_reader(File::open(dir.join("chat-oracle.json")).unwrap()).unwrap();
    assert_eq!(proof.cases.len(), 7);
    assert_eq!(proof.stop_ids, [248046, 248044]);
    assert_eq!(tokenizer.encode("<|im_end|>").unwrap(), [proof.stop_ids[0]]);
    assert_eq!(
        tokenizer.encode("<|endoftext|>").unwrap(),
        [proof.stop_ids[1]]
    );
    for case in &proof.cases {
        let messages: Vec<_> = case
            .messages
            .iter()
            .map(|m| match m.role.as_str() {
                "developer" => ChatMessage::Developer(&m.content),
                "system" => ChatMessage::System(&m.content),
                "user" => ChatMessage::User(&m.content),
                "assistant" => ChatMessage::Assistant {
                    content: &m.content,
                    reasoning: m.reasoning_content.as_deref(),
                },
                role => panic!("unsupported oracle role {role}"),
            })
            .collect();
        let out = chat
            .prompt(
                &tokenizer,
                &messages,
                ChatOptions {
                    enable_thinking: case.enable_thinking,
                    preserve_thinking: case.preserve_thinking,
                },
            )
            .unwrap();
        assert_eq!(out.rendered, case.rendered, "{}", case.name);
        assert_eq!(out.ids, case.ids, "{}", case.name);
        eprintln!(
            "{}: {} bytes, {} exact IDs",
            case.name,
            out.rendered.len(),
            out.ids.len()
        );
    }
    let opts = ChatOptions {
        enable_thinking: true,
        preserve_thinking: true,
    };
    assert!(chat.prompt(&tokenizer, &[], opts).is_err());
    assert!(
        chat.prompt(
            &tokenizer,
            &[ChatMessage::User("one"), ChatMessage::User("two")],
            opts
        )
        .is_err()
    );
    assert!(
        chat.prompt(
            &tokenizer,
            &[
                ChatMessage::User("one"),
                ChatMessage::System("instruction"),
                ChatMessage::User("two")
            ],
            opts
        )
        .is_err()
    );
    for marker in [
        "<|im_start|>",
        "<|im_end|>",
        "<|endoftext|>",
        "<think>",
        "</think>",
        "<tool_response>",
        "<|vision_start|>",
    ] {
        let text = format!("a {marker} b");
        assert!(
            chat.prompt(&tokenizer, &[ChatMessage::User(&text)], opts)
                .is_err(),
            "{marker}"
        );
        let history = [
            ChatMessage::User("hi"),
            ChatMessage::Assistant {
                content: "hello",
                reasoning: Some(&text),
            },
            ChatMessage::User("hi"),
        ];
        assert!(chat.prompt(&tokenizer, &history, opts).is_err(), "{marker}");
    }
    assert!(
        chat.prompt(
            &tokenizer,
            &[ChatMessage::User(&"x".repeat(256 * 1024 + 1))],
            opts
        )
        .is_err()
    );
    // A declared tool schema renders into the instruction turn, and a
    // history call and its result render in the pinned dialect.
    let call = r#"[{"name":"get_weather","arguments":"{\"city\":\"Monterey\"}"}]"#;
    let with_tools = chat
        .prompt(
            &tokenizer,
            &[
                ChatMessage::Tools(r#"{"type":"function","function":{"name":"get_weather"}}"#),
                ChatMessage::User("weather?"),
                ChatMessage::AssistantCalls {
                    content: "",
                    calls: call,
                },
                ChatMessage::Tool("sunny"),
            ],
            opts,
        )
        .unwrap();
    for marker in [
        "<tools>",
        "\"name\":\"get_weather\"",
        "<function=get_weather>",
        "<parameter=city>",
        "<tool_response>",
        "sunny",
    ] {
        assert!(with_tools.rendered.contains(marker), "{marker}");
    }
    // The directive is only legal first.
    assert!(
        chat.prompt(
            &tokenizer,
            &[
                ChatMessage::User("hi"),
                ChatMessage::Tools("{}"),
                ChatMessage::User("hi"),
            ],
            opts,
        )
        .is_err()
    );
    if let Some(Metadata::Text(source)) = index.metadata.get_mut("tokenizer.chat_template") {
        source.push(' ');
    }
    assert!(bind_chat(&index).is_err());
}
