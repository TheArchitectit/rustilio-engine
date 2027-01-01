// completion audit wiring (2027-01-01): requirements this file proves.
// spec: recover-packed-dense-07
//   recover-packed-dense-07 - Dense FFN replay separates exact and order-dependent halves

use super::*;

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
