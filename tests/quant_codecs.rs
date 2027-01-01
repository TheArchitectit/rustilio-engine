// completion audit wiring (2027-01-01): requirements this file proves.
// spec: recover-packed-dense-03, recover-packed-dense-04, recover-packed-dense-05
//   recover-packed-dense-03 - Packed codec rows match pinned geometry and reference bits
//   recover-packed-dense-04 - A replay row must match the declared tensor length
//   recover-packed-dense-05 - IQ and K-quant replay preserves tables and scales

//! Bounded scalar decoder checks for queue item 21.
//!
//! Every expectation below is derived from the pinned GGML reference
//! (`ggml/src/ggml-common.h` layouts, `dequantize_row_*` loops in
//! `ggml/src/ggml-quants.c`), not from the prototype's own output. The two
//! K-quant cases are additionally cross-checked against Candle's independent
//! GGML port. No model file is opened and no device is used.

use rustilio_engine::quant_codecs::{
    IQ1_M_BLOCK_BYTES, IQ1_S_BLOCK_BYTES, IQ2_XS_BLOCK_BYTES, Q2_0_BLOCK_BYTES, Q2_K_BLOCK_BYTES,
    Q3_K_BLOCK_BYTES, QK_K, decode_q2_0, decode_q2_k, decode_q3_k, iq1_m_groups, iq1_s_groups,
    iq2_xs_groups, unpack_q3_k_scales,
};

/// `f16` for exactly 1.0.
const ONE: [u8; 2] = 0x3c00u16.to_le_bytes();
/// `f16` for exactly 0.5.
const HALF: [u8; 2] = 0x3800u16.to_le_bytes();

fn block(len: usize) -> Vec<u8> {
    vec![0u8; len]
}

#[test]
fn block_geometry_matches_the_pinned_layouts() {
    // ggml-common.h: 18 / 84 / 110 / 74 / 50 / 56 bytes.
    assert_eq!(Q2_0_BLOCK_BYTES, 18);
    assert_eq!(Q2_K_BLOCK_BYTES, 84);
    assert_eq!(Q3_K_BLOCK_BYTES, 110);
    assert_eq!(IQ2_XS_BLOCK_BYTES, 74);
    assert_eq!(IQ1_S_BLOCK_BYTES, 50);
    assert_eq!(IQ1_M_BLOCK_BYTES, 56);
    assert_eq!(QK_K, 256);
}

#[test]
fn decoders_reject_a_short_block() {
    for result in [
        decode_q2_0(&block(Q2_0_BLOCK_BYTES - 1)).map(|_| ()),
        decode_q2_k(&block(Q2_K_BLOCK_BYTES - 1)).map(|_| ()),
        decode_q3_k(&block(Q3_K_BLOCK_BYTES - 1)).map(|_| ()),
    ] {
        assert!(result.is_err(), "a short block must not decode");
    }
    assert!(iq2_xs_groups(&block(IQ2_XS_BLOCK_BYTES - 1)).is_err());
    assert!(iq1_s_groups(&block(IQ1_S_BLOCK_BYTES - 1)).is_err());
    assert!(iq1_m_groups(&block(IQ1_M_BLOCK_BYTES - 1)).is_err());
}

/// Q2_0 maps the four 2-bit codes onto -1, 0, +1, +2 before the block scale.
/// With `d = 2` and every code byte `0xE4` (00, 01, 10, 11 low to high) the
/// block is exactly [-2, 0, 2, 4] repeated.
#[test]
fn q2_0_maps_the_four_codes_onto_minus_one_through_two() {
    let mut raw = block(Q2_0_BLOCK_BYTES);
    raw[..2].copy_from_slice(&0x4000u16.to_le_bytes()); // d = 2.0
    raw[2..].fill(0xe4);
    let decoded = decode_q2_0(&raw).expect("Q2_0 block must decode");
    let expected: Vec<f32> = [-2.0, 0.0, 2.0, 4.0].repeat(16);
    assert_eq!(decoded, expected);
}

/// Q2_K: `d = 1`, `dmin = 0.5`, every scale byte `0x21` (scale 1, min 2) and
/// every code byte `0xE4`. Each 2-bit plane therefore lands on 0, 1, 2, 3 and
/// `y = 1 * q - 0.5 * 2`, so each 128-value half is -1 x32, 0 x32, 1 x32, 2 x32.
#[test]
fn q2_k_applies_the_scale_and_min_in_ggml_plane_order() {
    let mut raw = block(Q2_K_BLOCK_BYTES);
    raw[..16].fill(0x21);
    raw[16..80].fill(0xe4);
    raw[80..82].copy_from_slice(&ONE);
    raw[82..84].copy_from_slice(&HALF);
    let decoded = decode_q2_k(&raw).expect("Q2_K block must decode");
    let mut expected = Vec::with_capacity(QK_K);
    for _ in 0..2 {
        for value in [-1.0, 0.0, 1.0, 2.0] {
            expected.extend(std::iter::repeat_n(value, 32));
        }
    }
    assert_eq!(decoded, expected);
}

/// Q2_K scale indexing: with `dmin = 0`, scales 0..16 in order and every code
/// 3, the i-th 16-value group is exactly `3 * i`.
#[test]
fn q2_k_walks_the_sixteen_sub_block_scales_in_order() {
    let mut raw = block(Q2_K_BLOCK_BYTES);
    raw[80..82].copy_from_slice(&ONE);
    for (index, slot) in raw[..16].iter_mut().enumerate() {
        *slot = index as u8;
    }
    raw[16..80].fill(0xff);
    let decoded = decode_q2_k(&raw).expect("Q2_K block must decode");
    for index in 0..16 {
        let group = &decoded[16 * index..16 * (index + 1)];
        assert!(
            group.iter().all(|&value| value == 3.0 * index as f32),
            "group {index} must be 3 * scale"
        );
    }
}

/// Q3_K: all sixteen six-bit scales are 33, so `d * (33 - 32) = 1`. With every
/// code byte `0xE4` and every high-mask bit set the block is 0, 1, 2, 3 per
/// 2-bit plane; clearing the high mask subtracts the reference `4`.
#[test]
fn q3_k_decodes_scales_and_the_high_mask_term() {
    let mut raw = block(Q3_K_BLOCK_BYTES);
    // scales[0..8] = 0x11 (low nibble 1 for scales 0..16), scales[8..12] = 0xAA
    // (two high bits 0b10 for every scale) => 0x21 = 33.
    raw[96..104].fill(0x11);
    raw[104..108].fill(0xaa);
    raw[108..].copy_from_slice(&ONE);
    raw[32..96].fill(0xe4);

    raw[..32].fill(0xff);
    let high = decode_q3_k(&raw).expect("Q3_K block must decode");
    let mut expected = Vec::with_capacity(QK_K);
    for _ in 0..2 {
        for value in [0.0, 1.0, 2.0, 3.0] {
            expected.extend(std::iter::repeat_n(value, 32));
        }
    }
    assert_eq!(high, expected);

    raw[..32].fill(0x00);
    let low = decode_q3_k(&raw).expect("Q3_K block must decode");
    let expected: Vec<f32> = expected.iter().map(|value| value - 4.0).collect();
    assert_eq!(low, expected);
}

/// The Q3_K scale nibble shuffle, checked against the packing written by
/// `quantize_row_q3_K_impl`: byte `b` of `scales[0..8]` holds the low nibble of
/// scale `b` and of scale `b + 8`; `scales[8..12]` holds the two high bits of
/// scale `4k + b` at bits `2k` of byte `b`.
#[test]
fn q3_k_scale_shuffle_matches_the_documented_packing() {
    // scales = 0..16: every value fits the low nibble alone.
    let mut raw = [0u8; 12];
    for (b, byte) in raw[..8].iter_mut().enumerate() {
        *byte = b as u8 | (((b + 8) as u8) << 4);
    }
    let expected: Vec<i8> = (0..16).collect();
    assert_eq!(unpack_q3_k_scales(&raw).to_vec(), expected);

    // scales = 32..48: low nibbles repeat 0..16, high bits are 0b10 everywhere.
    raw[8..].fill(0xaa);
    let expected: Vec<i8> = (32..48).collect();
    assert_eq!(unpack_q3_k_scales(&raw).to_vec(), expected);
}

/// IQ2_XS: each 16-bit code is a 9-bit grid row plus a 7-bit sign code, and the
/// low/high nibble of `scales[ib32]` selects `d * (0.5 + nibble) * 0.25` for the
/// first and last two of the four groups.
#[test]
fn iq2_xs_splits_grid_sign_and_scale() {
    let mut raw = block(IQ2_XS_BLOCK_BYTES);
    raw[..2].copy_from_slice(&ONE);
    let codes: [u16; 4] = [0x01ff, 0x0201, 0x0402, 0x07ff];
    for (index, code) in codes.iter().enumerate() {
        let at = 2 + 2 * index;
        raw[at..at + 2].copy_from_slice(&code.to_le_bytes());
    }
    raw[66] = 0x21; // ib32 0: low nibble 1, high nibble 2
    let groups = iq2_xs_groups(&raw).expect("IQ2_XS block must split");
    let expected = [
        (511u16, 0u8, 0.375f32),
        (1, 1, 0.375),
        (2, 2, 0.625),
        (511, 3, 0.625),
    ];
    for (index, (grid, code, scale)) in expected.iter().enumerate() {
        assert_eq!(groups[index].grid, *grid, "group {index} grid");
        assert_eq!(groups[index].code, *code, "group {index} sign code");
        assert_eq!(groups[index].scale, *scale, "group {index} scale");
    }
    // Untouched sub-block: zero codes, zero nibbles, scale d * 0.5 * 0.25.
    assert_eq!(groups[4].grid, 0);
    assert_eq!(groups[4].code, 0);
    assert_eq!(groups[31].scale, 0.125);
}

/// IQ1_S: one 3-bit scale and one delta sign per 32-value sub-block, four
/// 11-bit grid rows (`qs` low 8 bits plus three bits of `qh`).
#[test]
fn iq1_s_splits_grid_delta_and_three_bit_scale() {
    let mut raw = block(IQ1_S_BLOCK_BYTES);
    raw[..2].copy_from_slice(&ONE);
    raw[2..6].copy_from_slice(&[1, 2, 3, 4]);
    // qh[0] = 0xD8D1: bit15 delta negative, bits 12..14 = 5, index highs 1..4.
    let qh = 0x8000u16 | (5 << 12) | (1 << 0) | (2 << 3) | (3 << 6) | (4 << 9);
    assert_eq!(qh, 0xd8d1);
    raw[34..36].copy_from_slice(&qh.to_le_bytes());
    let groups = iq1_s_groups(&raw).expect("IQ1_S block must split");
    for (index, high) in [1u16, 2, 3, 4].iter().enumerate() {
        assert_eq!(groups[index].grid, (index as u16 + 1) | (high << 8));
        assert_eq!(groups[index].code, 1, "group {index} delta is negative");
        assert_eq!(groups[index].scale, 11.0, "2 * 5 + 1");
    }
    assert_eq!(groups[4].grid, 0);
    assert_eq!(groups[4].code, 0);
    assert_eq!(groups[4].scale, 1.0, "2 * 0 + 1");
}

/// IQ1_M: the block scale is stitched from the four high nibbles of `scales`,
/// each 32-value sub-block carries two 3-bit scales, and the delta sign lives
/// in bit 3 (rows 0, 2) or bit 7 (rows 1, 3) of the two `qh` bytes.
#[test]
fn iq1_m_stitches_the_scale_and_splits_rows() {
    let mut raw = block(IQ1_M_BLOCK_BYTES);
    // sc[0] = 0x08D1: the low f16 nibble stays 0, scales for ib=0 (1, 2) and
    // ib=1 (3, 4). sc[1] = 0x01F5: scales for ib=2 (5, 6) and ib=3 (7, 0).
    // sc[2] = 0xC000 and sc[3] = 0x3000 supply the remaining f16 bits, so the
    // stitched scale is 0x3C00 = 1.0.
    let scales = [0x08d1u16, 0x01f5, 0xc000, 0x3000];
    for (index, value) in scales.iter().enumerate() {
        raw[48 + 2 * index..50 + 2 * index].copy_from_slice(&value.to_le_bytes());
    }
    raw[..4].copy_from_slice(&[1, 2, 5, 7]);
    raw[32] = 0x88; // rows 0 and 1 take the negative delta, index highs zero
    raw[33] = 0x03; // row 2 index high bits 0b011, row 3 zero
    let decoded = iq1_m_groups(&raw).expect("IQ1_M block must split");
    assert_eq!(decoded.d, 1.0);

    let rows = [
        (1u16, 1u8, 3.0f32),
        (2, 1, 3.0),
        (0x305, 0, 5.0),
        (7, 0, 5.0),
    ];
    for (index, (grid, code, scale)) in rows.iter().enumerate() {
        assert_eq!(decoded.groups[index].grid, *grid, "group {index} grid");
        assert_eq!(decoded.groups[index].code, *code, "group {index} delta");
        assert_eq!(decoded.groups[index].scale, *scale, "group {index} scale");
    }
    // ib=1 => both 3-bit scales come from bits 6..11 of sc[0]: 3 and 4.
    assert_eq!(decoded.groups[4].scale, 7.0, "2 * 3 + 1");
    assert_eq!(decoded.groups[6].scale, 9.0, "2 * 4 + 1");
    // ib=2 => sc[1] bits 0..5: 5 and 6.
    assert_eq!(decoded.groups[8].scale, 11.0, "2 * 5 + 1");
    assert_eq!(decoded.groups[10].scale, 13.0, "2 * 6 + 1");
    // ib=3 => sc[1] bits 6..11: 7 and 0.
    assert_eq!(decoded.groups[12].scale, 15.0, "2 * 7 + 1");
    assert_eq!(decoded.groups[14].scale, 1.0, "2 * 0 + 1");
    // Untouched rows keep the positive delta.
    assert_eq!(decoded.groups[5].code, 0);
    assert_eq!(decoded.groups[31].grid, 0);
}

/// Cross-check both K-quant prototypes against Candle's independent GGML port
/// on the same controlled blocks. Candle's `to_float` is a separate
/// transcription of the same reference loop, so exact equality is meaningful.
#[cfg(feature = "gguf")]
#[test]
fn k_quant_prototypes_agree_with_candle_exactly() {
    use candle_core::Device;
    use candle_core::quantized::{GgmlDType, ggml_file::qtensor_from_ggml};

    let cpu = Device::Cpu;
    let mut q2_k = block(Q2_K_BLOCK_BYTES);
    for (index, slot) in q2_k[..16].iter_mut().enumerate() {
        *slot = (index as u8) | (((15 - index) as u8) << 4);
    }
    q2_k[16..80].fill(0xe4);
    q2_k[80..82].copy_from_slice(&ONE);
    q2_k[82..84].copy_from_slice(&HALF);

    let mut q3_k = block(Q3_K_BLOCK_BYTES);
    q3_k[96..104].fill(0x11);
    q3_k[104..108].fill(0xaa);
    q3_k[108..].copy_from_slice(&ONE);
    q3_k[32..96].fill(0xe4);
    q3_k[..32].fill(0x5a);

    fn candle_row(dtype: GgmlDType, raw: &[u8], cpu: &Device) -> Vec<f32> {
        qtensor_from_ggml(dtype, raw, vec![QK_K], cpu)
            .expect("candle must accept the block")
            .dequantize(cpu)
            .expect("candle must dequantize the block")
            .to_vec1::<f32>()
            .expect("one row")
    }

    let ours = decode_q2_k(&q2_k).expect("prototype must decode Q2_K");
    assert_eq!(ours, candle_row(GgmlDType::Q2K, &q2_k, &cpu), "Q2_K");
    let ours = decode_q3_k(&q3_k).expect("prototype must decode Q3_K");
    assert_eq!(ours, candle_row(GgmlDType::Q3K, &q3_k, &cpu), "Q3_K");
}
