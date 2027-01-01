// completion audit wiring (2027-01-01): requirements this file proves.
// spec: inkling2-coda-q8-01
//   inkling2-coda-q8-01 - the first checked q8 coda layer matches the controlled reference

#![cfg(feature = "gguf")]

use rustilio_engine::{
    Cpu, Error,
    gguf::Index,
    inkling2::coda_entry::{
        CodaEntry18, CodaEntryInput, CodaStatic19, CodaStatic20, CodaStaticInput, CodaStaticOutput,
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
#[ignore = "requires three exact packed coda provider proofs"]
fn first_q8_coda_layer_matches_independent_controlled_and_linked_reference() {
    let [a, b, c] = [18, 19, 20].map(|i| {
        PathBuf::from(
            std::env::var_os(format!("RUSTILIO_INK2_CODA{i}_PROOF")).expect("coda proof directory"),
        )
    });
    let prefix = fs::read(a.join("prefix.bin")).unwrap();
    assert_eq!(
        format!("{:x}", Sha256::digest(&prefix)),
        "4aa211d1af0c29821511836e8216a6a73389276971bb4ce9dde361d11c856bad"
    );
    for prior in [&b, &c] {
        assert_eq!(prefix, fs::read(prior.join("prefix.bin")).unwrap());
    }
    let mut ix = Index::parse_prefix(&prefix, 17_629_760_736).unwrap();
    assert!(rustilio_engine::inkling2::PackedMoe::bind(&ix, 20).is_err());
    let scale = ix.tensors["blk.19.ffn_gate_up_exps.scale"].clone();
    ix.tensors
        .insert("blk.20.ffn_gate_up_exps.scale".into(), scale);
    assert!(
        matches!(CodaStatic20::bind(&ix), Err(Error::Backend(msg)) if msg.contains("unexpected scales"))
    );
    ix.tensors.remove("blk.20.ffn_gate_up_exps.scale");
    let wrong = ix.tensors["blk.19.ffn_down_exps.weight"].clone();
    let right = ix
        .tensors
        .insert("blk.20.ffn_down_exps.weight".into(), wrong)
        .unwrap();
    assert!(
        matches!(CodaStatic20::bind(&ix), Err(Error::Backend(msg)) if msg.contains("ffn_down_exps.weight"))
    );
    ix.tensors
        .insert("blk.20.ffn_down_exps.weight".into(), right);
    let [ar, br, cr] = [&a, &b, &c].map(|dir| fs::read(dir.join("oracle.json")).unwrap());
    for (bytes, want) in [
        (
            &ar,
            "0e3602d60a66002e1134f2d17a904a12093dee4834a37e3aa93e6a7fd0dc6b7f",
        ),
        (
            &br,
            "d68ea55bce03271bfa42f218da09ba022173a1f38e01ac8b45a97685825bff2d",
        ),
        (
            &cr,
            "59dacf54d31d036a7f39cc169ac5e4d2de000c883731495a4ad9826a361dca5a",
        ),
    ] {
        assert_eq!(format!("{:x}", Sha256::digest(bytes)), want);
    }
    let entry: Entry = serde_json::from_slice(&ar).unwrap();
    let previous: Oracle = serde_json::from_slice(&br).unwrap();
    let test: Oracle = serde_json::from_slice(&cr).unwrap();
    assert_eq!(
        [
            entry.physical_layer,
            previous.physical_layer,
            test.physical_layer
        ],
        [18, 19, 20]
    );
    assert_eq!(
        [entry.ids, previous.ids, test.ids],
        [[10, 50, 4096, 8901, 50]; 3]
    );
    assert_eq!(
        [entry.paths.len(), previous.paths.len(), test.paths.len()],
        [5; 3]
    );
    assert_eq!(
        [entry.ranges.len(), previous.ranges.len(), test.ranges.len()],
        [72, 76, 76]
    );
    let ap = Ranges::load(
        &a,
        entry.ranges,
        include_str!("../scripts/inkling2-coda18-ranges.tsv"),
    );
    let bp = Ranges::load(
        &b,
        previous.ranges,
        include_str!("../scripts/inkling2-coda19-ranges.tsv"),
    );
    let cp = Ranges::load(
        &c,
        test.ranges,
        include_str!("../scripts/inkling2-coda20-ranges.tsv"),
    );
    let mut file = Pack {
        parts: [&ap, &bp, &cp],
        offset: 0,
        deny: None,
    };
    let mut entry_session = CodaEntry18::bind(&ix).unwrap();
    let mut previous_session = CodaStatic19::bind(&ix).unwrap();
    let mut direct = CodaStatic20::bind(&ix).unwrap();
    let mut clean = CodaStatic20::bind(&ix).unwrap();
    let mut linked = CodaStatic20::bind(&ix).unwrap();
    let mut exact_errors = [0.; 11];
    let mut link_errors = [0.; 11];
    for (position, (pre, gold)) in entry.paths.iter().zip(&test.paths).enumerate() {
        let [embedding, prelude, later_core_boundary, current] =
            pre.depth_states.each_ref().map(Vec::as_slice);
        assert_eq!(direct.position(), position);
        let good = clean.step(&mut file, &Cpu, gold.controlled()).unwrap();
        if position == 3 {
            file.deny = Some(ix.tensors["blk.20.ffn_post_conv.weight"].offset());
            assert!(
                matches!(direct.step(&mut file,&Cpu,gold.controlled()),Err(Error::Backend(msg)) if msg.contains("deliberate final MLP convolution read failure"))
            );
            assert_eq!(direct.position(), position);
            file.deny = None;
        }
        let out = direct.step(&mut file, &Cpu, gold.controlled()).unwrap();
        assert!(bits_same(&out.attention_residual, &good.attention_residual));
        assert!(bits_same(&out.mlp_post, &good.mlp_post));
        assert!(bits_same(&out.hidden, &good.hidden));
        let e = entry_session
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
        let bank = [embedding, prelude, later_core_boundary, &e.new_boundary];
        let next = previous_session
            .step(
                &mut file,
                &Cpu,
                CodaStaticInput {
                    bank,
                    current: &e.hidden,
                },
            )
            .unwrap();
        let y = linked
            .step(
                &mut file,
                &Cpu,
                CodaStaticInput {
                    bank,
                    current: &next.hidden,
                },
            )
            .unwrap();
        assert_eq!(
            [
                entry_session.position(),
                previous_session.position(),
                direct.position(),
                linked.position()
            ],
            [position + 1; 4]
        );
        track(&out, gold, &mut exact_errors);
        track(&y, gold, &mut link_errors);
    }
    println!(
        "isolated Q8 coda 20 max errors {exact_errors:?}; linked 18->20 coda max errors {link_errors:?}"
    );
    for (mode, observed, bounds) in [
        (
            "isolated",
            exact_errors,
            [
                2e-6, 3e-5, 8e-4, 8e-4, 1e-5, 6e-4, 2e-4, 1e-4, 2e-4, 5e-4, 8e-4,
            ],
        ),
        (
            "linked",
            link_errors,
            [
                2e-6, 1e-4, 7e-4, 8e-4, 1e-5, 8e-4, 2e-4, 1e-4, 2e-4, 7e-4, 8e-4,
            ],
        ),
    ] {
        for (field, (got, limit)) in observed.into_iter().zip(bounds).enumerate() {
            assert!(
                got <= limit,
                "{mode} field {field}, observed {got} > {limit}"
            );
        }
    }
}
