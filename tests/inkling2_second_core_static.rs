// completion audit wiring (2027-01-01): requirements this file proves.
// spec: inkling2-second-core-block-boundary-01
//   inkling2-second-core-block-boundary-01 - the second static core checks the new boundary bank and rolls back atomically

#![cfg(feature = "gguf")]

use rustilio_engine::{
    Cpu, check_parity, gguf::Index, inkling2::layer_zero::SecondCoreStaticSegment,
};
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
    attention_mix: Vec<f32>,
    attention: Vec<f32>,
    attention_residual: Vec<f32>,
    mlp_mix: [f32; 4],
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
#[ignore = "requires exact provider evidence through the second static core segment"]
fn actual_second_static_core_checks_new_boundary_bank_and_atomic_rollback() {
    let a = evidence("RUSTILIO_INK2_SWA_PROOF");
    let b = evidence("RUSTILIO_INK2_LAYER_PROOF");
    let c = evidence("RUSTILIO_INK2_STATIC_PROOF");
    let d = evidence("RUSTILIO_INK2_GLOBAL_PROOF");
    let e = evidence("RUSTILIO_INK2_FIRST_CORE_PROOF");
    let f = evidence("RUSTILIO_INK2_CORE_STATIC_PROOF");
    let g = evidence("RUSTILIO_INK2_CORE_GLOBAL_PROOF");
    let h = evidence("RUSTILIO_INK2_SECOND_CORE_STATIC_PROOF");
    let swa: Header = load(&a);
    let layer: Header = load(&b);
    let static_layers: Header = load(&c);
    let prelude: Header = load(&d);
    let first: Header = load(&e);
    let later: Header = load(&f);
    let core_global: Earlier = load(&g);
    let target: Reference = load(&h);
    assert_eq!(target.ids, [10, 50, 4096, 8901, 50]);
    assert_eq!(target.layers.len(), 5);
    assert!(
        target
            .layers
            .iter()
            .all(|layer| layer.len() == target.ids.len())
    );
    assert_eq!(target.ranges.len(), 320);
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
    let later_ranges = Ranges::load(
        &f,
        later.ranges,
        include_str!("../scripts/inkling2-core-static-ranges.tsv"),
    );
    let core_global_ranges = Ranges::load(
        &g,
        core_global.ranges,
        include_str!("../scripts/inkling2-core-global-ranges.tsv"),
    );
    let target_ranges = Ranges::load(
        &h,
        target.ranges,
        include_str!("../scripts/inkling2-second-core-static-ranges.tsv"),
    );
    let mut file = Pack {
        parts: [
            &swa,
            &layer,
            &static_layers,
            &global,
            &core,
            &later_ranges,
            &core_global_ranges,
            &target_ranges,
        ],
        offset: 0,
        deny: None,
    };
    let mut run = SecondCoreStaticSegment::bind(&index).unwrap();
    let mut control = SecondCoreStaticSegment::bind(&index).unwrap();
    let mut maxima = [[0.0_f32; 10]; 5];
    for (i, &id) in target.ids.iter().enumerate() {
        if i == 3 {
            for name in ["blk.12.ffn_post_conv.weight", "blk.16.ffn_post_conv.weight"] {
                file.deny = Some(index.tensors[name].offset());
                let err = run.step(&mut file, &Cpu, id).err().unwrap();
                assert!(err.to_string().contains("deliberate final MLP convolution"));
                assert_eq!(run.position(), i);
            }
            file.deny = None;
        }
        let all = run.step(&mut file, &Cpu, id).unwrap();
        let uninterrupted = control.step(&mut file, &Cpu, id).unwrap();
        assert_eq!(run.position(), i + 1);
        assert_eq!(all.len(), 17);
        assert_eq!(all[11].experts.expert_ids, core_global.layers[0][i].ids);
        check_parity(
            &core_global.layers[0][i].hidden,
            &all[11].hidden,
            9e-3,
            3e-3,
        )
        .unwrap();
        for (j, (g, ctrl)) in all.iter().zip(uninterrupted).enumerate() {
            assert!(
                g.hidden
                    .iter()
                    .map(|x| x.to_bits())
                    .eq(ctrl.hidden.iter().map(|x| x.to_bits())),
                "atomic at position {i}, layer {j}"
            );
        }
        for (j, (layer, maxima)) in target.layers.iter().zip(&mut maxima).enumerate() {
            let physical = j + 12;
            let r = &layer[i];
            let g = &all[physical];
            assert!(r.cutoff > 0.0);
            assert!(g.attention_depth_weights.is_none());
            assert!(g.global_attention_depth_weights.is_none());
            assert!(g.core_global_attention_depth_weights.is_none());
            assert!(g.attention.dynamic_kv_taps.is_none());
            assert_eq!(
                g.experts.expert_ids, r.ids,
                "expert rank at layer {physical}, position {i}"
            );
            let mix: &[f32] = if physical == 12 {
                assert_eq!(g.attention_residual, g.attention.post_convolution);
                assert!(g.second_block_attention_depth_weights.is_none());
                g.core_attention_depth_weights.as_ref().unwrap()
            } else {
                assert!(g.core_attention_depth_weights.is_none());
                g.second_block_attention_depth_weights.as_ref().unwrap()
            };
            let cases: [(&[f32], &[f32]); 10] = [
                (&r.attention_mix, mix),
                (&r.attention, &g.attention.post_convolution),
                (&r.attention_residual, &g.attention_residual),
                (&r.mlp_mix, &g.depth_weights),
                (&r.mlp_input, &g.mlp_input),
                (&r.logits, &g.experts.logits),
                (&r.route, &g.experts.expert_weights),
                (&r.moe, &g.experts.values),
                (&r.post, &g.post_mlp_convolution),
                (&r.hidden, &g.hidden),
            ];
            for (stage, ((expected, actual), max)) in cases.into_iter().zip(maxima).enumerate() {
                let delta = check_parity(expected, actual, 9e-3, 3e-3).unwrap_or_else(|e| {
                    panic!("physical layer {physical} position {i}, stage {stage}: {e}")
                });
                *max = (*max).max(delta);
            }
        }
    }
    for (j, maxima) in maxima.iter().enumerate() {
        println!(
            "physical layer {} maximum absolute errors across ten stages: {maxima:?}",
            j + 12
        );
    }
}
