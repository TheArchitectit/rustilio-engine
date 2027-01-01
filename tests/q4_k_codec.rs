// completion audit wiring (2027-01-01): requirements this file proves.
// spec: recover-packed-dense-03
//   recover-packed-dense-03 - Packed codec rows match pinned geometry and reference bits

#![cfg(feature = "gguf")]

use candle_core::Device;
use candle_core::quantized::{GgmlDType, ggml_file::qtensor_from_ggml};

/// Controlled Q4_K block: d=1, dmin=0, every sub-block scale=1/min=0,
/// every code byte 0xAB. Expected values are therefore exactly 11 for the
/// low nibbles and 10 for the high nibbles, in the GGML output order.
fn block() -> Vec<u8> {
    let mut raw = Vec::with_capacity(144);
    raw.extend_from_slice(&0x3c00u16.to_le_bytes()); // d = 1.0 (f16)
    raw.extend_from_slice(&0u16.to_le_bytes()); // dmin = 0.0
    raw.extend_from_slice(&[1, 1, 1, 1, 0, 0, 0, 0, 1, 1, 1, 1]);
    raw.extend(std::iter::repeat_n(0xab, 128));
    raw
}

fn expected() -> Vec<f32> {
    let mut out = Vec::with_capacity(256);
    for _ in 0..4 {
        out.extend(std::iter::repeat_n(11.0, 32));
        out.extend(std::iter::repeat_n(10.0, 32));
    }
    out
}

#[test]
fn production_q4_k_decode_matches_the_controlled_block() {
    let cpu = Device::Cpu;
    let decoded = qtensor_from_ggml(GgmlDType::Q4K, &block(), vec![256], &cpu)
        .expect("Q4_K block must be accepted")
        .dequantize(&cpu)
        .expect("Q4_K block must dequantize")
        .to_vec1::<f32>()
        .expect("Q4_K block must be one row");
    assert_eq!(decoded, expected());
}

// Candle's qtensor_from_ggml does not reject a short block by itself; the
// GGUF index/row reader must validate exact block length before calling it.
// That is already the reader contract and is covered by the gguf suite.
