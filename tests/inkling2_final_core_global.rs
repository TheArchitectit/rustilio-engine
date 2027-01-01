// completion audit wiring (2027-01-01): requirements this file proves.
// spec: inkling2-first-pass-completion-01
//   inkling2-first-pass-completion-01 - the final global visit of the first core pass rolls back eighteen layers

#![cfg(feature = "gguf")]

use rustilio_engine::{
    Cpu, check_parity,
    gguf::Index,
    inkling2::layer_zero::{FirstCorePass, GlobalLayer17, LayerOutput},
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
struct First {
    ranges: Vec<Span>,
    paths: Vec<Embedding>,
}
#[derive(Deserialize)]
struct Embedding {
    embedding: Vec<f32>,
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
    attention_mix: [[f32; 4]; 3],
    attention: Vec<f32>,
    attention_residual: Vec<f32>,
    k_tap: Vec<f32>,
    v_tap: Vec<f32>,
    raw_key: Vec<f32>,
    raw_value: Vec<f32>,
    k_conv: Vec<f32>,
    v_conv: Vec<f32>,
    gated: Vec<f32>,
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
#[ignore = "requires exact provider evidence through the final global visit of the first core pass"]
fn actual_final_first_pass_global_visit_checks_four_entry_queries_and_rolls_back_eighteen_layers() {
    let a = evidence("RUSTILIO_INK2_SWA_PROOF");
    let b = evidence("RUSTILIO_INK2_LAYER_PROOF");
    let c = evidence("RUSTILIO_INK2_STATIC_PROOF");
    let d = evidence("RUSTILIO_INK2_GLOBAL_PROOF");
    let e = evidence("RUSTILIO_INK2_FIRST_CORE_PROOF");
    let f = evidence("RUSTILIO_INK2_CORE_STATIC_PROOF");
    let g = evidence("RUSTILIO_INK2_CORE_GLOBAL_PROOF");
    let h = evidence("RUSTILIO_INK2_SECOND_CORE_STATIC_PROOF");
    let n = evidence("RUSTILIO_INK2_FINAL_CORE_GLOBAL_PROOF");
    let swa: Header = load(&a);
    let first_layer: First = load(&b);
    let static_layers: Header = load(&c);
    let prelude: Earlier = load(&d);
    let first: Header = load(&e);
    let later: Header = load(&f);
    let first_block: Earlier = load(&g);
    let second_static: Earlier = load(&h);
    let target: Reference = load(&n);
    assert_eq!(target.ids, [10, 50, 4096, 8901, 50]);
    assert_eq!(target.layers.len(), 1);
    assert_eq!(target.layers[0].len(), 5);
    assert_eq!(target.ranges.len(), 58);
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
        first_layer.ranges,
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
    let global_core = Ranges::load(
        &g,
        first_block.ranges,
        include_str!("../scripts/inkling2-core-global-ranges.tsv"),
    );
    let second_static_ranges = Ranges::load(
        &h,
        second_static.ranges,
        include_str!("../scripts/inkling2-second-core-static-ranges.tsv"),
    );
    let final_global = Ranges::load(
        &n,
        target.ranges,
        include_str!("../scripts/inkling2-final-core-global-ranges.tsv"),
    );
    let mut file = Pack {
        parts: [
            &swa,
            &layer,
            &static_layers,
            &global,
            &core,
            &later_ranges,
            &global_core,
            &second_static_ranges,
            &final_global,
        ],
        offset: 0,
        deny: None,
    };
    let mut run = FirstCorePass::bind(&index).unwrap();
    let mut control = FirstCorePass::bind(&index).unwrap();
    let mut isolated = GlobalLayer17::bind(&index).unwrap();
    let mut chained_maxima = [0.0_f32; 17];
    let mut isolated_maxima = [0.0_f32; 17];
    for (i, (&id, r)) in target.ids.iter().zip(&target.layers[0]).enumerate() {
        if i == 3 {
            file.deny = Some(index.tensors["blk.17.ffn_post_conv.weight"].offset());
            let err = run.step(&mut file, &Cpu, id).err().unwrap();
            assert!(err.to_string().contains("deliberate final MLP convolution"));
            assert_eq!(run.position(), i);
            file.deny = None;
        }
        let all = run.step(&mut file, &Cpu, id).unwrap();
        let uninterrupted = control.step(&mut file, &Cpu, id).unwrap();
        assert_eq!(all.len(), 18);
        for (j, (g, ctrl)) in all.iter().zip(uninterrupted).enumerate() {
            assert!(
                g.hidden
                    .iter()
                    .map(|x| x.to_bits())
                    .eq(ctrl.hidden.iter().map(|x| x.to_bits())),
                "atomic at position {i}, layer {j}"
            );
        }
        assert_eq!(run.position(), i + 1);
        let prev = &second_static.layers[4][i];
        assert_eq!(all[16].experts.expert_ids, prev.ids);
        check_parity(&prev.hidden, &all[16].hidden, 9e-3, 3e-3).unwrap();
        let isolated = isolated
            .step(
                &mut file,
                &Cpu,
                [
                    &first_layer.paths[i].embedding,
                    &prelude.layers[0][i].hidden,
                    &first_block.layers[0][i].hidden,
                    &prev.hidden,
                ],
            )
            .unwrap();
        assert!(r.cutoff >= 0.0004);
        for (mode, output, maxima) in [
            ("chained", &all[17], &mut chained_maxima),
            ("isolated", &isolated, &mut isolated_maxima),
        ] {
            assert_eq!(
                output.experts.expert_ids, r.ids,
                "{mode} expert rank at position {i}"
            );
            for (stage, (expected, actual)) in comparisons(r, output).into_iter().enumerate() {
                let delta = check_parity(expected, actual, 9e-3, 3e-3).unwrap_or_else(|e| {
                    panic!("{mode} global physical layer 17 position {i}, stage {stage}: {e}")
                });
                maxima[stage] = maxima[stage].max(delta);
            }
        }
    }
    println!("layer 17 chained maximum absolute errors: {chained_maxima:?}");
    println!("layer 17 isolated maximum absolute errors: {isolated_maxima:?}");
}

fn comparisons<'a>(r: &'a Step, g: &'a LayerOutput) -> [(&'a [f32], &'a [f32]); 17] {
    assert!(g.attention_depth_weights.is_none());
    assert!(g.global_attention_depth_weights.is_none());
    assert!(g.core_attention_depth_weights.is_none());
    assert!(g.core_global_attention_depth_weights.is_none());
    let mix = g
        .second_block_global_attention_depth_weights
        .as_ref()
        .unwrap();
    let taps = g.attention.dynamic_kv_taps.as_ref().unwrap();
    [
        (r.attention_mix.as_flattened(), mix.as_flattened()),
        (&r.k_tap, &taps[0]),
        (&r.v_tap, &taps[1]),
        (&r.raw_key, &g.attention.key_before_short_conv),
        (&r.raw_value, &g.attention.value_before_short_conv),
        (&r.k_conv, &g.attention.key_after_short_conv),
        (&r.v_conv, &g.attention.value_after_short_conv),
        (&r.gated, &g.attention.gated_attention),
        (&r.attention, &g.attention.post_convolution),
        (&r.attention_residual, &g.attention_residual),
        (&r.mlp_mix, &g.depth_weights),
        (&r.mlp_input, &g.mlp_input),
        (&r.logits, &g.experts.logits),
        (&r.route, &g.experts.expert_weights),
        (&r.moe, &g.experts.values),
        (&r.post, &g.post_mlp_convolution),
        (&r.hidden, &g.hidden),
    ]
}
