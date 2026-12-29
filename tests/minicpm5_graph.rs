#![cfg(feature = "gguf")]

use rustilio_engine::ModelSession;
use rustilio_engine::{
    Cpu, Token, check_parity,
    gguf::Index,
    greedy_id,
    minicpm5_graph::{Identity, PACK_BYTES, PreparedMiniCpm5, VOCAB, verify_identity},
};
use serde::Deserialize;
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
};

#[test]
fn measured_identity_refuses_a_non_pinned_file() {
    // A tiny file measures to its own size and digest, never the pinned one, so
    // require_pinned must refuse it rather than accept the binding.
    let dir = std::env::temp_dir().join(format!("rustilio-minicpm5-id-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("not-the-pack.bin");
    let mut file = File::create(&path).unwrap();
    file.write_all(b"not the pinned publisher GGUF").unwrap();
    drop(file);
    let measured = Identity::measure(&path).unwrap();
    assert_ne!(measured.bytes, PACK_BYTES);
    assert!(measured.require_pinned().is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[derive(Deserialize)]
struct Reference {
    prompt: Vec<Token>,
    tokens: Vec<Token>,
    logits: Vec<f32>,
    atol: f32,
    rtol: f32,
}

/// Only whole reads inside a pinned byte range are legal, so a range-backed
/// copy cannot silently serve a sparse hole as model data.
struct Covered {
    file: File,
    ranges: Vec<(u64, u64)>,
}
impl Seek for Covered {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        self.file.seek(to)
    }
}
impl Read for Covered {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let start = self.file.stream_position()?;
        let end = start + buf.len() as u64;
        if !self.ranges.iter().any(|&(a, b)| a <= start && end <= b) {
            return Err(std::io::Error::other("read outside pinned provider ranges"));
        }
        self.file.read(buf)
    }
}

fn workspace(pack: &Path) -> (Index, PathBuf) {
    let index = Index::inspect(pack).unwrap();
    assert_eq!(index.architecture(), Some("minicpm5_moe"));
    assert_eq!(index.logical_bytes(), PACK_BYTES);
    (index, pack.to_path_buf())
}

#[test]
#[ignore = "requires the pinned 9.1 GB MiniCPM5 publisher pack on the lead host"]
fn real_minicpm5_graph_greedy_is_deterministic_and_matches_reference() {
    let pack = PathBuf::from(std::env::var_os("RUSTILIO_MINICPM5_PACK").expect("pack path"));
    let identity = verify_identity(&pack).expect("pack must match the pinned identity");
    println!("minicpm5 identity {identity:?}");
    let (index, artifact) = workspace(&pack);
    let backend = Cpu;
    let mut source = File::open(&pack).unwrap();
    let model = PreparedMiniCpm5::prepare(&index, &artifact, &mut source, &backend, 64)
        .expect("graph must bind");

    // A pinned token-id prompt: no tokenizer is needed to gate the graph itself.
    let prompt: Vec<Token> = vec![0, 13, 902, 4_242];
    let first = model.generate(&prompt, 8).expect("greedy run");
    let second = model.generate(&prompt, 8).expect("greedy run");
    assert_eq!(first, second, "greedy stream must be deterministic");
    println!(
        "minicpm5 greedy tokens {:?} stop {:?}",
        first.tokens, first.stop
    );

    // Teacher-forced logits at the final prompt position must be finite and full.
    let mut session = model.start_session().unwrap();
    let logits = session.prefill(&prompt).unwrap();
    assert_eq!(logits.len(), VOCAB as usize);
    assert!(logits.iter().all(|v| v.is_finite()));
    let best = greedy_id(&logits, VOCAB).unwrap();
    println!("minicpm5 first greedy id {best}");

    // Optional independent reference, exactly the oracle.json style: when the
    // lead supplies one, the token stream and teacher-forced logits must agree.
    let Some(reference_path) = std::env::var_os("RUSTILIO_MINICPM5_GRAPH_REFERENCE") else {
        println!("minicpm5 graph reference NOT_RUN: no RUSTILIO_MINICPM5_GRAPH_REFERENCE");
        return;
    };
    let reference: Reference =
        serde_json::from_reader(File::open(reference_path).unwrap()).unwrap();
    assert_eq!(prompt, reference.prompt, "reference prompt mismatch");
    assert_eq!(
        first.tokens, reference.tokens,
        "greedy token stream mismatch"
    );
    let error = check_parity(&reference.logits, &logits, reference.atol, reference.rtol)
        .expect("teacher-forced logits within the declared tolerance");
    println!("minicpm5 teacher-forced logits max error {error:e}");
}

/// Sparse-hole guard: the range-backed reader refuses a read outside its cover.
#[test]
fn covered_reader_refuses_reads_outside_pinned_ranges() {
    let dir = std::env::temp_dir().join(format!("rustilio-minicpm5-cover-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("pack.bin");
    std::fs::write(&path, b"0123456789abcdef").unwrap();
    let mut reader = Covered {
        file: File::open(&path).unwrap(),
        ranges: vec![(4, 8)],
    };
    let mut hole = [0u8; 4];
    reader.seek(SeekFrom::Start(0)).unwrap();
    assert!(reader.read_exact(&mut hole).is_err());
    reader.seek(SeekFrom::Start(4)).unwrap();
    reader.read_exact(&mut hole).unwrap();
    assert_eq!(&hole, b"4567");
    std::fs::remove_dir_all(&dir).unwrap();
}
