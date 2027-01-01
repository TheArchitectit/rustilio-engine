// completion audit wiring (2027-01-01): requirements this file proves.
// spec: inkling2-first-swa-01, inkling2-first-swa-02
//   inkling2-first-swa-01 - embeddings and the first static sliding attention match at five causal positions
//   inkling2-first-swa-02 - the attention slice commits state only after every stage and a denied range rolls back

#![cfg(feature = "gguf")]

use rustilio_engine::{Cpu, check_parity, gguf::Index, inkling2::swa::SwaLayer0};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Read, Seek, SeekFrom},
    path::Path,
};

#[derive(Deserialize)]
struct Oracle {
    ids: Vec<u32>,
    ranges: Vec<(u64, u64, usize, String)>,
    trace: Vec<[Vec<f32>; 6]>,
}

struct Payload<'a> {
    cursor: u64,
    spans: &'a [(u64, u64, usize, String)],
    bytes: &'a [u8],
    fail_at: Option<u64>,
}
impl Seek for Payload<'_> {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        if let SeekFrom::Start(offset) = pos {
            self.cursor = offset;
            Ok(offset)
        } else {
            Err(io::Error::other("only absolute GGUF seeks are covered"))
        }
    }
}
impl Read for Payload<'_> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        let cursor = self.cursor;
        let end = cursor
            .checked_add(out.len() as u64)
            .ok_or_else(|| io::Error::other("extent overflow"))?;
        if self.fail_at.is_some_and(|a| cursor <= a && a < end) {
            return Err(io::Error::other(
                "deliberately missing the late output-conv range",
            ));
        }
        let (a, _, p, _) = self
            .spans
            .iter()
            .find(|&&(a, n, ..)| a <= cursor && end <= a + n)
            .ok_or_else(|| io::Error::other("read outside pinned SWA provider ranges"))?;
        let p = p + (cursor - a) as usize;
        out.copy_from_slice(&self.bytes[p..p + out.len()]);
        self.cursor = end;
        Ok(out.len())
    }
}

#[test]
#[ignore = "requires the independent reference and pinned Inkling embedding and SWA ranges"]
fn actual_inkling2_embeddings_and_first_swa_match_at_five_causal_positions() {
    let name = std::env::var_os("RUSTILIO_INK2_SWA_PROOF").expect("proof dir");
    let dir = Path::new(&name);
    let oracle: Oracle =
        serde_json::from_slice(&fs::read(dir.join("oracle.json")).unwrap()).unwrap();
    let bytes = fs::read(dir.join("ranges.bin")).unwrap();
    let prefix = fs::read(dir.join("prefix.bin")).unwrap();
    assert_eq!(
        format!("{:x}", Sha256::digest(&prefix)),
        "4aa211d1af0c29821511836e8216a6a73389276971bb4ce9dde361d11c856bad"
    );
    let pins: BTreeMap<_, _> = include_str!("../scripts/inkling2-swa-ranges.tsv")
        .lines()
        .filter(|line| !line.starts_with('#') && !line.is_empty())
        .map(|line| {
            let mut parts = line.split_ascii_whitespace();
            let start: u64 = parts.next().unwrap().parse().unwrap();
            let count: u64 = parts.next().unwrap().parse().unwrap();
            ((start, count), parts.next().unwrap())
        })
        .collect();
    assert_eq!(pins.len(), 19);
    assert_eq!(oracle.ranges.len(), pins.len());
    for (start, count, at, sha) in &oracle.ranges {
        assert_eq!(sha, pins.get(&(*start, *count)).unwrap());
        assert_eq!(
            *sha,
            format!("{:x}", Sha256::digest(&bytes[*at..*at + *count as usize]))
        );
    }
    let mut file = Payload {
        cursor: 0,
        spans: &oracle.ranges,
        bytes: &bytes,
        fail_at: None,
    };
    let index = Index::parse_prefix(&prefix, 17_629_760_736).unwrap();
    let mut model = SwaLayer0::bind(&index).unwrap();
    assert_eq!(oracle.ids, [10, 50, 4096, 8901, 50]);
    assert_eq!(oracle.ids.len(), oracle.trace.len());
    assert!(model.step(&mut file, &Cpu, 200_058).is_err());
    assert_eq!(model.position(), 0);
    let mut maxima = [0.0_f32; 6];
    for (p, (id, expected)) in oracle.ids.iter().zip(&oracle.trace).enumerate() {
        if p == 4 {
            file.fail_at = Some(index.tensors["blk.0.attn_post_conv.weight"].offset());
            let err = model.step(&mut file, &Cpu, *id).err().unwrap();
            assert!(err.to_string().contains("deliberately missing the late"));
            assert_eq!(model.position(), p);
            file.fail_at = None;
        }
        let out = model.step(&mut file, &Cpu, *id).unwrap();
        assert_eq!(model.position(), p + 1);
        let got = [
            out.embedding,
            out.key_after_short_conv,
            out.value_after_short_conv,
            out.gated_attention,
            out.projected,
            out.post_convolution,
        ];
        for (i, (a, b)) in expected.iter().zip(&got).enumerate() {
            let max_err = check_parity(a, b, 3e-3, 1e-3)
                .unwrap_or_else(|e| panic!("position {p}, stage {i}: {e}"));
            maxima[i] = maxima[i].max(max_err);
        }
    }
    assert_ne!(oracle.trace[1][5], oracle.trace[4][5]);
    println!(
        "Inkling first SWA maximum absolute errors, embedding/Kconv/Vconv/attention/projected/branch: {maxima:?}"
    );
}
