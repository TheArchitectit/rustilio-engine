//! Queue item 37 — layer-0 real FFN slice gate, data-gated.
//!
//! The gate has two halves and they are proven differently:
//!
//! - **Without a range set it refuses to run.** `RUSTILIO_DENSE_FFN_SLICE` names
//!   a directory holding `manifest.tsv` (exact ranges), the pinned activation and
//!   the pinned oracle. No environment variable, an empty one, a pack of the
//!   wrong length, a byte that disagrees with its SHA-256, or a manifest whose
//!   geometry disagrees with itself all fail closed, and the real run reports
//!   `NOT_RUN` with the blocker named.
//! - **With a range set the arithmetic is the pinned operator's.** The streamed
//!   pass in `tests/support/dense_slice.rs` is compared bitwise (`f32::to_bits`)
//!   against `ffn_shard::Ffn::forward` on the same decoded weights, for `f32` and
//!   `q8_0` packs, and against an independent FP64 pass for the down projection.
//!   The real-data half compares against an oracle produced outside this
//!   repository, which is why it cannot be satisfied by construction here.
//!
//! Everything in this file runs on synthetic packs built in a temporary
//! directory. No real pack, no model file, no device, no driver, no weight
//! download, no `.devgate/` scanner.

#![cfg(feature = "gguf")]

#[path = "support/dense_slice.rs"]
mod slice;

use rustilio_engine::dense_text::Target;
use rustilio_engine::ffn_shard::{BANK, Ffn};
use rustilio_engine::quant_codecs::decode_q4_k;
use rustilio_engine::{Matrix, check_parity};
use sha2::{Digest, Sha256};
use slice::{
    Codec, Manifest, Pack, Slice, forward, load_activation, load_oracle, read_rows, root_from_env,
};
use std::ffi::OsString;
use std::fs;
use std::path::Path;

/// Hidden width of the synthetic FFN. 32 so one Q8_0 block is one row.
const HIDDEN: usize = 32;
/// Intermediate width: two banks, so the whole-bank rule is satisfied and the
/// down projection still sums over more than one block.
const INTERMEDIATE: usize = 2 * BANK;
/// Accepted absolute error against the externally produced oracle. Wider than a
/// bitwise comparison on purpose: the reference is a different implementation
/// (accumulating in f64, or in a different order), and the down projection sums
/// 17,408 terms per output on a real range.
const ORACLE_ATOL: f32 = 1e-4;
/// Accepted relative error against the externally produced oracle.
const ORACLE_RTOL: f32 = 1e-4;

/// xorshift64* with a fixed seed; no `rand` dependency and no host entropy, so
/// two runs on two hosts see the same tensors.
struct Lcg(u64);

impl Lcg {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn unit(&mut self) -> f32 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        let bits = self.0.wrapping_mul(0x2545_f491_4f6c_dd1d);
        ((bits >> 40) as f32 / (1u32 << 24) as f32) - 0.5
    }

    fn fill(&mut self, len: usize, scale: f32) -> Vec<f32> {
        (0..len).map(|_| self.unit() * scale).collect()
    }
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// Encode f32 values with a codec. `q8_0` goes through a real symmetric block
/// scale, so the decoded values differ slightly from the input on purpose: the
/// test compares against what the pack actually decodes to, not against what was
/// encoded.
fn encode(codec: Codec, values: &[f32]) -> Vec<u8> {
    match codec {
        Codec::F32 => values.iter().flat_map(|v| v.to_le_bytes()).collect(),
        Codec::Q8_0 => {
            let mut out = Vec::new();
            for block in values.chunks_exact(32) {
                let max = block.iter().fold(0.0f32, |m, v| m.max(v.abs()));
                let scale = max / 127.0;
                let inverse = if scale == 0.0 { 0.0 } else { 1.0 / scale };
                out.extend(half::f16::from_f32(scale).to_bits().to_le_bytes());
                out.extend(
                    block
                        .iter()
                        .map(|v| (v * inverse).round().clamp(-127.0, 127.0) as i8 as u8),
                );
            }
            out
        }
        other => panic!("{} has no synthetic encoder", other.name()),
    }
}

/// One synthetic range root: pack, activation, dummy oracle and manifest.
struct Fixture {
    root: tempfile::TempDir,
    manifest: Manifest,
}

impl Fixture {
    fn path(&self) -> &Path {
        self.root.path()
    }

    fn build(codec: Codec, seed: u64) -> Self {
        let mut rng = Lcg::new(seed);
        let gate = encode(codec, &rng.fill(INTERMEDIATE * HIDDEN, 0.5));
        let up = encode(codec, &rng.fill(INTERMEDIATE * HIDDEN, 0.5));
        let down = encode(codec, &rng.fill(HIDDEN * INTERMEDIATE, 0.5));
        let activation = rng.fill(HIDDEN, 1.0);
        let activation_bytes: Vec<u8> = activation.iter().flat_map(|v| v.to_le_bytes()).collect();
        // A leading pad proves the manifest's absolute offsets are used.
        let mut pack = vec![0xaa_u8; 64];
        let gate_offset = pack.len() as u64;
        pack.extend(&gate);
        let up_offset = pack.len() as u64;
        pack.extend(&up);
        let down_offset = pack.len() as u64;
        pack.extend(&down);
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("pack.bin"), &pack).unwrap();
        fs::write(root.path().join("activation.f32"), &activation_bytes).unwrap();
        fs::write(root.path().join("oracle.json"), b"{}").unwrap();
        let text = manifest_text(
            codec,
            &Layout {
                pack_bytes: pack.len() as u64,
                gate: (gate_offset, gate),
                up: (up_offset, up),
                down: (down_offset, down),
                activation: activation_bytes.clone(),
            },
        );
        fs::write(root.path().join("manifest.tsv"), &text).unwrap();
        let manifest = Manifest::parse(&text).expect("synthetic manifest parses");
        Self { root, manifest }
    }

    /// Replace the oracle and re-pin its digest in `manifest.tsv`, which is what
    /// an owner does when the reference is regenerated.
    fn set_oracle(&mut self, bytes: &[u8]) {
        fs::write(self.path().join("oracle.json"), bytes).unwrap();
        let text = fs::read_to_string(self.path().join("manifest.tsv")).unwrap();
        let text = with_line(&text, "oracle", &format!("oracle.json\t{}", digest(bytes)));
        fs::write(self.path().join("manifest.tsv"), &text).unwrap();
        self.manifest = Manifest::parse(&text).expect("re-pinned manifest parses");
    }
}

/// The manifest for the synthetic shape, with every field spelled out. Row
/// lengths are not taken from [`Codec::row_bytes`] here: the numbers are pinned
/// literally so the test cannot inherit a geometry bug from the code it checks.
fn manifest_text(codec: Codec, layout: &Layout) -> String {
    let (name, gate_row, down_row) = match codec {
        Codec::F32 => ("f32", HIDDEN * 4, INTERMEDIATE * 4),
        Codec::Q8_0 => ("q8_0", 34, INTERMEDIATE / 32 * 34),
        other => panic!("{} has no pinned geometry", other.name()),
    };
    format!(
        "{header}\n\
         target\tqwen3.8-27b\n\
         layer\t0\n\
         pack\tpack.bin\t{pack_bytes}\n\
         activation\tactivation.f32\t{activation_digest}\n\
         gate\tblk.0.ffn_gate.weight\t{name}\t{INTERMEDIATE}\t{HIDDEN}\t0\t{INTERMEDIATE}\t{gate_offset}\t{gate_bytes}\t{gate_digest}\n\
         up\tblk.0.ffn_up.weight\t{name}\t{INTERMEDIATE}\t{HIDDEN}\t0\t{INTERMEDIATE}\t{up_offset}\t{up_bytes}\t{up_digest}\n\
         down\tblk.0.ffn_down.weight\t{name}\t{HIDDEN}\t{INTERMEDIATE}\t0\t{HIDDEN}\t{down_offset}\t{down_bytes}\t{down_digest}\n\
         oracle\toracle.json\t{oracle_digest}\n",
        header = slice::HEADER,
        pack_bytes = layout.pack_bytes,
        gate_offset = layout.gate.0,
        up_offset = layout.up.0,
        down_offset = layout.down.0,
        gate_bytes = gate_row * INTERMEDIATE,
        up_bytes = gate_row * INTERMEDIATE,
        down_bytes = down_row * HIDDEN,
        activation_digest = digest(&layout.activation),
        gate_digest = digest(&layout.gate.1),
        up_digest = digest(&layout.up.1),
        down_digest = digest(&layout.down.1),
        oracle_digest = digest(b"{}"),
    )
}

/// Byte placement of the synthetic pack: offsets and payloads per tensor.
struct Layout {
    pack_bytes: u64,
    gate: (u64, Vec<u8>),
    up: (u64, Vec<u8>),
    down: (u64, Vec<u8>),
    activation: Vec<u8>,
}

/// A syntactically valid but arbitrary digest, so a negative case reaches the
/// rule it is about instead of failing the digest format first.
const PIN: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// Replace the payload of one manifest line, keeping its key.
fn with_line(text: &str, key: &str, payload: &str) -> String {
    let payload = payload.replace("@PIN@", PIN);
    let mut out = String::new();
    for line in text.lines() {
        let cells: Vec<&str> = line.split('\t').collect();
        if cells[0] == key {
            out.push_str(key);
            out.push('\t');
            out.push_str(&payload);
        } else {
            out.push_str(line);
        }
        out.push('\n');
    }
    out
}

fn expect_rejected(text: &str, needle: &str) {
    match Manifest::parse(text) {
        Ok(_) => panic!("manifest was accepted, expected an error containing {needle:?}"),
        Err(error) => assert!(
            error.contains(needle),
            "error {error:?} does not mention {needle:?}"
        ),
    }
}

/// FP64 reference over the same decoded f32 weights, accumulated in ascending
/// order on both axes.
fn fp64_forward(gate: &[f32], up: &[f32], down: &[f32], x: &[f32]) -> Vec<f64> {
    let mut act = vec![0.0f64; INTERMEDIATE];
    for i in 0..INTERMEDIATE {
        let row = &gate[i * HIDDEN..(i + 1) * HIDDEN];
        let gate_dot: f64 = row
            .iter()
            .zip(x)
            .map(|(w, v)| f64::from(*w) * f64::from(*v))
            .sum();
        let row = &up[i * HIDDEN..(i + 1) * HIDDEN];
        let up_dot: f64 = row
            .iter()
            .zip(x)
            .map(|(w, v)| f64::from(*w) * f64::from(*v))
            .sum();
        act[i] = gate_dot / (1.0 + (-gate_dot).exp()) * up_dot;
    }
    (0..HIDDEN)
        .map(|o| {
            down[o * INTERMEDIATE..(o + 1) * INTERMEDIATE]
                .iter()
                .zip(&act)
                .map(|(w, a)| f64::from(*w) * a)
                .sum()
        })
        .collect()
}

fn relative_l2(expected: &[f64], actual: &[f32]) -> f64 {
    let mut error = 0.0f64;
    let mut norm = 0.0f64;
    for (expected, actual) in expected.iter().zip(actual) {
        let delta = expected - f64::from(*actual);
        error += delta * delta;
        norm += expected * expected;
    }
    (error / norm.max(f64::MIN_POSITIVE)).sqrt()
}

#[test]
fn manifest_rejects_malformed_text() {
    let base = Fixture::build(Codec::F32, 1);
    let zero_matrix = vec![0u8; HIDDEN * 4 * INTERMEDIATE];
    let gate_offset = 64;
    let up_offset = gate_offset + zero_matrix.len() as u64;
    let down_offset = up_offset + zero_matrix.len() as u64;
    let text = manifest_text(
        Codec::F32,
        &Layout {
            pack_bytes: base.manifest.pack_bytes,
            gate: (gate_offset, zero_matrix.clone()),
            up: (up_offset, zero_matrix.clone()),
            down: (down_offset, zero_matrix),
            activation: vec![0u8; HIDDEN * 4],
        },
    );
    // The baseline must parse, or every case below would pass vacuously.
    Manifest::parse(&text).expect("baseline synthetic manifest parses");

    expect_rejected("", "manifest is empty");
    expect_rejected("# rustilio-dense-ffn-slice v0\n", "first line must be");
    expect_rejected(slice::HEADER, "needs 8 data lines");
    expect_rejected(&format!("{text}layer\t0\n"), "needs 8 data lines");
    expect_rejected(&text.replace("layer\t0", "layer\t1"), "layer must be 0");
    expect_rejected(
        &text.replace("target\tqwen3.8-27b", "target\tqwen3.6-27b"),
        "unknown target",
    );
    expect_rejected(
        &text.replace("target\tqwen3.8-27b", "target\tMuse-Glimmer-1.5-30B"),
        "unknown target",
    );
    expect_rejected(
        &with_line(
            &text,
            "gate",
            "blk.0.ffn_gate.weight\tiq2_xs\t512\t32\t0\t512\t64\t65536\t@PIN@",
        ),
        "unsupported codec iq2_xs",
    );
    expect_rejected(
        &with_line(
            &text,
            "gate",
            "blk.0.ffn_gate.weight\tq8_0\t512\t30\t0\t256\t64\t65536\t@PIN@",
        ),
        "not a whole number of 32-value q8_0 blocks",
    );
    expect_rejected(
        &with_line(&text, "pack", "pack.bin\t0"),
        "pack length must be nonzero",
    );
    expect_rejected(
        &with_line(&text, "pack", "pack.bin\t1024"),
        "past the pinned pack length",
    );
    expect_rejected(
        &with_line(&text, "pack", "/tmp/pack.bin\t196672"),
        "must be relative",
    );
    expect_rejected(
        &with_line(&text, "pack", "../pack.bin\t196672"),
        "must not escape",
    );
    // 512 rows is exactly two banks; 200 rows is neither a whole bank nor a
    // multiple of one, and stays clear of the up range so this is the rule that
    // fails first.
    expect_rejected(
        &with_line(
            &text,
            "gate",
            "blk.0.ffn_gate.weight\tf32\t512\t32\t0\t200\t64\t25600\t@PIN@",
        ),
        "whole number of 256-value banks",
    );
    // nbytes must equal the byte length the codec geometry implies.
    expect_rejected(
        &with_line(
            &text,
            "gate",
            "blk.0.ffn_gate.weight\tf32\t512\t32\t0\t512\t64\t65535\t@PIN@",
        ),
        "codec geometry implies",
    );
    // gate and up must cover the same intermediate rows.
    expect_rejected(
        &with_line(
            &text,
            "up",
            "blk.0.ffn_up.weight\tf32\t512\t32\t256\t256\t65600\t32768\t@PIN@",
        ),
        "must cover the same intermediate rows",
    );
    expect_rejected(
        &with_line(
            &text,
            "gate",
            "blk.0.ffn_gate.weight\tf32\t512\t32\t0\t512\t131136\t65536\t@PIN@",
        ),
        "byte ranges overlap",
    );
    expect_rejected(
        &with_line(
            &text,
            "gate",
            "blk.0.ffn_up.weight\tf32\t512\t32\t0\t512\t64\t65536\t@PIN@",
        ),
        "three distinct tensors",
    );
    expect_rejected(
        &with_line(
            &text,
            "gate",
            "blk.0.ffn_gate.weight\tf32\t512\t32\t0\t512\t64\t65536\tABC",
        ),
        "not 64 lowercase hex",
    );
    expect_rejected(&text.replace('\n', "\r\n"), "LF line endings");
}

#[test]
fn manifest_shape_is_checked_against_the_pinned_target_table() {
    let fixture = Fixture::build(Codec::F32, 2);
    let error = fixture
        .manifest
        .check_target(Target::Qwen)
        .expect_err("synthetic shape is not Qwen");
    assert!(
        error.contains("gate/up must be intermediate x hidden"),
        "{error}"
    );
    assert_eq!(fixture.manifest.shape(), (HIDDEN, INTERMEDIATE));

    // The real Qwen geometry is accepted for Qwen and refused for Glimmer.
    let real = real_manifest();
    let manifest = Manifest::parse(&real).expect("real Qwen geometry parses");
    manifest
        .check_target(Target::Qwen)
        .expect("real Qwen geometry matches the pinned table");
    let error = manifest
        .check_target(Target::Glimmer)
        .expect_err("Qwen geometry is not Glimmer");
    assert!(
        error.contains("manifest targets qwen3.8-27b, not"),
        "{error}"
    );
    assert_eq!(manifest.shape(), (5120, 17408));

    // down must cover every hidden row, and must be hidden x intermediate.
    expect_rejected(
        &with_line(
            &real,
            "down",
            "blk.0.ffn_down.weight\tq4_k\t5120\t17408\t0\t256\t1476000\t2506752\t@PIN@",
        ),
        "down must cover every hidden row",
    );
    expect_rejected(
        &with_line(
            &real,
            "down",
            "blk.0.ffn_down.weight\tq4_k\t17408\t5120\t0\t256\t1476000\t737280\t@PIN@",
        ),
        "down must be hidden x intermediate",
    );
}

/// The pinned Qwen layer-0 FFN geometry: 17,408 intermediate rows of 5,120
/// hidden values for gate/up, and 5,120 hidden rows of 17,408 values for down.
/// A Q4_K row of 5,120 values is 20 blocks of 144 bytes (2,880 B); a Q4_K row of
/// 17,408 values is 68 blocks (9,792 B).
fn real_manifest() -> String {
    format!(
        "{header}\n\
         target\tqwen3.8-27b\n\
         layer\t0\n\
         pack\tpack.bin\t100000000\n\
         activation\tactivation.f32\t{digest}\n\
         gate\tblk.0.ffn_gate.weight\tq4_k\t17408\t5120\t0\t256\t64\t737280\t{digest}\n\
         up\tblk.0.ffn_up.weight\tq4_k\t17408\t5120\t0\t256\t738000\t737280\t{digest}\n\
         down\tblk.0.ffn_down.weight\tq4_k\t5120\t17408\t0\t5120\t1476000\t50135040\t{digest}\n\
         oracle\toracle.json\t{digest}\n",
        header = slice::HEADER,
        digest = digest(b"x"),
    )
}

#[test]
fn codec_rows_decode_the_ggml_layout() {
    // Q8_0: one 34-byte block, scale 0.5, codes -16..15 in order.
    let codes: Vec<i8> = (-16..16).collect();
    let mut block = Vec::with_capacity(34);
    block.extend(half::f16::from_f32(0.5).to_bits().to_le_bytes());
    block.extend(codes.iter().map(|&q| q as u8));
    let decoded = Codec::Q8_0.decode_row(&block, 32).unwrap();
    for (value, code) in decoded.iter().zip(&codes) {
        assert_eq!(*value, 0.5 * f32::from(*code));
    }

    // Q4_K: d = 1, dmin = 0, every scale byte 0x11, every code nibble 1. The
    // twelve packed six-bit scales give sub-block scales 17, 17, 17, 17, 1, 1,
    // 1, 1 (get_scale_min_k4), so the first 128 values are 17 and the rest 1.
    let mut block = Vec::with_capacity(144);
    block.extend(half::f16::from_f32(1.0).to_bits().to_le_bytes());
    block.extend(half::f16::from_f32(0.0).to_bits().to_le_bytes());
    block.extend([0x11_u8; 12]);
    block.extend([0x11_u8; 128]);
    let decoded = Codec::Q4K.decode_row(&block, 256).unwrap();
    assert!(decoded[..128].iter().all(|value| *value == 17.0));
    assert!(decoded[128..].iter().all(|value| *value == 1.0));
    // The row decoder is the item 32 decoder, block for block.
    assert_eq!(decoded, decode_q4_k(&block).unwrap());

    // Q2_0: d = 0.5, every 2-bit code cycling 0, 1, 2, 3, so values cycle
    // -0.5, 0, 0.5, 1 (x = (q - 1) * d).
    let mut block = Vec::with_capacity(18);
    block.extend(half::f16::from_f32(0.5).to_bits().to_le_bytes());
    block.extend([0xe4_u8; 16]);
    let decoded = Codec::Q2_0.decode_row(&block, 64).unwrap();
    for (index, value) in decoded.iter().enumerate() {
        let expected = (index % 4) as f32 * 0.5 - 0.5;
        assert_eq!(*value, expected, "q2_0 value {index}");
    }

    // A wrong row length is refused, not padded.
    assert!(Codec::Q8_0.decode_row(&[0; 33], 32).is_err());
    assert!(
        Codec::parse("q5_k")
            .unwrap_err()
            .contains("unsupported codec")
    );
}

#[test]
fn streamed_pass_is_bitwise_the_pinned_shard_operator() {
    let mut measured = Vec::new();
    for (codec, seed) in [(Codec::F32, 0x5eed), (Codec::Q8_0, 0xbeef)] {
        let fixture = Fixture::build(codec, seed);
        let manifest = &fixture.manifest;
        let mut pack = Pack::open(fixture.path(), manifest).unwrap();
        for slice in [&manifest.gate, &manifest.up, &manifest.down] {
            pack.verify(slice).expect("synthetic range verifies");
        }
        let x = load_activation(fixture.path(), manifest).unwrap();
        assert_eq!(x.len(), HIDDEN);
        let streamed = forward(&mut pack, manifest, &x).unwrap();
        assert_eq!(streamed.gate.len(), INTERMEDIATE);
        assert_eq!(streamed.out.len(), HIDDEN);

        // The same decoded weights through the pinned operator.
        let gate = read_rows(&mut pack, &manifest.gate, 0, manifest.gate.count).unwrap();
        let up = read_rows(&mut pack, &manifest.up, 0, manifest.up.count).unwrap();
        let down = read_rows(&mut pack, &manifest.down, 0, manifest.down.count).unwrap();
        let operator = Ffn::new(
            Matrix::new(INTERMEDIATE as u32, HIDDEN as u32, &gate).unwrap(),
            Matrix::new(INTERMEDIATE as u32, HIDDEN as u32, &up).unwrap(),
            Matrix::new(HIDDEN as u32, INTERMEDIATE as u32, &down).unwrap(),
        )
        .unwrap();
        let whole = operator.forward(&x, 1, BANK).unwrap();
        for (stage, expected, actual) in [
            ("gate", &whole.gate, &streamed.gate),
            ("up", &whole.up, &streamed.up),
            ("act", &whole.act, &streamed.act),
            ("out", &whole.out, &streamed.out),
        ] {
            assert_eq!(expected.len(), actual.len(), "{stage} length");
            for (index, (expected, actual)) in expected.iter().zip(actual).enumerate() {
                assert_eq!(
                    expected.to_bits(),
                    actual.to_bits(),
                    "{} {stage} value {index}: {expected} vs {actual}",
                    codec.name()
                );
            }
        }

        // Independent FP64 pass over the same decoded f32 weights: the streamed
        // f32 result may drift, and the drift is reported, not assumed.
        let reference = fp64_forward(&gate, &up, &down, &x);
        let error = relative_l2(&reference, &streamed.out);
        assert!(
            error < 1e-5,
            "{} down drift {error:e} against FP64 is too large",
            codec.name()
        );
        measured.push(format!("{}: {error:e}", codec.name()));
    }
    println!(
        "streamed vs FP64 relative L2 down drift {}",
        measured.join(", ")
    );
}

#[test]
fn reader_fails_closed_when_the_pack_does_not_match() {
    let fixture = Fixture::build(Codec::F32, 3);
    let manifest = &fixture.manifest;
    let original = fs::read(fixture.path().join("pack.bin")).unwrap();

    // One flipped byte inside the gate range.
    let mut corrupted = original.clone();
    corrupted[manifest.gate.offset as usize + 1] ^= 0x40;
    let path = fixture.path().join("pack.bin");
    fs::write(&path, &corrupted).unwrap();
    let mut pack = Pack::open(fixture.path(), manifest).unwrap();
    let error = pack
        .verify(&manifest.gate)
        .expect_err("a flipped byte must fail the pin");
    assert!(
        error.contains("does not match the pinned SHA-256"),
        "{error}"
    );
    // The up range is untouched and still verifies in the same corrupted file.
    pack.verify(&manifest.up).unwrap();

    // A truncated pack is refused at open, before any read.
    fs::write(&path, &original[..original.len() - 16]).unwrap();
    let error = Pack::open(fixture.path(), manifest).expect_err("a short pack must not open");
    assert!(error.contains("manifest pins"), "{error}");

    // A read past the pinned rows is refused.
    fs::write(&path, &original).unwrap();
    let mut pack = Pack::open(fixture.path(), manifest).unwrap();
    let error = read_rows(&mut pack, &manifest.gate, 0, INTERMEDIATE + 1)
        .expect_err("a row past the slice must not decode");
    assert!(error.contains("leave the 512 pinned rows"), "{error}");
    // And a row read from the wrong codec geometry is refused, not guessed.
    // A column count that disagrees with the pinned row length is refused.
    let bogus = Slice {
        cols: HIDDEN + 1,
        ..manifest.gate.clone()
    };
    let error = read_rows(&mut pack, &bogus, 0, 1).expect_err("a bad column count must not decode");
    assert!(error.contains("needs 132 bytes, got 128"), "{error}");
    // And a block codec refuses a column count that is not a whole block.
    assert!(Codec::Q8_0.row_bytes(30).is_err());
}

#[test]
fn oracle_comparison_accepts_a_match_and_refuses_a_mismatch() {
    let mut fixture = Fixture::build(Codec::F32, 5);
    let manifest = &fixture.manifest;
    let mut pack = Pack::open(fixture.path(), manifest).unwrap();
    for range in [&manifest.gate, &manifest.up, &manifest.down] {
        pack.verify(range).unwrap();
    }
    let x = load_activation(fixture.path(), manifest).unwrap();
    let streamed = forward(&mut pack, manifest, &x).unwrap();
    let gate = read_rows(&mut pack, &manifest.gate, 0, manifest.gate.count).unwrap();
    let up = read_rows(&mut pack, &manifest.up, 0, manifest.up.count).unwrap();
    let down = read_rows(&mut pack, &manifest.down, 0, manifest.down.count).unwrap();
    let reference = fp64_forward(&gate, &up, &down, &x);
    let out: Vec<f32> = reference.iter().map(|v| *v as f32).collect();

    // An oracle that matches passes at the real-run tolerance.
    let matching = serde_json::json!({
        "gate": streamed.gate,
        "up": streamed.up,
        "act": streamed.act,
        "out": out,
    })
    .to_string();
    fixture.set_oracle(matching.as_bytes());
    let oracle = load_oracle(fixture.path(), &fixture.manifest).unwrap();
    for (stage, expected, actual) in [
        ("gate", &oracle.gate, &streamed.gate),
        ("up", &oracle.up, &streamed.up),
        ("act", &oracle.act, &streamed.act),
        ("out", &oracle.out, &streamed.out),
    ] {
        check_parity(expected, actual, ORACLE_ATOL, ORACLE_RTOL)
            .unwrap_or_else(|e| panic!("{stage} should match: {e}"));
    }

    // One perturbed output value is a failure, not a rounding detail.
    let mut tampered = oracle.clone();
    tampered.out[0] += 1.0;
    let error = check_parity(&tampered.out, &streamed.out, ORACLE_ATOL, ORACLE_RTOL)
        .expect_err("a perturbed oracle must fail parity");
    assert!(
        error.to_string().contains("parity failed at index 0"),
        "{error}"
    );
    // A short oracle is refused before any comparison.
    let mut short = oracle.clone();
    short.out.pop();
    assert!(check_parity(&short.out, &streamed.out, ORACLE_ATOL, ORACLE_RTOL).is_err());

    // An oracle rewritten without re-pinning its digest is refused.
    fs::write(fixture.path().join("oracle.json"), b"{}").unwrap();
    let error = load_oracle(fixture.path(), &fixture.manifest)
        .expect_err("an unpinned oracle must not load");
    assert!(error.contains("pinned SHA-256"), "{error}");
}

#[test]
fn gate_reports_not_run_without_a_range_root() {
    let error = root_from_env(None).expect_err("unset variable is NOT_RUN");
    assert!(error.starts_with("NOT_RUN: RUSTILIO_DENSE_FFN_SLICE is not set"));
    let error = root_from_env(Some(OsString::from(""))).expect_err("empty variable is NOT_RUN");
    assert!(error.contains("is empty"));
    assert_eq!(
        root_from_env(Some(OsString::from("/ranges"))).unwrap(),
        Path::new("/ranges")
    );
    // An oracle that does not parse is an error, not an empty comparison.
    let fixture = Fixture::build(Codec::F32, 4);
    let error = load_oracle(fixture.path(), &fixture.manifest)
        .expect_err("an empty JSON object must not parse as an oracle");
    assert!(error.contains("oracle JSON"), "{error}");
}

#[test]
#[ignore = "requires a supplied pack, exact layer-0 FFN ranges and an externally produced oracle"]
fn real_dense_layer_zero_ffn_slice_matches_the_supplied_oracle() {
    let root = root_from_env(std::env::var_os(slice::ENV)).expect("range root");
    let text = fs::read_to_string(root.join("manifest.tsv")).expect("manifest.tsv");
    let manifest = Manifest::parse(&text).expect("range manifest");
    let target = Target::from_name(&manifest.target).expect("pinned target name");
    manifest
        .check_target(target)
        .expect("pinned target geometry");
    let mut pack = Pack::open(&root, &manifest).expect("pinned pack");
    for range in [&manifest.gate, &manifest.up, &manifest.down] {
        pack.verify(range).expect("pinned range");
    }
    let x = load_activation(&root, &manifest).expect("pinned activation");
    let streamed = forward(&mut pack, &manifest, &x).expect("layer-0 FFN pass");
    let oracle = load_oracle(&root, &manifest).expect("pinned oracle");
    for (stage, expected, actual) in [
        ("gate", &oracle.gate, &streamed.gate),
        ("up", &oracle.up, &streamed.up),
        ("act", &oracle.act, &streamed.act),
        ("out", &oracle.out, &streamed.out),
    ] {
        assert_eq!(expected.len(), actual.len(), "{stage} length");
        let max = check_parity(expected, actual, ORACLE_ATOL, ORACLE_RTOL)
            .unwrap_or_else(|e| panic!("{stage}: {e}"));
        println!("{stage} absolute max {max:e}");
    }
    assert_eq!(streamed.out.len(), target.hidden());
    println!(
        "layer-0 FFN slice: rows {}..{} of {} intermediate, {} hidden, target {} @ {}",
        manifest.gate.first,
        manifest.gate.end(),
        manifest.gate.rows,
        streamed.out.len(),
        target.name(),
        target.revision()
    );
}
