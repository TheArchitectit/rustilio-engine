// completion audit wiring (2027-01-01): requirements this file proves.
// spec: inkling2-sampled-output-head-01
//   inkling2-sampled-output-head-01 - output depth and sampled logits stay isolated under unpadded bounds

#![cfg(feature = "gguf")]

use rustilio_engine::{
    Backend, Cpu, Error, Matrix, Result,
    gguf::{Index, Metadata},
    inkling2::output_head::OutputHead,
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Cursor, Read, Seek, SeekFrom},
    path::PathBuf,
};

#[path = "support/inkling_ranges.rs"]
mod ranges;
use ranges::{Pack, Ranges, Span};

#[derive(Deserialize)]
struct Reference {
    ids: Vec<u32>,
    scored_ids: Vec<u32>,
    padded_ids: Vec<u32>,
    ranges: Vec<Span>,
    cases: Vec<Case>,
}
#[derive(Deserialize)]
struct Case {
    id: u32,
    states: [Vec<f32>; 5],
    depth_weights: [f32; 5],
    mixed: Vec<f32>,
    normalized: Vec<f32>,
    scores: Vec<f32>,
    strong_scores: Vec<f32>,
}

fn peak(got: &[f32], wanted: &[f32], limit: f32) -> f32 {
    assert_eq!(got.len(), wanted.len());
    assert!(got.iter().chain(wanted).all(|x| x.is_finite()));
    let e = got
        .iter()
        .zip(wanted)
        .map(|(&x, &y)| (x - y).abs())
        .fold(0.0, f32::max);
    assert!(e <= limit, "peak {e} > {limit}");
    e
}

struct NoIo;
impl Read for NoIo {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        panic!("invalid request read from its source")
    }
}
impl Seek for NoIo {
    fn seek(&mut self, _: SeekFrom) -> io::Result<u64> {
        panic!("invalid request sought within its source")
    }
}

struct InvalidScores(bool);
impl Backend for InvalidScores {
    fn matvec(&self, _weights: Matrix<'_>, _input: &[f32]) -> Result<Vec<f32>> {
        Ok(if self.0 { vec![f32::NAN] } else { vec![] })
    }
}

#[test]
#[ignore = "requires pinned range provider proof and controlled first-pass inputs"]
fn actual_inkling_cpu_output_depth_and_sampled_head_with_unpadded_bounds() {
    let at =
        PathBuf::from(std::env::var_os("RUSTILIO_INK2_OUTPUT_HEAD_PROOF").expect("proof path"));
    let source = fs::read(at.join("oracle.json")).unwrap();
    assert_eq!(
        format!("{:x}", Sha256::digest(&source)),
        "831a4296e73fad3dd80909159f50203a6aaf19c5e055095fb9ca2261f370ad9f"
    );
    let oracle: Reference = serde_json::from_slice(&source).unwrap();
    assert_eq!(oracle.ids, [10, 50, 4096, 8901, 50]);
    assert_eq!(oracle.cases.len(), oracle.ids.len());
    assert_eq!(
        oracle.scored_ids,
        [
            0, 10, 50, 4096, 8901, 99999, 199999, 200001, 200004, 200006, 200008, 200010, 200057
        ]
    );
    assert_eq!(oracle.padded_ids, [200058, 201023]);
    assert_eq!(oracle.ranges.len(), 17);
    let prefix = fs::read(at.join("prefix.bin")).unwrap();
    assert_eq!(
        format!("{:x}", Sha256::digest(&prefix)),
        "4aa211d1af0c29821511836e8216a6a73389276971bb4ce9dde361d11c856bad"
    );
    let mut index = Index::parse_prefix(&prefix, 17_629_760_736).unwrap();
    {
        let head = OutputHead::bind(&index).unwrap();
        let pin = Ranges::load(
            &at,
            oracle.ranges,
            include_str!("../scripts/inkling2-output-head-ranges.tsv"),
        );
        let mut source = Pack {
            parts: [&pin],
            offset: 0,
            deny: None,
        };
        let mut maxima = [0.0_f32; 5];
        let mut clipped = 0;
        for (case, id) in oracle.cases.iter().zip(oracle.ids) {
            assert_eq!(case.id, id);
            let [a, b, c, d, current] = case.states.each_ref().map(Vec::as_slice);
            let out = head.mix(&mut source, [a, b, c, d], current).unwrap();
            let controlled_strong = case.normalized.iter().map(|x| x * 64.0).collect::<Vec<_>>();
            let scores = oracle
                .scored_ids
                .iter()
                .map(|&id| {
                    head.score_span(&mut source, &Cpu, &out.normalized, id, 1)
                        .unwrap()[0]
                })
                .collect::<Vec<_>>();
            let strong = oracle
                .scored_ids
                .iter()
                .map(|&id| {
                    head.score_span(&mut source, &Cpu, &controlled_strong, id, 1)
                        .unwrap()[0]
                })
                .collect::<Vec<_>>();
            let errors = [
                peak(&out.depth_weights, &case.depth_weights, 2e-6),
                peak(&out.mixed, &case.mixed, 2e-5),
                peak(&out.normalized, &case.normalized, 5e-5),
                peak(&scores, &case.scores, 1e-4),
                peak(&strong, &case.strong_scores, 2e-4),
            ];
            for (total, delta) in maxima.iter_mut().zip(errors) {
                *total = total.max(delta);
            }
            assert!(scores.iter().chain(&strong).all(|x| x.abs() <= 30.0));
            clipped += strong.iter().filter(|&&x| x.abs() >= 29.9).count();
        }
        assert!(clipped > 0);
        println!(
            "maxima depth/mixed/normalized/raw-fixture/cap-stress {maxima:?}, saturation cases {clipped}"
        );
        let h = &oracle.cases[0].normalized;
        let mut in_prefix = Cursor::new(&prefix);
        let tile = head.score_span(&mut in_prefix, &Cpu, h, 0, 455).unwrap();
        assert_eq!(tile.len(), 455);
        for i in [0, 1, 2, 454] {
            assert_eq!(
                tile[i],
                head.score_span(&mut in_prefix, &Cpu, h, i as u32, 1)
                    .unwrap()[0]
            );
        }
        assert_eq!(
            head.score_span(&mut source, &Cpu, h, 200057, 1)
                .unwrap()
                .len(),
            1
        );
        for (first, count) in [
            (200058, 1),
            (201023, 1),
            (200057, 2),
            (u32::MAX, 1),
            (0, 0),
            (0, 456),
        ] {
            assert!(matches!(
                head.score_span(&mut NoIo, &Cpu, h, first, count),
                Err(Error::Request(_))
            ));
        }
        let mut nonfinite = h.clone();
        nonfinite[0] = f32::NAN;
        for bad in [&h[..h.len() - 1], nonfinite.as_slice()] {
            assert!(matches!(
                head.score_span(&mut NoIo, &Cpu, bad, 0, 1),
                Err(Error::Request(_))
            ));
            assert!(matches!(
                head.mix(&mut NoIo, [bad, h, h, h], h),
                Err(Error::Request(_))
            ));
            assert!(matches!(
                head.mix(&mut NoIo, [h, h, h, h], bad),
                Err(Error::Request(_))
            ));
        }
        let mut overflowing = h.clone();
        overflowing[0] = 1e20;
        assert!(head.mix(&mut source, [&overflowing, h, h, h], h).is_err());
        for missing in ["output_res_query.weight", "output_norm.weight"] {
            source.deny = Some(index.tensors[missing].offset());
            assert!(head.mix(&mut source, [h, h, h, h], h).is_err());
        }
        source.deny = None;
        for backend in [InvalidScores(true), InvalidScores(false)] {
            assert!(matches!(
                head.score_span(&mut source, &backend, h, 0, 1),
                Err(Error::InvalidLogits)
            ));
        }
        assert!(
            head.score_span(&mut Cursor::new([]), &Cpu, h, 0, 1)
                .is_err()
        );
    }
    index.metadata.insert(
        "inkling2_loop.vocab_size_unpadded".into(),
        Metadata::U32(201024),
    );
    assert!(OutputHead::bind(&index).is_err());
}
