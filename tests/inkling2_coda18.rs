// completion audit wiring (2027-01-01): requirements this file proves.
// spec: inkling2-coda-entry-01
//   inkling2-coda-entry-01 - the controlled first coda visit commits only after every stage

#![cfg(feature = "gguf")]

use rustilio_engine::{
    Cpu, Error,
    gguf::Index,
    inkling2::coda_entry::{CodaEntry18, CodaEntryInput},
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Read, Seek, SeekFrom},
    path::PathBuf,
};

#[path = "support/inkling_ranges.rs"]
mod ranges;
use ranges::{Pack, Ranges, Span};

#[derive(Deserialize)]
struct Golden {
    ids: [u32; 5],
    physical_layer: u32,
    paths: Vec<Step>,
    ranges: Vec<Span>,
}
#[derive(Deserialize)]
struct Step {
    depth_states: [Vec<f32>; 4],
    attention_mix: [f32; 4],
    attention_in: Vec<f32>,
    attention: Vec<f32>,
    mlp_mix: [f32; 5],
    mlp_in: Vec<f32>,
    router: Vec<f32>,
    experts: Vec<usize>,
    route: Vec<f32>,
    moe: Vec<f32>,
    post: Vec<f32>,
    hidden: Vec<f32>,
    cutoff: f32,
}
impl Step {
    fn input(&self) -> CodaEntryInput<'_> {
        let [embedding, prelude, later_core_boundary, current] =
            self.depth_states.each_ref().map(Vec::as_slice);
        CodaEntryInput {
            embedding,
            prelude,
            later_core_boundary,
            current,
        }
    }
}
struct NoIo;
impl Read for NoIo {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        panic!("invalid coda request reached read")
    }
}
impl Seek for NoIo {
    fn seek(&mut self, _: SeekFrom) -> io::Result<u64> {
        panic!("invalid coda request reached seek")
    }
}

fn assert_same_bits(a: &[f32], b: &[f32]) {
    assert_eq!(a.len(), b.len());
    for (i, (x, y)) in a.iter().zip(b).enumerate() {
        assert_eq!(x.to_bits(), y.to_bits(), "bit mismatch at lane {i}");
    }
}

fn max_delta(got: &[f32], expected: &[f32]) -> f32 {
    assert_eq!(got.len(), expected.len());
    assert!(got.iter().chain(expected).all(|x| x.is_finite()));
    got.iter()
        .zip(expected)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f32::max)
}

#[test]
#[ignore = "requires pinned physical-layer-18 provider ranges and the controlled input oracle"]
fn actual_coda_entry_commits_only_after_every_stage_on_controlled_predecessors() {
    let dir = PathBuf::from(
        std::env::var_os("RUSTILIO_INK2_CODA18_PROOF").expect("coda test proof path"),
    );
    let prefix = fs::read(dir.join("prefix.bin")).unwrap();
    assert_eq!(
        format!("{:x}", Sha256::digest(&prefix)),
        "4aa211d1af0c29821511836e8216a6a73389276971bb4ce9dde361d11c856bad"
    );
    let index = Index::parse_prefix(&prefix, 17_629_760_736).unwrap();
    let raw = fs::read(dir.join("oracle.json")).unwrap();
    assert_eq!(
        format!("{:x}", Sha256::digest(&raw)),
        "0e3602d60a66002e1134f2d17a904a12093dee4834a37e3aa93e6a7fd0dc6b7f"
    );
    let proof: Golden = serde_json::from_slice(&raw).unwrap();
    assert_eq!(proof.ids, [10, 50, 4096, 8901, 50]);
    assert_eq!(proof.physical_layer, 18);
    assert_eq!(proof.paths.len(), 5);
    assert_eq!(proof.ranges.len(), 72);
    let checked = Ranges::load(
        &dir,
        proof.ranges,
        include_str!("../scripts/inkling2-coda18-ranges.tsv"),
    );
    let mut file = Pack {
        parts: [&checked],
        offset: 0,
        deny: None,
    };
    let mut engine = CodaEntry18::bind(&index).unwrap();
    let mut clean = CodaEntry18::bind(&index).unwrap();
    let mut maxima = [0.0_f32; 10];
    let max = [2e-6, 3e-5, 1e-3, 1e-5, 1.5e-3, 2e-4, 1e-4, 1e-3, 1e-3, 1e-3];
    let labels = [
        "attention mix",
        "attention in",
        "attention",
        "mlp mix",
        "mlp in",
        "router",
        "route",
        "moe",
        "post",
        "hidden",
    ];
    let p = &proof.paths[0];
    let h = &p.depth_states[0];
    let mut invalid = h.clone();
    invalid[0] = f32::NAN;
    assert!(
        engine
            .step(
                &mut NoIo,
                &Cpu,
                CodaEntryInput {
                    current: &h[..h.len() - 1],
                    ..p.input()
                }
            )
            .is_err()
    );
    assert!(
        engine
            .step(
                &mut NoIo,
                &Cpu,
                CodaEntryInput {
                    later_core_boundary: &invalid,
                    ..p.input()
                }
            )
            .is_err()
    );
    assert_eq!(engine.position(), 0);
    for (pos, want) in proof.paths.iter().enumerate() {
        assert_eq!(engine.position(), pos);
        let control = clean.step(&mut file, &Cpu, want.input()).unwrap();
        if pos == 2 {
            file.deny = Some(index.tensors["blk.18.ffn_post_conv.weight"].offset());
            assert!(matches!(engine.step(&mut file, &Cpu, want.input()),
                Err(Error::Backend(msg)) if msg.contains("deliberate final MLP convolution read failure")));
            assert_eq!(engine.position(), pos);
            file.deny = None;
        }
        let got = engine.step(&mut file, &Cpu, want.input()).unwrap();
        assert_eq!(engine.position(), pos + 1);
        assert_eq!(got.new_boundary, want.depth_states[3]);
        assert!(got.attention.dynamic_kv_taps.is_none());
        assert_eq!(got.experts.expert_ids, want.experts);
        assert!(want.cutoff > 1e-3);
        assert_same_bits(&got.hidden, &control.hidden);
        assert_same_bits(
            &got.attention.post_convolution,
            &control.attention.post_convolution,
        );
        assert_same_bits(&got.mlp_post, &control.mlp_post);
        for (i, (a, b)) in [
            (&got.attention_mix[..], &want.attention_mix[..]),
            (&got.attention_in, &want.attention_in),
            (&got.attention.post_convolution, &want.attention),
            (&got.mlp_mix, &want.mlp_mix),
            (&got.mlp_input, &want.mlp_in),
            (&got.experts.logits, &want.router),
            (&got.experts.expert_weights, &want.route),
            (&got.experts.values, &want.moe),
            (&got.mlp_post, &want.post),
            (&got.hidden, &want.hidden),
        ]
        .into_iter()
        .enumerate()
        {
            let peak = max_delta(a, b);
            maxima[i] = maxima[i].max(peak);
            assert!(
                peak <= max[i],
                "position {pos}, {}: peak {peak} > {}",
                labels[i],
                max[i]
            );
        }
    }
    println!("physical layer 18 max abs by field {labels:?}: {maxima:?}");
}
