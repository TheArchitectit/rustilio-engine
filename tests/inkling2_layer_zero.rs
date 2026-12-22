#![cfg(feature = "gguf")]

use rustilio_engine::{Cpu, check_parity, gguf::Index, inkling2::layer_zero::LayerZero};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Read, Seek, SeekFrom},
    path::Path,
};

type Span = (u64, u64, usize, String);

#[derive(Deserialize)]
struct Header {
    ranges: Vec<Span>,
}

#[derive(Deserialize)]
struct Reference {
    ids: Vec<u32>,
    ranges: Vec<Span>,
    paths: Vec<Position>,
}

#[derive(Deserialize)]
struct Position {
    attention: Vec<f32>,
    mixture: Vec<f32>,
    mlp_input: Vec<f32>,
    logits: Vec<f32>,
    ids: Vec<usize>,
    weights: Vec<f32>,
    moe: Vec<f32>,
    post: Vec<f32>,
    hidden: Vec<f32>,
    cutoff_gap: f32,
}

struct Ranges {
    spans: Vec<Span>,
    payload: Vec<u8>,
}
impl Ranges {
    fn load(dir: &Path, spans: Vec<Span>, pins: &str) -> Self {
        let expected: BTreeMap<_, _> = pins
            .lines()
            .filter(|line| !line.starts_with('#') && !line.is_empty())
            .map(|line| {
                let mut p = line.split_ascii_whitespace();
                let a: u64 = p.next().unwrap().parse().unwrap();
                let n: u64 = p.next().unwrap().parse().unwrap();
                ((a, n), p.next().unwrap())
            })
            .collect();
        assert_eq!(expected.len(), spans.len());
        assert!(spans.windows(2).all(|w| w[0].0 + w[0].1 <= w[1].0));
        let payload = fs::read(dir.join("ranges.bin")).unwrap();
        assert_eq!(payload.len() as u64, spans.iter().map(|s| s.1).sum::<u64>());
        for (a, n, at, sha) in &spans {
            assert_eq!(expected[&(*a, *n)], sha);
            assert_eq!(
                *sha,
                format!("{:x}", Sha256::digest(&payload[*at..*at + *n as usize]))
            );
        }
        Self { spans, payload }
    }
}

struct Pack<'a> {
    parts: [&'a Ranges; 2],
    offset: u64,
    deny: Option<u64>,
}
impl Seek for Pack<'_> {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        match pos {
            SeekFrom::Start(v) => {
                self.offset = v;
                Ok(v)
            }
            _ => Err(io::Error::other("only absolute seeks supported")),
        }
    }
}
impl Read for Pack<'_> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        let start = self.offset;
        let end = start
            .checked_add(out.len() as u64)
            .ok_or_else(|| io::Error::other("proof read extent overflow"))?;
        if self.deny.is_some_and(|pos| pos >= start && pos < end) {
            return Err(io::Error::other(
                "deliberate final MLP convolution read failure",
            ));
        }
        for r in self.parts {
            if let Some((a, _, at, _)) = r
                .spans
                .iter()
                .find(|&&(a, n, ..)| a <= start && end <= a + n)
            {
                let i = at + (start - a) as usize;
                out.copy_from_slice(&r.payload[i..i + out.len()]);
                self.offset = end;
                return Ok(out.len());
            }
        }
        Err(io::Error::other(
            "no exact provider range for this layer read",
        ))
    }
}

#[test]
#[ignore = "requires pinned real Inkling SWA and first-layer MoE ranges"]
fn actual_inkling2_physical_layer_zero_matches_at_five_positions_and_commits_atomically() {
    let swa = std::env::var_os("RUSTILIO_INK2_SWA_PROOF").expect("SWA proof directory");
    let layer = std::env::var_os("RUSTILIO_INK2_LAYER_PROOF").expect("layer proof directory");
    let swa_dir = Path::new(&swa);
    let layer_dir = Path::new(&layer);
    let prior: Header =
        serde_json::from_slice(&fs::read(swa_dir.join("oracle.json")).unwrap()).unwrap();
    let refs: Reference =
        serde_json::from_slice(&fs::read(layer_dir.join("oracle.json")).unwrap()).unwrap();
    assert_eq!(refs.ids, [10, 50, 4096, 8901, 50]);
    assert_eq!(refs.ids.len(), refs.paths.len());
    assert_eq!(prior.ranges.len(), 19);
    assert_eq!(refs.ranges.len(), 71);
    let prefix = fs::read(swa_dir.join("prefix.bin")).unwrap();
    assert_eq!(
        format!("{:x}", Sha256::digest(&prefix)),
        "4aa211d1af0c29821511836e8216a6a73389276971bb4ce9dde361d11c856bad"
    );
    let index = Index::parse_prefix(&prefix, 17_629_760_736).unwrap();
    let swa = Ranges::load(
        swa_dir,
        prior.ranges,
        include_str!("../scripts/inkling2-swa-ranges.tsv"),
    );
    let moe = Ranges::load(
        layer_dir,
        refs.ranges,
        include_str!("../scripts/inkling2-layer-ranges.tsv"),
    );
    let mut file = Pack {
        parts: [&swa, &moe],
        offset: 0,
        deny: None,
    };
    let mut layer = LayerZero::bind(&index).unwrap();
    let mut intact = LayerZero::bind(&index).unwrap();
    let mut max = [0.0_f32; 8];
    for (i, (&id, r)) in refs.ids.iter().zip(&refs.paths).enumerate() {
        if i == 3 {
            file.deny = Some(index.tensors["blk.0.ffn_post_conv.weight"].offset());
            let failure = layer.step(&mut file, &Cpu, id).err().unwrap();
            assert!(
                failure
                    .to_string()
                    .contains("deliberate final MLP convolution")
            );
            assert_eq!(layer.position(), i);
            file.deny = None;
        }
        let got = layer.step(&mut file, &Cpu, id).unwrap();
        let control = intact.step(&mut file, &Cpu, id).unwrap();
        assert_eq!(got.hidden, control.hidden, "atomic retry at {i}");
        assert_eq!(got.experts.expert_ids, r.ids, "expert ordering at {i}");
        assert!(r.cutoff_gap > 1e-3);
        assert_eq!(layer.position(), i + 1);
        for (stage, (expected, actual)) in [
            (&r.attention[..], &got.attention.post_convolution[..]),
            (&r.mixture, &got.depth_weights[..]),
            (&r.mlp_input, &got.mlp_input),
            (&r.logits, &got.experts.logits),
            (&r.weights, &got.experts.expert_weights),
            (&r.moe, &got.experts.values),
            (&r.post, &got.post_mlp_convolution),
            (&r.hidden, &got.hidden),
        ]
        .into_iter()
        .enumerate()
        {
            let absolute = check_parity(expected, actual, 8e-4, 7e-4)
                .unwrap_or_else(|e| panic!("position {i}, stage {stage}: {e}"));
            max[stage] = max[stage].max(absolute);
        }
    }
    println!(
        "Inkling complete physical layer absolute max by stage (SWA, depth, MLP input, logits, route, MoE, post-conv, hidden): {max:?}"
    );
}
