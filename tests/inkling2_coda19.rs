// completion audit wiring (2027-01-01): requirements this file proves.
// spec: inkling2-coda-continuation-01
//   inkling2-coda-continuation-01 - packed interior coda keeps the bank and adds the current token

#![cfg(feature = "gguf")]

use rustilio_engine::{
    Cpu, Error,
    gguf::Index,
    inkling2::coda_entry::{
        CodaEntry18, CodaEntryInput, CodaStatic19, CodaStaticInput, CodaStaticOutput,
    },
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{fs, path::PathBuf};
#[path = "support/inkling_ranges.rs"]
mod ranges;
use ranges::{Pack, Ranges, Span};

#[derive(Deserialize)]
struct Entry {
    ids: [u32; 5],
    physical_layer: u32,
    ranges: Vec<Span>,
    paths: Vec<EntryRow>,
}
#[derive(Deserialize)]
struct EntryRow {
    depth_states: [Vec<f32>; 4],
}
#[derive(Deserialize)]
struct Oracle {
    ids: [u32; 5],
    physical_layer: u32,
    ranges: Vec<Span>,
    paths: Vec<Row>,
}
#[derive(Deserialize)]
struct Row {
    depth_states: [Vec<f32>; 5],
    attention_mix: [f32; 5],
    attention_in: Vec<f32>,
    attention: Vec<f32>,
    attention_residual: Vec<f32>,
    mlp_mix: [f32; 5],
    mlp_in: Vec<f32>,
    router: Vec<f32>,
    experts: Vec<usize>,
    route: Vec<f32>,
    moe: Vec<f32>,
    post: Vec<f32>,
    hidden: Vec<f32>,
}
impl Row {
    fn controlled(&self) -> CodaStaticInput<'_> {
        let [a, b, c, d, current] = self.depth_states.each_ref().map(Vec::as_slice);
        CodaStaticInput {
            bank: [a, b, c, d],
            current,
        }
    }
}
fn bits_same(a: &[f32], b: &[f32]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits())
}
fn peak(a: &[f32], b: &[f32]) -> f32 {
    assert_eq!(a.len(), b.len());
    assert!(a.iter().chain(b).all(|x| x.is_finite()));
    a.iter()
        .zip(b)
        .map(|(x, y)| (x - y).abs())
        .fold(0.0, f32::max)
}
fn track(g: &CodaStaticOutput, w: &Row, maxima: &mut [f32; 11]) {
    assert_eq!(g.experts.expert_ids, w.experts);
    assert!(g.attention.dynamic_kv_taps.is_none());
    let v = [
        (&g.attention_mix[..], &w.attention_mix[..]),
        (&g.attention_in, &w.attention_in),
        (&g.attention.post_convolution, &w.attention),
        (&g.attention_residual, &w.attention_residual),
        (&g.mlp_mix, &w.mlp_mix),
        (&g.mlp_input, &w.mlp_in),
        (&g.experts.logits, &w.router),
        (&g.experts.expert_weights, &w.route),
        (&g.experts.values, &w.moe),
        (&g.mlp_post, &w.post),
        (&g.hidden, &w.hidden),
    ];
    for (m, (a, b)) in maxima.iter_mut().zip(v) {
        *m = m.max(peak(a, b));
    }
}

#[test]
#[ignore = "requires exact packed coda-entry and layer-19 provider proofs"]
fn packed_interior_coda_keeps_bank_and_adds_current_in_controlled_and_linked_visits() {
    let a = PathBuf::from(std::env::var_os("RUSTILIO_INK2_CODA18_PROOF").expect("coda entry path"));
    let b =
        PathBuf::from(std::env::var_os("RUSTILIO_INK2_CODA19_PROOF").expect("coda interior path"));
    let prefix = fs::read(a.join("prefix.bin")).unwrap();
    assert_eq!(
        format!("{:x}", Sha256::digest(&prefix)),
        "4aa211d1af0c29821511836e8216a6a73389276971bb4ce9dde361d11c856bad"
    );
    assert_eq!(prefix, fs::read(b.join("prefix.bin")).unwrap());
    let i = Index::parse_prefix(&prefix, 17_629_760_736).unwrap();
    let ar = fs::read(a.join("oracle.json")).unwrap();
    let br = fs::read(b.join("oracle.json")).unwrap();
    assert_eq!(
        format!("{:x}", Sha256::digest(&ar)),
        "0e3602d60a66002e1134f2d17a904a12093dee4834a37e3aa93e6a7fd0dc6b7f"
    );
    assert_eq!(
        format!("{:x}", Sha256::digest(&br)),
        "d68ea55bce03271bfa42f218da09ba022173a1f38e01ac8b45a97685825bff2d"
    );
    let entry: Entry = serde_json::from_slice(&ar).unwrap();
    let test: Oracle = serde_json::from_slice(&br).unwrap();
    assert_eq!((entry.physical_layer, test.physical_layer), (18, 19));
    assert_eq!(test.ids, [10, 50, 4096, 8901, 50]);
    assert_eq!(entry.ids, test.ids);
    assert_eq!((entry.paths.len(), test.paths.len()), (5, 5));
    assert_eq!((entry.ranges.len(), test.ranges.len()), (72, 76));
    let ap = Ranges::load(
        &a,
        entry.ranges,
        include_str!("../scripts/inkling2-coda18-ranges.tsv"),
    );
    let bp = Ranges::load(
        &b,
        test.ranges,
        include_str!("../scripts/inkling2-coda19-ranges.tsv"),
    );
    let mut file = Pack {
        parts: [&ap, &bp],
        offset: 0,
        deny: None,
    };
    let mut layer18 = CodaEntry18::bind(&i).unwrap();
    let mut controlled = CodaStatic19::bind(&i).unwrap();
    let mut linked = CodaStatic19::bind(&i).unwrap();
    let mut direct_max = [0.0; 11];
    let mut link_max = [0.0; 11];
    let mut direct_clean = CodaStatic19::bind(&i).unwrap();
    for (pos, (pre, gold)) in entry.paths.iter().zip(&test.paths).enumerate() {
        let [embedding, prelude, later_core_boundary, current] =
            pre.depth_states.each_ref().map(Vec::as_slice);
        assert_eq!(controlled.position(), pos);
        let good = direct_clean
            .step(&mut file, &Cpu, gold.controlled())
            .unwrap();
        if pos == 3 {
            file.deny = Some(i.tensors["blk.19.ffn_post_conv.weight"].offset());
            assert!(
                matches!(controlled.step(&mut file,&Cpu,gold.controlled()),Err(Error::Backend(msg)) if msg.contains("deliberate final MLP convolution read failure"))
            );
            assert_eq!(controlled.position(), pos);
            file.deny = None;
        }
        let out = controlled.step(&mut file, &Cpu, gold.controlled()).unwrap();
        assert!(bits_same(&out.hidden, &good.hidden));
        assert!(bits_same(&out.attention_residual, &good.attention_residual));
        assert!(bits_same(&out.mlp_post, &good.mlp_post));
        let built = layer18
            .step(
                &mut file,
                &Cpu,
                CodaEntryInput {
                    embedding,
                    prelude,
                    later_core_boundary,
                    current,
                },
            )
            .unwrap();
        let stepped = linked
            .step(
                &mut file,
                &Cpu,
                CodaStaticInput {
                    bank: [embedding, prelude, later_core_boundary, &built.new_boundary],
                    current: &built.hidden,
                },
            )
            .unwrap();
        assert_eq!(
            (controlled.position(), linked.position(), layer18.position()),
            (pos + 1, pos + 1, pos + 1)
        );
        track(&out, gold, &mut direct_max);
        track(&stepped, gold, &mut link_max);
    }
    println!(
        "isolated coda layer 19 max errors {direct_max:?}; linked controlled coda layers 18->19 max errors {link_max:?}"
    );
    for (mode, observed, bounds) in [
        (
            "isolated",
            direct_max,
            [
                2e-6, 3e-5, 5e-4, 5e-4, 1e-5, 5e-4, 2e-4, 1e-4, 3e-4, 4e-4, 4e-4,
            ],
        ),
        (
            "linked",
            link_max,
            [
                2e-6, 1e-4, 7e-4, 8e-4, 1e-5, 1e-3, 2e-4, 1e-4, 5e-4, 6e-4, 8e-4,
            ],
        ),
    ] {
        for (i, (got, limit)) in observed.into_iter().zip(bounds).enumerate() {
            assert!(got <= limit, "{mode} field {i}, observed {got} > {limit}");
        }
    }
}
