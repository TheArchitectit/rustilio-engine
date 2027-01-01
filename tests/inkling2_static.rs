// completion audit wiring (2027-01-01): requirements this file proves.
// spec: inkling2-static-prelude-01, inkling2-static-prelude-02
//   inkling2-static-prelude-01 - five true static layers match the independent causal stack
//   inkling2-static-prelude-02 - every staged position and layer retries atomically

#![cfg(feature = "gguf")]

use rustilio_engine::{Cpu, check_parity, gguf::Index, inkling2::layer_zero::StaticPrelude};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{fs, path::Path};

#[path = "support/inkling_ranges.rs"]
mod ranges;
use ranges::{Pack, Ranges, Span};

#[derive(Deserialize)]
struct Header {
    ranges: Vec<Span>,
}
#[derive(Deserialize)]
struct First {
    ranges: Vec<Span>,
    paths: Vec<FirstPosition>,
}
#[derive(Deserialize)]
struct FirstPosition {
    hidden: Vec<f32>,
    ids: Vec<usize>,
}
#[derive(Deserialize)]
struct Reference {
    ids: Vec<u32>,
    ranges: Vec<Span>,
    layers: Vec<Vec<Position>>,
}
#[derive(Deserialize)]
struct Position {
    attention: Vec<f32>,
    attention_mix: Vec<f32>,
    attention_residual: Vec<f32>,
    mlp_mix: Vec<f32>,
    mlp_input: Vec<f32>,
    logits: Vec<f32>,
    ids: Vec<usize>,
    route: Vec<f32>,
    moe: Vec<f32>,
    post: Vec<f32>,
    hidden: Vec<f32>,
    cutoff: f32,
}

fn evidence(var: &str) -> std::path::PathBuf {
    std::env::var_os(var).expect(var).into()
}
fn load<T: serde::de::DeserializeOwned>(dir: &Path) -> T {
    serde_json::from_slice(&fs::read(dir.join("oracle.json")).unwrap()).unwrap()
}

#[test]
#[ignore = "requires exact independent SWA, layer-zero and static continuation evidence"]
fn actual_inkling2_five_static_layers_match_the_independent_causal_stack() {
    let a = evidence("RUSTILIO_INK2_SWA_PROOF");
    let b = evidence("RUSTILIO_INK2_LAYER_PROOF");
    let c = evidence("RUSTILIO_INK2_STATIC_PROOF");
    let prior: Header = load(&a);
    let first: First = load(&b);
    let later: Reference = load(&c);
    assert_eq!(later.ids, [10, 50, 4096, 8901, 50]);
    assert_eq!(first.paths.len(), 5);
    assert_eq!(later.layers.len(), 4);
    assert!(later.layers.iter().all(|l| l.len() == 5));
    assert_eq!(
        (prior.ranges.len(), first.ranges.len(), later.ranges.len()),
        (19, 71, 312)
    );
    let prefix = fs::read(a.join("prefix.bin")).unwrap();
    assert_eq!(
        format!("{:x}", Sha256::digest(&prefix)),
        "4aa211d1af0c29821511836e8216a6a73389276971bb4ce9dde361d11c856bad"
    );
    let index = Index::parse_prefix(&prefix, 17_629_760_736).unwrap();
    let swa = Ranges::load(
        &a,
        prior.ranges,
        include_str!("../scripts/inkling2-swa-ranges.tsv"),
    );
    let first_ranges = Ranges::load(
        &b,
        first.ranges,
        include_str!("../scripts/inkling2-layer-ranges.tsv"),
    );
    let later_ranges = Ranges::load(
        &c,
        later.ranges,
        include_str!("../scripts/inkling2-static-ranges.tsv"),
    );
    let mut file = Pack {
        parts: [&swa, &first_ranges, &later_ranges],
        offset: 0,
        deny: None,
    };
    let mut model = StaticPrelude::bind(&index).unwrap();
    let mut control = StaticPrelude::bind(&index).unwrap();
    let mut max = [[0.0_f32; 10]; 4];
    for (i, &id) in later.ids.iter().enumerate() {
        if i == 3 {
            file.deny = Some(index.tensors["blk.4.ffn_post_conv.weight"].offset());
            let err = model.step(&mut file, &Cpu, id).err().unwrap();
            assert!(err.to_string().contains("deliberate final MLP convolution"));
            assert_eq!(model.position(), i);
            file.deny = None;
        }
        let got = model.step(&mut file, &Cpu, id).unwrap();
        let uninterrupted = control.step(&mut file, &Cpu, id).unwrap();
        assert_eq!(model.position(), i + 1);
        assert_eq!(got.len(), 5);
        assert!(got[0].attention_depth_weights.is_none());
        check_parity(&first.paths[i].hidden, &got[0].hidden, 8e-4, 7e-4).unwrap();
        assert_eq!(got[0].experts.expert_ids, first.paths[i].ids);
        for (j, (r, out)) in later
            .layers
            .iter()
            .map(|l| &l[i])
            .zip(&got[1..])
            .enumerate()
        {
            assert!(r.cutoff > 0.0);
            assert_eq!(
                out.experts.expert_ids,
                r.ids,
                "expert ranking in layer {}, token {i}",
                j + 1
            );
            let w = out.attention_depth_weights.unwrap();
            let stage = [
                (&r.attention[..], &out.attention.post_convolution[..]),
                (&r.attention_mix, &w[..]),
                (&r.attention_residual, &out.attention_residual),
                (&r.mlp_mix, &out.depth_weights[..]),
                (&r.mlp_input, &out.mlp_input),
                (&r.logits, &out.experts.logits),
                (&r.route, &out.experts.expert_weights),
                (&r.moe, &out.experts.values),
                (&r.post, &out.post_mlp_convolution),
                (&r.hidden, &out.hidden),
            ];
            for (k, (expected, actual)) in stage.into_iter().enumerate() {
                let error = check_parity(expected, actual, 9e-3, 3e-3)
                    .unwrap_or_else(|e| panic!("position {i}, layer {}, stage {k}: {e}", j + 1));
                max[j][k] = max[j][k].max(error);
            }
        }
        for (j, (actual, reference)) in got.iter().zip(uninterrupted).enumerate() {
            assert_eq!(
                actual.hidden, reference.hidden,
                "atomic joint retry at position {i}, layer {j}"
            );
        }
    }
    println!("physical layers 1 through 4, maximum absolute errors by stage: {max:?}");
}
