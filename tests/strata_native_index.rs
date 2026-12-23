#![cfg(feature = "strata-native-index")]

use rustilio_engine::strata_native_index::{Kind, NativeIndex};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Read, Seek, SeekFrom},
    path::Path,
};

struct ExactRanges {
    extent: u64,
    at: u64,
    pieces: BTreeMap<u64, Vec<u8>>,
    read: Vec<(u64, usize)>,
}
impl ExactRanges {
    fn new(extent: u64, h: Vec<u8>) -> Self {
        Self {
            extent,
            at: 0,
            pieces: BTreeMap::from([(0, h)]),
            read: Vec::new(),
        }
    }
    fn add(mut self, at: u64, data: Vec<u8>) -> Self {
        self.pieces.insert(at, data);
        self
    }
}
impl Read for ExactRanges {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        self.read.push((self.at, b.len()));
        if !self
            .at
            .checked_add(b.len() as u64)
            .is_some_and(|end| end <= self.extent)
        {
            return Err(io::Error::other("read past known extent"));
        }
        let data = self
            .pieces
            .get(&self.at)
            .filter(|data| data.len() == b.len())
            .ok_or_else(|| io::Error::other("attempted non-metadata read"))?;
        b.copy_from_slice(data);
        self.at += b.len() as u64;
        Ok(b.len())
    }
}
impl Seek for ExactRanges {
    fn seek(&mut self, at: SeekFrom) -> io::Result<u64> {
        let at = match at {
            SeekFrom::Start(v) => Some(v),
            SeekFrom::End(v) => self.extent.checked_add_signed(v),
            SeekFrom::Current(v) => self.at.checked_add_signed(v),
        }
        .ok_or_else(|| io::Error::other("seek overflow"))?;
        self.at = at;
        Ok(at)
    }
}

fn raw_zstd(src: &[u8]) -> Vec<u8> {
    let mut v = vec![0x28, 0xb5, 0x2f, 0xfd];
    if src.len() < 256 {
        v.extend([0x20, src.len() as u8]);
    } else {
        v.push(0x60);
        v.extend(u16::try_from(src.len() - 256).unwrap().to_le_bytes());
    }
    v.extend(&((src.len() as u32) << 3 | 1).to_le_bytes()[..3]);
    v.extend(src);
    v
}
fn section(
    frame: &mut [u8],
    table: usize,
    id: usize,
    offset: u64,
    bytes: u64,
    flags: u32,
    digest: [u8; 32],
) {
    let at = table + id * 64;
    frame[at..at + 8].copy_from_slice(&offset.to_le_bytes());
    frame[at + 8..at + 16].copy_from_slice(&bytes.to_le_bytes());
    frame[at + 16..at + 48].copy_from_slice(&digest);
    frame[at + 48..at + 52].copy_from_slice(&(id as u32).to_le_bytes());
    frame[at + 52..at + 56].copy_from_slice(&flags.to_le_bytes());
}
fn header(vision: bool, table: usize) -> Vec<u8> {
    let mut h = vec![0; 4096];
    h[..8].copy_from_slice(b"STRATA\0\x01");
    h[8] = 1;
    h[12] = if vision { 2 } else { 1 };
    h[14] = 6;
    for i in 0..6 {
        section(&mut h, table, i, 0, 0, 0, [0; 32]);
    }
    h
}
fn vision_manifest(arch: &str) -> Vec<u8> {
    raw_zstd(format!(r#"{{"arch":"{arch}","format":"strata-v1.1-vision","num_tensors":1,"tensors":[{{"name":"a","dtype":"bfloat16","shape":[2],"offset":0,"bytes":4}}]}}"#).as_bytes())
}
fn vision(raw: Vec<u8>) -> ExactRanges {
    let mut h = header(true, 32);
    section(
        &mut h,
        32,
        0,
        32768,
        raw.len() as u64,
        0,
        Sha256::digest(&raw).into(),
    );
    section(&mut h, 32, 1, 16384, 4, 0, [0; 32]);
    ExactRanges::new(49152, h).add(32768, raw)
}
fn text(raw_dir: Vec<u8>, page: u64) -> ExactRanges {
    let m=raw_zstd(br#"{"arch":"inkling2_loop","format":"strata-v1.1","build":"test","section1_bytes":4,"section4_bytes":16,"num_physical_layers":1,"num_experts_per_layer":2,"trunk_tensors":[{"name":"a","format":"F32","shape":[1],"offset":0,"bytes":4}]}"#);
    let table = if page == 4096 { 16 } else { 32 };
    let mut h = header(false, table);
    for (i, data, offset, flags) in [(0, &m, page, 0), (3, &raw_dir, 2 * page, 1)] {
        section(
            &mut h,
            table,
            i,
            offset,
            data.len() as u64,
            flags,
            Sha256::digest(data).into(),
        );
    }
    section(&mut h, table, 1, 3 * page, 4, 0, [0; 32]);
    section(&mut h, table, 4, 4 * page, 16, 0, [0; 32]);
    ExactRanges::new(5 * page, h)
        .add(page, m)
        .add(2 * page, raw_dir)
}
fn directory() -> Vec<u8> {
    let mut d = vec![0; 68];
    d[0] = 1;
    d[40] = 8;
    d[16] = 8;
    d[48] = 8;
    d[20] = 4;
    d[52] = 4;
    d[64] = 1;
    d
}

#[test]
fn reads_only_metadata_and_accepts_arch_identified_vision() {
    let mut raw = vision_manifest("inkling2_vision");
    raw.extend([0x50, 0x2a, 0x4d, 0x18, 2, 0, 0, 0, 0, 0]);
    let n = raw.len();
    let mut source = vision(raw);
    let index = NativeIndex::read(&mut source).unwrap();
    assert_eq!(index.kind, Kind::Vision);
    assert_eq!(index.header.profile, 2);
    assert_eq!(index.header.page_size, 16384);
    assert_eq!(source.read, vec![(0, 4096), (32768, n)]);
    assert!(index.experts.is_empty());
    assert_eq!(index.tensors[0].name, "a");
}

#[test]
fn rejects_bad_header_without_loading_sections() {
    for mode in 0..5 {
        let mut s = vision(vision_manifest("inkling2_vision"));
        let h = s.pieces.get_mut(&0).unwrap();
        match mode {
            0 => h[0] = 0,
            1 => h[14] = 0,
            2 => h[32 + 64 + 48] = 0,
            3 => h[32 + 64..32 + 64 + 8].copy_from_slice(&32768u64.to_le_bytes()),
            _ => s.extent = 32768,
        };
        assert!(NativeIndex::read(&mut s).is_err(), "{mode}");
        assert_eq!(s.read, vec![(0, 4096)]);
    }
}

#[test]
fn rejects_wrong_digest_invalid_arch_and_bad_frame_tail() {
    let m = vision_manifest("inkling2_vision");
    let mut bad = vision(m.clone());
    bad.pieces.get_mut(&32768).unwrap()[0] = 0;
    assert!(
        NativeIndex::read(&mut bad)
            .unwrap_err()
            .to_string()
            .contains("digest")
    );
    assert!(NativeIndex::read(&mut vision(vision_manifest("different_arch"))).is_err());
    for tail in [
        &[0x50, 0x2a, 0x4d, 0x18, 1, 0, 0, 0][..],
        &[1, 2, 3][..],
        m.as_slice(),
    ] {
        let mut b = m.clone();
        b.extend(tail);
        assert!(NativeIndex::read(&mut vision(b)).is_err());
    }
}

#[test]
fn text_experts_keep_directory_order_and_check_ranges_and_priority() {
    for page in [4096, 16384] {
        let mut valid = directory();
        if page == 16384 {
            valid.resize(16384, 0);
        }
        let mut source = text(valid, page);
        let a = NativeIndex::read(&mut source).unwrap();
        assert_eq!(a.header.page_size, page);
        assert_eq!(a.experts[0].expert_id, 1);
        assert_eq!(a.experts[1].expert_id, 0);
        assert_eq!(a.vram_order, vec![1, 0]);
        assert_eq!(source.read.len(), 3);
    }
    for (at, value) in [(0, 0), (0, 2), (40, 0), (40, 16), (20, 8), (64, 0), (64, 2)] {
        let mut bad = directory();
        bad[at] = value;
        assert!(
            NativeIndex::read(&mut text(bad, 4096)).is_err(),
            "{at} {value}"
        );
    }
    let mut bad = directory();
    bad.push(1);
    assert!(NativeIndex::read(&mut text(bad.clone(), 4096)).is_err());
    assert!(NativeIndex::read(&mut text(bad, 16384)).is_err());
}

fn row(s: &str) -> Vec<u64> {
    s.split('\t').map(|v| v.parse().unwrap()).collect()
}

#[test]
#[ignore = "requires exact provider metadata and unchanged tagged C++ reader output; see native index evidence"]
fn exact_provider_slices_match_tagged_reference() {
    let base = std::env::var("INKLING_NATIVE_METADATA").expect("provider metadata directory");
    let cases = [
        ("sq20", 19_374_768_128, 19374751744, 19374620672, 646),
        ("sq15", 14_348_316_672, 14348304384, 14348193792, 646),
        ("sq10", 10_471_526_400, 10471514112, 10471403520, 646),
        ("vision", 636_551_168, 636534784, 0, 422),
    ];
    for (name, extent, manifest, experts, tensors) in cases {
        let path = Path::new(&base).join(name);
        let b = |name: &str| fs::read(path.join(name)).unwrap();
        let mut source = ExactRanges::new(extent, b("header.bin")).add(manifest, b("section0.bin"));
        if experts > 0 {
            source = source.add(experts, b("section3.bin"));
        }
        let index = NativeIndex::read(&mut source).unwrap();
        let expected = String::from_utf8(b("ref.tsv")).unwrap();
        let mut lines = expected.lines();
        let h = &index.header;
        let vision = index.kind == Kind::Vision;
        assert_eq!(
            vec![
                h.page_size,
                u64::from(h.flags),
                u64::from(h.profile),
                u64::from(h.tile_layout_id),
                u64::from(vision)
            ],
            row(lines.next().unwrap()),
            "{name}"
        );
        for (i, s) in h.sections.iter().enumerate() {
            assert_eq!(
                vec![i as u64, s.offset, s.bytes, u64::from(s.flags)],
                row(lines.next().unwrap()),
                "{name}"
            );
        }
        assert_eq!(
            vec![index.experts.len() as u64, index.vram_order.len() as u64],
            row(lines.next().unwrap()),
            "{name}"
        );
        for e in &index.experts {
            assert_eq!(
                vec![
                    e.expert_id.into(),
                    e.gate_up_code.into(),
                    e.down_code.into(),
                    e.cluster.into(),
                    e.flags.into(),
                    e.body_offset,
                    e.body_bytes.into(),
                    e.down_offset.into(),
                    e.aux_offsets[0].into(),
                    e.aux_offsets[1].into()
                ],
                row(lines.next().unwrap()),
                "{name}"
            );
        }
        for i in &index.vram_order {
            assert_eq!(vec![u64::from(*i)], row(lines.next().unwrap()), "{name}");
        }
        assert!(lines.next().is_none());
        let ref_manifest = b("ref.manifest.json");
        assert_eq!(index.manifest_bytes(), ref_manifest, "{name}");
        let external: serde_json::Value = serde_json::from_slice(&ref_manifest).unwrap();
        let descriptors = external[if vision { "tensors" } else { "trunk_tensors" }]
            .as_array()
            .unwrap();
        // The C++ reader supplies exact decoded manifest bytes. Rust Value
        // interprets the oracle descriptors independently of our typed structs,
        // but this part is not a second non-Rust descriptor decoder.
        assert_eq!(index.tensors.len(), descriptors.len(), "{name}");
        assert_eq!(index.tensors.len(), tensors, "{name}");
        for (t, e) in index.tensors.iter().zip(descriptors) {
            assert_eq!(t.name, e["name"].as_str().unwrap());
            assert_eq!(
                t.format,
                e[if vision { "dtype" } else { "format" }].as_str().unwrap()
            );
            assert_eq!(t.offset, e["offset"].as_u64().unwrap());
            assert_eq!(t.bytes, e["bytes"].as_u64().unwrap());
            assert!(
                t.shape.iter().copied().eq(e["shape"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|d| d.as_u64().unwrap()))
            );
        }
        assert_eq!(source.read.len(), if vision { 2 } else { 3 });
        eprintln!(
            "{name}: {:?}, {} tensor descriptors, {} directory rows, {} priority rows, {} reads",
            index.kind,
            index.tensors.len(),
            index.experts.len(),
            index.vram_order.len(),
            source.read.len()
        );
    }
}
