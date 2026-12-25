#![cfg(all(feature = "strata-native-index", feature = "inkling2-tokenizer"))]

use std::{fs::File, path::Path};

use rustilio_engine::{
    Error, Stop,
    inkling2_tokenizer::Inkling2Tokenizer,
    strata_native_index::{
        MAX_STATIC_CACHE_PAYLOAD_BYTES, NativeStaticCacheStats, NativeTensorReader,
    },
};

#[test]
#[ignore = "requires the pinned controlled SQ10 file and raw tokenizer"]
fn native_static_retention_preserves_stream_output_and_request_isolation() {
    const CAP: usize = 256 * 1024 * 1024;
    let pack = std::env::var("INKLING_NATIVE_CLI_PACK").unwrap();
    let tokenizer = std::env::var("INKLING_NATIVE_RAW_TOKENIZER").unwrap();
    let codec = Inkling2Tokenizer::load(Path::new(&tokenizer)).unwrap();
    let raw_reader = || NativeTensorReader::open(File::open(&pack).unwrap()).unwrap();
    assert!(
        raw_reader()
            .with_native_static_cache(MAX_STATIC_CACHE_PAYLOAD_BYTES + 1)
            .is_err()
    );
    let mut plain = raw_reader().with_native_static_cache(0).unwrap();
    let mut cached = raw_reader().with_native_static_cache(CAP).unwrap();
    assert_eq!(plain.native_static_cache_stats(), None);
    assert_eq!(
        cached.native_static_cache_stats(),
        Some(NativeStaticCacheStats::default())
    );

    let run = |reader: &mut NativeTensorReader<File>| {
        let mut seen = Vec::new();
        let completed = reader
            .observe_native_scalar_text(&codec, "!", 2, 3, 12582912, |text| {
                seen.push(text.to_owned());
                Ok::<(), Error>(())
            })
            .unwrap();
        (completed, seen)
    };
    let expected = run(&mut plain);
    assert_eq!(expected.0.generation.tokens, [31274, 151056]);
    assert_eq!(expected.0.generation.stop, Stop::TokenLimit);
    assert_eq!(expected.0.text, "pip install");
    assert_eq!(expected.1, ["pip", " install"]);
    assert_eq!(run(&mut cached), expected);
    assert_eq!(plain.native_static_cache_stats(), None);
    // The exact sample's counters prove the opt-in path did something. These
    // are logical byte requests avoided, not physical bytes or timing.
    assert_eq!(
        cached.native_static_cache_stats(),
        Some(NativeStaticCacheStats {
            hits: 711,
            hit_bytes: 882_146_816,
            entries: 315,
            payload_bytes: 268_430_848,
        })
    );
    let another = raw_reader().with_native_static_cache(CAP).unwrap();
    assert_eq!(
        another.native_static_cache_stats(),
        Some(NativeStaticCacheStats::default())
    );
    drop(another);

    let mut visible = Vec::new();
    let aborted = cached.observe_native_scalar_text(&codec, "!", 2, 3, 12582912, |text| {
        visible.push(text.to_owned());
        Err(Error::Request("synthetic observer stop"))
    });
    assert!(matches!(
        aborted,
        Err(Error::Request("synthetic observer stop"))
    ));
    assert_eq!(visible, ["pip"]);
    assert_eq!(run(&mut cached), expected);
    let final_stats = cached.native_static_cache_stats().unwrap();
    assert!(final_stats.payload_bytes <= CAP);
    assert!(final_stats.hits > 711);
    assert_eq!(
        cached
            .with_native_static_cache(0)
            .unwrap()
            .native_static_cache_stats(),
        None
    );
}

#[cfg(unix)]
#[test]
#[ignore = "requires the pinned controlled SQ10 file and raw tokenizer"]
fn positioned_native_file_combines_with_static_retention() {
    check_positioned_native_file(
        256 * 1024 * 1024,
        Some(NativeStaticCacheStats {
            hits: 711,
            hit_bytes: 882_146_816,
            entries: 315,
            payload_bytes: 268_430_848,
        }),
    );
}

#[cfg(unix)]
#[test]
#[ignore = "requires the pinned controlled SQ10 file and raw tokenizer"]
fn positioned_native_file_without_retention_preserves_output() {
    check_positioned_native_file(0, None);
}

#[cfg(unix)]
fn check_positioned_native_file(cap: usize, stats: Option<NativeStaticCacheStats>) {
    let pack = std::env::var("INKLING_NATIVE_CLI_PACK").unwrap();
    let tokenizer = std::env::var("INKLING_NATIVE_RAW_TOKENIZER").unwrap();
    let codec = Inkling2Tokenizer::load(Path::new(&tokenizer)).unwrap();
    let mut reader = NativeTensorReader::open_positioned(File::open(&pack).unwrap())
        .unwrap()
        .with_native_static_cache(cap)
        .unwrap();
    let mut deltas = Vec::new();
    let out = reader
        .observe_native_scalar_text(&codec, "!", 2, 3, 12_582_912, |delta| {
            deltas.push(delta.to_owned());
            Ok::<_, Error>(())
        })
        .unwrap();
    assert_eq!(out.generation.tokens, [31274, 151056]);
    assert_eq!(out.generation.stop, Stop::TokenLimit);
    assert_eq!(out.text, "pip install");
    assert_eq!(deltas, ["pip", " install"]);
    assert_eq!(reader.native_static_cache_stats(), stats);
}
