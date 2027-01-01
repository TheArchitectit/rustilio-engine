// completion audit wiring (2027-01-01): requirements this file proves.
// spec: recover-packed-dense-06
//   recover-packed-dense-06 - A shard set is closed or refused

use super::*;

#[test]
fn rejects_partitions_that_do_not_close() {
    let codec = Codec::Q4_K;
    let close = |ranges: &[(usize, usize)]| {
        manifest(
            "synthetic-ffn",
            HIDDEN,
            INTERMEDIATE,
            codec,
            ranges,
            &zeros(ranges.len()),
        )
    };
    let cases: [(&str, Vec<(usize, usize)>); 7] = [
        ("gap", vec![(0, 256), (512, 1024)]),
        ("overlap", vec![(0, 512), (256, 1024)]),
        (
            "first shard does not start at zero",
            vec![(256, 512), (512, 1024)],
        ),
        ("last shard ends short", vec![(0, 512), (512, 768)]),
        ("last shard runs past the end", vec![(0, 512), (512, 1280)]),
        ("boundary inside a bank", vec![(0, 128), (128, 1024)]),
        ("no shards", Vec::new()),
    ];
    for (what, ranges) in cases {
        expect_error(Manifest::parse(&close(&ranges)), what);
    }

    // An empty range and an out-of-order index are refused before tiling.
    expect_error(
        Manifest::parse(&close(&[(0, 0), (0, 1024)])),
        "empty first range",
    );
    expect_error(
        Manifest::parse(&close(&[(0, 1024), (0, 0)])),
        "second range is empty",
    );
    // Shard lines must be ordered, so a single full-range shard cannot be
    // followed by a duplicate of index 0.
    let duplicated = synthetic_text(codec).replace("shard 1 256 512", "shard 0 256 512");
    expect_error(Manifest::parse(&duplicated), "out-of-order duplicate index");

    // Declared byte length must agree with the codec's own geometry. 3456 is
    // the Q4_K length; Q2_0 would need 3 * 4 blocks * 18 bytes = 216.
    let wrong_bytes = synthetic_text(codec).replace("shard 0 0 256 3456", "shard 0 0 256 216");
    expect_error(
        Manifest::parse(&wrong_bytes),
        "declared bytes disagree with the codec",
    );
}

#[test]
fn refuses_codecs_without_pinned_block_geometry() {
    // IQ2_XXS and Q2_K both appear in the inspected target packs, but only the
    // second has pinned block constants in this engine. The manifest must
    // refuse the first instead of guessing its block size from the pack name.
    for name in ["IQ2_XXS", "IQ3_XXS", "Q8_0", "BF16", "F32"] {
        let text = synthetic_text(Codec::Q4_K).replace("codec Q4_K", &format!("codec {name}"));
        match Manifest::parse(&text) {
            Ok(manifest) => panic!("codec {name} was accepted as {}", manifest.codec().name()),
            Err(error) => assert!(
                error.to_string().contains("no pinned block geometry"),
                "codec {name}: unexpected error {error}"
            ),
        }
    }
    // Q2_K is pinned and therefore accepted, which shows the refusal is about
    // missing geometry, not about the IQ family as such.
    let text = synthetic_text(Codec::Q4_K).replace("codec Q4_K", "codec Q2_K");
    // Q2_K blocks are 84 bytes, so the Q4_K byte lengths no longer hold.
    expect_error(Manifest::parse(&text), "Q2_K byte lengths differ");
    let q2k = manifest(
        "synthetic-ffn",
        HIDDEN,
        INTERMEDIATE,
        Codec::Q2_K,
        &RANGES,
        &zeros(RANGES.len()),
    );
    assert!(Manifest::parse(&q2k).is_ok(), "Q2_K is pinned and sized");
}

#[test]
fn binds_only_a_complete_and_verified_set() {
    let codec = Codec::Q4_K;
    let payloads = payloads(codec, &RANGES);
    let digests: Vec<u64> = payloads.iter().map(|payload| digest(payload)).collect();
    let text = manifest(
        "synthetic-ffn",
        HIDDEN,
        INTERMEDIATE,
        codec,
        &RANGES,
        &digests,
    );
    let manifest = Manifest::parse(&text).expect("synthetic manifest parses");
    let expect = Geometry {
        target: "synthetic-ffn",
        hidden: HIDDEN,
        intermediate: INTERMEDIATE,
    };
    let refs = bind_list(&payloads);

    // Missing shard: no plan, no partial bind.
    let missing = &refs[..RANGES.len() - 1];
    expect_error(manifest.bind(expect, missing), "missing shard 3");

    // Duplicated index in the supplied list.
    let mut duplicated = refs.clone();
    duplicated.push((1, payloads[1].as_slice()));
    expect_error(
        manifest.bind(expect, &duplicated),
        "duplicate payload index",
    );

    // Index the manifest never declared.
    let mut unknown = refs.clone();
    unknown.push((9, payloads[0].as_slice()));
    expect_error(manifest.bind(expect, &unknown), "unknown payload index");

    // No payloads at all.
    expect_error(manifest.bind(expect, &[]), "empty payload list");

    // Truncated and extended payloads: length is checked before digest, so the
    // error names the length.
    let mut short: Vec<(usize, &[u8])> = refs.clone();
    short[2] = (2, &payloads[2][..payloads[2].len() - 1]);
    match manifest.bind(expect, &short) {
        Ok(_) => panic!("truncated payload was accepted"),
        Err(error) => assert!(
            error.to_string().contains("payload is 3455 bytes"),
            "truncation error names the length: {error}"
        ),
    }
    let padded = payloads[1]
        .iter()
        .copied()
        .chain([0u8])
        .collect::<Vec<u8>>();
    let mut long = refs.clone();
    long[1] = (1, padded.as_slice());
    expect_error(manifest.bind(expect, &long), "extended payload");

    // Right length, wrong content: the digest is the only thing that can catch
    // this, and it does.
    let mut flipped = payloads[0].clone();
    let middle = flipped.len() / 2;
    flipped[middle] ^= 0x01;
    let mut corrupt = refs.clone();
    corrupt[0] = (0, flipped.as_slice());
    match manifest.bind(expect, &corrupt) {
        Ok(_) => panic!("corrupt payload was accepted"),
        Err(error) => assert!(
            error.to_string().contains("digest is"),
            "digest error names the tag: {error}"
        ),
    }
    // The rewrite of one shard's digest in the text is caught by the same path.
    let forged = text.replace(
        &format!("shard 0 0 256 3456 {}", digest_tag(digests[0])),
        "shard 0 0 256 3456 fnv1a64:1111111111111111",
    );
    let forged = Manifest::parse(&forged).expect("forged digest still parses as text");
    expect_error(forged.bind(expect, &refs), "forged digest");
}

#[test]
fn binds_only_against_the_declared_geometry_and_target() {
    let payloads = payloads(Codec::Q4_K, &RANGES);
    let digests: Vec<u64> = payloads.iter().map(|payload| digest(payload)).collect();
    let text = manifest(
        "synthetic-ffn",
        HIDDEN,
        INTERMEDIATE,
        Codec::Q4_K,
        &RANGES,
        &digests,
    );
    let manifest = Manifest::parse(&text).expect("synthetic manifest parses");
    let refs = bind_list(&payloads);

    // Another target name, even with identical arithmetic.
    expect_error(
        manifest.bind(
            Geometry {
                target: "qwen3.8-27b",
                hidden: HIDDEN,
                intermediate: INTERMEDIATE,
            },
            &refs,
        ),
        "target mismatch",
    );
    // Hidden from the other dense target.
    expect_error(
        manifest.bind(
            Geometry {
                target: "synthetic-ffn",
                hidden: 5_120,
                intermediate: INTERMEDIATE,
            },
            &refs,
        ),
        "hidden mismatch",
    );
    // Intermediate from the other dense target.
    expect_error(
        manifest.bind(
            Geometry {
                target: "synthetic-ffn",
                hidden: HIDDEN,
                intermediate: 17_408,
            },
            &refs,
        ),
        "intermediate mismatch",
    );
    // The same check on the FFN side: a plan cannot be applied to a tensor of
    // another shape just because it bound cleanly.
    let expect = Geometry {
        target: "synthetic-ffn",
        hidden: HIDDEN,
        intermediate: INTERMEDIATE,
    };
    let plan = manifest.bind(expect, &refs).expect("complete set binds");
    let (gate, up, down) = ffm(HIDDEN, 2 * BANK);
    let other = Ffn::new(
        Matrix::new(2 * BANK as u32, HIDDEN as u32, &gate).unwrap(),
        Matrix::new(2 * BANK as u32, HIDDEN as u32, &up).unwrap(),
        Matrix::new(HIDDEN as u32, 2 * BANK as u32, &down).unwrap(),
    )
    .expect("synthetic FFN builds");
    expect_error(plan.check_against(&other), "plan against a two-bank FFN");
}

#[test]
fn manifest_check_against_uses_the_operator_partition() {
    let text = manifest(
        "synthetic-ffn",
        HIDDEN,
        INTERMEDIATE,
        Codec::Q4_K,
        &RANGES,
        &zeros(RANGES.len()),
    );
    let parsed = Manifest::parse(&text).expect("synthetic manifest parses");
    let (gate, up, down) = ffm(HIDDEN, INTERMEDIATE);
    let ffn = Ffn::new(
        Matrix::new(INTERMEDIATE as u32, HIDDEN as u32, &gate).unwrap(),
        Matrix::new(INTERMEDIATE as u32, HIDDEN as u32, &up).unwrap(),
        Matrix::new(HIDDEN as u32, INTERMEDIATE as u32, &down).unwrap(),
    )
    .expect("synthetic FFN builds");
    parsed
        .check_against(&ffn)
        .expect("manifest tiling checks against the FFN");

    // A manifest whose ranges close but do not match the operator's own even
    // split is still a legal closed set: 1-way is closed and tiles the FFN.
    let one = manifest(
        "synthetic-ffn",
        HIDDEN,
        INTERMEDIATE,
        Codec::Q4_K,
        &[(0, INTERMEDIATE)],
        &zeros(1),
    );
    let one = Manifest::parse(&one).expect("single-shard manifest is closed");
    one.check_against(&ffn).expect("single shard tiles the FFN");
    assert_ne!(one.partition(), ffn.split_banks(4).unwrap());
}

#[test]
fn reports_the_closed_geometry() {
    // Printed for the run log: real target shapes, no payload allocated.
    let glimmer = Manifest::parse(&manifest(
        GLIMMER.0,
        GLIMMER.1,
        GLIMMER.2,
        Codec::Q2_K,
        &[(0, 6_656), (6_656, 13_312), (13_312, 19_968)],
        &zeros(3),
    ))
    .expect("Glimmer Q2_K closes");
    let qwen = Manifest::parse(&manifest(
        QWEN.0,
        QWEN.1,
        QWEN.2,
        Codec::Q4_K,
        &[
            (0, 4_352),
            (4_352, 8_704),
            (8_704, 13_056),
            (13_056, 17_408),
        ],
        &zeros(4),
    ))
    .expect("Qwen Q4_K closes");
    println!(
        "target | banks | shards | codec | bytes/shard | total bytes\n{} | {} | {} | {} | {} | {}\n{} | {} | {} | {} | {} | {}",
        glimmer.target(),
        glimmer.intermediate() / BANK,
        glimmer.shards().len(),
        glimmer.codec().name(),
        glimmer.shards()[0].bytes(),
        glimmer
            .shards()
            .iter()
            .map(|entry| entry.bytes())
            .sum::<usize>(),
        qwen.target(),
        qwen.intermediate() / BANK,
        qwen.shards().len(),
        qwen.codec().name(),
        qwen.shards()[0].bytes(),
        qwen.shards()
            .iter()
            .map(|entry| entry.bytes())
            .sum::<usize>(),
    );
    assert_eq!(glimmer.intermediate() / BANK, 78);
    assert_eq!(qwen.intermediate() / BANK, 68);
    // Hand-computed payload totals for these two hypothetical assignments,
    // not the packs' actual per-layer type mix: 78 banks x ... and so on. They
    // are derived lengths only; no payload of this size is allocated here.
    assert_eq!(
        glimmer
            .shards()
            .iter()
            .map(|entry| entry.bytes())
            .sum::<usize>(),
        130_830_336
    );
    assert_eq!(
        qwen.shards()
            .iter()
            .map(|entry| entry.bytes())
            .sum::<usize>(),
        150_405_120
    );
}
