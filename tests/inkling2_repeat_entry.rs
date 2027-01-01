// completion audit wiring (2027-01-01): requirements this file proves.
// spec: inkling2-repeat-entry-controller-01
//   inkling2-repeat-entry-controller-01 - the cross-pass controller operators use real predecessor banks

#![cfg(feature = "gguf")]

use rustilio_engine::{
    Cpu, check_parity,
    gguf::Index,
    inkling2::{
        layer_zero::FirstCorePass,
        repeat_entry::{ControlledBranch, RepeatEntry6, RepeatEntryInputs},
    },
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
}
#[derive(Deserialize)]
struct Reference {
    ranges: Vec<Span>,
    ids: Vec<u32>,
    rows: Vec<[Step; 4]>,
}
#[derive(Deserialize)]
struct Step {
    depths: [f32; 2],
    msg: Vec<f32>,
    cur: Vec<f32>,
    gate: Vec<f32>,
    gain: Vec<f32>,
    forget: Vec<f32>,
    result: Vec<f32>,
}
fn evidence(key: &str) -> PathBuf {
    std::env::var_os(key).expect(key).into()
}
fn load<T: serde::de::DeserializeOwned>(dir: &Path) -> T {
    serde_json::from_slice(&fs::read(dir.join("oracle.json")).unwrap()).unwrap()
}

#[test]
#[ignore = "requires exact provider ranges and independently checked first-pass states"]
fn checked_repeat_entry_controllers_use_real_predecessor_banks_and_controlled_mlp_input() {
    let a = evidence("RUSTILIO_INK2_SWA_PROOF");
    let b = evidence("RUSTILIO_INK2_LAYER_PROOF");
    let c = evidence("RUSTILIO_INK2_STATIC_PROOF");
    let d = evidence("RUSTILIO_INK2_GLOBAL_PROOF");
    let e = evidence("RUSTILIO_INK2_FIRST_CORE_PROOF");
    let f = evidence("RUSTILIO_INK2_CORE_STATIC_PROOF");
    let g = evidence("RUSTILIO_INK2_CORE_GLOBAL_PROOF");
    let h = evidence("RUSTILIO_INK2_SECOND_CORE_STATIC_PROOF");
    let n = evidence("RUSTILIO_INK2_FINAL_CORE_GLOBAL_PROOF");
    let m = evidence("RUSTILIO_INK2_REPEAT_ENTRY_PROOF");
    let swa: Header = load(&a);
    let first_layer: First = load(&b);
    let static_layers: Header = load(&c);
    let prelude: Earlier = load(&d);
    let first: Header = load(&e);
    let later: Header = load(&f);
    let first_block: Earlier = load(&g);
    let second_static: Header = load(&h);
    let first_pass: Earlier = load(&n);
    let target: Reference = load(&m);
    assert_eq!(target.ids, [10, 50, 4096, 8901, 50]);
    assert_eq!(target.rows.len(), target.ids.len());
    assert_eq!(target.ranges.len(), 13);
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
        first_pass.ranges,
        include_str!("../scripts/inkling2-final-core-global-ranges.tsv"),
    );
    let controllers = Ranges::load(
        &m,
        target.ranges,
        include_str!("../scripts/inkling2-repeat-entry-ranges.tsv"),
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
            &controllers,
        ],
        offset: 0,
        deny: None,
    };
    let adapter = RepeatEntry6::bind(&index).unwrap();
    let mut pass = FirstCorePass::bind(&index).unwrap();
    let mut isolated_max = [[0.0_f32; 7]; 4];
    let mut chained_max = [[0.0_f32; 7]; 4];
    for (i, (&id, expected)) in target.ids.iter().zip(&target.rows).enumerate() {
        let controlled_mlp = &expected[3].cur;
        let isolated_inputs = || RepeatEntryInputs {
            embedding: &first_layer.paths[i].embedding,
            prelude: &prelude.layers[0][i].hidden,
            previous_first_block: &first_block.layers[0][i].hidden,
            previous_pass_output: &first_pass.layers[0][i].hidden,
            mlp_current: controlled_mlp,
        };
        let same_input = adapter.forward(&mut file, &Cpu, isolated_inputs()).unwrap();
        if i == 3 {
            file.deny = Some(index.tensors["blk.6.loop_ffn_ctrl_forget.weight"].offset());
            assert!(adapter.forward(&mut file, &Cpu, isolated_inputs()).is_err());
            file.deny = None;
            let retry = adapter.forward(&mut file, &Cpu, isolated_inputs()).unwrap();
            for (x, y) in same_input.iter().zip(&retry) {
                assert!(
                    x.output
                        .iter()
                        .map(|x| x.to_bits())
                        .eq(y.output.iter().map(|x| x.to_bits()))
                );
            }
        }
        let first_pass_rust = pass.step(&mut file, &Cpu, id).unwrap();
        assert_eq!(first_pass_rust.len(), 18);
        assert_eq!(pass.position(), i + 1);
        let chained = adapter
            .forward(
                &mut file,
                &Cpu,
                RepeatEntryInputs {
                    embedding: &first_pass_rust[0].attention.embedding,
                    prelude: &first_pass_rust[5].hidden,
                    previous_first_block: &first_pass_rust[11].hidden,
                    previous_pass_output: &first_pass_rust[17].hidden,
                    mlp_current: controlled_mlp,
                },
            )
            .unwrap();
        for (mode, actual, maxima) in [
            ("same-input", &same_input, &mut isolated_max),
            ("first-pass-chained", &chained, &mut chained_max),
        ] {
            for (branch, ((r, g), maxima)) in expected.iter().zip(actual).zip(maxima).enumerate() {
                for (stage, ((expect, got), max)) in
                    comparisons(r, g).into_iter().zip(maxima).enumerate()
                {
                    let e = check_parity(expect, got, 9e-3, 3e-3).unwrap_or_else(|e| {
                        panic!("{mode}, position {i}, branch {branch}, stage {stage}: {e}")
                    });
                    *max = (*max).max(e);
                }
            }
        }
    }
    println!("same-input maxima by Q, K, V, controlled MLP and seven stages: {isolated_max:?}");
    println!(
        "first-pass chained maxima by Q, K, V, controlled MLP and seven stages: {chained_max:?}"
    );
}

fn comparisons<'a>(r: &'a Step, g: &'a ControlledBranch) -> [(&'a [f32], &'a [f32]); 7] {
    [
        (&r.depths, &g.weights),
        (&r.msg, &g.message),
        (&r.cur, &g.current),
        (&r.gate, &g.rank_state),
        (&r.gain, &g.gain),
        (&r.forget, &g.forget),
        (&r.result, &g.output),
    ]
}
