// completion audit wiring (2027-01-01): requirements this file proves.
// spec: inkling2-coda-head-link-01
//   inkling2-coda-head-link-01 - six coda visits plus the full head commit only after success

#![cfg(feature = "gguf")]

use rustilio_engine::{
    Cpu, Error,
    gguf::Index,
    inkling2::{
        coda_entry::{CodaEntryInput, CodaHeadSession},
        output_head::OutputHead,
    },
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};
#[path = "support/inkling_ranges.rs"]
mod ranges;
use ranges::{Pack, Ranges, Span};
const H: usize = 2304;
const N: usize = 200_058;
const FIRST: u64 = 11_980_000;
const ROW_BYTES: u64 = 2448;
const TILE: usize = 1_048_576 / H;
const PRIOR_TILES: usize = (N - 1) / TILE;
const FINAL_START: u64 = FIRST + (PRIOR_TILES * TILE) as u64 * ROW_BYTES;
const LAST: u64 = FIRST + (N as u64 - 1) * ROW_BYTES;
const END: u64 = LAST + ROW_BYTES;
const PADDED_END: u64 = FIRST + 201_024 * ROW_BYTES;
const PACKED: &str = "037a50fdb3ccf855cfcb1b7db59eae14c119bb9b163a9d3316cc3f09821964bc";

#[derive(Deserialize)]
struct Header {
    ids: [u32; 5],
    physical_layer: u32,
    ranges: Vec<Span>,
}
#[derive(Deserialize)]
struct Entry {
    #[serde(flatten)]
    header: Header,
    paths: Vec<Start>,
}
#[derive(Deserialize)]
struct Start {
    depth_states: [Vec<f32>; 4],
}
impl Start {
    fn as_input(&self) -> CodaEntryInput<'_> {
        let [embedding, prelude, later_core_boundary, current] =
            self.depth_states.each_ref().map(Vec::as_slice);
        CodaEntryInput {
            embedding,
            prelude,
            later_core_boundary,
            current,
        }
    }
}
#[derive(Deserialize)]
struct Exit {
    #[serde(flatten)]
    header: Header,
    paths: Vec<Finish>,
}
#[derive(Deserialize)]
struct Finish {
    depth_states: [Vec<f32>; 5],
    hidden: Vec<f32>,
}
#[derive(Deserialize)]
struct Small {
    ranges: Vec<Span>,
}
#[derive(Deserialize)]
struct Reference {
    ids: [u32; 5],
    picks: [usize; 2],
    vocabulary: usize,
    full_packed_sha: String,
    scores_sha: String,
    top: [[u32; 2]; 2],
    cases: Vec<Depth>,
}
#[derive(Deserialize)]
struct Depth {
    depth_weights: [f32; 5],
    mixed: Vec<f32>,
    normalized: Vec<f32>,
}

struct Carrier<'a> {
    other: Pack<'a, 7>,
    full: fs::File,
    offset: u64,
    deny: Option<u64>,
    score_reads: usize,
    score_attempts: usize,
    last_score_range: Option<(u64, u64)>,
}
impl Seek for Carrier<'_> {
    fn seek(&mut self, from: SeekFrom) -> io::Result<u64> {
        if let SeekFrom::Start(at) = from {
            self.offset = at;
            Ok(at)
        } else {
            Err(io::Error::other("only absolute seeks are supported"))
        }
    }
}
impl Read for Carrier<'_> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        let at = self.offset;
        let end = at
            .checked_add(out.len() as u64)
            .ok_or_else(|| io::Error::other("proof extent overflow"))?;
        let touches_matrix = at < PADDED_END && FIRST < end;
        if touches_matrix {
            self.score_attempts += 1;
            self.last_score_range = Some((at, end));
            if at < FIRST || end > END {
                return Err(io::Error::other("read outside unpadded output rows"));
            }
        }
        if self.deny.is_some_and(|x| (at..end).contains(&x)) {
            return Err(io::Error::other("deliberate coda-head weight read failure"));
        }
        let count = if touches_matrix {
            self.full.seek(SeekFrom::Start(at))?;
            self.full.read_exact(out)?;
            self.score_reads += 1;
            out.len()
        } else {
            self.other.seek(SeekFrom::Start(at))?;
            self.other.read(out)?
        };
        self.offset += count as u64;
        Ok(count)
    }
}
fn hash(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}
fn open_full(path: &Path) -> fs::File {
    let mut file = fs::File::open(path.join("output-rows.gguf-region")).unwrap();
    assert_eq!(file.metadata().unwrap().len(), END);
    file.seek(SeekFrom::Start(FIRST)).unwrap();
    let mut sha = Sha256::new();
    assert_eq!(
        io::copy(&mut file.by_ref().take(END - FIRST), &mut sha).unwrap(),
        END - FIRST
    );
    assert_eq!(format!("{:x}", sha.finalize()), PACKED);
    file
}
fn peak(a: &[f32], b: &[f32]) -> f32 {
    assert_eq!(a.len(), b.len());
    assert!(a.iter().chain(b).all(|x| x.is_finite()));
    a.iter()
        .zip(b)
        .map(|(a, b)| (a - b).abs())
        .fold(0., f32::max)
}
fn bits(a: &[f32], b: &[f32]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.to_bits() == b.to_bits())
}
fn read_proof(name: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(name).expect("missing proof directory"))
}

#[test]
#[ignore = "requires all pinned provider coda ranges, sampled/full head carriers, and independent head-link oracle"]
fn six_coda_visits_and_full_head_commit_only_after_success() {
    const GOLD: [&str; 6] = [
        "0e3602d60a66002e1134f2d17a904a12093dee4834a37e3aa93e6a7fd0dc6b7f",
        "d68ea55bce03271bfa42f218da09ba022173a1f38e01ac8b45a97685825bff2d",
        "59dacf54d31d036a7f39cc169ac5e4d2de000c883731495a4ad9826a361dca5a",
        "039688d03bee37e222b77cf7469c5d82be169f8bf77ada88cf966a6c6d4aa2d2",
        "c6ed54ed8485fcb71db4a2e25584126fea8b7852533ea24f8e40e7c6b2229677",
        "24bd0f85d1366185680586b51dec9a2225f514f88357c53b141b7da3da17e28d",
    ];
    const PINS: [&str; 7] = [
        include_str!("../scripts/inkling2-coda18-ranges.tsv"),
        include_str!("../scripts/inkling2-coda19-ranges.tsv"),
        include_str!("../scripts/inkling2-coda20-ranges.tsv"),
        include_str!("../scripts/inkling2-coda21-ranges.tsv"),
        include_str!("../scripts/inkling2-coda22-ranges.tsv"),
        include_str!("../scripts/inkling2-coda23-ranges.tsv"),
        include_str!("../scripts/inkling2-output-head-ranges.tsv"),
    ];
    let dirs =
        [18, 19, 20, 21, 22, 23].map(|i| read_proof(&format!("RUSTILIO_INK2_CODA{i}_PROOF")));
    let sample = read_proof("RUSTILIO_INK2_OUTPUT_HEAD_PROOF");
    let full = read_proof("RUSTILIO_INK2_FULL_HEAD_PROOF");
    let coda_head = read_proof("RUSTILIO_INK2_CODA_HEAD_PROOF");
    let prefix = fs::read(dirs[0].join("prefix.bin")).unwrap();
    assert_eq!(
        hash(&prefix),
        "4aa211d1af0c29821511836e8216a6a73389276971bb4ce9dde361d11c856bad"
    );
    for p in dirs.iter().chain([&sample, &full]) {
        assert_eq!(prefix, fs::read(p.join("prefix.bin")).unwrap());
    }
    let ix = Index::parse_prefix(&prefix, 17_629_760_736).unwrap();
    let [a, b, c, d, e, f] = dirs.map(|dir| fs::read(dir.join("oracle.json")).unwrap());
    for (raw, want) in [&a, &b, &c, &d, &e, &f].into_iter().zip(GOLD) {
        assert_eq!(hash(raw), want);
    }
    let a: Entry = serde_json::from_slice(&a).unwrap();
    let [b, c, d, e] = [b, c, d, e].map(|raw| serde_json::from_slice::<Header>(&raw).unwrap());
    let f: Exit = serde_json::from_slice(&f).unwrap();
    for (i, h) in [&a.header, &b, &c, &d, &e, &f.header]
        .into_iter()
        .enumerate()
    {
        assert_eq!(h.ids, [10, 50, 4096, 8901, 50]);
        assert_eq!(h.physical_layer, 18 + i as u32);
    }
    let raw = fs::read(sample.join("oracle.json")).unwrap();
    assert_eq!(
        hash(&raw),
        "831a4296e73fad3dd80909159f50203a6aaf19c5e055095fb9ca2261f370ad9f"
    );
    let small: Small = serde_json::from_slice(&raw).unwrap();
    let raw = fs::read(coda_head.join("oracle.json")).unwrap();
    assert_eq!(
        hash(&raw),
        "2bd15db62fb6c999281f43b439898504d94d4355a17d07764612d86c42e93b0e"
    );
    let expected: Reference = serde_json::from_slice(&raw).unwrap();
    assert_eq!(
        (expected.ids, expected.picks, expected.vocabulary),
        ([10, 50, 4096, 8901, 50], [0, 4], N)
    );
    assert_eq!(expected.full_packed_sha, PACKED);
    assert_eq!(expected.top, [[1377, 16], [4096, 33957]]);
    assert_eq!(
        (a.paths.len(), f.paths.len(), expected.cases.len()),
        (5, 5, 5)
    );
    let score_bytes = fs::read(coda_head.join("scores.f32le")).unwrap();
    assert_eq!(hash(&score_bytes), expected.scores_sha);
    assert_eq!(score_bytes.len(), 2 * N * 4);
    let scores = score_bytes
        .as_chunks::<4>()
        .0
        .iter()
        .copied()
        .map(f32::from_le_bytes)
        .collect::<Vec<_>>();
    let refs = scores.as_chunks::<N>().0;
    let dirs =
        [18, 19, 20, 21, 22, 23].map(|i| read_proof(&format!("RUSTILIO_INK2_CODA{i}_PROOF")));
    let mut selects = dirs.iter().chain([&sample]).zip(PINS);
    let packs = [
        a.header.ranges,
        b.ranges,
        c.ranges,
        d.ranges,
        e.ranges,
        f.header.ranges,
        small.ranges,
    ]
    .map(|ranges| {
        let (dir, pins) = selects.next().unwrap();
        Ranges::load(dir, ranges, pins)
    });
    let mut file = Carrier {
        other: Pack {
            parts: packs.each_ref(),
            offset: 0,
            deny: None,
        },
        full: open_full(&full),
        offset: 0,
        deny: None,
        score_reads: 0,
        score_attempts: 0,
        last_score_range: None,
    };
    let mut unchanged = CodaHeadSession::bind(&ix).unwrap();
    let mut retry = CodaHeadSession::bind(&ix).unwrap();
    let head = OutputHead::bind(&ix).unwrap();
    let mut hidden_peak = 0.0_f32;
    let mut depth_peak = [0.0_f32; 3];
    for (pos, ((start, finish), r)) in a
        .paths
        .iter()
        .zip(&f.paths)
        .zip(&expected.cases)
        .enumerate()
    {
        let score_slot = expected.picks.iter().position(|&x| x == pos);
        let [a, b, c, d, _] = finish.depth_states.each_ref().map(Vec::as_slice);
        assert_eq!(finish.hidden.len(), H);
        let fixed = head.mix(&mut file, [a, b, c, d], &finish.hidden).unwrap();
        assert!(peak(&fixed.depth_weights, &r.depth_weights) <= 1e-5);
        assert!(peak(&fixed.mixed, &r.mixed) <= 1e-4);
        assert!(peak(&fixed.normalized, &r.normalized) <= 1e-4);
        if let Some(slot) = score_slot {
            let actual = head.score_all(&mut file, &Cpu, &fixed.normalized).unwrap();
            assert_eq!(actual.greedy, expected.top[slot][0]);
            let fixed_err = peak(&actual.logits, &refs[slot]);
            println!(
                "fixed layer-23 oracle position {pos}: greedy {}, unpadded logits {N}, peak {fixed_err}",
                actual.greedy
            );
            assert!(fixed_err <= 5e-4);
        }
        let prior_attempts = file.score_attempts;
        let good = unchanged
            .step(&mut file, &Cpu, start.as_input(), score_slot.is_some())
            .unwrap();
        if pos == 0 || pos == 1 {
            let before_failure = file.score_reads;
            let before_attempts = file.score_attempts;
            file.deny = Some(if pos == 1 {
                ix.tensors["output_norm.weight"].offset()
            } else {
                LAST
            });
            assert!(
                matches!(retry.step(&mut file,&Cpu,start.as_input(),score_slot.is_some()),Err(Error::Backend(msg)) if msg.contains("deliberate coda-head weight read failure"))
            );
            assert_eq!(retry.position(), pos);
            if pos == 0 {
                assert_eq!(file.score_reads - before_failure, PRIOR_TILES);
                assert_eq!(file.score_attempts - before_attempts, PRIOR_TILES + 1);
                assert_eq!(file.last_score_range, Some((FINAL_START, END)));
            }
            file.deny = None;
        }
        let out = retry
            .step(&mut file, &Cpu, start.as_input(), score_slot.is_some())
            .unwrap();
        assert_eq!((retry.position(), unchanged.position()), (pos + 1, pos + 1));
        assert!(bits(&out.hidden, &good.hidden));
        assert!(bits(&out.depth.depth_weights, &good.depth.depth_weights));
        assert!(bits(&out.depth.mixed, &good.depth.mixed));
        assert!(bits(&out.depth.normalized, &good.depth.normalized));
        hidden_peak = hidden_peak.max(peak(&out.hidden, &finish.hidden));
        for (j, (left, right)) in [
            (&out.depth.depth_weights[..], &r.depth_weights[..]),
            (&out.depth.mixed, &r.mixed),
            (&out.depth.normalized, &r.normalized),
        ]
        .into_iter()
        .enumerate()
        {
            depth_peak[j] = depth_peak[j].max(peak(left, right));
        }
        match (out.vocabulary, good.vocabulary, score_slot) {
            (Some(a), Some(b), Some(slot)) => {
                assert!(bits(&a.logits, &b.logits));
                assert!(a.logits.iter().all(|x| x.abs() <= 30.0));
                assert_eq!(
                    (a.greedy, b.greedy),
                    (expected.top[slot][0], expected.top[slot][0])
                );
                let err = peak(&a.logits, &refs[slot]);
                println!(
                    "linked coda-head position {pos}: greedy {}, unpadded logits {N}, peak {err}",
                    a.greedy
                );
                assert!(err <= 1e-3);
            }
            (None, None, None) => {
                assert_eq!(
                    file.score_attempts, prior_attempts,
                    "unsolicited vocabulary read, including padding"
                )
            }
            _ => panic!("vocabulary result did not match requested projection"),
        }
    }
    println!("linked coda/head hidden {hidden_peak}, depth errors {depth_peak:?}");
    assert!(hidden_peak <= 9e-4);
    for (measured, limit) in depth_peak.into_iter().zip([5e-6, 5e-4, 1.2e-3]) {
        assert!(measured <= limit);
    }
}
