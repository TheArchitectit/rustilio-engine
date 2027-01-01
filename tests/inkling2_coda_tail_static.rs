// completion audit wiring (2027-01-01): requirements this file proves.
// spec: inkling2-coda-tail-static-01
//   inkling2-coda-tail-static-01 - the last two static q8 coda visits run atomically

#![cfg(feature = "gguf")]

use rustilio_engine::{
    Cpu, Error,
    gguf::Index,
    inkling2::coda_entry::{
        CodaEntry18, CodaEntryInput, CodaStatic19, CodaStatic20, CodaStaticInput, CodaStaticOutput,
        CodaStaticTail,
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
#[ignore = "requires packed coda provider proofs for physical layers 18 through 22"]
fn atomically_runs_the_last_two_static_q8_coda_visits() {
    const GOLD: [&str; 5] = [
        "0e3602d60a66002e1134f2d17a904a12093dee4834a37e3aa93e6a7fd0dc6b7f",
        "d68ea55bce03271bfa42f218da09ba022173a1f38e01ac8b45a97685825bff2d",
        "59dacf54d31d036a7f39cc169ac5e4d2de000c883731495a4ad9826a361dca5a",
        "039688d03bee37e222b77cf7469c5d82be169f8bf77ada88cf966a6c6d4aa2d2",
        "c6ed54ed8485fcb71db4a2e25584126fea8b7852533ea24f8e40e7c6b2229677",
    ];
    const PINS: [&str; 5] = [
        include_str!("../scripts/inkling2-coda18-ranges.tsv"),
        include_str!("../scripts/inkling2-coda19-ranges.tsv"),
        include_str!("../scripts/inkling2-coda20-ranges.tsv"),
        include_str!("../scripts/inkling2-coda21-ranges.tsv"),
        include_str!("../scripts/inkling2-coda22-ranges.tsv"),
    ];
    let dirs = [18, 19, 20, 21, 22].map(|i| {
        PathBuf::from(
            std::env::var_os(format!("RUSTILIO_INK2_CODA{i}_PROOF")).expect("coda proof directory"),
        )
    });
    let prefix = fs::read(dirs[0].join("prefix.bin")).unwrap();
    assert_eq!(
        format!("{:x}", Sha256::digest(&prefix)),
        "4aa211d1af0c29821511836e8216a6a73389276971bb4ce9dde361d11c856bad"
    );
    let ix = Index::parse_prefix(&prefix, 17_629_760_736).unwrap();
    let [p18, p19, p20, p21, p22] = dirs.each_ref().map(|dir| {
        assert_eq!(prefix, fs::read(dir.join("prefix.bin")).unwrap());
        fs::read(dir.join("oracle.json")).unwrap()
    });
    for (bytes, want) in [&p18, &p19, &p20, &p21, &p22].into_iter().zip(GOLD) {
        assert_eq!(format!("{:x}", Sha256::digest(bytes)), want);
    }
    let entry: Entry = serde_json::from_slice(&p18).unwrap();
    assert_eq!(entry.physical_layer, 18);
    assert_eq!(entry.ids, [10, 50, 4096, 8901, 50]);
    assert_eq!((entry.paths.len(), entry.ranges.len()), (5, 72));
    let [o19, o20, o21, o22] =
        [p19, p20, p21, p22].map(|raw| serde_json::from_slice::<Oracle>(&raw).unwrap());
    for (oracle, (layer, count)) in
        [&o19, &o20, &o21, &o22]
            .into_iter()
            .zip([(19, 76), (20, 76), (21, 74), (22, 78)])
    {
        assert_eq!((oracle.physical_layer, oracle.ranges.len()), (layer, count));
        assert_eq!(oracle.paths.len(), 5);
        assert_eq!(oracle.ids, entry.ids);
    }
    let mut pairs = dirs.iter().zip(PINS);
    let packs = [entry.ranges, o19.ranges, o20.ranges, o21.ranges, o22.ranges].map(|ranges| {
        let (dir, pins) = pairs.next().unwrap();
        Ranges::load(dir, ranges, pins)
    });
    let parts = packs.each_ref();
    let mut file = Pack {
        parts,
        offset: 0,
        deny: None,
    };
    let mut safe = CodaStaticTail::bind(&ix).unwrap();
    let mut denied = CodaStaticTail::bind(&ix).unwrap();
    let mut linked = CodaStaticTail::bind(&ix).unwrap();
    let mut e18 = CodaEntry18::bind(&ix).unwrap();
    let mut e19 = CodaStatic19::bind(&ix).unwrap();
    let mut e20 = CodaStatic20::bind(&ix).unwrap();
    let mut max_fixed = [[0.; 11]; 2];
    let mut max_link = [[0.; 11]; 2];
    for (position, ((pre, r21), r22)) in entry
        .paths
        .iter()
        .zip(&o21.paths)
        .zip(&o22.paths)
        .enumerate()
    {
        let ok = safe.step(&mut file, &Cpu, r21.controlled()).unwrap();
        if position == 3 {
            file.deny = Some(ix.tensors["blk.22.ffn_post_conv.weight"].offset());
            assert!(
                matches!(denied.step(&mut file,&Cpu,r21.controlled()),Err(Error::Backend(msg)) if msg.contains("deliberate final MLP convolution read failure"))
            );
            assert_eq!(denied.position(), position);
            file.deny = None;
        }
        let retry = denied.step(&mut file, &Cpu, r21.controlled()).unwrap();
        for (a, b) in ok.iter().zip(&retry) {
            assert!(bits_same(&a.attention_residual, &b.attention_residual));
            assert!(bits_same(&a.mlp_post, &b.mlp_post));
            assert!(bits_same(&a.hidden, &b.hidden));
            assert_eq!(a.experts.expert_ids, b.experts.expert_ids);
        }
        let [embedding, prelude, later_core_boundary, current] =
            pre.depth_states.each_ref().map(Vec::as_slice);
        let starter = e18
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
        let bank = [
            embedding,
            prelude,
            later_core_boundary,
            &starter.new_boundary,
        ];
        let v19 = e19
            .step(
                &mut file,
                &Cpu,
                CodaStaticInput {
                    bank,
                    current: &starter.hidden,
                },
            )
            .unwrap();
        let v20 = e20
            .step(
                &mut file,
                &Cpu,
                CodaStaticInput {
                    bank,
                    current: &v19.hidden,
                },
            )
            .unwrap();
        let v = linked
            .step(
                &mut file,
                &Cpu,
                CodaStaticInput {
                    bank,
                    current: &v20.hidden,
                },
            )
            .unwrap();
        assert_eq!(
            [denied.position(), safe.position(), linked.position()],
            [position + 1; 3]
        );
        for (j, reference) in [r21, r22].into_iter().enumerate() {
            track(&retry[j], reference, &mut max_fixed[j]);
            track(&v[j], reference, &mut max_link[j]);
        }
    }
    println!(
        "layer-20 oracle input: {max_fixed:?}; Rust linked from controlled layer 18: {max_link:?}"
    );
    for (mode, observed, limits) in [
        (
            "fixed layer-20 input",
            max_fixed,
            [
                [
                    2e-6, 3e-5, 4e-4, 4e-4, 1e-5, 3e-4, 2e-4, 1e-4, 2e-4, 4e-4, 4e-4,
                ],
                [
                    2e-6, 5e-5, 7e-4, 7e-4, 1e-5, 4e-4, 2e-4, 1e-4, 2e-4, 5e-4, 7e-4,
                ],
            ],
        ),
        (
            "linked from layer 18",
            max_link,
            [
                [
                    2e-6, 6e-5, 5e-4, 7e-4, 1e-5, 6e-4, 2e-4, 1e-4, 2e-4, 6e-4, 7e-4,
                ],
                [
                    2e-6, 1e-4, 8e-4, 8e-4, 1e-5, 7e-4, 2e-4, 1e-4, 3e-4, 5e-4, 8e-4,
                ],
            ],
        ),
    ] {
        for (j, (errors, limits)) in observed.into_iter().zip(limits).enumerate() {
            for (field, (got, limit)) in errors.into_iter().zip(limits).enumerate() {
                assert!(
                    got <= limit,
                    "{mode} visit {j} field {field}: {got} > {limit}"
                );
            }
        }
    }
}
