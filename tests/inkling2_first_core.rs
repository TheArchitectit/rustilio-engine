// completion audit wiring (2027-01-01): requirements this file proves.
// spec: inkling2-first-core-visit-01
//   inkling2-first-core-visit-01 - the first packed loop visit extends the prelude and rolls back seven layers

#![cfg(feature = "gguf")]

use rustilio_engine::{Cpu, check_parity, gguf::Index, inkling2::layer_zero::FirstCoreVisit};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[path = "support/inkling_ranges.rs"]
mod ranges;
use ranges::{Pack, Ranges, Span};

#[derive(Deserialize)]
struct Header {
    ranges: Vec<Span>,
}
#[derive(Deserialize)]
struct Earlier {
    ranges: Vec<Span>,
    layers: Vec<Vec<Hidden>>,
}
#[derive(Deserialize)]
struct Hidden {
    hidden: Vec<f32>,
    ids: Vec<usize>,
}
#[derive(Deserialize)]
struct Reference {
    ranges: Vec<Span>,
    ids: Vec<u32>,
    layers: Vec<Vec<Step>>,
}
#[derive(Deserialize)]
struct Step {
    attention_mix: [f32; 2],
    attention: Vec<f32>,
    mlp_mix: [f32; 3],
    mlp_input: Vec<f32>,
    logits: Vec<f32>,
    route: Vec<f32>,
    ids: Vec<usize>,
    moe: Vec<f32>,
    post: Vec<f32>,
    hidden: Vec<f32>,
    cutoff: f32,
}
fn evidence(key: &str) -> PathBuf {
    std::env::var_os(key).expect(key).into()
}
fn load<T: serde::de::DeserializeOwned>(dir: &Path) -> T {
    serde_json::from_slice(&fs::read(dir.join("oracle.json")).unwrap()).unwrap()
}

#[test]
#[ignore = "requires layered exact-range Inkling oracles through first core visit"]
fn actual_first_core_visit_uses_new_depth_bank_and_rolls_back_all_seven_layers() {
    let a = evidence("RUSTILIO_INK2_SWA_PROOF");
    let b = evidence("RUSTILIO_INK2_LAYER_PROOF");
    let c = evidence("RUSTILIO_INK2_STATIC_PROOF");
    let d = evidence("RUSTILIO_INK2_GLOBAL_PROOF");
    let e = evidence("RUSTILIO_INK2_FIRST_CORE_PROOF");
    let swa: Header = load(&a);
    let layer: Header = load(&b);
    let static_layers: Header = load(&c);
    let prelude: Earlier = load(&d);
    let first: Reference = load(&e);
    assert_eq!(first.ids, [10, 50, 4096, 8901, 50]);
    assert_eq!(first.layers.len(), 1);
    assert_eq!(first.layers[0].len(), first.ids.len());
    assert_eq!(first.ranges.len(), 64);
    let prefix = fs::read(a.join("prefix.bin")).unwrap();
    assert_eq!(
        format!("{:x}", Sha256::digest(&prefix)),
        "4aa211d1af0c29821511836e8216a6a73389276971bb4ce9dde361d11c856bad"
    );
    let index = Index::parse_prefix(&prefix, 17_629_760_736).unwrap();
    let swa = Ranges::load(
        &a,
        swa.ranges,
        include_str!("../scripts/inkling2-swa-ranges.tsv"),
    );
    let layer = Ranges::load(
        &b,
        layer.ranges,
        include_str!("../scripts/inkling2-layer-ranges.tsv"),
    );
    let static_layers = Ranges::load(
        &c,
        static_layers.ranges,
        include_str!("../scripts/inkling2-static-ranges.tsv"),
    );
    let global = Ranges::load(
        &d,
        prelude.ranges,
        include_str!("../scripts/inkling2-global-ranges.tsv"),
    );
    let core = Ranges::load(
        &e,
        first.ranges,
        include_str!("../scripts/inkling2-first-core-ranges.tsv"),
    );
    let mut file = Pack {
        parts: [&swa, &layer, &static_layers, &global, &core],
        offset: 0,
        deny: None,
    };
    let mut run = FirstCoreVisit::bind(&index).unwrap();
    let mut control = FirstCoreVisit::bind(&index).unwrap();
    let mut max = [0.0_f32; 9];
    for (i, (&id, r)) in first.ids.iter().zip(&first.layers[0]).enumerate() {
        if i == 3 {
            file.deny = Some(index.tensors["blk.6.ffn_post_conv.weight"].offset());
            let err = run.step(&mut file, &Cpu, id).err().unwrap();
            assert!(err.to_string().contains("deliberate final MLP convolution"));
            assert_eq!(run.position(), i);
            file.deny = None;
        }
        let all = run.step(&mut file, &Cpu, id).unwrap();
        let uninterrupted = control.step(&mut file, &Cpu, id).unwrap();
        assert_eq!(run.position(), i + 1);
        assert_eq!(all.len(), 7);
        assert_eq!(all[5].experts.expert_ids, prelude.layers[0][i].ids);
        check_parity(&prelude.layers[0][i].hidden, &all[5].hidden, 9e-3, 3e-3).unwrap();
        for (j, (g, ctrl)) in all.iter().zip(uninterrupted).enumerate() {
            assert_eq!(g.hidden, ctrl.hidden, "atomic at position {i}, layer {j}");
        }
        let got = &all[6];
        assert!(r.cutoff > 0.0);
        assert_eq!(got.attention_residual, got.attention.post_convolution);
        assert!(got.global_attention_depth_weights.is_none());
        assert!(got.attention.dynamic_kv_taps.is_none());
        assert_eq!(
            got.experts.expert_ids, r.ids,
            "first core expert rank at {i}"
        );
        let mix = got.attention_depth_weights.unwrap();
        let cases = [
            (&r.attention_mix[..], &mix[..]),
            (&r.attention, &got.attention.post_convolution),
            (&r.mlp_mix, &got.depth_weights),
            (&r.mlp_input, &got.mlp_input),
            (&r.logits, &got.experts.logits),
            (&r.route, &got.experts.expert_weights),
            (&r.moe, &got.experts.values),
            (&r.post, &got.post_mlp_convolution),
            (&r.hidden, &got.hidden),
        ];
        for (j, (expected, actual)) in cases.into_iter().enumerate() {
            let delta = check_parity(expected, actual, 9e-3, 3e-3)
                .unwrap_or_else(|e| panic!("physical layer 6 position {i}, stage {j}: {e}"));
            max[j] = max[j].max(delta);
        }
    }
    println!("first core layer maximum absolute errors across nine stages: {max:?}");
}
