// completion audit wiring (2027-01-01): requirements this file proves.
// spec: inkling2-coda-exit-01
//   inkling2-coda-exit-01 - the final global q8 coda visit matches the independent mixes

#![cfg(feature = "gguf")]

use rustilio_engine::{
    Cpu, Error,
    gguf::Index,
    inkling2::coda_entry::{
        CodaEntry18, CodaEntryInput, CodaExit23, CodaExitOutput, CodaStatic19, CodaStatic20,
        CodaStaticInput, CodaStaticTail,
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
}
#[derive(Deserialize)]
struct ExitOracle {
    #[serde(flatten)]
    header: Oracle,
    paths: Vec<Row>,
}
#[derive(Deserialize)]
struct Row {
    depth_states: [Vec<f32>; 5],
    attention_mix: [[f32; 5]; 3],
    attention_in: [Vec<f32>; 3],
    k_tap: Vec<f32>,
    v_tap: Vec<f32>,
    raw_key: Vec<f32>,
    raw_value: Vec<f32>,
    k_conv: Vec<f32>,
    v_conv: Vec<f32>,
    gated: Vec<f32>,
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
const FIELDS: [&str; 22] = [
    "Q depth mix",
    "K depth mix",
    "V depth mix",
    "Q input",
    "K input",
    "V input",
    "K dynamic taps",
    "V dynamic taps",
    "K before ShortConv",
    "V before ShortConv",
    "K after ShortConv",
    "V after ShortConv",
    "gated attention",
    "attention post-convolution",
    "attention residual",
    "MLP depth mix",
    "MLP input",
    "router logits",
    "expert weights",
    "routed expert output",
    "MLP post-convolution",
    "hidden output",
];

fn fields(g: &CodaExitOutput, w: &Row, mut check: impl FnMut(&[f32], &[f32])) {
    assert_eq!(g.experts.expert_ids, w.experts);
    for (a, b) in g.attention_mix.iter().zip(&w.attention_mix) {
        check(a, b);
    }
    for (a, b) in g.attention_in.iter().zip(&w.attention_in) {
        check(a, b);
    }
    let taps = g.attention.dynamic_kv_taps.as_ref().unwrap();
    for (a, b) in [
        (&taps[0][..], &w.k_tap[..]),
        (&taps[1], &w.v_tap),
        (&g.attention.key_before_short_conv, &w.raw_key),
        (&g.attention.value_before_short_conv, &w.raw_value),
        (&g.attention.key_after_short_conv, &w.k_conv),
        (&g.attention.value_after_short_conv, &w.v_conv),
        (&g.attention.gated_attention, &w.gated),
        (&g.attention.post_convolution, &w.attention),
        (&g.attention_residual, &w.attention_residual),
        (&g.mlp_mix[..], &w.mlp_mix[..]),
        (&g.mlp_input, &w.mlp_in),
        (&g.experts.logits, &w.router),
        (&g.experts.expert_weights, &w.route),
        (&g.experts.values, &w.moe),
        (&g.mlp_post, &w.post),
        (&g.hidden, &w.hidden),
    ] {
        check(a, b);
    }
}
fn track(g: &CodaExitOutput, w: &Row, peaks: &mut [f32; 22]) {
    let mut values = peaks.iter_mut();
    fields(g, w, |a, b| {
        let m = values.next().unwrap();
        *m = m.max(peak(a, b));
    });
    assert!(values.next().is_none());
}
fn retry_same(g: &CodaExitOutput, b: &CodaExitOutput) {
    assert_eq!(g.experts.expert_ids, b.experts.expert_ids);
    for (x, y) in g.attention_in.iter().zip(&b.attention_in) {
        assert!(bits_same(x, y));
    }
    for (x, y) in g.attention_mix.iter().zip(&b.attention_mix) {
        assert!(bits_same(x, y));
    }
    assert!(bits_same(&g.attention.embedding, &b.attention.embedding));
    let gt = g.attention.dynamic_kv_taps.as_ref().unwrap();
    let bt = b.attention.dynamic_kv_taps.as_ref().unwrap();
    for (x, y) in [
        (&gt[0][..], &bt[0][..]),
        (&gt[1], &bt[1]),
        (
            &g.attention.key_before_short_conv,
            &b.attention.key_before_short_conv,
        ),
        (
            &g.attention.value_before_short_conv,
            &b.attention.value_before_short_conv,
        ),
        (
            &g.attention.key_after_short_conv,
            &b.attention.key_after_short_conv,
        ),
        (
            &g.attention.value_after_short_conv,
            &b.attention.value_after_short_conv,
        ),
        (&g.attention.gated_attention, &b.attention.gated_attention),
        (&g.attention.projected, &b.attention.projected),
        (&g.attention.post_convolution, &b.attention.post_convolution),
        (&g.attention_residual, &b.attention_residual),
        (&g.mlp_mix[..], &b.mlp_mix[..]),
        (&g.mlp_input, &b.mlp_input),
        (&g.experts.logits, &b.experts.logits),
        (&g.experts.expert_weights, &b.experts.expert_weights),
        (&g.experts.values, &b.experts.values),
        (&g.mlp_post, &b.mlp_post),
        (&g.hidden, &b.hidden),
    ] {
        assert!(bits_same(x, y));
    }
}

#[test]
#[ignore = "requires packed coda provider proofs for every coda layer"]
fn final_global_q8_coda_uses_independent_query_key_value_depth_mixes() {
    const GOLD: [&str; 6] = [
        "0e3602d60a66002e1134f2d17a904a12093dee4834a37e3aa93e6a7fd0dc6b7f",
        "d68ea55bce03271bfa42f218da09ba022173a1f38e01ac8b45a97685825bff2d",
        "59dacf54d31d036a7f39cc169ac5e4d2de000c883731495a4ad9826a361dca5a",
        "039688d03bee37e222b77cf7469c5d82be169f8bf77ada88cf966a6c6d4aa2d2",
        "c6ed54ed8485fcb71db4a2e25584126fea8b7852533ea24f8e40e7c6b2229677",
        "24bd0f85d1366185680586b51dec9a2225f514f88357c53b141b7da3da17e28d",
    ];
    const PINS: [&str; 6] = [
        include_str!("../scripts/inkling2-coda18-ranges.tsv"),
        include_str!("../scripts/inkling2-coda19-ranges.tsv"),
        include_str!("../scripts/inkling2-coda20-ranges.tsv"),
        include_str!("../scripts/inkling2-coda21-ranges.tsv"),
        include_str!("../scripts/inkling2-coda22-ranges.tsv"),
        include_str!("../scripts/inkling2-coda23-ranges.tsv"),
    ];
    let dirs = [18, 19, 20, 21, 22, 23].map(|i| {
        PathBuf::from(
            std::env::var_os(format!("RUSTILIO_INK2_CODA{i}_PROOF")).expect("coda proof directory"),
        )
    });
    let prefix = fs::read(dirs[0].join("prefix.bin")).unwrap();
    assert_eq!(
        format!("{:x}", Sha256::digest(&prefix)),
        "4aa211d1af0c29821511836e8216a6a73389276971bb4ce9dde361d11c856bad"
    );
    let mut ix = Index::parse_prefix(&prefix, 17_629_760_736).unwrap();
    let wrong = ix.tensors["blk.22.attn_res_query.weight"].clone();
    let correct = ix
        .tensors
        .insert("blk.23.attn_res_query.weight".into(), wrong)
        .unwrap();
    assert!(
        matches!(CodaExit23::bind(&ix),Err(Error::Backend(msg)) if msg.contains("blk.23.attn_res_query.weight"))
    );
    ix.tensors
        .insert("blk.23.attn_res_query.weight".into(), correct);
    let [p18, p19, p20, p21, p22, p23] = dirs.each_ref().map(|dir| {
        assert_eq!(prefix, fs::read(dir.join("prefix.bin")).unwrap());
        fs::read(dir.join("oracle.json")).unwrap()
    });
    for (data, want) in [&p18, &p19, &p20, &p21, &p22, &p23].into_iter().zip(GOLD) {
        assert_eq!(format!("{:x}", Sha256::digest(data)), want);
    }
    let e: Entry = serde_json::from_slice(&p18).unwrap();
    let previous = [p19, p20, p21, p22].map(|raw| serde_json::from_slice::<Oracle>(&raw).unwrap());
    let exit: ExitOracle = serde_json::from_slice(&p23).unwrap();
    assert_eq!(
        (e.physical_layer, e.ranges.len(), e.paths.len()),
        (18, 72, 5)
    );
    assert_eq!(e.ids, [10, 50, 4096, 8901, 50]);
    assert_eq!(exit.paths.len(), 5);
    for (oracle, (layer, count)) in previous.iter().chain([&exit.header]).zip([
        (19, 76),
        (20, 76),
        (21, 74),
        (22, 78),
        (23, 72),
    ]) {
        assert_eq!((oracle.physical_layer, oracle.ranges.len()), (layer, count));
        assert_eq!(oracle.ids, e.ids);
    }
    let [p19, p20, p21, p22] = previous.map(|prior| prior.ranges);
    let mut paths = dirs.iter().zip(PINS);
    let packs = [e.ranges, p19, p20, p21, p22, exit.header.ranges].map(|spans| {
        let (dir, pin) = paths.next().unwrap();
        Ranges::load(dir, spans, pin)
    });
    let mut file = Pack {
        parts: packs.each_ref(),
        offset: 0,
        deny: None,
    };
    let mut clean = CodaExit23::bind(&ix).unwrap();
    let mut retry = CodaExit23::bind(&ix).unwrap();
    let mut linked = CodaExit23::bind(&ix).unwrap();
    let mut c18 = CodaEntry18::bind(&ix).unwrap();
    let mut c19 = CodaStatic19::bind(&ix).unwrap();
    let mut c20 = CodaStatic20::bind(&ix).unwrap();
    let mut tail = CodaStaticTail::bind(&ix).unwrap();
    let mut max_fixed = [0.; 22];
    let mut max_link = [0.; 22];
    for (position, (pre, ref23)) in e.paths.iter().zip(&exit.paths).enumerate() {
        let good = clean.step(&mut file, &Cpu, ref23.controlled()).unwrap();
        if position == 3 {
            file.deny = Some(ix.tensors["blk.23.ffn_post_conv.weight"].offset());
            assert!(
                matches!(retry.step(&mut file,&Cpu,ref23.controlled()),Err(Error::Backend(msg)) if msg.contains("deliberate final MLP convolution read failure"))
            );
            assert_eq!(retry.position(), position);
            file.deny = None;
        }
        let direct = retry.step(&mut file, &Cpu, ref23.controlled()).unwrap();
        assert!(
            direct
                .attention_in
                .windows(2)
                .all(|views| !bits_same(&views[0], &views[1]))
        );
        retry_same(&direct, &good);
        track(&direct, ref23, &mut max_fixed);
        let [embedding, prelude, later_core_boundary, current] =
            pre.depth_states.each_ref().map(Vec::as_slice);
        let a = c18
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
        let bank = [embedding, prelude, later_core_boundary, &a.new_boundary];
        let b = c19
            .step(
                &mut file,
                &Cpu,
                CodaStaticInput {
                    bank,
                    current: &a.hidden,
                },
            )
            .unwrap();
        let c = c20
            .step(
                &mut file,
                &Cpu,
                CodaStaticInput {
                    bank,
                    current: &b.hidden,
                },
            )
            .unwrap();
        let [_, f] = tail
            .step(
                &mut file,
                &Cpu,
                CodaStaticInput {
                    bank,
                    current: &c.hidden,
                },
            )
            .unwrap();
        let all = linked
            .step(
                &mut file,
                &Cpu,
                CodaStaticInput {
                    bank,
                    current: &f.hidden,
                },
            )
            .unwrap();
        let linked_k = &all.attention.key_after_short_conv;
        for (component, (got, want)) in linked_k.iter().zip(&ref23.k_conv).enumerate() {
            let signed = got - want;
            if signed.abs() > 1e-3 {
                assert!(
                    matches!((position, component), (2, 745) | (3, 745)),
                    "unexpected controlled layer-23 post-ShortConv K outlier at {position}:{component}, Rust-minus-oracle {signed}"
                );
                println!(
                    "controlled layer-23 post-ShortConv K, position {position}, component {component}, Rust-minus-oracle {signed}"
                );
            }
        }
        track(&all, ref23, &mut max_link);
        assert_eq!(
            [clean.position(), retry.position(), linked.position()],
            [position + 1; 3]
        );
    }
    for ((field, fixed), linked) in FIELDS.into_iter().zip(max_fixed).zip(max_link) {
        println!("global layer 23 {field}: isolated max {fixed}, controlled linked max {linked}");
    }
    for (mode, observed, bounds) in [
        (
            "fixed input",
            max_fixed,
            [
                5e-6, 5e-6, 5e-6, 1e-4, 1e-4, 1e-4, 1e-4, 1e-4, 1e-4, 1e-4, 2e-4, 5e-4, 3e-4, 5e-4,
                5e-4, 1e-5, 3e-4, 2e-4, 1e-4, 2e-4, 6e-4, 6e-4,
            ],
        ),
        (
            "controlled full coda link",
            max_link,
            [
                8e-6, 8e-6, 8e-6, 2e-4, 2e-4, 1e-4, 1e-4, 1e-4, 1e-4, 1e-4, 1.8e-3, 5e-4, 3e-4,
                7e-4, 9e-4, 1e-5, 5e-4, 2e-4, 1e-4, 3e-4, 9e-4, 9e-4,
            ],
        ),
    ] {
        for (field, (got, bound)) in FIELDS.into_iter().zip(observed.into_iter().zip(bounds)) {
            assert!(got <= bound, "{mode} field {field}: {got} > {bound}");
        }
    }
}
