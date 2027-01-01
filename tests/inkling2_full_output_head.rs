// completion audit wiring (2027-01-01): requirements this file proves.
// spec: inkling2-full-output-head-01
//   inkling2-full-output-head-01 - every unpadded output score matches the controlled reference

#![cfg(feature = "gguf")]

use rustilio_engine::{Cpu, Error, gguf::Index, inkling2::output_head::OutputHead};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Read, Seek, SeekFrom},
    path::PathBuf,
};

const H: usize = 2304;
const COUNT: usize = 200_058;
const FIRST: u64 = 11_980_000;
const ROW_BYTES: u64 = 2448;
const LAST: u64 = FIRST + (COUNT as u64 - 1) * ROW_BYTES;
const END: u64 = LAST + ROW_BYTES;

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn read_values(raw: &[u8]) -> Vec<f32> {
    assert_eq!(raw.len() % 4, 0);
    raw.as_chunks::<4>()
        .0
        .iter()
        .copied()
        .map(f32::from_le_bytes)
        .collect()
}
struct DenyLast<'a> {
    file: &'a mut fs::File,
    offset: u64,
    denied: bool,
}
impl Read for DenyLast<'_> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        let end = self
            .offset
            .checked_add(out.len() as u64)
            .ok_or_else(|| io::Error::other("read overflow"))?;
        if end > LAST {
            self.denied = true;
            return Err(io::Error::other("deliberate failure on final output tile"));
        }
        let n = self.file.read(out)?;
        self.offset += n as u64;
        Ok(n)
    }
}
impl Seek for DenyLast<'_> {
    fn seek(&mut self, from: SeekFrom) -> io::Result<u64> {
        let next = self.file.seek(from)?;
        self.offset = next;
        Ok(next)
    }
}

#[test]
#[ignore = "requires the verified 489,741,984-byte unpadded provider region and independent full score oracle"]
fn every_actual_unpadded_inkling_cpu_score_matches_controlled_reference() {
    let proof = PathBuf::from(
        std::env::var_os("RUSTILIO_INK2_FULL_HEAD_PROOF").expect("full head proof path"),
    );
    let prefix = fs::read(proof.join("prefix.bin")).unwrap();
    assert_eq!(
        digest(&prefix),
        "4aa211d1af0c29821511836e8216a6a73389276971bb4ce9dde361d11c856bad"
    );
    let index = Index::parse_prefix(&prefix, 17_629_760_736).unwrap();
    let head = OutputHead::bind(&index).unwrap();
    let in_bytes = fs::read(proof.join("input.f32le")).unwrap();
    let expected_bytes = fs::read(proof.join("scores.f32le")).unwrap();
    assert_eq!(
        digest(&in_bytes),
        "87a617be5894ada55ba07d9d828f74a69fda8a89b8b73ffd15f506943d4f6e24"
    );
    assert_eq!(
        digest(&expected_bytes),
        "7be7d00683c28a23f2c24af52a3880afffb86553f0b8e73d75aacf79a39f6a23"
    );
    let inputs = read_values(&in_bytes);
    let expected = read_values(&expected_bytes);
    assert_eq!((inputs.len(), expected.len()), (2 * H, 2 * COUNT));
    assert!(inputs.iter().chain(&expected).all(|x| x.is_finite()));
    let mut file = fs::File::open(proof.join("output-rows.gguf-region")).unwrap();
    assert_eq!(file.metadata().unwrap().len(), END);
    file.seek(SeekFrom::Start(FIRST)).unwrap();
    let mut hash = Sha256::new();
    assert_eq!(
        io::copy(&mut file.by_ref().take(END - FIRST), &mut hash).unwrap(),
        END - FIRST
    );
    assert_eq!(
        format!("{:x}", hash.finalize()),
        "037a50fdb3ccf855cfcb1b7db59eae14c119bb9b163a9d3316cc3f09821964bc"
    );
    for (i, (row, golden)) in inputs
        .as_chunks::<H>()
        .0
        .iter()
        .zip(expected.as_chunks::<COUNT>().0)
        .enumerate()
    {
        let out = head.score_all(&mut file, &Cpu, row).unwrap();
        assert_eq!(out.logits.len(), COUNT);
        assert_eq!(out.greedy, [11, 149880][i]);
        let mut peak = 0.0_f32;
        let mut rss = 0.0_f64;
        for (x, y) in out.logits.into_iter().zip(golden) {
            assert!(x.is_finite() && x.abs() <= 30.0);
            let err = (x - y).abs();
            peak = peak.max(err);
            rss += f64::from(err).powi(2);
        }
        println!(
            "controlled input {i}: {COUNT} logits, greedy {}, peak {peak}, RMS {}",
            out.greedy,
            (rss / COUNT as f64).sqrt()
        );
        assert!(peak <= 1e-4, "full vocabulary max score error {peak}");
    }
    let offset = file.stream_position().unwrap();
    let mut broken = DenyLast {
        file: &mut file,
        offset,
        denied: false,
    };
    assert!(matches!(
        head.score_all(&mut broken, &Cpu, &inputs[..H]),
        Err(Error::Backend(_))
    ));
    assert!(broken.denied);
}
