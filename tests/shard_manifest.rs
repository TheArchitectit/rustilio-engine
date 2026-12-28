//! Queue item 35 — closed shard manifest and fail-closed loader validation.
//!
//! The gate here is negative: malformed, corrupt and fallback cases must be
//! refused. A loader that accepts a shard set it cannot verify is worse than no
//! loader, so each refusal test names the exact path taken:
//!
//! - **malformed** — the text does not parse into a manifest at all (header,
//!   field order, duplicates, unknown keys, non-canonical numbers, unknown
//!   codec, unknown digest algorithm);
//! - **not closed** — the entries parse but do not tile `[0, intermediate)` in
//!   whole banks, or their declared byte length disagrees with the codec's own
//!   block geometry;
//! - **corrupt** — the set is closed but a supplied payload has the wrong
//!   length or digest;
//! - **fallback** — a missing, duplicated or unknown payload index, a geometry
//!   or target mismatch, or an FFN of another shape. There is no partial plan
//!   and no unsharded fallback to accept instead.
//!
//! Payloads are synthetic bytes sized to the derived length. No pack, no model
//! file, no weights, no device, no driver, no download. FNV-1a 64 is pinned
//! against the published FNV test vectors so the integrity check itself is not
//! self-referential.

use rustilio_engine::ffn_shard::{BANK, Ffn};
use rustilio_engine::quant_codecs::{
    IQ1_M_BLOCK_BYTES, IQ1_S_BLOCK_BYTES, IQ2_XS_BLOCK_BYTES, Q2_0_BLOCK_BYTES, Q2_K_BLOCK_BYTES,
    Q3_K_BLOCK_BYTES, Q4_K_BLOCK_BYTES, QK_K, QK2_0,
};
use rustilio_engine::shard_manifest::{Codec, Geometry, HEADER, Manifest, digest, digest_tag};
use rustilio_engine::{Matrix, Result};

/// Real target geometry (`docs/research/dense-targets.md`): hidden, intermediate.
const GLIMMER: (&str, usize, usize) = ("muse-glimmer-1.5-30b", 6_656, 19_968);
const QWEN: (&str, usize, usize) = ("qwen3.8-27b", 5_120, 17_408);

/// Small synthetic FFN used for the full bind path: four banks of intermediate.
const HIDDEN: usize = 8;
const INTERMEDIATE: usize = 4 * BANK;

/// Four whole-bank shards over the synthetic FFN.
const RANGES: [(usize, usize); 4] = [(0, 256), (256, 512), (512, 768), (768, 1024)];

/// The digest of every synthetic payload is real, so the text helper takes the
/// digests separately from the ranges it derives the byte lengths from.
fn manifest(
    target: &str,
    hidden: usize,
    intermediate: usize,
    codec: Codec,
    ranges: &[(usize, usize)],
    digests: &[u64],
) -> String {
    assert_eq!(ranges.len(), digests.len(), "one digest per shard");
    let mut text = format!(
        "{HEADER}\ntarget {target}\nhidden {hidden}\nintermediate {intermediate}\ncodec {}\n",
        codec.name()
    );
    for (index, (start, end)) in ranges.iter().enumerate() {
        let bytes = codec
            .encoded_bytes(hidden, *start, *end)
            .expect("test ranges are bank-aligned");
        text.push_str(&format!(
            "shard {index} {start} {end} {bytes} {}\n",
            digest_tag(digests[index])
        ));
    }
    text
}

fn zeros(count: usize) -> Vec<u64> {
    vec![0; count]
}

/// A closed synthetic manifest whose declared digests are all zero, for tests
/// that only exercise parsing and tiling.
fn synthetic_text(codec: Codec) -> String {
    manifest(
        "synthetic-ffn",
        HIDDEN,
        INTERMEDIATE,
        codec,
        &RANGES,
        &zeros(RANGES.len()),
    )
}

/// xorshift64* with a fixed seed: identical payloads on every host and run.
struct Lcg(u64);

impl Lcg {
    fn bytes(&mut self, len: usize) -> Vec<u8> {
        (0..len)
            .map(|_| {
                self.0 ^= self.0 >> 12;
                self.0 ^= self.0 << 25;
                self.0 ^= self.0 >> 27;
                let bits = self.0.wrapping_mul(0x2545_f491_4f6c_dd1d);
                (bits >> 32) as u8
            })
            .collect()
    }
}

/// Four payloads of the exact derived length, each distinct.
fn payloads(codec: Codec, ranges: &[(usize, usize)]) -> Vec<Vec<u8>> {
    let mut seed = Lcg(0x9e37_79b9_7f4a_7c15);
    ranges
        .iter()
        .map(|(start, end)| {
            let len = codec
                .encoded_bytes(HIDDEN, *start, *end)
                .expect("test ranges are bank-aligned");
            seed.bytes(len)
        })
        .collect()
}

fn bind_list(payloads: &[Vec<u8>]) -> Vec<(usize, &[u8])> {
    payloads
        .iter()
        .enumerate()
        .map(|(index, payload)| (index, payload.as_slice()))
        .collect()
}

fn expect_error<T>(result: Result<T>, what: &str) {
    match result {
        Ok(_) => panic!("{what}: expected an error, loader accepted"),
        Err(error) => {
            let text = error.to_string();
            assert!(
                text.starts_with("shard manifest:") || text.contains("shard"),
                "{what}: error does not name the manifest: {text}"
            );
        }
    }
}

fn ffm(hidden: usize, intermediate: usize) -> (Vec<f32>, Vec<f32>, Vec<f32>) {
    (
        vec![0.0; intermediate * hidden],
        vec![0.0; intermediate * hidden],
        vec![0.0; hidden * intermediate],
    )
}

#[test]
fn codec_geometry_is_pinned_to_the_engine_constants() {
    // The manifest derives byte lengths from these numbers. If a codec constant
    // moves, the manifest's sizing has to move with it, so the equality is
    // asserted rather than assumed.
    let table = [
        (Codec::Q2_0, QK2_0, Q2_0_BLOCK_BYTES),
        (Codec::Q2_K, QK_K, Q2_K_BLOCK_BYTES),
        (Codec::Q3_K, QK_K, Q3_K_BLOCK_BYTES),
        (Codec::Q4_K, QK_K, Q4_K_BLOCK_BYTES),
        (Codec::Iq2Xs, QK_K, IQ2_XS_BLOCK_BYTES),
        (Codec::Iq1S, QK_K, IQ1_S_BLOCK_BYTES),
        (Codec::Iq1M, QK_K, IQ1_M_BLOCK_BYTES),
    ];
    assert_eq!(table.len(), Codec::ALL.len(), "every codec is covered");
    for (codec, values, bytes) in table {
        assert_eq!(
            codec.block_values(),
            values,
            "{} block values",
            codec.name()
        );
        assert_eq!(codec.block_bytes(), bytes, "{} block bytes", codec.name());
        assert_eq!(Codec::from_name(codec.name()), Some(codec));
    }
    assert_eq!(QK2_0, 64, "Q2_0 is the only 64-value codec in the table");
    assert_eq!(
        Codec::from_name("q4_k"),
        None,
        "codec names are case-sensitive"
    );

    // 256 intermediate values with a 64-value block codec is four blocks per
    // tensor row-set, so the 64-value block size is exercised rather than
    // accidentally equal to the 256-value one: 3 tensors x 32 blocks x 18 bytes.
    assert_eq!(Codec::Q2_0.encoded_bytes(8, 0, 256), Some(3 * 32 * 18));
    // Q4_K is a 256-value block: 3 tensors x 8 blocks x 144 bytes.
    assert_eq!(Codec::Q4_K.encoded_bytes(8, 0, 256), Some(3 * 8 * 144));
    // A tensor slice that is not a whole number of blocks has no encoded length,
    // and the check is per tensor, not on the summed value count.
    assert_eq!(Codec::Q4_K.encoded_bytes(1, 0, 128), None);
    assert_eq!(Codec::Q2_0.encoded_bytes(1, 0, 32), None);
    assert_eq!(Codec::Q2_0.encoded_bytes(1, 0, 64), Some(3 * 18));
}

#[test]
fn digest_matches_the_published_fnv1a64_vectors() {
    assert_eq!(digest(b""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(digest(b"a"), 0xaf63_dc4c_8601_ec8c);
    assert_eq!(digest(b"foobar"), 0x8594_4171_f739_67e8);
    assert_eq!(
        digest_tag(0x8594_4171_f739_67e8),
        "fnv1a64:85944171f73967e8"
    );
    // One changed byte changes the digest: the property the loader relies on.
    assert_ne!(digest(b"foobar"), digest(b"foobaz"));
}

#[test]
fn closes_a_real_glimmer_three_way_manifest() {
    let (target, hidden, intermediate) = GLIMMER;
    // 19,968 intermediate values is 78 banks; three ways is 26 banks each.
    let ranges = [(0, 6_656), (6_656, 13_312), (13_312, 19_968)];
    let text = manifest(
        target,
        hidden,
        intermediate,
        Codec::Q4_K,
        &ranges,
        &zeros(3),
    );
    let parsed = Manifest::parse(&text).expect("Glimmer manifest parses");
    assert_eq!(parsed.target(), target);
    assert_eq!(parsed.hidden(), hidden);
    assert_eq!(parsed.intermediate(), intermediate);
    assert_eq!(parsed.codec(), Codec::Q4_K);
    assert_eq!(parsed.shards().len(), 3);
    // Byte lengths, computed by hand from the codec table rather than by the
    // code under test: 26 banks x 256 values x 6,656 rows = 173,056 blocks of
    // each tensor, x 144 bytes = 24,920,064 bytes, x 3 tensors per shard.
    for entry in parsed.shards() {
        assert_eq!(entry.len(), 26 * BANK);
        assert_eq!(entry.bytes(), 74_760_192);
    }
    let total: usize = parsed.shards().iter().map(|entry| entry.bytes()).sum();
    assert_eq!(total, 224_280_576, "full Glimmer Q4_K FFN payload");
    // The partition is exactly the operator's own shard type.
    let partition = parsed.partition();
    assert_eq!(partition.len(), 3);
    assert_eq!(partition[2].range(), 13_312..19_968);
}

#[test]
fn closes_a_real_qwen_four_way_manifest_and_round_trips() {
    let (target, hidden, intermediate) = QWEN;
    // 17,408 intermediate values is 68 banks; four ways is exactly 17 banks
    // each, which Glimmer's 78 banks cannot do evenly.
    let ranges = [
        (0, 4_352),
        (4_352, 8_704),
        (8_704, 13_056),
        (13_056, 17_408),
    ];
    let digests = zeros(4);
    let text = manifest(target, hidden, intermediate, Codec::Q2_K, &ranges, &digests);
    let parsed = Manifest::parse(&text).expect("Qwen manifest parses");
    // 17 banks x 256 x 5,120 rows = 87,040 blocks per tensor, x 84 bytes.
    for entry in parsed.shards() {
        assert_eq!(entry.bytes(), 21_934_080);
    }
    assert_eq!(parsed.to_text(), text, "canonical text round-trips exactly");
    assert_eq!(Manifest::parse(&parsed.to_text()).unwrap(), parsed);
}

#[test]
fn binds_a_complete_set_and_tiles_the_ffn_operator() {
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
    let expect = Geometry {
        target: "synthetic-ffn",
        hidden: HIDDEN,
        intermediate: INTERMEDIATE,
    };
    let refs = bind_list(&payloads);
    let plan = manifest.bind(expect, &refs).expect("complete set binds");

    assert_eq!(plan.target(), "synthetic-ffn");
    assert_eq!(plan.hidden(), HIDDEN);
    assert_eq!(plan.intermediate(), INTERMEDIATE);
    assert_eq!(plan.codec(), Codec::Q4_K);
    assert_eq!(plan.shards().len(), RANGES.len());
    assert_eq!(plan.covered(), INTERMEDIATE, "each value is covered once");
    for bound in plan.shards() {
        assert_eq!(bound.bytes(), 3 * 256 * HIDDEN / BANK * Q4_K_BLOCK_BYTES);
        assert_eq!(bound.digest(), digests[bound.index()]);
        bound
            .verify(payloads[bound.index()].as_slice())
            .expect("payload re-verifies against its binding");
    }

    // The bound ranges are the exact partition the operator builds itself, and
    // they tile a matching FFN with no gap or overlap.
    let (gate, up, down) = ffm(HIDDEN, INTERMEDIATE);
    let ffn = Ffn::new(
        Matrix::new(INTERMEDIATE as u32, HIDDEN as u32, &gate).unwrap(),
        Matrix::new(INTERMEDIATE as u32, HIDDEN as u32, &up).unwrap(),
        Matrix::new(HIDDEN as u32, INTERMEDIATE as u32, &down).unwrap(),
    )
    .expect("synthetic FFN builds");
    plan.check_against(&ffn).expect("plan matches the FFN");
    assert_eq!(plan.partition(), ffn.split_banks(RANGES.len()).unwrap());

    // Keyed payloads: supply order is irrelevant, presence is not.
    let mut shuffled: Vec<(usize, &[u8])> = refs.clone();
    shuffled.reverse();
    manifest
        .bind(expect, &shuffled)
        .expect("order is irrelevant");
}

#[test]
fn rejects_malformed_manifests() {
    let base = synthetic_text(Codec::Q4_K);
    let cases: [(&str, String); 22] = [
        ("empty", String::new()),
        ("newline only", "\n".to_string()),
        (
            "wrong header",
            base.replace(HEADER, "rustilio-shard-manifest v2"),
        ),
        ("missing target", base.replace("target synthetic-ffn\n", "")),
        (
            "duplicate target",
            base.replace(
                "target synthetic-ffn\n",
                "target synthetic-ffn\ntarget synthetic-ffn\n",
            ),
        ),
        (
            "unknown key",
            base.replace("codec Q4_K\n", "codec Q4_K\nfallback unsharded\n"),
        ),
        (
            "out-of-order keys",
            base.replace(
                "target synthetic-ffn\nhidden 8\n",
                "hidden 8\ntarget synthetic-ffn\n",
            ),
        ),
        ("missing hidden", base.replace("hidden 8\n", "")),
        (
            "missing intermediate",
            base.replace("intermediate 1024\n", ""),
        ),
        ("missing codec", base.replace("codec Q4_K\n", "")),
        (
            "non-numeric hidden",
            base.replace("hidden 8\n", "hidden eight\n"),
        ),
        (
            "leading-zero hidden",
            base.replace("hidden 8\n", "hidden 08\n"),
        ),
        ("signed hidden", base.replace("hidden 8\n", "hidden +8\n")),
        ("negative hidden", base.replace("hidden 8\n", "hidden -8\n")),
        ("zero hidden", base.replace("hidden 8\n", "hidden 0\n")),
        (
            "non-bank intermediate",
            base.replace("intermediate 1024\n", "intermediate 1000\n"),
        ),
        (
            "unknown codec",
            base.replace("codec Q4_K\n", "codec Q5_K\n"),
        ),
        (
            "lowercase codec",
            base.replace("codec Q4_K\n", "codec q4_k\n"),
        ),
        ("blank line", base.replace("codec Q4_K\n", "codec Q4_K\n\n")),
        (
            "trailing junk",
            base.replace("codec Q4_K\n", "codec Q4_K\nshards 4\n"),
        ),
        (
            "uppercase digest",
            base.replace("fnv1a64:0000000000000000", "fnv1a64:000000000000000A"),
        ),
        (
            "short digest",
            base.replace("fnv1a64:0000000000000000", "fnv1a64:000000000000000"),
        ),
    ];
    for (what, text) in cases {
        expect_error(Manifest::parse(&text), what);
    }

    // Field-level damage on one shard line.
    let shard = "shard 0 0 256 3456 fnv1a64:0000000000000000";
    let cases: [(&str, String); 5] = [
        ("missing digest", base.replace(shard, "shard 0 0 256 3456")),
        (
            "extra field",
            base.replace(shard, &format!("{shard} extra")),
        ),
        (
            "doubled space",
            base.replace(shard, "shard  0 0 256 3456 fnv1a64:0000000000000000"),
        ),
        (
            "unknown digest algorithm",
            base.replace(shard, "shard 0 0 256 3456 sha256:0000000000000000"),
        ),
        (
            "digest without algorithm",
            base.replace(shard, "shard 0 0 256 3456 0000000000000000"),
        ),
    ];
    for (what, text) in cases {
        expect_error(Manifest::parse(&text), what);
    }
}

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
