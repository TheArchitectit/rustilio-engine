// completion audit wiring (2027-01-01): requirements this file proves.
// spec: inkling2-raw-tokenizer-01, inkling2-raw-tokenizer-02, inkling2-raw-tokenizer-03
//   inkling2-raw-tokenizer-01 - the pinned tokenizer artifact is required before parsing and matches strata
//   inkling2-raw-tokenizer-02 - explicit raw control tokens parse as tokens
//   inkling2-raw-tokenizer-03 - valid token bytes round-trip through the checked text decode

#![cfg(feature = "inkling2-tokenizer")]

use rustilio_engine::inkling2_tokenizer::Inkling2Tokenizer;
use std::io::Write;

#[test]
fn refuses_unpinned_artifact_before_parsing() {
    let mut f = tempfile::NamedTempFile::new().unwrap();
    f.write_all(br#"{"model":{"type":"BPE"}}"#).unwrap();
    let Err(err) = Inkling2Tokenizer::load(f.path()) else {
        panic!("loaded a foreign tokenizer")
    };
    assert!(err.to_string().contains("pinned first-party artifact"));
}

#[cfg(feature = "gguf")]
mod real {
    use super::*;
    use rustilio_engine::{
        Token,
        inkling2_tokenizer::{BOS, EOS, PAD, VOCAB_SIZE},
    };
    use serde::Deserialize;
    use sha2::{Digest, Sha256};
    use std::{fs, path::PathBuf};

    const ORACLE_SHA: &str = "39d08cb3ec48c27ec83719c818d29cabd98b06836e9c91f7f8b3305e94a55f15";

    #[derive(Deserialize)]
    struct Case {
        text: String,
        plain: Vec<Token>,
        explicit: Vec<Token>,
    }
    #[derive(Deserialize)]
    struct Decode {
        ids: Vec<Token>,
        text: String,
        bytes: Vec<u8>,
    }
    #[derive(Deserialize)]
    struct Oracle {
        artifact: String,
        prefix: String,
        strata: String,
        ids: Token,
        merge_pairs: usize,
        control_count: usize,
        max_control_bytes: usize,
        all_id_bytes_sha256: String,
        cases: Vec<Case>,
        decode_cases: Vec<Decode>,
        invalid_ids: Vec<Token>,
    }

    #[test]
    #[ignore = "requires the verified public tokenizer bytes and independent Strata oracle"]
    fn real_inkling_tokenizer_matches_strata() {
        let d = PathBuf::from(std::env::var_os("RUSTILIO_INK2_TOKENIZER_PROOF").unwrap());
        let packed = fs::read(d.join("oracle.json")).unwrap();
        assert_eq!(format!("{:x}", Sha256::digest(&packed)), ORACLE_SHA);
        let gold: Oracle = serde_json::from_slice(&packed).unwrap();
        assert_eq!(
            gold.artifact,
            "7f332727f9a3f093dd452a39cc978e6757627e5dad1b0673aa4e75174f236dd6"
        );
        assert_eq!(
            gold.prefix,
            "4aa211d1af0c29821511836e8216a6a73389276971bb4ce9dde361d11c856bad"
        );
        assert_eq!(gold.strata, "91eb3c22e7e3986030e2304a5d6c77d7672c3494");
        assert_eq!(
            (
                gold.ids,
                gold.merge_pairs,
                gold.control_count,
                gold.max_control_bytes
            ),
            (VOCAB_SIZE, 424_413, 60, 30)
        );
        let codec = Inkling2Tokenizer::load(&d.join("tokenizer.json")).unwrap();
        assert_eq!((BOS, EOS, PAD), (200_028, 200_006, 199_999));
        assert_eq!(
            codec
                .encode_controls("<|begin_of_text|><|content_model_end_sampling|><|endoftext|>")
                .unwrap(),
            [BOS, EOS, PAD]
        );
        assert!(
            codec
                .encode("<|begin_of_text|><|content_model_end_sampling|><|endoftext|>")
                .unwrap()
                .iter()
                .all(|&i| i < 199_998)
        );
        let mut digest = Sha256::new();
        for id in 0..VOCAB_SIZE {
            let bytes = codec.decode_bytes(&[id]).unwrap();
            digest.update(u32::try_from(bytes.len()).unwrap().to_le_bytes());
            digest.update(&bytes);
        }
        assert_eq!(format!("{:x}", digest.finalize()), gold.all_id_bytes_sha256);

        assert_eq!(gold.cases.len(), 1402);
        let mut count = 0;
        for (i, c) in gold.cases.iter().enumerate() {
            let ctx = || format!("case {i}: {:?}", c.text);
            let text = codec.encode(&c.text).unwrap();
            let control = codec.encode_controls(&c.text).unwrap();
            assert_eq!(text, c.plain, "plain IDs {}", ctx());
            assert_eq!(control, c.explicit, "control IDs {}", ctx());
            assert_eq!(codec.decode(&text).unwrap(), c.text, "plain text {}", ctx());
            assert_eq!(
                codec.decode_bytes(&control).unwrap(),
                c.text.as_bytes(),
                "control bytes {}",
                ctx()
            );
            count += text.len() + control.len();
        }
        assert_eq!(count, 167_827);
        for c in gold.decode_cases {
            assert_eq!(codec.decode(&c.ids).unwrap(), c.text);
            assert_eq!(codec.decode_bytes(&c.ids).unwrap(), c.bytes);
        }
        assert_eq!(gold.invalid_ids, [200_058, 201_023, 201_024, u32::MAX]);
        for id in gold.invalid_ids {
            assert!(codec.decode_bytes(&[id]).is_err());
            assert!(codec.decode(&[BOS, id, EOS]).is_err());
        }
        let mut bad = tempfile::NamedTempFile::new().unwrap();
        let mut asset = fs::read(d.join("tokenizer.json")).unwrap();
        asset[0] ^= 1;
        bad.write_all(&asset).unwrap();
        let Err(err) = Inkling2Tokenizer::load(bad.path()) else {
            panic!("loaded a same-length corrupt artifact")
        };
        assert!(err.to_string().contains("pinned first-party artifact"));
        println!(
            "exact {count} IDs and {VOCAB_SIZE} decoded token bytes; digest and invalid-ID gates passed"
        );
    }
}
