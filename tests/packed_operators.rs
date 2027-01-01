// completion audit wiring (2027-01-01): requirements this file proves.
// spec: recover-packed-dense-03
//   recover-packed-dense-03 - Packed codec rows match pinned geometry and reference bits

// spec: product-efficiency-02, product-efficiency-03
//! Synthetic mixed-quant GGUF with independent GGML Q6_K output bits.
//! No real model, device, product CPU backend or serving path is exercised.
#![cfg(unix)]

use rustilio_engine::artifact::{
    ArtifactAdapter, DType, GgufAdapter, HeldArtifact, IngestError, TensorBinding,
    gguf::{PACKED_OPERATOR_CAPABILITIES, PackedIndex},
    label_artifact,
};
use std::io::Write;
use tempfile::NamedTempFile;

const FIXTURE: &[u8] = include_bytes!("fixtures/packed_operators.gguf");
const ORACLE: &str = include_str!("fixtures/q6k_ggml_oracle.txt");
const PIN: &str = "64d7a291ef1c70b2ded1a5871c31215f7f4e7c0af30cccad33e2e342137adac5";

fn oracle_blocks() -> Vec<([u8; 210], Vec<u32>)> {
    let mut lines = ORACLE
        .lines()
        .filter(|line| line.starts_with("block ") || line.starts_with("bits "));
    let mut blocks = Vec::new();
    while let Some(header) = lines.next() {
        let packed: Vec<u8> = (0..210)
            .map(|index| {
                u8::from_str_radix(
                    &header.split_whitespace().nth(2).unwrap()[index * 2..index * 2 + 2],
                    16,
                )
                .unwrap()
            })
            .collect();
        let bits = lines
            .next()
            .unwrap()
            .split_whitespace()
            .skip(1)
            .map(|word| u32::from_str_radix(word, 16).unwrap())
            .collect::<Vec<_>>();
        assert_eq!(bits.len(), 256);
        blocks.push((packed.try_into().unwrap(), bits));
    }
    assert_eq!(blocks.len(), 3);
    blocks
}

fn opened() -> (NamedTempFile, HeldArtifact, [u8; 32]) {
    let mut file = NamedTempFile::new().unwrap();
    file.write_all(FIXTURE).unwrap();
    let mut held = HeldArtifact::open(file.path()).unwrap();
    let view = GgufAdapter.read(&held).unwrap();
    let digest = held
        .measure_whole_file(&label_artifact(&view, &[]))
        .unwrap();
    assert_eq!(held.identity().digest.hex().as_deref(), Some(PIN));
    (file, held, digest)
}

fn bindings() -> Vec<TensorBinding> {
    vec![
        TensorBinding::new("projection", DType::Q6K, vec![256, 3]),
        TensorBinding::new("bias", DType::F32, vec![2]),
        TensorBinding::new("unsupported", DType::Q4K, vec![256]),
    ]
}

fn admitted(held: &HeldArtifact, pin: [u8; 32]) -> PackedIndex<'_> {
    PackedIndex::admit(held, pin, &bindings()).unwrap()
}

#[test]
fn capability_table_is_per_family_and_declares_fixed_scratch() {
    assert_eq!(PACKED_OPERATOR_CAPABILITIES.len(), 2);
    let f32 = PACKED_OPERATOR_CAPABILITIES[0];
    assert_eq!(f32.dtype(), DType::F32);
    assert_eq!((f32.block_elements(), f32.block_bytes()), (1, 4));
    assert_eq!(f32.scratch_bytes(), 0);
    let q6k = PACKED_OPERATOR_CAPABILITIES[1];
    assert_eq!(q6k.dtype(), DType::Q6K);
    assert_eq!((q6k.block_elements(), q6k.block_bytes()), (256, 210));
    assert_eq!(q6k.scratch_bytes(), 64);
}

#[test]
fn q6k_rows_match_independent_ggml_output_bits_exactly() {
    let (_file, held, pin) = opened();
    let index = admitted(&held, pin);
    let operator = index.operator("projection").unwrap();
    let mut packed = [0_u8; 210];
    let mut output = [f32::NAN; 256];
    let mut scratch = [0xa5_u8; 64];
    for (row, (_, expected)) in oracle_blocks().into_iter().enumerate() {
        output.fill(f32::NAN);
        let before = held.bytes_read();
        operator
            .decode_row(row as u64, &mut packed, &mut output, &mut scratch, 64)
            .unwrap();
        assert_eq!(held.bytes_read() - before, 210);
        let actual = output.map(f32::to_bits).to_vec();
        assert_eq!(actual, expected, "GGML mismatch in Q6_K row {row}");
    }
}

#[test]
fn mixed_f32_and_q6k_calls_keep_dispatch_and_caller_storage_independent() {
    let (_file, held, pin) = opened();
    let index = admitted(&held, pin);
    let projection = index.operator("projection").unwrap();
    let bias = index.operator("bias").unwrap();
    let mut packed = [0_u8; 210];
    let mut output = [0.0_f32; 256];
    let mut scratch = [0_u8; 64];
    let mut f32_bytes = [0_u8; 8];
    let mut f32_output = [0.0_f32; 2];

    bias.decode_row(0, &mut f32_bytes, &mut f32_output, &mut [], 0)
        .unwrap();
    assert_eq!(f32_output.map(f32::to_bits), [0x3fc00000, 0xc0100000]);
    projection
        .decode_row(0, &mut packed, &mut output, &mut scratch, 64)
        .unwrap();
    let first = output;
    bias.decode_row(0, &mut f32_bytes, &mut f32_output, &mut scratch, 64)
        .unwrap();
    assert_eq!(f32_output.map(f32::to_bits), [0x3fc00000, 0xc0100000]);
    projection
        .decode_row(0, &mut packed, &mut output, &mut scratch, 64)
        .unwrap();
    assert_eq!(output, first);
    assert_eq!(index.descriptors(), admitted(&held, pin).descriptors());
}

#[test]
fn unsupported_family_and_every_bad_budget_or_shape_fail_before_weight_reads() {
    let (_file, held, pin) = opened();
    let index = admitted(&held, pin);
    let before = held.bytes_read();
    assert!(matches!(
        index.operator("unsupported"),
        Err(IngestError::UnsupportedDtype { .. })
    ));
    assert!(index.operator("absent").is_err());
    assert_eq!(held.bytes_read(), before);

    let operator = index.operator("projection").unwrap();
    let mut packed = [0_u8; 210];
    let mut output = [f32::NAN; 256];
    let mut scratch = [0_u8; 64];
    assert!(matches!(
        operator.decode_row(0, &mut packed, &mut output, &mut scratch, 63),
        Err(IngestError::BudgetExceeded {
            budget: 63,
            required: 64
        })
    ));
    assert!(matches!(
        operator.decode_row(0, &mut packed, &mut output, &mut scratch[..63], 64),
        Err(IngestError::BudgetExceeded {
            budget: 63,
            required: 64
        })
    ));
    assert!(
        operator
            .decode_row(0, &mut packed[..209], &mut output, &mut scratch, 64)
            .is_err()
    );
    assert!(
        operator
            .decode_row(0, &mut packed, &mut output[..255], &mut scratch, 64)
            .is_err()
    );
    assert!(
        operator
            .decode_row(3, &mut packed, &mut output, &mut scratch, 64)
            .is_err()
    );
    assert_eq!(held.bytes_read(), before);
    assert!(output.iter().all(|value| value.is_nan()));
    assert_eq!(packed, [0; 210]);
}
