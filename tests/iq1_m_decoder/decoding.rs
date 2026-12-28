use super::*;

#[test]
fn decode_reproduces_the_reference_bits_exactly() {
    for (name, raw, golden) in [
        ("A structured", block_a(), GOLDEN_A),
        ("B full range", block_b(), GOLDEN_B),
        ("C zero scale", block_c(), GOLDEN_C),
    ] {
        let decoded = decode_iq1_m(&raw).expect("IQ1_M block must decode");
        assert_eq!(decoded.len(), QK_K, "{name}: value count");
        assert_eq!(bits(&decoded), golden.to_vec(), "{name}: decoded bits");
    }
    // The harness stitched the same block scales out of the same `scales` bytes,
    // which is what `iq1_m_groups` reports as `Iq1M::d`.
    for (name, raw, d) in [
        ("A", block_a(), 1.0f32),
        ("B", block_b(), BLOCK_B_D),
        ("C", block_c(), BLOCK_C_D),
    ] {
        let split = iq1_m_groups(&raw).expect("IQ1_M block must split");
        assert_eq!(
            split.d.to_bits(),
            d.to_bits(),
            "{name}: stitched block scale"
        );
    }
}

/// With `d = 0` the group scale is zero and only the sign of `grid[j] + delta`
/// survives, so the reference's `dl * (grid[j] + delta)` yields `-0.0` where that
/// sum is negative and `+0.0` where it is positive. Folding the delta into a
/// pre-scaled value would collapse both to `+0.0`.
#[test]
fn zero_block_scale_keeps_the_reference_signed_zeros() {
    let decoded = decode_iq1_m(&block_c()).expect("IQ1_M block must decode");
    let bits = bits(&decoded);
    assert!(
        bits.iter().all(|&b| b == 0x0000_0000 || b == 0x8000_0000),
        "only signed zeros"
    );
    assert!(bits.contains(&0x0000_0000), "+0.0 present");
    assert!(bits.contains(&0x8000_0000), "-0.0 present");
}

/// The block scale is not a stored half: it is stitched from the four high
/// nibbles of `scales[0..8]`, and every other bit of those bytes is a 3-bit
/// selector. Each case below keeps the selectors at zero, so `dl1 = dl2 = d` and
/// all 256 values must be exactly `d * (grid[0][j] + delta)` — including a
/// subnormal `d`, where a pre-scaled implementation would flush to zero.
#[test]
fn the_block_scale_is_stitched_from_four_scale_nibbles() {
    // Grid row 0 is all -1 and the delta is positive, so every value is
    // `d * -0.875`.
    for (d_bits, d) in [
        (0x3c00u16, 1.0f32),
        (0x3800, 0.5),
        // f16 0x3555 is (1 + 341/1024) / 4, exactly representable in f32; the
        // bits avoid clippy's excessive-precision lint on the decimal form.
        (0x3555, f32::from_bits(0x3eaa_a000)),
        (0x7bff, 65504.0),
        (0x0001, 5.960_464_5e-8), // 2^-24, the smallest subnormal half
    ] {
        let raw = build([0u8; 32], [0u8; 16], scale_bytes(scale_words(d_bits)));
        let split = iq1_m_groups(&raw).expect("IQ1_M block must split");
        assert_eq!(
            split.d.to_bits(),
            d.to_bits(),
            "stitched d for {d_bits:#06x}"
        );
        let decoded = decode_iq1_m(&raw).expect("IQ1_M block must decode");
        let expected = d * -0.875;
        assert_eq!(bits(&decoded), vec![expected.to_bits(); QK_K], "d = {d}");
    }

    // The first two bytes are `qs[0]` and `qs[1]`, not a scale: this block stores
    // zeros there yet decodes to non-zero values because the scale comes from the
    // tail of the block.
    let raw = build([0u8; 32], [0u8; 16], scale_bytes(scale_words(0x3c00)));
    let prologue = u16::from_le_bytes([raw[0], raw[1]]);
    assert_eq!(
        prologue, 0x0000,
        "bytes 0..2 are codes, so they read as 0.0"
    );
    let decoded = decode_iq1_m(&raw).expect("IQ1_M block must decode");
    assert_eq!(
        decoded[0].to_bits(),
        (-0.875f32).to_bits(),
        "a two-byte prologue reader would have produced 0.0 here"
    );
}

/// One 16-bit scale word carries four 3-bit scales in one sub-block pair: bits
/// 0..2 scale the even sub-block's rows 0,1, bits 3..5 its rows 2,3, bits 6..8
/// the odd sub-block's rows 0,1 and bits 9..11 its rows 2,3. Each of the sixteen
/// fields is exercised alone.
#[test]
fn each_three_bit_field_scales_its_own_rows() {
    // Row 0 is all -1, so with `d = 1` a selector of 0 gives -0.875 everywhere
    // and a selector of 7 gives `15 * -0.875 = -13.125`.
    let selectors: [(usize, usize); 16] = {
        let mut out = [(0usize, 0usize); 16];
        for (index, slot) in out.iter_mut().enumerate() {
            *slot = (index / 4, index % 4);
        }
        out
    };
    for (word, field) in selectors {
        let mut words = scale_words(BLOCK_A_D_BITS);
        words[word] |= 7 << (3 * field);
        let raw = build([0u8; 32], [0u8; 16], scale_bytes(words));
        let decoded = decode_iq1_m(&raw).expect("IQ1_M block must decode");
        let ib = 2 * word + usize::from(field >= 2);
        let rows = if field % 2 == 0 { 0..2 } else { 2..4 };
        for sub in 0..8 {
            for l in 0..4 {
                let scaled = sub == ib && rows.contains(&l);
                let expected = if scaled { -13.125f32 } else { -0.875 };
                for j in 0..8 {
                    let at = 32 * sub + 8 * l + j;
                    assert_eq!(
                        decoded[at].to_bits(),
                        expected.to_bits(),
                        "word {word}, field {field}, sub-block {sub}, row {l}, element {j}"
                    );
                }
            }
        }
    }
}

/// The row index is `qs[4*ib + l]` in the low eight bits plus three high bits
/// from the sub-block's two `qh` bytes: `(qh[2*ib] << 8) & 0x700` and
/// `(qh[2*ib] << 4) & 0x700` for rows 0 and 1, the same two shifts of `qh[2*ib+1]`
/// for rows 2 and 3.
#[test]
fn the_row_index_uses_two_qh_bytes_with_separate_masks() {
    let mut qs = [0u8; 32];
    let mut qh = [0u8; 16];
    for ib in 0..8 {
        for l in 0..4 {
            qs[4 * ib + l] = (17 * ib + 5 * l) as u8;
        }
        let (a, b, c, d) = ((ib) % 8, (ib + 1) % 8, (ib + 2) % 8, (ib + 3) % 8);
        qh[2 * ib] = (a as u8) | ((b as u8) << 4);
        qh[2 * ib + 1] = (c as u8) | ((d as u8) << 4);
    }
    let raw = build(qs, qh, scale_bytes(scale_words(BLOCK_A_D_BITS)));
    let decoded = decode_iq1_m(&raw).expect("IQ1_M block must decode");
    for ib in 0..8 {
        let idx = [
            usize::from(qs[4 * ib]) | ((usize::from(qh[2 * ib]) << 8) & 0x700),
            usize::from(qs[4 * ib + 1]) | ((usize::from(qh[2 * ib]) << 4) & 0x700),
            usize::from(qs[4 * ib + 2]) | ((usize::from(qh[2 * ib + 1]) << 8) & 0x700),
            usize::from(qs[4 * ib + 3]) | ((usize::from(qh[2 * ib + 1]) << 4) & 0x700),
        ];
        for (l, &index) in idx.iter().enumerate() {
            assert!(index < NGRID_IQ1S, "index stays inside the table");
            let row = IQ1S_GRID[index].to_le_bytes();
            for (j, &magnitude) in row.iter().enumerate() {
                let expected = f32::from(magnitude as i8) + IQ1S_DELTA;
                let at = 32 * ib + 8 * l + j;
                assert_eq!(
                    decoded[at].to_bits(),
                    expected.to_bits(),
                    "sub-block {ib}, row {l}, index {index}, element {j}"
                );
            }
        }
    }
}

/// The delta sign is bit 3 (rows 0 and 2) and bit 7 (rows 1 and 3) of the same
/// `qh` bytes whose bits 0..2 and 4..6 hold index bits, so a sign bit must flip
/// only its own row and must not touch the index.
#[test]
fn the_delta_sign_bits_are_3_and_7_of_the_two_qh_bytes() {
    let mut qh = [0u8; 16];
    // 0x08 -> row 0 negative, 0x80 -> row 1 negative, 0x88 -> both.
    qh[0] = 0x08;
    qh[1] = 0x00;
    qh[2] = 0x80;
    qh[3] = 0x00;
    qh[4] = 0x00;
    qh[5] = 0x08;
    qh[6] = 0x00;
    qh[7] = 0x80;
    qh[8] = 0x88;
    qh[9] = 0x88;
    let raw = build([0u8; 32], qh, scale_bytes(scale_words(BLOCK_A_D_BITS)));
    let decoded = decode_iq1_m(&raw).expect("IQ1_M block must decode");
    let negative = (-1.125f32).to_bits();
    let positive = (-0.875f32).to_bits();
    let expected = [
        // !l0 l1 l2 l3
        [negative, positive, positive, positive], // ib 0: bit 3 of qh[0]
        [positive, negative, positive, positive], // ib 1: bit 7 of qh[2]
        [positive, positive, negative, positive], // ib 2: bit 3 of qh[5]
        [positive, positive, positive, negative], // ib 3: bit 7 of qh[7]
        [negative, negative, negative, negative], // ib 4: 0x88 on both bytes
        [positive, positive, positive, positive],
        [positive, positive, positive, positive],
        [positive, positive, positive, positive],
    ];
    for (ib, row_bits) in expected.iter().enumerate() {
        for (l, &bits) in row_bits.iter().enumerate() {
            for j in 0..8 {
                assert_eq!(
                    decoded[32 * ib + 8 * l + j].to_bits(),
                    bits,
                    "sub-block {ib}, row {l}, element {j}"
                );
            }
        }
    }
    // The sign bits are not index bits: every group above still reads row 0.
    let groups = iq1_m_groups(&raw).expect("IQ1_M block must split");
    assert!(groups.groups.iter().all(|group| group.grid == 0));
}

/// The item-21 structural split and the full reader must describe the same block:
/// rebuilding values from `iq1_m_groups` (grid row, delta sign bit, per-group
/// scale, stitched block scale) has to reproduce the decoder bit for bit.
#[test]
fn the_item_21_group_split_agrees_with_the_decoder() {
    for raw in [block_a(), block_b(), block_c()] {
        let decoded = decode_iq1_m(&raw).expect("IQ1_M block must decode");
        let split = iq1_m_groups(&raw).expect("IQ1_M block must split");
        let mut rebuilt = Vec::with_capacity(QK_K);
        for group in &split.groups {
            assert!(usize::from(group.grid) < NGRID_IQ1S, "grid index in range");
            let delta = if group.code != 0 {
                -IQ1S_DELTA
            } else {
                IQ1S_DELTA
            };
            for &magnitude in IQ1S_GRID[usize::from(group.grid)].to_le_bytes().iter() {
                rebuilt.push(group.scale * (f32::from(magnitude as i8) + delta));
            }
        }
        assert_eq!(rebuilt.len(), QK_K, "group count times eight");
        assert_eq!(
            bits(&rebuilt),
            bits(&decoded),
            "split and reader must agree"
        );
    }
}

/// The decoder takes `&[u8]`: the packed block is neither consumed nor widened,
/// and repeated decodes agree with the reference bits.
#[test]
fn packed_bytes_are_not_mutated_and_decoding_is_repeatable() {
    let raw = block_b();
    let before = raw;
    let first = decode_iq1_m(&raw).expect("IQ1_M block must decode");
    let second = decode_iq1_m(&raw).expect("IQ1_M block must decode again");
    assert_eq!(raw, before, "packed block must be untouched");
    assert_eq!(bits(&first), bits(&second), "repeat decode must match");
    assert_eq!(
        bits(&first),
        GOLDEN_B.to_vec(),
        "repeat decode must match the reference"
    );
}

/// A row is a whole number of packed blocks: the decoded row is the plain
/// concatenation of its blocks, in order.
#[test]
fn a_two_block_row_decodes_block_by_block() {
    let (a, b) = (block_a(), block_b());
    let mut row = Vec::with_capacity(2 * IQ1_M_BLOCK_BYTES);
    row.extend_from_slice(&a);
    row.extend_from_slice(&b);
    let mut decoded = Vec::new();
    for packed in row.as_chunks::<IQ1_M_BLOCK_BYTES>().0 {
        decoded.extend(decode_iq1_m(packed).expect("row block"));
    }
    assert_eq!(decoded.len(), 2 * QK_K);
    assert_eq!(bits(&decoded[..QK_K]), GOLDEN_A.to_vec(), "first 256");
    assert_eq!(bits(&decoded[QK_K..]), GOLDEN_B.to_vec(), "second 256");
}

/// A short or long block is refused rather than decoded as if it were an IQ1_M
/// super-block, and an IQ1_S-sized block (50 bytes) is refused too: the two
/// layouts differ by exactly the scale prologue.
#[test]
fn block_length_is_enforced() {
    let raw = block_a();
    assert!(
        decode_iq1_m(&raw[..IQ1_M_BLOCK_BYTES - 1]).is_err(),
        "short block"
    );
    assert!(
        decode_iq1_m(&raw[..IQ1_S_BLOCK_BYTES]).is_err(),
        "an IQ1_S-shaped block must not decode as IQ1_M"
    );
    let mut long = raw.to_vec();
    long.push(0);
    assert!(decode_iq1_m(&long).is_err(), "long block");
}

/// The table is shared with IQ1_S, so it is checked here as well: the whole grid,
/// not a sample, since a mistyped row would otherwise only show up on a block
/// that happens to select it.
#[test]
fn the_shared_grid_matches_the_pinned_reference() {
    let bytes = grid_bytes();
    assert_eq!(IQ1S_GRID.len(), NGRID_IQ1S, "row count");
    assert_eq!(bytes.len(), 16384, "2048 rows of eight bytes");
    assert_eq!(
        fnv1a64(&bytes),
        IQ1S_GRID_FNV1A64,
        "grid bytes must match the compiled reference table"
    );
    assert!(
        bytes.iter().all(|&byte| matches!(byte as i8, -1..=1)),
        "the reference grid is ternary"
    );
}
