#![cfg(feature = "strata-native-index")]

use rustilio_engine::strata_native_index::{
    Kind, MAX_FP32_WINDOW_ELEMENTS, NativeExpertMatrix, NativeIndex, NativeTensorReader,
};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Read, Seek, SeekFrom},
    path::Path,
};

fn assert_preview_bits(field: &str, actual: &[f32], expected: &[f32]) {
    assert_eq!(actual.len(), expected.len(), "{field} length");
    for (i, (a, b)) in actual.iter().zip(expected).enumerate() {
        assert_eq!(a.to_bits(), b.to_bits(), "{field}[{i}]");
    }
}

struct ExactRanges {
    extent: u64,
    at: u64,
    pieces: BTreeMap<u64, Vec<u8>>,
    read: Vec<(u64, usize)>,
    short_body_at: Option<u64>,
    fail_once_on: Option<(u64, usize)>,
}
impl ExactRanges {
    fn new(extent: u64, h: Vec<u8>) -> Self {
        Self {
            extent,
            at: 0,
            pieces: BTreeMap::from([(0, h)]),
            read: Vec::new(),
            short_body_at: None,
            fail_once_on: None,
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
        if let Some((target, remaining)) = &mut self.fail_once_on
            && self.at == *target
        {
            *remaining -= 1;
            if *remaining == 0 {
                self.fail_once_on = None;
                return Err(io::Error::other("injected native body read failure"));
            }
        }
        if !self
            .at
            .checked_add(b.len() as u64)
            .is_some_and(|end| end <= self.extent)
        {
            return Err(io::Error::other("read past known extent"));
        }
        if let Some(start) = self.short_body_at {
            let short = &self.pieces[&start];
            if self.at == start && b.len() == short.len() + 1 {
                b[..short.len()].copy_from_slice(short);
                self.at += short.len() as u64;
                return Ok(short.len());
            }
            if self.at == start + short.len() as u64 && b.len() == 1 {
                return Ok(0);
            }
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
    text_with_tensor_format(raw_dir, page, "F32")
}
fn text_with_tensor_format(raw_dir: Vec<u8>, page: u64, format: &str) -> ExactRanges {
    text_with_tensor_shape(raw_dir, page, format, &[1], 4)
}
fn text_with_tensor_shape(
    raw_dir: Vec<u8>,
    page: u64,
    format: &str,
    shape: &[u64],
    tensor_bytes: u64,
) -> ExactRanges {
    let raw = serde_json::json!({"arch":"inkling2_loop","format":"strata-v1.1","build":"test","section1_bytes":tensor_bytes,"section4_bytes":16,"num_physical_layers":1,"num_experts_per_layer":2,"trunk_tensors":[{"name":"a","format":format,"shape":shape,"offset":0,"bytes":tensor_bytes}]});
    let m = raw_zstd(raw.to_string().as_bytes());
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
    section(&mut h, table, 1, 3 * page, tensor_bytes, 0, [0; 32]);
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

#[test]
fn fp32_windows_preserve_bits_and_skip_adjacent_bytes() {
    let source = text(directory(), 4096).add(3 * 4096, 0x7fc00042u32.to_le_bytes().to_vec());
    let mut text = NativeTensorReader::open(source).unwrap();
    assert_eq!(text.read_fp32("a", 0, 1).unwrap()[0].to_bits(), 0x7fc00042);
    assert_eq!(text.into_inner().read.last(), Some(&(3 * 4096, 4)));

    let source =
        vision(vision_manifest("inkling2_vision")).add(16386, 0x8000u16.to_le_bytes().to_vec());
    let mut vision = NativeTensorReader::open(source).unwrap();
    assert_eq!(
        vision.read_fp32("a", 1, 1).unwrap()[0].to_bits(),
        0x80000000
    );
    assert_eq!(vision.into_inner().read.last(), Some(&(16386, 2)));
}

#[test]
fn fp32_windows_reject_invalid_requests_before_data_reads() {
    let source = text(directory(), 4096);
    let mut reader = NativeTensorReader::open(source).unwrap();
    for (name, start, count) in [
        ("missing", 0, 1),
        ("a", 0, 0),
        ("a", 0, MAX_FP32_WINDOW_ELEMENTS + 1),
        ("a", u64::MAX, 1),
        ("a", 1, 1),
        ("a", 0, 2),
    ] {
        assert!(reader.read_fp32(name, start, count).is_err());
    }
    assert_eq!(reader.into_inner().read.len(), 3);
    let quant = text_with_tensor_format(directory(), 4096, "Q8_ROW");
    let mut reader = NativeTensorReader::open(quant).unwrap();
    assert!(
        reader
            .read_fp32("a", 0, 1)
            .unwrap_err()
            .to_string()
            .contains("fixed-width")
    );
    assert_eq!(reader.into_inner().read.len(), 3);
}

#[test]
fn incomplete_fp32_window_exposes_no_partial_values_and_can_retry() {
    struct ShortOnce {
        exact: ExactRanges,
        phase: u8,
    }
    impl Seek for ShortOnce {
        fn seek(&mut self, at: SeekFrom) -> io::Result<u64> {
            self.exact.seek(at)
        }
    }
    impl Read for ShortOnce {
        fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
            if self.phase == 0 && self.exact.at == 3 * 4096 {
                self.phase = 1;
                out[..2].copy_from_slice(&self.exact.pieces[&(3 * 4096)][..2]);
                self.exact.at += 2;
                return Ok(2);
            }
            if self.phase == 1 && self.exact.at == 3 * 4096 + 2 {
                self.phase = 2;
                return Ok(0);
            }
            self.exact.read(out)
        }
    }
    let exact = text(directory(), 4096).add(3 * 4096, (-1.0f32).to_le_bytes().to_vec());
    let mut reader = NativeTensorReader::open(ShortOnce { exact, phase: 0 }).unwrap();
    assert!(reader.read_fp32("a", 0, 1).is_err());
    assert_eq!(reader.read_fp32("a", 0, 1).unwrap(), vec![-1.0]);
    assert_eq!(reader.into_inner().exact.read.last(), Some(&(3 * 4096, 4)));
}

#[test]
#[ignore = "requires exact provider metadata plus C++-planned/reported value windows"]
fn exact_native_value_windows_match_independent_cpp_bits() {
    let formats = [
        ("sq20", 19_374_768_128, 19374751744, 19374620672, 3),
        ("sq15", 14_348_316_672, 14348304384, 14348193792, 2),
        ("sq10", 10_471_526_400, 10471514112, 10471403520, 2),
        ("vision", 636_551_168, 636534784, 0, 2),
    ];
    let meta = std::env::var("INKLING_NATIVE_METADATA").expect("provider metadata directory");
    let values = std::env::var("INKLING_NATIVE_VALUES").expect("provider values directory");
    let mut cases = 0;
    let mut nvalues = 0;
    let mut range_bytes = 0;
    for (name, extent, manifest, experts, expected_rows) in formats {
        let m = Path::new(&meta).join(name);
        let v = Path::new(&values).join(name);
        let b = |name: &str| fs::read(m.join(name)).unwrap();
        let mut source = ExactRanges::new(extent, b("header.bin")).add(manifest, b("section0.bin"));
        if experts > 0 {
            source = source.add(experts, b("section3.bin"));
        }
        let refs = fs::read_to_string(v.join("bits.tsv")).unwrap();
        let rows: Vec<_> = refs
            .lines()
            .map(|row| row.split('\t').collect::<Vec<_>>())
            .collect();
        assert_eq!(rows.len(), expected_rows, "{name}");
        let mut reads_expected = Vec::new();
        for row in &rows {
            let offset: u64 = row[4].parse().unwrap();
            let nbytes: usize = row[5].parse().unwrap();
            let raw = fs::read(v.join(format!("{offset}.bin"))).unwrap();
            assert_eq!(raw.len(), nbytes, "{name}");
            source = source.add(offset, raw);
            reads_expected.push((offset, nbytes));
            range_bytes += nbytes;
        }
        let mut reader = NativeTensorReader::open(source).unwrap();
        for row in &rows {
            let (t, start, count, fmt) = (
                row[0],
                row[1].parse::<u64>().unwrap(),
                row[2].parse::<usize>().unwrap(),
                row[3],
            );
            let out = reader.read_fp32(t, start, count).unwrap();
            let reference: Vec<u32> = row[6..].iter().map(|bits| bits.parse().unwrap()).collect();
            assert_eq!(reference.len(), count, "{name} {t} {start}");
            assert_eq!(out.len(), count, "{name} {t} {start}");
            assert!(
                out.iter().map(|x| x.to_bits()).eq(reference),
                "{name} {t} {start} {fmt}"
            );
            assert_eq!(
                reader
                    .index()
                    .tensors
                    .iter()
                    .find(|d| d.name == t)
                    .unwrap()
                    .format,
                fmt
            );
            nvalues += count;
            cases += 1;
        }
        let read = reader.into_inner().read;
        let metadata_reads = if experts > 0 { 3 } else { 2 };
        assert_eq!(read.len(), metadata_reads + rows.len(), "{name}");
        assert_eq!(&read[metadata_reads..], reads_expected, "{name}");
    }
    assert_eq!((cases, nvalues, range_bytes), (9, 8373, 26148));
    eprintln!(
        "{cases} bounded value windows, {nvalues} fp32 bit patterns, {range_bytes} raw provider bytes"
    );
}

#[test]
fn q8_row_window_uses_selected_scale_and_splits_exact_reads() {
    let base = 3 * 4096;
    let selected = base + 4;
    let codes = base + 2 * 4 + 5 + 1;
    let source = text_with_tensor_shape(directory(), 4096, "Q8_ROW", &[2, 5], 18)
        .add(selected, 0.5f32.to_le_bytes().to_vec())
        .add(codes, vec![128, 0, 127]);
    let mut reader = NativeTensorReader::open(source).unwrap();
    assert_eq!(
        reader.read_q8_row_fp32("a", 1, 1, 3).unwrap(),
        vec![-64.0, 0.0, 63.5]
    );
    assert_eq!(&reader.into_inner().read[3..], &[(selected, 4), (codes, 3)]);
}

#[test]
fn q8_row_preflight_rejects_shape_length_format_bounds_and_large_requests() {
    let valid = text_with_tensor_shape(directory(), 4096, "Q8_ROW", &[2, 5], 18);
    let mut reader = NativeTensorReader::open(valid).unwrap();
    for (name, row, start, count) in [
        ("missing", 0, 0, 1),
        ("a", 2, 0, 1),
        ("a", 0, 4, 2),
        ("a", 0, 5, 1),
        ("a", u64::MAX, 0, 1),
        ("a", 0, u64::MAX, 1),
        ("a", 0, 0, 0),
        ("a", 0, 0, MAX_FP32_WINDOW_ELEMENTS + 1),
    ] {
        assert!(reader.read_q8_row_fp32(name, row, start, count).is_err());
    }
    assert_eq!(reader.into_inner().read.len(), 3);
    for (format, shape, bytes) in [
        ("F32", &[1][..], 4),
        ("Q8_ROW", &[2][..], 10),
        ("Q8_ROW", &[2, 5][..], 17),
        ("Q8_ROW", &[2, 5][..], 19),
    ] {
        let source = text_with_tensor_shape(directory(), 4096, format, shape, bytes);
        let mut reader = NativeTensorReader::open(source).unwrap();
        assert!(reader.read_q8_row_fp32("a", 0, 0, 1).is_err());
        assert_eq!(reader.into_inner().read.len(), 3);
    }
    let mut reader = NativeTensorReader::open(vision(vision_manifest("inkling2_vision"))).unwrap();
    assert!(reader.read_q8_row_fp32("a", 0, 0, 1).is_err());
    assert_eq!(reader.into_inner().read.len(), 2);
}

#[test]
fn q8_row_rejects_nonfinite_scale_and_reports_missing_payload() {
    let scale_at = 3 * 4096;
    for s in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1.0] {
        let source = text_with_tensor_shape(directory(), 4096, "Q8_ROW", &[2, 5], 18)
            .add(scale_at, s.to_le_bytes().to_vec());
        let mut reader = NativeTensorReader::open(source).unwrap();
        let error = reader
            .read_q8_row_fp32("a", 0, 2, 1)
            .unwrap_err()
            .to_string();
        let observed = reader.into_inner().read;
        if s.is_finite() {
            assert!(error.contains("non-metadata read"));
            assert_eq!(&observed[3..], &[(scale_at, 4), (scale_at + 10, 1)]);
        } else {
            assert!(error.contains("not finite"));
            assert_eq!(&observed[3..], &[(scale_at, 4)]);
        }
    }
}

#[test]
#[ignore = "requires exact provider metadata plus C++-planned two-range Q8_ROW samples"]
fn exact_q8row_windows_match_independent_cpp_bits() {
    let meta = std::env::var("INKLING_NATIVE_METADATA").expect("provider metadata directory");
    let values = std::env::var("INKLING_NATIVE_Q8_VALUES").expect("provider Q8 directory");
    let packs = [
        ("sq10", 10_471_526_400, 10471514112, 10471403520),
        ("sq15", 14_348_316_672, 14348304384, 14348193792),
    ];
    let mut total = (0, 0, 0);
    for (key, extent, manifest, experts) in packs {
        let m = Path::new(&meta).join(key);
        let q = Path::new(&values).join(key);
        let b = |file: &str| fs::read(m.join(file)).unwrap();
        let mut source = ExactRanges::new(extent, b("header.bin"))
            .add(manifest, b("section0.bin"))
            .add(experts, b("section3.bin"));
        let expected = fs::read_to_string(q.join("bits.tsv")).unwrap();
        let rows: Vec<_> = expected
            .lines()
            .map(|s| s.split('\t').collect::<Vec<_>>())
            .collect();
        assert_eq!(rows.len(), 3, "{key}");
        let mut requests = Vec::new();
        for x in &rows {
            let n: usize = x[3].parse().unwrap();
            let a: u64 = x[4].parse().unwrap();
            let b: u64 = x[5].parse().unwrap();
            let scale = fs::read(q.join(format!("{a}.bin"))).unwrap();
            let payload = fs::read(q.join(format!("{b}.bin"))).unwrap();
            assert_eq!(scale.len(), 4);
            assert_eq!(payload.len(), n);
            let expected_scale: u32 = x[6].parse().unwrap();
            assert_eq!(
                u32::from_le_bytes(scale.as_slice().try_into().unwrap()),
                expected_scale
            );
            source = source.add(a, scale).add(b, payload);
            requests.extend([(a, 4), (b, n)]);
            total.0 += 1;
            total.1 += n;
            total.2 += n + 4;
        }
        let mut reader = NativeTensorReader::open(source).unwrap();
        for x in &rows {
            let n: usize = x[3].parse().unwrap();
            let expected: Vec<u32> = x[7..].iter().map(|v| v.parse().unwrap()).collect();
            let actual = reader
                .read_q8_row_fp32(x[0], x[1].parse().unwrap(), x[2].parse().unwrap(), n)
                .unwrap();
            assert_eq!(expected.len(), n);
            assert!(
                actual.iter().map(|v| v.to_bits()).eq(expected),
                "{key} {} row {} start {}",
                x[0],
                x[1],
                x[2]
            );
        }
        assert_eq!(&reader.into_inner().read[3..], requests, "{key}");
    }
    assert_eq!(total, (6, 3806, 3830));
    eprintln!(
        "Q8_ROW: {} windows, {} exact FP32 products, {} provider bytes",
        total.0, total.1, total.2
    );
}

#[test]
fn expert_rows_refuse_mixed_or_nonlossless_codes_without_weight_reads() {
    let mut d = directory();
    d[2] = 15;
    d[3] = 16;
    let mut reader = NativeTensorReader::open(text(d, 4096)).unwrap();
    assert!(
        reader
            .read_native_expert_row_fp32(0, 1, NativeExpertMatrix::GateUp, 0)
            .unwrap_err()
            .to_string()
            .contains("codec pair")
    );
    assert_eq!(reader.into_inner().read.len(), 3);
    let mut reader = NativeTensorReader::open(vision(vision_manifest("inkling2_vision"))).unwrap();
    assert!(
        reader
            .read_native_expert_row_fp32(0, 0, NativeExpertMatrix::Down, 0)
            .is_err()
    );
    assert_eq!(reader.into_inner().read.len(), 2);
}

#[test]
#[ignore = "requires exact SQv2-20 metadata and tagged C++ expert row references"]
fn exact_native_sf4_mx8_rows_match_tagged_scalar_decoder() {
    let m = Path::new(&std::env::var("INKLING_NATIVE_METADATA").unwrap()).join("sq20");
    let v = Path::new(&std::env::var("INKLING_NATIVE_EXPERT_VALUES").unwrap()).join("sq20");
    let read = |f: &str| fs::read(m.join(f)).unwrap();
    let mut source = ExactRanges::new(19_374_768_128, read("header.bin"))
        .add(19374751744, read("section0.bin"))
        .add(19374620672, read("section3.bin"));
    let reference = fs::read_to_string(v.join("bits.tsv")).unwrap();
    let rows: Vec<_> = reference
        .lines()
        .map(|line| line.split('\t').collect::<Vec<_>>())
        .collect();
    assert_eq!(rows.len(), 6);
    let mut expected_reads = Vec::new();
    let mut counts = (0, 0, 0, 0);
    for x in &rows {
        let code: u8 = x[4].parse().unwrap();
        match code {
            15 => counts.0 += 1,
            16 => counts.1 += 1,
            _ => panic!("wrong oracle codec"),
        };
        counts.2 += x[5].parse::<usize>().unwrap();
        for pair in x[6..12].as_chunks::<2>().0 {
            let at: u64 = pair[0].parse().unwrap();
            let n: usize = pair[1].parse().unwrap();
            if n == 0 {
                assert_eq!(code, 16);
                assert_eq!(at, 0);
                continue;
            }
            let raw = fs::read(v.join(format!("{at}.bin"))).unwrap();
            assert_eq!(raw.len(), n);
            source = source.add(at, raw);
            expected_reads.push((at, n));
            counts.3 += n;
        }
    }
    let mut reader = NativeTensorReader::open(source).unwrap();
    for (layer, id, row) in [(24, 0, 0), (0, 128, 0), (0, 62, 2304)] {
        assert!(
            reader
                .read_native_expert_row_fp32(layer, id, NativeExpertMatrix::GateUp, row)
                .is_err()
        );
    }
    for x in &rows {
        let matrix = match x[2] {
            "gu" => NativeExpertMatrix::GateUp,
            "down" => NativeExpertMatrix::Down,
            _ => panic!("unexpected matrix"),
        };
        let actual = reader
            .read_native_expert_row_fp32(
                x[0].parse().unwrap(),
                x[1].parse().unwrap(),
                matrix,
                x[3].parse().unwrap(),
            )
            .unwrap();
        let expected: Vec<u32> = x[12..].iter().map(|v| v.parse().unwrap()).collect();
        assert_eq!(expected.len(), x[5].parse::<usize>().unwrap());
        assert_eq!(actual.len(), expected.len());
        assert!(
            actual.iter().map(|x| x.to_bits()).eq(expected),
            "layer {} expert {} matrix {} row {}",
            x[0],
            x[1],
            x[2],
            x[3]
        );
    }
    let mut source = reader.into_inner();
    assert_eq!(&source.read[3..], expected_reads);
    assert_eq!(counts, (3, 3, 11520, 9204));
    assert_eq!(expected_reads.len(), 15);
    eprintln!(
        "SF4/MX8: six expert rows, scalar {} exact FP32 bits, {} provider bytes in {} spans",
        counts.2,
        counts.3,
        expected_reads.len()
    );
    for denominator in [0.0f32, f32::NAN] {
        let first_outer = expected_reads[0].0;
        source.pieces.get_mut(&first_outer).unwrap()[4..8]
            .copy_from_slice(&denominator.to_le_bytes());
        source.read.clear();
        let mut reader = NativeTensorReader::open(source).unwrap();
        assert!(
            reader
                .read_native_expert_row_fp32(0, 62, NativeExpertMatrix::GateUp, 0)
                .unwrap_err()
                .to_string()
                .contains("outer scale")
        );
        source = reader.into_inner();
        assert_eq!(&source.read[3..], &expected_reads[..1]);
    }
}

fn scalar_expert_fixture(
    body_bytes: u32,
    down_at: u32,
    codec: (u8, u8),
    hidden: u32,
    data: Option<Vec<u8>>,
) -> ExactRanges {
    const BODY_AT: u64 = 16384;
    let raw = serde_json::json!({"arch":"inkling2_loop","format":"strata-v1.1","build":"test","section1_bytes":4,"section4_bytes":body_bytes,"num_physical_layers":1,"num_experts_per_layer":1,"config":{"text_config":{"hidden_size":hidden,"intermediate_size":1152}},"trunk_tensors":[{"name":"a","format":"F32","shape":[1],"offset":0,"bytes":4}]});
    let m = raw_zstd(raw.to_string().as_bytes());
    let mut dir = vec![0; 32];
    dir[2] = codec.0;
    dir[3] = codec.1;
    dir[16..20].copy_from_slice(&body_bytes.to_le_bytes());
    dir[20..24].copy_from_slice(&down_at.to_le_bytes());
    let mut h = header(false, 16);
    for (id, bytes, at) in [(0, &m, 4096), (3, &dir, 8192)] {
        section(
            &mut h,
            16,
            id,
            at,
            bytes.len() as u64,
            0,
            Sha256::digest(bytes).into(),
        );
    }
    section(&mut h, 16, 1, 12288, 4, 0, [0; 32]);
    section(&mut h, 16, 4, BODY_AT, u64::from(body_bytes), 0, [0; 32]);
    let source = ExactRanges::new(BODY_AT + u64::from(body_bytes), h)
        .add(4096, m)
        .add(8192, dir);
    match data {
        Some(data) => source.add(BODY_AT, data),
        None => source,
    }
}

#[test]
fn native_scalar_expert_failures_never_return_partial_values() {
    const DOWN: u32 = 16 + 2304 * (2304 / 2 + 2304 / 16);
    const LEN: u32 = DOWN + 2304 * (1152 / 2 + 1152 / 16);
    let input = [0.0; 2304];
    for (source, needle) in [
        (
            scalar_expert_fixture(16 * 1024 * 1024 + 1, DOWN, (15, 15), 2304, None),
            "body exceeds read limit",
        ),
        (
            scalar_expert_fixture(LEN, DOWN - 1, (15, 15), 2304, None),
            "exceeds body region",
        ),
        (
            scalar_expert_fixture(LEN - 1, DOWN, (15, 15), 2304, None),
            "exceeds body region",
        ),
        (
            scalar_expert_fixture(LEN, DOWN, (15, 16), 2304, None),
            "codec pair",
        ),
        (
            scalar_expert_fixture(LEN, DOWN, (15, 15), 1152, None),
            "scalar expert dimensions",
        ),
    ] {
        let mut reader = NativeTensorReader::open(source).unwrap();
        let error = reader
            .eval_native_expert_scalar_fp32(0, 0, &input)
            .unwrap_err();
        assert!(error.to_string().contains(needle), "{error}");
        assert_eq!(reader.into_inner().read.len(), 3);
    }
    let mut source =
        scalar_expert_fixture(LEN, DOWN, (15, 15), 2304, Some(vec![0; LEN as usize - 1]));
    source.short_body_at = Some(16384);
    let mut reader = NativeTensorReader::open(source).unwrap();
    let error = reader
        .eval_native_expert_scalar_fp32(0, 0, &input)
        .unwrap_err();
    assert!(
        error.to_string().contains("failed to fill whole buffer"),
        "{error}"
    );
    let mut source = reader.into_inner();
    assert_eq!(
        &source.read[3..],
        &[(16384, LEN as usize), (16384 + u64::from(LEN) - 1, 1)]
    );
    source.read.clear();
    source.short_body_at = None;
    source
        .pieces
        .get_mut(&16384)
        .unwrap()
        .resize(LEN as usize, 0);
    let mut reader = NativeTensorReader::open(source).unwrap();
    let error = reader
        .eval_native_expert_scalar_fp32(0, 0, &input)
        .unwrap_err();
    assert!(error.to_string().contains("outer scale"), "{error}");
    let mut source = reader.into_inner();
    assert_eq!(&source.read[3..], &[(16384, LEN as usize)]);
    source.read.clear();
    let body = source.pieces.get_mut(&16384).unwrap();
    for at in [0, 4, 8, 12] {
        body[at..at + 4].copy_from_slice(&1.0f32.to_le_bytes());
    }
    body[16] = 0x77;
    let scale = 16 + 2304 * (2304 / 2);
    body[scale] = 0x38;
    let mut reader = NativeTensorReader::open(source).unwrap();
    let error = reader
        .eval_native_expert_scalar_fp32(0, 0, &[f32::MAX; 2304])
        .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("non-finite native scalar expert dot")
    );
    assert_eq!(
        reader.eval_native_expert_scalar_fp32(0, 0, &input).unwrap(),
        input
    );
    assert_eq!(&reader.into_inner().read[3..], &[(16384, LEN as usize); 2]);
}

#[test]
#[ignore = "requires exact SQv2-20 metadata and complete scalar controlled expert references"]
fn exact_complete_homogeneous_native_expert_reader() {
    let m = Path::new(&std::env::var("INKLING_NATIVE_METADATA").unwrap()).join("sq20");
    let v = Path::new(&std::env::var("INKLING_NATIVE_FULL_EXPERT").unwrap()).join("sq20");
    let read = |f: &str| fs::read(m.join(f)).unwrap();
    let mut source = ExactRanges::new(19_374_768_128, read("header.bin"))
        .add(19374751744, read("section0.bin"))
        .add(19374620672, read("section3.bin"));
    let ref_text = fs::read_to_string(v.join("bits.tsv")).unwrap();
    let refs: Vec<_> = ref_text
        .lines()
        .map(|l| l.split('\t').collect::<Vec<_>>())
        .collect();
    assert_eq!(refs.len(), 2);
    let mut expect_reads = Vec::new();
    let mut actual_values = 0;
    for line in &refs {
        let at = line[3].parse::<u64>().unwrap();
        let n = line[4].parse::<usize>().unwrap();
        let blob = fs::read(v.join(format!("{at}.bin"))).unwrap();
        assert_eq!(blob.len(), n);
        source = source.add(at, blob);
        expect_reads.extend([(at, n); 2]);
    }
    let mut reader = NativeTensorReader::open(source).unwrap();
    for invalid in [&[][..], &[f32::NAN; 2304][..]] {
        assert!(
            reader
                .eval_native_expert_scalar_fp32(0, 62, invalid)
                .is_err()
        );
    }
    assert!(
        reader
            .eval_native_expert_scalar_fp32(24, 62, &[0.0; 2304])
            .is_err()
    );
    for line in refs {
        let layer = line[0].parse().unwrap();
        let expert = line[1].parse().unwrap();
        assert_eq!(line.len(), 6 + 2 * 5760);
        for variant in [0, 1] {
            let input: Vec<_> = (0..2304)
                .map(|i| {
                    let code = (i * if variant == 0 { 17 } else { 97 }
                        + if variant == 0 { 3 } else { 19 })
                        % 251;
                    (code - 125) as f32
                        * if variant == 0 {
                            1.0 / 256.0
                        } else {
                            1.0 / 512.0
                        }
                })
                .collect();
            let result = reader
                .eval_native_expert_scalar_fp32(layer, expert, &input)
                .unwrap();
            let expected = &line[6 + variant * 5760 + 3456..6 + (variant + 1) * 5760];
            assert!(
                result
                    .iter()
                    .map(|v| v.to_bits())
                    .eq(expected.iter().map(|v| v.parse::<u32>().unwrap())),
                "{layer}/{expert}, {variant}"
            );
            actual_values += result.len();
        }
    }
    assert_eq!(&reader.into_inner().read[3..], expect_reads);
    assert_eq!(actual_values, 9216);
}

#[test]
fn native_routing_rejects_bad_descriptors_scores_and_selected_codecs() {
    const WEIGHT_AT: u64 = 12288;
    const WEIGHT_LEN: u64 = 4 * 2304 * 128;
    const BIAS_AT: u64 = WEIGHT_AT + WEIGHT_LEN;
    const BODY_AT: u64 = (BIAS_AT + 512).next_multiple_of(4096);
    let input = [0.0; 2304];
    for (bias_shape, bias_value, expected, router_reads) in [
        ([1, 128].as_slice(), 0.0f32, "F32 router tensor", 0),
        ([128].as_slice(), f32::NAN, "router logits or scores", 2),
        ([128].as_slice(), 0.0, "codec pair", 2),
    ] {
        let config = serde_json::json!({"text_config":{"hidden_size":2304,"intermediate_size":1152,"n_routed_experts":128,"num_experts_per_tok":8,"n_shared_experts":0,"route_scale":8.0}});
        let raw = serde_json::json!({"arch":"inkling2_loop","format":"strata-v1.1","build":"test","section1_bytes":WEIGHT_LEN+512,"section4_bytes":128*8,"num_physical_layers":1,"num_experts_per_layer":128,"config":config,
            "trunk_tensors":[{"name":"model.llm.layers.0.mlp.gate.weight","format":"F32","shape":[128,2304],"offset":0,"bytes":WEIGHT_LEN},
            {"name":"model.llm.layers.0.mlp.gate.bias","format":"F32","shape":bias_shape,"offset":WEIGHT_LEN,"bytes":512}]});
        let m = raw_zstd(raw.to_string().as_bytes());
        let mut dir = vec![0; 128 * 32];
        for (id, entry) in dir.as_chunks_mut::<32>().0.iter_mut().enumerate() {
            entry[..2].copy_from_slice(&(id as u16).to_le_bytes());
            entry[8..16].copy_from_slice(&(id as u64 * 8).to_le_bytes());
            entry[16..20].copy_from_slice(&8_u32.to_le_bytes());
            entry[20..24].copy_from_slice(&4_u32.to_le_bytes());
        }
        let mut h = header(false, 16);
        for (id, bytes, at) in [(0, &m, 4096), (3, &dir, 8192)] {
            section(
                &mut h,
                16,
                id,
                at,
                bytes.len() as u64,
                0,
                Sha256::digest(bytes).into(),
            );
        }
        section(&mut h, 16, 1, WEIGHT_AT, WEIGHT_LEN + 512, 0, [0; 32]);
        section(&mut h, 16, 4, BODY_AT, 128 * 8, 0, [0; 32]);
        let source = ExactRanges::new(BODY_AT + 128 * 8, h)
            .add(4096, m)
            .add(8192, dir)
            .add(WEIGHT_AT, vec![0; WEIGHT_LEN as usize])
            .add(BIAS_AT, bias_value.to_le_bytes().repeat(128));
        let mut reader = NativeTensorReader::open(source).unwrap();
        let error = reader
            .eval_native_routed_experts_scalar_fp32(0, &input)
            .unwrap_err();
        assert!(error.to_string().contains(expected), "{error}");
        assert_eq!(
            &reader.into_inner().read[3..],
            &[(WEIGHT_AT, WEIGHT_LEN as usize), (BIAS_AT, 512)][..router_reads]
        );
    }
}

#[test]
#[ignore = "requires exact SQv2-20 native router and selected expert bodies"]
fn exact_native_routed_scalar_matches_tagged_cpu() {
    let root = std::env::var("INKLING_NATIVE_ROUTED_EXPERTS").unwrap();
    assert_native_routed_scalar(
        "sq20",
        Path::new(&root),
        &[(0, 0, 35913728), (20, 1, 65798144)],
    );
}

#[test]
#[ignore = "requires exact native SQ-10 and SQ-15 S_K router and selected expert bodies"]
fn exact_native_sk_routed_scalar_matches_tagged_cpu() {
    let root = std::env::var("INKLING_NATIVE_SK_ROUTED").unwrap();
    let root = Path::new(&root);
    assert_native_routed_scalar("sq10", &root.join("sq10-l20"), &[(20, 1, 23437312)]);
    assert_native_routed_scalar("sq15", &root.join("sq15-l20"), &[(20, 1, 33390592)]);
}

fn assert_native_routed_scalar(
    key: &str,
    ranges: &Path,
    expected_counts: &[(usize, usize, usize)],
) {
    let meta = Path::new(&std::env::var("INKLING_NATIVE_METADATA").unwrap()).join(key);
    let metadata: serde_json::Value =
        serde_json::from_slice(&fs::read(meta.join("header.json")).unwrap()).unwrap();
    let offset = |k: usize| metadata["sections"][k]["offset"].as_u64().unwrap();
    let plan: serde_json::Value =
        serde_json::from_slice(&fs::read(ranges.join("ranges.json")).unwrap()).unwrap();
    let read = |f: &str| fs::read(meta.join(f)).unwrap();
    for &(layer, variant, body_bytes) in expected_counts {
        let mut source = ExactRanges::new(metadata["size"].as_u64().unwrap(), read("header.bin"))
            .add(offset(0), read("section0.bin"))
            .add(offset(3), read("section3.bin"));
        let row = &plan[&layer.to_string()];
        assert_eq!(row["variant"].as_u64(), Some(variant as u64));
        let header_range = row["trunk"].as_array().unwrap();
        let body_ranges = row["bodies"].as_array().unwrap();
        assert_eq!((header_range.len(), body_ranges.len()), (2, 8));
        let mut exact_reads = Vec::new();
        for entry in header_range.iter().chain(body_ranges) {
            let at = entry["at"].as_u64().unwrap();
            let n = entry["bytes"].as_u64().unwrap() as usize;
            let blob = fs::read(ranges.join(format!("{at}.bin"))).unwrap();
            assert_eq!(blob.len(), n);
            assert_eq!(
                format!("{:x}", Sha256::digest(&blob)),
                entry["sha256"].as_str().unwrap()
            );
            source = source.add(at, blob);
            exact_reads.push((at, n));
        }
        assert_eq!(
            exact_reads[2..].iter().map(|&(_, n)| n).sum::<usize>(),
            body_bytes
        );
        let text = fs::read_to_string(ranges.join(format!("{layer}-bits.tsv"))).unwrap();
        assert_eq!(
            format!("{:x}", Sha256::digest(text.as_bytes())),
            row["reference_sha256"].as_str().unwrap()
        );
        let parts: Vec<_> = text
            .lines()
            .map(|line| line.split('\t').collect::<Vec<_>>())
            .collect();
        assert_eq!(parts.len(), 3);
        assert_eq!(
            [parts[0][0], parts[1][0], parts[2][0]],
            ["logits", "selected", "reduced"]
        );
        let input: Vec<_> = (0_i32..2304)
            .map(|i| {
                let r = (i * if variant == 0 { 17 } else { 97 }
                    + if variant == 0 { 3 } else { 19 })
                    % 251;
                (r - 125) as f32
                    * if variant == 0 {
                        1.0 / 256.0
                    } else {
                        1.0 / 512.0
                    }
            })
            .collect();
        let mut reader = NativeTensorReader::open(source).unwrap();
        for (l, hidden) in [
            (24, &input[..]),
            (layer, &input[..1]),
            (layer, &[f32::INFINITY; 2304][..]),
        ] {
            assert!(
                reader
                    .eval_native_routed_experts_scalar_fp32(l, hidden)
                    .is_err()
            );
        }
        let actual = reader
            .eval_native_routed_experts_scalar_fp32(layer, &input)
            .unwrap();
        let matches = |values: &[f32], oracle: &[&str]| -> bool {
            values
                .iter()
                .map(|v| v.to_bits())
                .eq(oracle.iter().map(|v| v.parse::<u32>().unwrap()))
        };
        assert!(
            matches(&actual.logits, &parts[0][1..]),
            "layer {layer} router logits"
        );
        assert!(
            matches(&actual.values, &parts[2][1..]),
            "layer {layer} expert reduction"
        );
        let selected: Vec<_> = parts[1][1..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|[id, w]| (id.parse::<u16>().unwrap(), w.parse::<u32>().unwrap()))
            .collect();
        assert_eq!(
            actual
                .selected
                .iter()
                .map(|&(id, w)| (id, w.to_bits()))
                .collect::<Vec<_>>(),
            selected
        );
        assert_eq!(
            (
                actual.logits.len(),
                actual.selected.len(),
                actual.values.len()
            ),
            (128, 8, 2304)
        );
        eprintln!(
            "{key} layer {layer}, exact 128 logits, 8 IDs and weights, 2304 reduced values; weight bodies {body_bytes} bytes"
        );
        let mut source = reader.into_inner();
        assert_eq!(&source.read[3..], exact_reads);
        if key != "sq20" || layer != 0 {
            continue;
        }

        // A later incompatible selected expert must be found before even the first body request.
        let last_expert = selected.last().unwrap().0;
        let original_dir = read("section3.bin");
        let mut bad_dir = original_dir.clone();
        let last_entry = bad_dir[..128 * 32]
            .as_chunks_mut::<32>()
            .0
            .iter_mut()
            .find(|r| u16::from_le_bytes([r[0], r[1]]) == last_expert)
            .unwrap();
        last_entry[3] = 16;
        source.read.clear();
        let h = source.pieces.get_mut(&0).unwrap();
        let table_digest_start = 32 + 3 * 64 + 16;
        h[table_digest_start..table_digest_start + 32].copy_from_slice(&Sha256::digest(&bad_dir));
        source = source.add(19374620672, bad_dir);
        let mut reader = NativeTensorReader::open(source).unwrap();
        assert!(
            reader
                .eval_native_routed_experts_scalar_fp32(layer, &input)
                .unwrap_err()
                .to_string()
                .contains("codec pair")
        );
        let mut source = reader.into_inner();
        assert_eq!(&source.read[3..], &exact_reads[..2]);
        source.read.clear();
        source = source
            .add(0, read("header.bin"))
            .add(19374620672, original_dir);

        let (at, n) = *exact_reads.last().unwrap();
        let last = source.pieces.get_mut(&at).unwrap().pop().unwrap();
        source.short_body_at = Some(at);
        let mut reader = NativeTensorReader::open(source).unwrap();
        assert!(
            reader
                .eval_native_routed_experts_scalar_fp32(layer, &input)
                .unwrap_err()
                .to_string()
                .contains("failed to fill whole buffer")
        );
        let mut source = reader.into_inner();
        assert_eq!(&source.read[3..13], exact_reads);
        assert_eq!(&source.read[13..], &[(at + n as u64 - 1, 1)]);
        source.short_body_at = None;
        source.pieces.get_mut(&at).unwrap().push(last);
        source.read.clear();
        let mut reader = NativeTensorReader::open(source).unwrap();
        let retry = reader
            .eval_native_routed_experts_scalar_fp32(layer, &input)
            .unwrap();
        assert!(matches(&retry.values, &parts[2][1..]));
        assert_eq!(&reader.into_inner().read[3..], exact_reads);
    }
}

#[test]
#[ignore = "requires exact native SQ-10/SQ-15 complete S_K expert bodies"]
fn exact_native_sk_indexed_reader_matches_tagged_scalar_cpu() {
    let metadata = std::env::var("INKLING_NATIVE_METADATA").unwrap();
    let sk = std::env::var("INKLING_NATIVE_SK_EXPERTS").unwrap();
    let mut counts = (0, 0, 0);
    for key in ["sq10", "sq15"] {
        let meta = Path::new(&metadata).join(key);
        let raw = Path::new(&sk).join(key);
        let m: serde_json::Value =
            serde_json::from_slice(&fs::read(meta.join("header.json")).unwrap()).unwrap();
        let read = |f: &str| fs::read(meta.join(f)).unwrap();
        let offset = |s: usize| m["sections"][s]["offset"].as_u64().unwrap();
        let mut source = ExactRanges::new(m["size"].as_u64().unwrap(), read("header.bin"))
            .add(offset(0), read("section0.bin"))
            .add(offset(3), read("section3.bin"));
        let bits = fs::read_to_string(raw.join("bits.tsv")).unwrap();
        let mut expected = Vec::new();
        for line in bits.lines() {
            let r: Vec<_> = line.split('\t').collect();
            let at = r[4].parse::<u64>().unwrap();
            let n = r[5].parse::<usize>().unwrap();
            let body = fs::read(raw.join(format!("{at}.bin"))).unwrap();
            assert_eq!(body.len(), n);
            source = source.add(at, body);
            expected.extend([(at, n); 2]);
            counts.0 += 1;
            counts.1 += n;
        }
        let mut reader = NativeTensorReader::open(source).unwrap();
        for line in bits.lines() {
            let r: Vec<_> = line.split('\t').collect();
            let layer = r[0].parse().unwrap();
            let id = r[1].parse().unwrap();
            assert_eq!(r.len(), 7 + 2 * 5760);
            for variant in [0, 1] {
                let input: Vec<_> = (0..2304)
                    .map(|i| {
                        let n = (i * if variant == 0 { 17 } else { 97 }
                            + if variant == 0 { 3 } else { 19 })
                            % 251;
                        (n - 125) as f32
                            * if variant == 0 {
                                1.0 / 256.0
                            } else {
                                1.0 / 512.0
                            }
                    })
                    .collect();
                let values = reader
                    .eval_native_expert_scalar_fp32(layer, id, &input)
                    .unwrap();
                let expected = &r[7 + variant * 5760 + 3456..7 + (variant + 1) * 5760];
                assert!(
                    values
                        .iter()
                        .map(|v| v.to_bits())
                        .eq(expected.iter().map(|v| v.parse::<u32>().unwrap())),
                    "{key} {layer} {id}, variant {variant}"
                );
                assert_eq!(values.len(), 2304);
                counts.2 += values.len();
            }
        }
        assert_eq!(&reader.into_inner().read[3..], expected);
    }
    assert_eq!(counts, (6, 22388736, 27648));
}

#[test]
#[ignore = "requires exact native static MLP boundary reference and selected expert bodies"]
fn exact_native_scalar_mlp_boundary_matches_tagged_causal_history() {
    let root = std::env::var("INKLING_NATIVE_MLP_BOUNDARY").unwrap();
    let root = Path::new(&root);
    let meta = std::env::var("INKLING_NATIVE_METADATA").unwrap();
    let meta = Path::new(&meta);
    let mut total = (0, 0, 0);
    for (key, layer) in [("sq20", 0), ("sq10", 20)] {
        let dir = root.join(key);
        let m = meta.join(key);
        let h: serde_json::Value =
            serde_json::from_slice(&fs::read(m.join("header.json")).unwrap()).unwrap();
        let off = |i: usize| h["sections"][i]["offset"].as_u64().unwrap();
        let read = |f: &str| fs::read(m.join(f)).unwrap();
        let mut source = ExactRanges::new(h["size"].as_u64().unwrap(), read("header.bin"))
            .add(off(0), read("section0.bin"))
            .add(off(3), read("section3.bin"));
        let plan: serde_json::Value =
            serde_json::from_slice(&fs::read(dir.join("ranges.json")).unwrap()).unwrap();
        let plan = &plan[&layer.to_string()];
        let trunk = plan["trunk"].as_array().unwrap();
        let bodies = plan["bodies"].as_array().unwrap();
        let selected = plan["selected_by_variant"].as_array().unwrap();
        let mut trunk_reads = Vec::new();
        let mut body_reads = Vec::new();
        for (entries, reads) in [(trunk, &mut trunk_reads), (bodies, &mut body_reads)] {
            for e in entries {
                let at = e["at"].as_u64().unwrap();
                let n = e["bytes"].as_u64().unwrap() as usize;
                let data = fs::read(dir.join(format!("{at}.bin"))).unwrap();
                assert_eq!(data.len(), n);
                assert_eq!(
                    format!("{:x}", Sha256::digest(&data)),
                    e["sha256"].as_str().unwrap()
                );
                source = source.add(at, data);
                reads.push((at, n));
                total.0 += n;
            }
        }
        assert_eq!((trunk_reads.len(), body_reads.len()), (4, 15));
        let read_set = |variant: usize| {
            let mut order = trunk_reads[2..].to_vec();
            for id in selected[variant].as_array().unwrap() {
                let k = id.as_u64().unwrap().to_string();
                let i = bodies
                    .iter()
                    .position(|b| b["label"].as_str() == Some(&k))
                    .unwrap();
                order.push(body_reads[i]);
            }
            order
        };
        let first = read_set(0);
        let second = read_set(1);
        let failed = second.last().unwrap().0;
        source.fail_once_on = Some((failed, 1 + usize::from(first.iter().any(|r| r.0 == failed))));
        let mut expected = trunk_reads[..2].to_vec();
        let carrier = fs::read_to_string(dir.join(format!("{layer}-bits.tsv"))).unwrap();
        assert_eq!(
            format!("{:x}", Sha256::digest(carrier.as_bytes())),
            plan["reference_sha256"].as_str().unwrap()
        );
        let mut reader = NativeTensorReader::open(source).unwrap();
        assert!(reader.start_native_scalar_mlp(24).is_err());
        let mut session = reader.start_native_scalar_mlp(layer).unwrap();
        assert!(session.history_bf16_bits().iter().all(|&x| x == 0));
        assert!(session.step(&[0.0], &[0.0; 2304]).is_err());
        assert!(session.step(&[f32::MAX; 2304], &[0.0; 2304]).is_err());
        let parts: Vec<_> = carrier.lines().collect();
        assert_eq!(parts.len(), 4 * 7);
        for (pos, rows) in parts.as_chunks::<7>().0.iter().enumerate() {
            let v = pos % 2;
            let input: Vec<_> = (0_i32..2304)
                .map(|i| {
                    let r = (i * if v == 0 { 17 } else { 97 } + if v == 0 { 3 } else { 19 }) % 251;
                    (r - 125) as f32 * if v == 0 { 1.0 / 256.0 } else { 1.0 / 512.0 }
                })
                .collect();
            let residual: Vec<_> = (0..2304)
                .map(|i| (((i * 13 + pos * 29) % 127) as i32 - 63) as f32 * (1.0 / 128.0))
                .collect();
            let order = if v == 0 { &first } else { &second };
            if pos == 1 {
                let before = session.history_bf16_bits().to_vec();
                assert!(
                    session
                        .step(&input, &residual)
                        .unwrap_err()
                        .to_string()
                        .contains("injected native body read failure")
                );
                assert_eq!(session.history_bf16_bits(), before);
                expected.extend(order);
            }
            let actual = if pos == 2 {
                let before = session.history_bf16_bits().to_vec();
                let abandoned = session.prepare(&input, &residual).unwrap();
                let first = abandoned.output();
                let expected_normalized = first.normalized.clone();
                let expected_routed_logits = first.routed.logits.clone();
                let expected_routed_values = first.routed.values.clone();
                let expected_convolved = first.convolved.clone();
                let expected_values = first.values.clone();
                let expected_routes = first.routed.selected.clone();
                drop(abandoned);
                assert_eq!(session.history_bf16_bits(), before);
                expected.extend(order);
                let retry = session.prepare(&input, &residual).unwrap();
                let next = retry.output();
                assert_preview_bits("normalized", &next.normalized, &expected_normalized);
                assert_preview_bits(
                    "routed.logits",
                    &next.routed.logits,
                    &expected_routed_logits,
                );
                assert_preview_bits(
                    "routed.values",
                    &next.routed.values,
                    &expected_routed_values,
                );
                assert_preview_bits("convolved", &next.convolved, &expected_convolved);
                assert_preview_bits("values", &next.values, &expected_values);
                assert_eq!(next.routed.selected.len(), expected_routes.len());
                for (i, ((id, weight), (expected_id, expected_weight))) in next
                    .routed
                    .selected
                    .iter()
                    .zip(&expected_routes)
                    .enumerate()
                {
                    assert_eq!(id, expected_id, "selected[{i}] ID");
                    assert_eq!(
                        weight.to_bits(),
                        expected_weight.to_bits(),
                        "selected[{i}] weight"
                    );
                }
                retry.commit()
            } else {
                session.step(&input, &residual).unwrap()
            };
            expected.extend(order);
            for (i, phase, values) in [
                (0, "normalized", &actual.normalized),
                (1, "logits", &actual.routed.logits),
                (3, "reduced", &actual.routed.values),
                (4, "convolved", &actual.convolved),
                (5, "output", &actual.values),
            ] {
                let mut oracle = rows[i].split('\t');
                assert_eq!(oracle.next(), Some(phase));
                let bits: Vec<u32> = oracle.map(|v| v.parse().unwrap()).collect();
                let mut n = 0;
                let mut peak = 0.0_f32;
                for (a, &b) in values.iter().zip(&bits) {
                    n += usize::from(a.to_bits() != b);
                    peak = peak.max((*a - f32::from_bits(b)).abs());
                }
                assert_eq!(values.len(), bits.len());
                assert_eq!(n, 0, "{key} L{layer} p{pos} {phase}: peak {peak}");
                total.1 += bits.len();
            }
            let pairs: Vec<_> = rows[2].split('\t').collect();
            assert_eq!(pairs[0], "selected");
            assert_eq!(pairs.len(), 17);
            assert!(
                actual
                    .routed
                    .selected
                    .iter()
                    .map(|&(id, w)| (id, w.to_bits()))
                    .eq(pairs[1..]
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .map(|&[id, w]| (id.parse().unwrap(), w.parse().unwrap())))
            );
            total.1 += 8;
            let mut bf16 = rows[6].split('\t');
            assert_eq!(bf16.next(), Some("history"));
            assert!(
                session
                    .history_bf16_bits()
                    .iter()
                    .copied()
                    .eq(bf16.map(|v| v.parse::<u16>().unwrap())),
                "{key} L{layer} p{pos} history"
            );
            total.2 += session.history_bf16_bits().len();
        }
        drop(session);
        let new = reader.start_native_scalar_mlp(layer).unwrap();
        assert!(new.history_bf16_bits().iter().all(|&x| x == 0));
        drop(new);
        expected.extend(&trunk_reads[..2]);
        assert_eq!(&reader.into_inner().read[3..], expected);
        eprintln!(
            "{key} L{layer}: four causal positions, exact routed/F32 boundary and BF16 history with rollback"
        );
    }
    assert_eq!(total, (113155072, 74816, 55296));
}

#[test]
fn native_token_boundaries_reject_unrecognized_profile_without_weight_reads() {
    let source = text(directory(), 4096);
    let mut reader = NativeTensorReader::open(source).unwrap();
    assert!(reader.read_native_text_embedding_scalar(0).is_err());
    assert!(reader.eval_native_text_head_scalar(&[0.0; 2304]).is_err());
    assert_eq!(reader.into_inner().read.len(), 3);
}

#[test]
#[ignore = "requires the pinned SQ-10 and SQv2-20 token windows and full unpadded head ranges"]
fn exact_native_token_boundaries_match_tagged_scalar_cpu() {
    use rustilio_engine::strata_native_index::MAX_NATIVE_HEAD_TILE_ROWS;

    struct Trace {
        file: fs::File,
        metadata: ExactRanges,
        spans: Vec<(u64, u64, u64)>,
        calls: Vec<(u64, usize)>,
    }
    impl Read for Trace {
        fn read(&mut self, data: &mut [u8]) -> io::Result<usize> {
            let at = self.metadata.at;
            self.calls.push((at, data.len()));
            if self.metadata.pieces.contains_key(&at) {
                return self.metadata.read(data);
            }
            let n = self.spans.partition_point(|s| s.0 <= at);
            let (start, len, packed) = n
                .checked_sub(1)
                .map(|i| self.spans[i])
                .filter(|s| at - s.0 + data.len() as u64 <= s.1)
                .ok_or_else(|| io::Error::other("read outside acquired token ranges"))?;
            debug_assert!(at - start < len);
            self.file.seek(SeekFrom::Start(packed + at - start))?;
            self.file.read_exact(data)?;
            self.metadata.at += data.len() as u64;
            Ok(data.len())
        }
    }
    impl Seek for Trace {
        fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
            self.metadata.seek(to)
        }
    }

    fn compare<'a>(label: &str, values: &[f32], reference: impl Iterator<Item = &'a str>) {
        let bits: Vec<u32> = reference.map(|s| s.parse().unwrap()).collect();
        assert_eq!(bits.len(), values.len(), "{label} length");
        let mut mismatches = values
            .iter()
            .zip(bits)
            .enumerate()
            .filter_map(|(i, (v, r))| (v.to_bits() != r).then_some((i, v.to_bits(), r)));
        let first = mismatches.next();
        assert!(
            first.is_none(),
            "{label}: {} bit mismatches; first {first:?}",
            1 + mismatches.count()
        );
    }

    const H: usize = 2304;
    const V: usize = 200058;
    let root = std::env::var("INKLING_NATIVE_TOKEN_BOUNDARIES").unwrap();
    let meta = std::env::var("INKLING_NATIVE_METADATA").unwrap();
    for (key, digest, stride) in [
        (
            "sq10",
            "4240dcf191def9458949b40892246b11b7e7293856624c5e193d5a4df7414e54",
            1782,
        ),
        (
            "sq20",
            "ddc9bad51e07fcaed9cb872446319fde2d2a20ba12ad8a199e5070e63dc9612e",
            4608,
        ),
    ] {
        let d = Path::new(&root).join(key);
        let table = fs::read_to_string(d.join("bits.tsv")).unwrap();
        assert_eq!(format!("{:x}", Sha256::digest(table.as_bytes())), digest);
        let mut lines = table.lines();
        let plan: serde_json::Value =
            serde_json::from_slice(&fs::read(d.join("ranges.json")).unwrap()).unwrap();
        let spans = plan["spans"].as_array().unwrap();
        let span = |label: &str| {
            spans
                .iter()
                .find(|s| s["label"].as_str() == Some(label))
                .map(|s| {
                    (
                        s["at"].as_u64().unwrap(),
                        s["bytes"].as_u64().unwrap() as usize,
                    )
                })
        };
        let m = Path::new(&meta).join(key);
        let geometry: serde_json::Value =
            serde_json::from_slice(&fs::read(m.join("header.json")).unwrap()).unwrap();
        let read = |name: &str| fs::read(m.join(name)).unwrap();
        let offset = |i: usize| geometry["sections"][i]["offset"].as_u64().unwrap();
        let metadata = ExactRanges::new(geometry["size"].as_u64().unwrap(), read("header.bin"))
            .add(offset(0), read("section0.bin"))
            .add(offset(3), read("section3.bin"));
        let mut packed = 0;
        let mut mapping: Vec<_> = spans
            .iter()
            .map(|span| {
                let entry = (
                    span["at"].as_u64().unwrap(),
                    span["bytes"].as_u64().unwrap(),
                    packed,
                );
                packed += entry.1;
                entry
            })
            .collect();
        mapping.sort_unstable();
        assert!(
            mapping
                .windows(2)
                .all(|pair| pair[0].0 + pair[0].1 <= pair[1].0)
        );
        let file = fs::File::open(d.join("ranges.dat")).unwrap();
        assert_eq!(file.metadata().unwrap().len(), packed);
        let trace = Trace {
            file,
            metadata,
            spans: mapping,
            calls: Vec::new(),
        };
        let mut reader = NativeTensorReader::open(trace).unwrap();
        assert!(reader.read_native_text_embedding_scalar(V).is_err());
        assert!(reader.eval_native_text_head_scalar(&[0.0]).is_err());
        assert!(reader.eval_native_text_head_scalar(&[f32::NAN; H]).is_err());
        let mut expected = Vec::new();
        for tok in [0, 10, 50, 4096, 8901, V - 1] {
            let mut fields = lines.next().unwrap().split('\t');
            assert_eq!(fields.next(), Some("embed"));
            assert_eq!(fields.next().unwrap().parse::<usize>().unwrap(), tok);
            let embedding = reader.read_native_text_embedding_scalar(tok).unwrap();
            expected.push(span("embednorm").unwrap());
            expected.extend(span(&format!("scale-{tok}")));
            expected.push(span(&format!("emb-{tok}")).unwrap());
            compare(
                &format!("{key} {tok} embedding"),
                &embedding.raw,
                fields.by_ref().take(H),
            );
            compare(
                &format!("{key} {tok} embedding norm"),
                &embedding.normalized,
                fields,
            );
        }
        let input: Vec<_> = (0_i32..H as i32)
            .map(|i| (((i * 97 + 7) % 503) - 251) as f32 / 128.0)
            .collect();
        let output = reader.eval_native_text_head_scalar(&input).unwrap();
        let mut norm = lines.next().unwrap().split('\t');
        assert_eq!(norm.next(), Some("headnorm"));
        compare(&format!("{key} head norm"), &output.normalized, norm);
        let mut scores = lines.next().unwrap().split('\t');
        assert_eq!(scores.next(), Some("scores"));
        compare(&format!("{key} head scores"), &output.scores, scores);
        let mut winner = lines.next().unwrap().split('\t');
        assert_eq!(winner.next(), Some("winner"));
        assert_eq!(
            winner.next().unwrap().parse::<usize>().unwrap(),
            output.winning_id
        );
        assert_eq!(
            winner.next().unwrap().parse::<u32>().unwrap(),
            output.scores[output.winning_id].to_bits()
        );
        assert_eq!(winner.next(), None);
        assert_eq!(lines.next(), None);
        assert_eq!(output.scores.len(), V);
        expected.push(span("headnorm").unwrap());
        let head_start = plan["unpadded_head"]["at"].as_u64().unwrap();
        assert_eq!(
            plan["unpadded_head"]["row_bytes"].as_u64().unwrap(),
            stride as u64
        );
        expected.extend((0..V).step_by(MAX_NATIVE_HEAD_TILE_ROWS).map(|first| {
            (
                head_start + (first * stride) as u64,
                MAX_NATIVE_HEAD_TILE_ROWS.min(V - first) * stride,
            )
        }));
        assert_eq!(&reader.into_inner().calls[3..], expected);
    }
}

#[test]
#[ignore = "requires the pinned native SQ-10/SQv2-20 projection tensors and tagged scalar CPU trace"]
fn exact_native_attention_projections_match_tagged_scalar_cpu() {
    use rustilio_engine::strata_native_index::NativeAttentionInputs;

    let root = std::env::var("INKLING_NATIVE_ATTENTION_PROJECTIONS").unwrap();
    let meta = std::env::var("INKLING_NATIVE_METADATA").unwrap();
    let mut total = 0;
    for (key, layer, digest, size) in [
        (
            "sq10",
            0,
            "919053338ea9b071b0a7bb138a0336015b04263c4e443f37e9d4e20ee3bfb210",
            20_023_808,
        ),
        (
            "sq20",
            5,
            "7f52acd8784662d7dba1d0f1b4f3d6f8e13bb7bb5d9b4b2dc1350d839147400d",
            40_356_864,
        ),
    ] {
        let d = Path::new(&root).join(key);
        let m = Path::new(&meta).join(key);
        let header: serde_json::Value =
            serde_json::from_slice(&fs::read(m.join("header.json")).unwrap()).unwrap();
        let read = |name: &str| fs::read(m.join(name)).unwrap();
        let offset = |i: usize| header["sections"][i]["offset"].as_u64().unwrap();
        let mut file = ExactRanges::new(header["size"].as_u64().unwrap(), read("header.bin"))
            .add(offset(0), read("section0.bin"))
            .add(offset(3), read("section3.bin"));
        let plan: serde_json::Value =
            serde_json::from_slice(&fs::read(d.join("ranges.json")).unwrap()).unwrap();
        assert_eq!(plan["layer"].as_u64(), Some(layer as u64));
        let mut logical = Vec::new();
        for s in plan["spans"].as_array().unwrap() {
            let at = s["at"].as_u64().unwrap();
            let data = fs::read(d.join(format!("{at}.bin"))).unwrap();
            assert_eq!(data.len(), s["bytes"].as_u64().unwrap() as usize);
            assert_eq!(
                format!("{:x}", Sha256::digest(&data)),
                s["sha256"].as_str().unwrap()
            );
            logical.push((at, data.len()));
            file = file.add(at, data);
        }
        assert_eq!(logical.iter().map(|x| x.1).sum::<usize>(), size);
        let last = logical.last().unwrap().0;
        const H: usize = 2304;
        if layer == 0 {
            // In the pinned SQ-10 layout the first four Q matrix bytes are
            // row zero's scale. Corrupt only a copy of the in-memory fixture.
            let q_at = logical[1].0;
            let original = <[u8; 4]>::try_from(&file.pieces[&q_at][..4]).unwrap();
            file.pieces.get_mut(&q_at).unwrap()[..4].copy_from_slice(&f32::NAN.to_le_bytes());
            let mut poisoned = NativeTensorReader::open(file).unwrap();
            let err = poisoned
                .eval_native_attention_projections_scalar(
                    0,
                    NativeAttentionInputs::SharedLocal(&[0.0; H]),
                )
                .unwrap_err();
            assert!(
                err.to_string()
                    .contains("non-finite native attention Q8_ROW scale")
            );
            file = poisoned.into_inner();
            assert_eq!(&file.read[3..], &logical[..2]);
            file.pieces.get_mut(&q_at).unwrap()[..4].copy_from_slice(&original);
            file.read.clear();
        }
        file.fail_once_on = Some((last, 2));
        let mut reader = NativeTensorReader::open(file).unwrap();
        assert!(
            reader
                .eval_native_attention_projections_scalar(
                    24,
                    NativeAttentionInputs::SharedLocal(&[0.0; H])
                )
                .is_err()
        );
        assert!(
            reader
                .eval_native_attention_projections_scalar(
                    layer,
                    NativeAttentionInputs::SharedLocal(&[f32::NAN; H])
                )
                .is_err()
        );
        if layer == 5 {
            let zero = [0.0; H];
            let nan = [f32::NAN; H];
            for (key, value) in [(&nan, &zero), (&zero, &nan)] {
                let err = reader
                    .eval_native_attention_projections_scalar(
                        layer,
                        NativeAttentionInputs::Split {
                            query: &zero,
                            key,
                            value,
                        },
                    )
                    .unwrap_err();
                assert!(err.to_string().contains("needs finite full hidden vectors"));
            }
            assert!(
                reader
                    .eval_native_attention_projections_scalar(
                        layer,
                        NativeAttentionInputs::SharedLocal(&[0.0; H])
                    )
                    .is_err()
            );
        }
        let bits = fs::read_to_string(d.join("bits.tsv")).unwrap();
        assert_eq!(format!("{:x}", Sha256::digest(bits.as_bytes())), digest);
        let mut lines = bits.lines();
        let mut checked_reads = Vec::new();
        for pattern in 0_i32..2 {
            let make = |branch: i32| {
                (0_i32..H as i32)
                    .map(|i| {
                        let seed = 97 + 12 * branch + 20 * pattern;
                        (((i * seed + 7 + 17 * branch + 23 * pattern) % 503) - 251) as f32 / 128.0
                    })
                    .collect::<Vec<_>>()
            };
            let [q, k, v] = [make(0), make(1), make(2)];
            let input = if layer == 0 && pattern == 0 {
                NativeAttentionInputs::SharedLocal(&q)
            } else {
                NativeAttentionInputs::Split {
                    query: &q,
                    key: &k,
                    value: &v,
                }
            };
            if pattern == 1 {
                let failure = reader
                    .eval_native_attention_projections_scalar(layer, input)
                    .unwrap_err();
                assert!(
                    failure
                        .to_string()
                        .contains("injected native body read failure")
                );
                checked_reads.extend(&logical);
            }
            let out = reader
                .eval_native_attention_projections_scalar(layer, input)
                .unwrap();
            checked_reads.extend(&logical);
            assert_eq!(lines.next().unwrap(), format!("pattern\t{pattern}"));
            let mut phases = vec![
                ("qnorm", out.query_norm),
                ("knorm", out.key_norm),
                ("vnorm", out.value_norm),
                ("q", out.query),
                ("k", out.key_raw),
                ("v", out.value_raw),
                ("r", out.relative_raw),
                ("sink", out.sink),
                ("gate", out.gate),
            ];
            if layer == 5 {
                let [k, v] = out.global_taps.unwrap();
                phases.extend([("kdyn", k), ("vdyn", v)]);
            } else {
                assert!(out.global_taps.is_none());
            }
            for (label, values) in phases {
                let mut line = lines.next().unwrap().split('\t');
                assert_eq!(line.next(), Some(label));
                let oracle: Vec<u32> = line.map(|x| x.parse().unwrap()).collect();
                assert_eq!(values.len(), oracle.len(), "{key} {pattern} {label}");
                let first = values
                    .iter()
                    .zip(&oracle)
                    .position(|(v, &r)| v.to_bits() != r);
                assert_eq!(first, None, "{key} {pattern} {label}");
                total += values.len();
            }
        }
        assert_eq!(lines.next(), None);
        assert_eq!(&reader.into_inner().read[3..], checked_reads);
    }
    assert_eq!(total, 62_176);
}

#[test]
#[ignore = "requires exact native projection and pre-cache ranges plus tagged causal trace"]
fn exact_native_precache_matches_tagged_bf16_lags_and_phase_bits() {
    use rustilio_engine::strata_native_index::NativeAttentionInputs;
    let root = std::env::var("INKLING_NATIVE_ATTENTION_PRECACHE").unwrap();
    let projections = std::env::var("INKLING_NATIVE_ATTENTION_PROJECTIONS").unwrap();
    let meta = std::env::var("INKLING_NATIVE_METADATA").unwrap();
    let mut count = (0, 0);
    for (key, layer, digest) in [
        (
            "sq10",
            0,
            "134a495915b6f00eaf3e93f6693f0c9c4df1d0e7fffdcb20457f954fbaca1b5e",
        ),
        (
            "sq20",
            5,
            "58e14401a7694dfa2269a6e5cd449023800287f254f96f4500638941459ce260",
        ),
    ] {
        let d = Path::new(&root).join(key);
        let p = Path::new(&projections).join(key);
        let m = Path::new(&meta).join(key);
        let header: serde_json::Value =
            serde_json::from_slice(&fs::read(m.join("header.json")).unwrap()).unwrap();
        let metadata = |field: &str| fs::read(m.join(field)).unwrap();
        let offset = |i: usize| header["sections"][i]["offset"].as_u64().unwrap();
        let mut source = ExactRanges::new(header["size"].as_u64().unwrap(), metadata("header.bin"))
            .add(offset(0), metadata("section0.bin"))
            .add(offset(3), metadata("section3.bin"));
        let mut span_lists = Vec::new();
        for dir in [&d, &p] {
            let plan: serde_json::Value =
                serde_json::from_slice(&fs::read(dir.join("ranges.json")).unwrap()).unwrap();
            assert_eq!(plan["layer"].as_u64(), Some(layer as u64));
            let mut reads = Vec::new();
            for s in plan["spans"].as_array().unwrap() {
                let at = s["at"].as_u64().unwrap();
                let data = fs::read(dir.join(format!("{at}.bin"))).unwrap();
                let n = s["bytes"].as_u64().unwrap() as usize;
                assert_eq!(data.len(), n);
                assert_eq!(
                    format!("{:x}", Sha256::digest(&data)),
                    s["sha256"].as_str().unwrap()
                );
                source = source.add(at, data);
                reads.push((at, n));
            }
            span_lists.push(reads);
        }
        let [static_reads, project_reads]: [Vec<_>; 2] = span_lists.try_into().unwrap();
        assert_eq!(static_reads.iter().map(|r| r.1).sum::<usize>(), 46_592);
        source.fail_once_on = Some((project_reads.last().unwrap().0, 3));
        let mut reader = NativeTensorReader::open(source).unwrap();
        let bits = fs::read_to_string(d.join("bits.tsv")).unwrap();
        assert_eq!(format!("{:x}", Sha256::digest(bits.as_bytes())), digest);
        let mut lines = bits.lines();
        let mut expected_reads = Vec::new();
        for first in [0, 16383] {
            let mut session = reader.start_native_scalar_precache(layer, first).unwrap();
            expected_reads.extend(&static_reads);
            assert!(
                session
                    .history_bf16_bits()
                    .into_iter()
                    .flatten()
                    .all(|&b| b == 0)
            );
            for step in 0..5 {
                let pos = first + step;
                let pat = (step % 2) as i32;
                let make = |branch: i32| {
                    (0_i32..2304)
                        .map(|i| {
                            let seed = 97 + 12 * branch + 20 * pat;
                            (((i * seed + 7 + 17 * branch + 23 * pat) % 503) - 251) as f32 / 128.0
                        })
                        .collect::<Vec<_>>()
                };
                let [q, k, v] = [make(0), make(1), make(2)];
                let input = if layer == 0 && pat == 0 {
                    NativeAttentionInputs::SharedLocal(&q)
                } else {
                    NativeAttentionInputs::Split {
                        query: &q,
                        key: &k,
                        value: &v,
                    }
                };
                assert_eq!(session.next_position(), pos);
                if first == 0 && step == 2 {
                    let before = session.history_bf16_bits().map(<[u16]>::to_vec);
                    let err = session.step(input).unwrap_err();
                    assert!(
                        err.to_string()
                            .contains("injected native body read failure")
                    );
                    assert_eq!(session.next_position(), pos);
                    assert_eq!(session.history_bf16_bits().map(<[u16]>::to_vec), before);
                    expected_reads.extend(&project_reads);
                }
                let out = if first == 0 && step == 3 {
                    let before = session.history_bf16_bits().map(<[u16]>::to_vec);
                    let abandoned = session.prepare(input).unwrap();
                    let first = abandoned.output();
                    assert_eq!(first.position, pos);
                    let expected_key_convolved = first.key_convolved.clone();
                    let expected_value_convolved = first.value_convolved.clone();
                    let expected_query = first.query.clone();
                    let expected_relative = first.relative.clone();
                    let expected_key = first.key.clone();
                    let expected_value = first.value.clone();
                    let expected_sink = first.sink.clone();
                    let expected_gate = first.gate.clone();
                    let expected_tau = first.tau;
                    drop(abandoned);
                    assert_eq!(session.next_position(), pos);
                    assert_eq!(session.history_bf16_bits().map(<[u16]>::to_vec), before);
                    expected_reads.extend(&project_reads);
                    let retry = session.prepare(input).unwrap();
                    let next = retry.output();
                    assert_eq!(next.position, pos);
                    assert_preview_bits(
                        "key_convolved",
                        &next.key_convolved,
                        &expected_key_convolved,
                    );
                    assert_preview_bits(
                        "value_convolved",
                        &next.value_convolved,
                        &expected_value_convolved,
                    );
                    assert_preview_bits("query", &next.query, &expected_query);
                    assert_preview_bits("relative", &next.relative, &expected_relative);
                    assert_preview_bits("key", &next.key, &expected_key);
                    assert_preview_bits("value", &next.value, &expected_value);
                    assert_preview_bits("sink", &next.sink, &expected_sink);
                    assert_preview_bits("gate", &next.gate, &expected_gate);
                    assert_eq!(next.tau.to_bits(), expected_tau.to_bits(), "tau");
                    retry.commit()
                } else {
                    session.step(input).unwrap()
                };
                assert_eq!(out.position, pos);
                assert_eq!(lines.next().unwrap(), format!("pos\t{pos}"));
                for (tag, phase) in [
                    ("kconv", out.key_convolved),
                    ("vconv", out.value_convolved),
                    ("tau", vec![out.tau]),
                    ("q", out.query),
                    ("r", out.relative),
                    ("k", out.key),
                    ("v", out.value),
                ] {
                    let mut l = lines.next().unwrap().split('\t');
                    assert_eq!(l.next(), Some(tag));
                    let golden: Vec<u32> = l.map(|s| s.parse().unwrap()).collect();
                    assert_eq!(phase.len(), golden.len());
                    let first = phase
                        .iter()
                        .zip(&golden)
                        .position(|(v, &b)| v.to_bits() != b);
                    assert_eq!(first, None, "{key} position {pos} {tag}");
                    count.0 += phase.len();
                }
                let [kh, vh] = session.history_bf16_bits();
                for (tag, phase) in [("kh", kh), ("vh", vh)] {
                    let mut l = lines.next().unwrap().split('\t');
                    assert_eq!(l.next(), Some(tag));
                    let golden: Vec<u16> = l.map(|s| s.parse().unwrap()).collect();
                    assert_eq!(phase, golden, "{key} position {pos} {tag}");
                    count.1 += phase.len();
                }
                expected_reads.extend(&project_reads);
            }
        }
        assert_eq!(&reader.into_inner().read[3..], expected_reads);
        assert_eq!(lines.next(), None);
    }
    assert_eq!(count, (151_060, 122_880));
}

#[test]
#[ignore = "requires synthetic tagged SlotKvPages FP16 trace; no model fixtures"]
fn exact_native_fp16_kv_matches_tagged_page_and_codec_bits() {
    use rustilio_engine::strata_native_index::{NativeScalarFp16Kv, NativeScalarKvMode};
    let path = std::env::var("INKLING_NATIVE_FP16_KV_REFERENCE").unwrap();
    let bits = fs::read_to_string(path).unwrap();
    assert_eq!(
        format!("{:x}", Sha256::digest(bits.as_bytes())),
        "d2ae71719df5eee2b6b13607e01bc8b7266b2d9e41884662d7e0e3d43d9a92f8"
    );
    let mut lines = bits.lines();
    let mut local = NativeScalarFp16Kv::new(NativeScalarKvMode::Local, 1027).unwrap();
    let mut reserved =
        NativeScalarFp16Kv::with_reserved_local_payload(1027, 4 * 1024 * 1024).unwrap();
    let mut global = NativeScalarFp16Kv::new(NativeScalarKvMode::Global, 1027).unwrap();
    let mut staged_global =
        NativeScalarFp16Kv::with_staged_global_payload(1027, 17 * 256 * 1024).unwrap();
    let mut rows = 0;
    let mut compare = |mode: &str, pos: u32, cache: &NativeScalarFp16Kv| {
        let mut row = lines.next().unwrap().split('\t');
        assert_eq!(row.next(), Some(mode));
        assert_eq!(row.next().unwrap().parse::<u32>().unwrap(), pos);
        let (k, v) = cache.stored_bits(pos).unwrap();
        let [kf, vf] = cache.load(pos).unwrap();
        let expected: Vec<u32> = row.map(|x| x.parse().unwrap()).collect();
        let output: Vec<u32> = k
            .iter()
            .chain(v)
            .map(|&x| u32::from(x))
            .chain(kf.iter().chain(&vf).map(|x| x.to_bits()))
            .collect();
        assert_eq!(output.len(), 4096);
        assert_eq!(output.len(), expected.len());
        let first = output.iter().zip(&expected).position(|(a, b)| a != b);
        assert_eq!(first, None, "{mode} row {pos}");
        rows += 1;
    };
    for pos in 0..1027 {
        let make = |is_value: bool| {
            let edge = [
                0, 0x80000000, 0x33000000, 0xb3000000, 0x33800000, 0x387fe000, 0x3f801000,
                0xbf801000, 0x3fffe000, 0x3f7ff000, 0x477fe000, 0xc77fe000,
            ];
            (0_i32..1024)
                .map(|col| {
                    if col < edge.len() as i32 {
                        f32::from_bits(
                            edge[(col as usize + pos as usize + usize::from(is_value))
                                % edge.len()],
                        )
                    } else {
                        let offset = if is_value { 97 } else { 17 };
                        (((pos as i32 * 257 + col * 53 + offset) % 16381) - 8190) as f32 / 4096.0
                    }
                })
                .collect::<Vec<_>>()
        };
        let [k, v] = [make(false), make(true)];
        if pos == 1024 {
            let old = local.load(0).unwrap();
            assert!(local.append(&k, &[f32::MAX; 1024]).is_err());
            assert_eq!(local.next_position(), pos);
            assert_eq!(local.load(0).unwrap(), old);
        }
        assert_eq!(local.append(&k, &v).unwrap(), pos);
        assert_eq!(reserved.append(&k, &v).unwrap(), pos);
        assert_eq!(reserved.readable_positions(), local.readable_positions());
        assert_eq!(
            reserved.stored_bits(pos).unwrap(),
            local.stored_bits(pos).unwrap()
        );
        assert_eq!(global.append(&k, &v).unwrap(), pos);
        assert_eq!(staged_global.append(&k, &v).unwrap(), pos);
        assert_eq!(
            staged_global.stored_bits(pos).unwrap(),
            global.stored_bits(pos).unwrap()
        );
        if [0, 63, 64, 1023, 1024, 1026].contains(&pos) {
            compare("local", pos, &local);
            compare("global", pos, &global);
        }
    }
    compare("global", 0, &global);
    compare("local", 3, &local);
    assert!(local.load(0).is_err());
    assert!(local.stored_bits(2).is_err());
    assert!(global.load(1027).is_err());
    assert_eq!(local.readable_positions(), 3..1027);
    assert_eq!(reserved.readable_positions(), local.readable_positions());
    for pos in reserved.readable_positions() {
        assert_eq!(
            reserved.stored_bits(pos).unwrap(),
            local.stored_bits(pos).unwrap()
        );
    }
    assert_eq!(global.readable_positions(), 0..1027);
    assert_eq!(
        staged_global.readable_positions(),
        global.readable_positions()
    );
    for pos in staged_global.readable_positions() {
        assert_eq!(
            staged_global.stored_bits(pos).unwrap(),
            global.stored_bits(pos).unwrap()
        );
    }
    assert_eq!(rows, 14);
    assert_eq!(lines.next(), None);
}

#[test]
#[ignore = "requires pinned native relative projection ranges and tagged scalar GQA trace"]
fn exact_native_fp16_gqa_matches_tagged_relative_and_gated_heads() {
    use rustilio_engine::strata_native_index::{
        NativeScalarFp16Kv, NativeScalarGqaInputs, NativeScalarKvMode,
    };
    let root = std::env::var("INKLING_NATIVE_GQA").unwrap();
    let meta = std::env::var("INKLING_NATIVE_METADATA").unwrap();
    let mut total = 0;
    for (key, layer, mode, digest) in [
        (
            "sq10",
            0,
            NativeScalarKvMode::Local,
            "94159741f2e0840c7537bec847e6b3f5a108f8bedbd6f20febcad18e73d68679",
        ),
        (
            "sq20",
            5,
            NativeScalarKvMode::Global,
            "7fef45d82fef4a1b240bc7d44220dac7f4f947130c501bc2502c5bf3c38d3d6c",
        ),
    ] {
        let d = Path::new(&root).join(key);
        let m = Path::new(&meta).join(key);
        let metadata = |f: &str| fs::read(m.join(f)).unwrap();
        let header: serde_json::Value = serde_json::from_slice(&metadata("header.json")).unwrap();
        let off = |i: usize| header["sections"][i]["offset"].as_u64().unwrap();
        let plan: serde_json::Value =
            serde_json::from_slice(&fs::read(d.join("ranges.json")).unwrap()).unwrap();
        assert_eq!(plan["layer"].as_u64(), Some(layer as u64));
        let at = plan["at"].as_u64().unwrap();
        let data = fs::read(d.join(format!("{at}.bin"))).unwrap();
        assert_eq!(data.len(), 65536);
        assert_eq!(
            format!("{:x}", Sha256::digest(&data)),
            plan["sha256"].as_str().unwrap()
        );
        let source = ExactRanges::new(header["size"].as_u64().unwrap(), metadata("header.bin"))
            .add(off(0), metadata("section0.bin"))
            .add(off(3), metadata("section3.bin"))
            .add(at, data);
        let mut reader = NativeTensorReader::open(source).unwrap();
        let eval = reader.load_native_scalar_gqa(layer).unwrap();
        assert_eq!(&reader.into_inner().read[3..], &[(at, 65536)]);
        let mut cache = match mode {
            NativeScalarKvMode::Local => {
                NativeScalarFp16Kv::with_reserved_local_payload(1027, 4 * 1024 * 1024).unwrap()
            }
            NativeScalarKvMode::Global => {
                NativeScalarFp16Kv::with_staged_global_payload(1027, 17 * 256 * 1024).unwrap()
            }
        };
        let bits = fs::read_to_string(d.join("bits.tsv")).unwrap();
        assert_eq!(format!("{:x}", Sha256::digest(bits.as_bytes())), digest);
        let mut lines = bits.lines();
        let make = |n: i32, mul: i32, add: i32, div: i32, scale: f32| {
            (0..n)
                .map(|i| (((i * mul + add) % div) - div / 2) as f32 * scale)
                .collect::<Vec<_>>()
        };
        for p in 0_i32..=1026 {
            let k = make(1024, 53, 11 + p * 73, 503, 1.0 / 256.0);
            let v = make(1024, 39, 17 + p * 79, 521, 1.0 / 128.0);
            if ![0, 64, 1026].contains(&p) {
                assert_eq!(cache.append(&k, &v).unwrap(), p as u32);
                continue;
            }
            let q = make(3072, 113, 3 + p * 3, 503, 1.0 / 128.0);
            let r = make(384, 97, 11 + p * 5, 251, 1.0 / 128.0);
            let sink = make(24, 23, 47 + p * 7, 127, 1.0 / 16.0);
            let gate = make(3072, 73, 7 + p * 3, 239, 1.0 / 64.0);
            let input = NativeScalarGqaInputs {
                query: &q,
                relative: &r,
                sink: &sink,
                gate: &gate,
            };
            {
                let stage = cache.prepare_append(&k, &v).unwrap();
                let mut invalid = input;
                invalid.query = &q[..3071];
                assert!(eval.eval_staged(&stage, invalid).is_err());
            }
            assert_eq!(cache.next_position(), p as u32);
            let stage = cache.prepare_append(&k, &v).unwrap();
            let preview = eval.eval_staged(&stage, input).unwrap();
            assert_eq!(stage.commit(), p as u32);
            assert!(eval.eval(&cache, p as u32 + 1, input).is_err());
            let out = eval.eval(&cache, p as u32, input).unwrap();
            for (staged, accepted) in [
                (&preview.relative_bias, &out.relative_bias),
                (&preview.attention, &out.attention),
            ] {
                assert_eq!(staged.len(), accepted.len());
                assert!(
                    staged
                        .iter()
                        .zip(accepted)
                        .all(|(a, b)| a.to_bits() == b.to_bits())
                );
            }
            assert_eq!(lines.next().unwrap(), format!("position\t{p}"));
            for (name, phase) in [
                ("relative", out.relative_bias),
                ("attention", out.attention),
            ] {
                let mut line = lines.next().unwrap().split('\t');
                assert_eq!(line.next(), Some(name));
                let expected: Vec<u32> = line.map(|x| x.parse().unwrap()).collect();
                assert_eq!(phase.len(), expected.len());
                let first = phase
                    .iter()
                    .zip(&expected)
                    .position(|(v, &b)| v.to_bits() != b);
                assert_eq!(first, None, "{key} pos {p} {name}");
                total += phase.len();
            }
        }
        assert_eq!(lines.next(), None);
    }
    assert_eq!(total, 166_032);
}

#[test]
#[ignore = "requires pinned native O and ShortConv ranges and tagged scalar tail trace"]
fn exact_native_attention_tail_matches_tagged_residual_and_lags() {
    let root = std::env::var("INKLING_NATIVE_ATTENTION_TAIL").unwrap();
    let meta = std::env::var("INKLING_NATIVE_METADATA").unwrap();
    let mut count = [0, 0];
    for (key, layer, matrix_bytes, digest) in [
        (
            "sq10",
            0,
            7_087_104,
            "ff77968e9244d1564ea2e1e5c91427a30b333b2c2b192bec7ab949932f4d4a95",
        ),
        (
            "sq20",
            5,
            14_155_776,
            "5a81ab978a767b8c777a0b5e4b72a39e3d950bc7db61e12d0805f17f29cb64f1",
        ),
    ] {
        let d = Path::new(&root).join(key);
        let m = Path::new(&meta).join(key);
        let metadata = |f: &str| fs::read(m.join(f)).unwrap();
        let header: serde_json::Value = serde_json::from_slice(&metadata("header.json")).unwrap();
        let off = |i: usize| header["sections"][i]["offset"].as_u64().unwrap();
        let mut source = ExactRanges::new(header["size"].as_u64().unwrap(), metadata("header.bin"))
            .add(off(0), metadata("section0.bin"))
            .add(off(3), metadata("section3.bin"));
        let plan: serde_json::Value =
            serde_json::from_slice(&fs::read(d.join("ranges.json")).unwrap()).unwrap();
        assert_eq!(plan["layer"].as_u64(), Some(layer as u64));
        let spans = plan["spans"].as_array().unwrap();
        assert_eq!(spans.len(), 2);
        let mut reads = Vec::new();
        for (span, (label, n)) in spans.iter().zip([
            ("attn.wo_ud.weight", matrix_bytes),
            ("attn_sconv.weight", 36_864),
        ]) {
            assert_eq!(span["label"].as_str(), Some(label));
            assert_eq!(span["bytes"].as_u64(), Some(n as u64));
            let at = span["at"].as_u64().unwrap();
            let data = fs::read(d.join(format!("{at}.bin"))).unwrap();
            assert_eq!(data.len(), n);
            assert_eq!(
                format!("{:x}", Sha256::digest(&data)),
                span["sha256"].as_str().unwrap()
            );
            source = source.add(at, data);
            reads.push((at, n));
        }
        source.fail_once_on = Some((reads[0].0, 4));
        let mut reader = NativeTensorReader::open(source).unwrap();
        let bits = fs::read_to_string(d.join("bits.tsv")).unwrap();
        assert_eq!(format!("{:x}", Sha256::digest(bits.as_bytes())), digest);
        let mut lines = bits.lines();
        assert!(reader.start_native_scalar_attention_tail(24, 0).is_err());
        assert!(
            reader
                .start_native_scalar_attention_tail(layer, i32::MAX as u32)
                .is_err()
        );
        let mut session = reader.start_native_scalar_attention_tail(layer, 0).unwrap();
        for step in 0_i32..5 {
            let input = (0_i32..3072)
                .map(|i| (((i * 73 + 7 + step * 19) % 503) - 251) as f32 / 128.0)
                .collect::<Vec<_>>();
            let residual = (0_i32..2304)
                .map(|i| (((i * 39 + 11 + step * 13) % 257) - 128) as f32 / 256.0)
                .collect::<Vec<_>>();
            let history = session.history_bf16_bits().to_vec();
            assert!(session.step(&input[..3071], &residual).is_err());
            if step == 0 {
                assert!(history.iter().all(|v| *v == 0));
            }
            if step == 1 {
                let err = session.step(&vec![f32::MAX; 3072], &residual).unwrap_err();
                assert!(
                    err.to_string()
                        .contains("non-finite native attention projection")
                );
            }
            if step == 2 {
                assert!(history.iter().any(|v| *v != 0));
                assert!(session.step(&input, &residual).is_err());
            }
            assert_eq!(session.next_position(), step as u32);
            assert_eq!(session.history_bf16_bits(), history);
            let out = if step == 3 {
                let abandoned = session.prepare(&input, &residual).unwrap();
                let first = abandoned.output();
                assert_eq!(first.position, step as u32);
                let expected_output_projection = first.output_projection.clone();
                let expected_convolved = first.convolved.clone();
                let expected_current = first.current.clone();
                let expected_saved = first.saved_residual.clone();
                drop(abandoned);
                assert_eq!(session.next_position(), step as u32);
                assert_eq!(session.history_bf16_bits(), history);
                let retry = session.prepare(&input, &residual).unwrap();
                let next = retry.output();
                assert_eq!(next.position, step as u32);
                assert_preview_bits(
                    "output_projection",
                    &next.output_projection,
                    &expected_output_projection,
                );
                assert_preview_bits("convolved", &next.convolved, &expected_convolved);
                assert_preview_bits("current", &next.current, &expected_current);
                match (next.saved_residual.as_deref(), expected_saved.as_deref()) {
                    (Some(a), Some(b)) => assert_preview_bits("saved_residual", a, b),
                    (None, None) => {}
                    _ => panic!("saved_residual presence changed on retry"),
                }
                retry.commit()
            } else {
                session.step(&input, &residual).unwrap()
            };
            assert_eq!(out.position, step as u32);
            assert_eq!(lines.next().unwrap(), format!("step\t{step}"));
            let mut exact = |name, actual: Vec<f32>| {
                let mut fields = lines.next().unwrap().split('\t');
                assert_eq!(fields.next(), Some(name));
                for (i, v) in actual.into_iter().enumerate() {
                    assert_eq!(
                        v.to_bits(),
                        fields.next().unwrap().parse::<u32>().unwrap(),
                        "{key} {step} {name} {i}"
                    );
                    count[0] += 1;
                }
                assert_eq!(fields.next(), None);
            };
            exact("o", out.output_projection);
            exact("sconv", out.convolved);
            if layer == 0 {
                exact("saved", out.saved_residual.unwrap());
            } else {
                assert!(out.saved_residual.is_none());
            }
            exact("current", out.current);
            let mut fields = lines.next().unwrap().split('\t');
            assert_eq!(fields.next(), Some("history"));
            for (i, v) in session.history_bf16_bits().iter().enumerate() {
                assert_eq!(
                    *v,
                    fields.next().unwrap().parse::<u16>().unwrap(),
                    "{key} {step} history {i}"
                );
                count[1] += 1;
            }
            assert_eq!(fields.next(), None);
        }
        assert_eq!(lines.next(), None);
        assert_eq!(session.next_position(), 5);
        let end = i32::MAX as u32 - 1;
        let mut terminal = reader
            .start_native_scalar_attention_tail(layer, end)
            .unwrap();
        assert_eq!(
            terminal.step(&[0.0; 3072], &[0.0; 2304]).unwrap().position,
            end
        );
        let history = terminal.history_bf16_bits().to_vec();
        assert!(terminal.step(&[0.0; 3072], &[0.0; 2304]).is_err());
        assert_eq!(terminal.next_position(), end + 1);
        assert_eq!(terminal.history_bf16_bits(), history);
        let actual = reader.into_inner().read;
        assert_eq!(actual[3], reads[1]);
        assert_eq!(&actual[4..12], &[reads[0]; 8]);
        assert_eq!(&actual[12..], &[reads[1], reads[0]]);
    }
    assert_eq!(count, [80_640, 69_120]);
    eprintln!(
        "exact native tail: {} F32 and {} BF16 bits",
        count[0], count[1]
    );
}

#[test]
#[ignore = "requires pinned native depth query ranges and tagged scalar mixed residual trace"]
fn exact_native_depth_residual_matches_tagged_base() {
    use rustilio_engine::strata_native_index::NativeScalarAttentionDepth;

    let root = std::env::var("INKLING_NATIVE_ATTNRES").unwrap();
    let meta = std::env::var("INKLING_NATIVE_METADATA").unwrap();
    let mut checked = 0;
    for (key, digest) in [
        (
            "sq10",
            "eb3c54a8efdb2215b357d77bf137a525b2ce2cecb665a64df5dd77007f68024f",
        ),
        (
            "sq20",
            "645acc060b66d8c4ee8b8d10d27541757463be97cc474cb8f3815b5b052bdfa0",
        ),
    ] {
        let d = Path::new(&root).join(key);
        let m = Path::new(&meta).join(key);
        let metadata = |f: &str| fs::read(m.join(f)).unwrap();
        let header: serde_json::Value = serde_json::from_slice(&metadata("header.json")).unwrap();
        let off = |i: usize| header["sections"][i]["offset"].as_u64().unwrap();
        let mut source = ExactRanges::new(header["size"].as_u64().unwrap(), metadata("header.bin"))
            .add(off(0), metadata("section0.bin"))
            .add(off(3), metadata("section3.bin"));
        let plan: serde_json::Value =
            serde_json::from_slice(&fs::read(d.join("ranges.json")).unwrap()).unwrap();
        let spans = plan["spans"].as_array().unwrap();
        let cases = [
            ("attn1", 1, 1, 1),
            ("attn5", 5, 3, 1),
            ("mlp0", 0, 1, 1),
            ("mlp23", 23, 1, 8),
        ];
        assert_eq!(spans.len(), cases.len());
        let mut reads = Vec::new();
        for (span, (label, _, queries, _)) in spans.iter().zip(cases) {
            let n = queries * 9216;
            assert_eq!(span["label"].as_str(), Some(label));
            assert_eq!(span["bytes"].as_u64(), Some(n as u64));
            let at = span["at"].as_u64().unwrap();
            let data = fs::read(d.join(format!("{at}.bin"))).unwrap();
            assert_eq!(data.len(), n);
            assert_eq!(
                format!("{:x}", Sha256::digest(&data)),
                span["sha256"].as_str().unwrap()
            );
            source = source.add(at, data);
            reads.push((at, n));
        }
        source.fail_once_on = Some((reads[1].0, 1));
        let bits = fs::read_to_string(d.join("bits.tsv")).unwrap();
        assert_eq!(format!("{:x}", Sha256::digest(bits.as_bytes())), digest);
        let mut lines = bits.lines();
        let mut reader = NativeTensorReader::open(source).unwrap();
        let mut identity = vec![0.0; 2304];
        identity[0] = -0.0;
        identity[1] = 1.25;
        let NativeScalarAttentionDepth::SharedLocal(actual) = reader
            .native_scalar_attention_depth(0, &[], &identity)
            .unwrap()
        else {
            panic!("layer zero must be a shared bypass");
        };
        assert!(
            identity
                .iter()
                .zip(actual)
                .all(|(a, b)| a.to_bits() == b.to_bits())
        );
        assert!(
            reader
                .native_scalar_attention_depth(0, &[&identity], &identity)
                .is_err()
        );
        assert!(
            reader
                .native_scalar_attention_depth(1, &[], &identity)
                .is_err()
        );
        assert!(
            reader
                .native_scalar_mlp_depth(24, &[&identity], &identity)
                .is_err()
        );
        assert!(
            reader
                .native_scalar_mlp_depth(0, &[identity.as_slice(); 9], &identity)
                .is_err()
        );
        assert!(
            reader
                .native_scalar_mlp_depth(0, &[&identity], &[f32::NAN; 2304])
                .is_err()
        );
        assert!(
            reader
                .native_scalar_mlp_depth(0, &[&identity], &[f32::MAX; 2304])
                .is_err()
        );
        for (label, layer, nqueries, nblocks) in cases {
            for scenario in 0_i32..3 {
                let mut current = (0_i32..2304)
                    .map(|i| (((i * (73 + scenario * 4) + 7) % 509) - 254) as f32 / 128.0)
                    .collect::<Vec<_>>();
                let mut states = (0_i32..nblocks)
                    .map(|j| {
                        (0_i32..2304)
                            .map(|i| {
                                (((i * (39 + j * 4) + 5 + scenario * 17 + j * 11) % 503) - 251)
                                    as f32
                                    / 256.0
                            })
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                if scenario == 1 {
                    states[0].fill(0.0);
                }
                if scenario == 2 {
                    current.fill(0.0);
                }
                let blocks: Vec<_> = states.iter().map(Vec::as_slice).collect();
                let out = if label.starts_with("attn") {
                    if layer == 5 && scenario == 0 {
                        assert!(
                            reader
                                .native_scalar_attention_depth(layer, &blocks, &current)
                                .is_err()
                        );
                    }
                    match reader
                        .native_scalar_attention_depth(layer, &blocks, &current)
                        .unwrap()
                    {
                        NativeScalarAttentionDepth::SharedLocal(q) => vec![q],
                        NativeScalarAttentionDepth::Split { query, key, value } => {
                            vec![query, key, value]
                        }
                    }
                } else {
                    vec![
                        reader
                            .native_scalar_mlp_depth(layer, &blocks, &current)
                            .unwrap(),
                    ]
                };
                assert_eq!(out.len(), nqueries);
                let mut fields = lines.next().unwrap().split('\t');
                assert_eq!(fields.next(), Some(label));
                assert_eq!(fields.next().unwrap().parse::<i32>().unwrap(), scenario);
                for (i, v) in out.into_iter().flatten().enumerate() {
                    assert_eq!(
                        v.to_bits(),
                        fields.next().unwrap().parse::<u32>().unwrap(),
                        "{key} {label} {scenario} {i}"
                    );
                    checked += 1;
                }
                assert_eq!(fields.next(), None);
            }
        }
        assert_eq!(lines.next(), None);
        let actual = reader.into_inner().read;
        let expected: Vec<_> = reads
            .into_iter()
            .enumerate()
            .flat_map(|(i, span)| std::iter::repeat_n(span, if i == 1 { 4 } else { 3 }))
            .collect();
        assert_eq!(&actual[3..], expected);
    }
    assert_eq!(checked, 82_944);
    eprintln!("exact native residual mix: {checked} F32 bits");
}

#[test]
#[ignore = "requires pinned native loop controller ranges and tagged scalar phase trace"]
fn exact_native_loop_controller_matches_tagged_scalar_output() {
    use rustilio_engine::strata_native_index::NativeScalarControllerKind as Part;
    let root = std::env::var("INKLING_NATIVE_LOOP_CONTROLLER").unwrap();
    let meta = std::env::var("INKLING_NATIVE_METADATA").unwrap();
    let mut checked = 0;
    for (key, layer, parts, digest) in [
        (
            "sq10",
            6,
            [("attn", Part::Attention), ("mlp", Part::Mlp)],
            "e51bc3a566555d236f12f2df4a138b21da45a0f1b9760c22af2c0ac7365a2df5",
        ),
        (
            "sq20",
            11,
            [("k", Part::Key), ("v", Part::Value)],
            "c0b2a7e734cb892ba575d67e5eb975835d2cf2c1a6dbbf89273092f346503f2d",
        ),
    ] {
        let d = Path::new(&root).join(key);
        let m = Path::new(&meta).join(key);
        let metadata = |f: &str| fs::read(m.join(f)).unwrap();
        let header: serde_json::Value = serde_json::from_slice(&metadata("header.json")).unwrap();
        let off = |i: usize| header["sections"][i]["offset"].as_u64().unwrap();
        let mut source = ExactRanges::new(header["size"].as_u64().unwrap(), metadata("header.bin"))
            .add(off(0), metadata("section0.bin"))
            .add(off(3), metadata("section3.bin"));
        let plan: serde_json::Value =
            serde_json::from_slice(&fs::read(d.join("ranges.json")).unwrap()).unwrap();
        assert_eq!(plan["layer"].as_u64(), Some(layer as u64));
        let spans = plan["spans"].as_array().unwrap();
        let expected = parts.iter().flat_map(|(part, _)| {
            [
                ("down_weight", 1_179_648),
                ("gain_weight", 589_824),
                ("forget_weight", 589_824),
            ]
            .map(|(w, n)| (format!("{part}.{w}"), n))
        });
        assert_eq!(spans.len(), 6);
        let mut reads = Vec::new();
        for (span, (label, n)) in spans.iter().zip(expected) {
            assert_eq!(span["label"].as_str(), Some(label.as_str()));
            assert_eq!(span["bytes"].as_u64(), Some(n as u64));
            let at = span["at"].as_u64().unwrap();
            let data = fs::read(d.join(format!("{at}.bin"))).unwrap();
            assert_eq!(data.len(), n);
            assert_eq!(
                format!("{:x}", Sha256::digest(&data)),
                span["sha256"].as_str().unwrap()
            );
            source = source.add(at, data);
            reads.push((at, n));
        }
        source.fail_once_on = Some((reads[2].0, 1));
        let mut reader = NativeTensorReader::open(source).unwrap();
        let bits = fs::read_to_string(d.join("bits.tsv")).unwrap();
        assert_eq!(format!("{:x}", Sha256::digest(bits.as_bytes())), digest);
        let mut lines = bits.lines();
        assert!(
            reader
                .load_native_scalar_loop_controller(5, parts[0].1)
                .is_err()
        );
        assert!(
            reader
                .load_native_scalar_loop_controller(18, parts[0].1)
                .is_err()
        );
        assert!(
            reader
                .load_native_scalar_loop_controller(layer, parts[0].1)
                .is_err()
        );
        for (part, kind) in parts {
            let loaded = reader
                .load_native_scalar_loop_controller(layer, kind)
                .unwrap();
            assert!(loaded.eval(&[0.0; 2303], &[0.0; 2304]).is_err());
            assert!(loaded.eval(&[0.0; 2304], &[f32::NAN; 2304]).is_err());
            assert!(loaded.eval(&[0.0; 2304], &[f32::MAX; 2304]).is_err());
            for scenario in 0_i32..4 {
                let mut current = (0_i32..2304)
                    .map(|i| (((i * (71 + scenario * 6) + 7) % 509) - 254) as f32 / 128.0)
                    .collect::<Vec<_>>();
                let mut message = (0_i32..2304)
                    .map(|i| {
                        (((i * (43 + scenario * 2) + 5 + scenario * 17) % 503) - 251) as f32 / 256.0
                    })
                    .collect::<Vec<_>>();
                if scenario == 1 || scenario == 3 {
                    current.fill(0.0);
                }
                if scenario == 2 || scenario == 3 {
                    message.fill(0.0);
                }
                let out = loaded.eval(&current, &message).unwrap();
                let mut fields = lines.next().unwrap().split('\t');
                assert_eq!(fields.next(), Some(part));
                assert_eq!(fields.next().unwrap().parse::<i32>().unwrap(), scenario);
                for (i, v) in out.into_iter().enumerate() {
                    assert_eq!(
                        v.to_bits(),
                        fields.next().unwrap().parse::<u32>().unwrap(),
                        "{key} {part} {scenario} {i}"
                    );
                    checked += 1;
                }
                assert_eq!(fields.next(), None);
            }
        }
        assert_eq!(lines.next(), None);
        let actual = reader.into_inner().read;
        assert_eq!(&actual[3..6], &reads[..3]);
        assert_eq!(&actual[6..], reads);
    }
    assert_eq!(checked, 36_864);
    eprintln!("exact native loop controller: {checked} F32 bits");
}

#[test]
#[ignore = "requires pinned native cross-pass and output query ranges and tagged scalar trace"]
fn exact_native_bank_messages_and_pre_head_depth_match_tagged() {
    let root = std::env::var("INKLING_NATIVE_BANK_OUTPUT").unwrap();
    let meta = std::env::var("INKLING_NATIVE_METADATA").unwrap();
    let mut checked = 0;
    for (key, digest) in [
        (
            "sq10",
            "a207817086f9e5a932cbe179ebeaf1a057d8a15ea6d16f1cbc57214b980fa178",
        ),
        (
            "sq20",
            "2edf48b9fd88318dea6ac9f21cb55575216d9d2f4a5af772f98f60bd861f943a",
        ),
    ] {
        let d = Path::new(&root).join(key);
        let m = Path::new(&meta).join(key);
        let metadata = |f: &str| fs::read(m.join(f)).unwrap();
        let header: serde_json::Value = serde_json::from_slice(&metadata("header.json")).unwrap();
        let off = |i: usize| header["sections"][i]["offset"].as_u64().unwrap();
        let mut source = ExactRanges::new(header["size"].as_u64().unwrap(), metadata("header.bin"))
            .add(off(0), metadata("section0.bin"))
            .add(off(3), metadata("section3.bin"));
        let plan: serde_json::Value =
            serde_json::from_slice(&fs::read(d.join("ranges.json")).unwrap()).unwrap();
        let spans = plan["spans"].as_array().unwrap();
        assert_eq!(spans.len(), 5);
        let mut reads = Vec::new();
        for (span, (label, n)) in spans.iter().zip([
            ("6.q", 18432),
            ("6.kv", 18432),
            ("17.q", 18432),
            ("17.kv", 18432),
            ("head", 9216),
        ]) {
            assert_eq!(span["label"].as_str(), Some(label));
            assert_eq!(span["bytes"].as_u64(), Some(n as u64));
            let at = span["at"].as_u64().unwrap();
            let data = fs::read(d.join(format!("{at}.bin"))).unwrap();
            assert_eq!(data.len(), n);
            assert_eq!(
                format!("{:x}", Sha256::digest(&data)),
                span["sha256"].as_str().unwrap()
            );
            source = source.add(at, data);
            reads.push((at, n));
        }
        source.fail_once_on = Some((reads[1].0, 1));
        let bits = fs::read_to_string(d.join("bits.tsv")).unwrap();
        assert_eq!(format!("{:x}", Sha256::digest(bits.as_bytes())), digest);
        let mut lines = bits.lines();
        let mut reader = NativeTensorReader::open(source).unwrap();
        let zero = [0.0; 2304];
        assert!(reader.native_scalar_core_messages(5, &zero, &zero).is_err());
        assert!(
            reader
                .native_scalar_core_messages(18, &zero, &zero)
                .is_err()
        );
        assert!(
            reader
                .native_scalar_core_messages(6, &zero[..2303], &zero)
                .is_err()
        );
        assert!(
            reader
                .native_scalar_core_messages(6, &zero, &[f32::NAN; 2304])
                .is_err()
        );
        assert!(
            reader
                .native_scalar_pre_head_depth(&[zero.as_slice(); 3], &zero)
                .is_err()
        );
        assert!(reader.native_scalar_core_messages(6, &zero, &zero).is_err());
        for (label, layer, nblocks) in [("6", Some(6), 1), ("17", Some(17), 1), ("head", None, 4)] {
            for scenario in 0_i32..3 {
                let mut current = (0_i32..2304)
                    .map(|i| (((i * (61 + scenario * 8) + 3) % 509) - 254) as f32 / 128.0)
                    .collect::<Vec<_>>();
                let mut states = (0_i32..nblocks)
                    .map(|j| {
                        (0_i32..2304)
                            .map(|i| {
                                (((i * (41 + j * 6) + 7 + scenario * 19 + j * 13) % 503) - 251)
                                    as f32
                                    / 256.0
                            })
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                if scenario == 1 {
                    states[0].fill(0.0);
                }
                if scenario == 2 {
                    current.fill(0.0);
                }
                let out = if let Some(layer) = layer {
                    let m = reader
                        .native_scalar_core_messages(layer, &states[0], &current)
                        .unwrap();
                    vec![m.attention, m.key, m.value, m.mlp]
                } else {
                    let blocks: Vec<_> = states.iter().map(Vec::as_slice).collect();
                    vec![
                        reader
                            .native_scalar_pre_head_depth(&blocks, &current)
                            .unwrap(),
                    ]
                };
                let mut fields = lines.next().unwrap().split('\t');
                assert_eq!(fields.next(), Some(label));
                assert_eq!(fields.next().unwrap().parse::<i32>().unwrap(), scenario);
                for (i, v) in out.into_iter().flatten().enumerate() {
                    assert_eq!(
                        v.to_bits(),
                        fields.next().unwrap().parse::<u32>().unwrap(),
                        "{key} {label} {scenario} {i}"
                    );
                    checked += 1;
                }
                assert_eq!(fields.next(), None);
            }
        }
        assert_eq!(lines.next(), None);
        let actual = reader.into_inner().read;
        assert_eq!(&actual[3..11], reads[..2].repeat(4));
        assert_eq!(&actual[11..17], reads[2..4].repeat(3));
        assert_eq!(&actual[17..], &[reads[4]; 3]);
    }
    assert_eq!(checked, 124_416);
    eprintln!("exact native bank and pre-head depth: {checked} F32 bits");
}

#[cfg(unix)]
#[test]
fn positioned_index_and_tensor_preserve_shared_file_cursor() {
    use std::os::unix::fs::FileExt;
    let source = vision(vision_manifest("inkling2_vision"));
    let mut file = tempfile::tempfile().unwrap();
    file.set_len(source.extent).unwrap();
    for (at, bytes) in source.pieces {
        file.write_all_at(&bytes, at).unwrap();
    }
    let encoded = [0x3fc0_u16, 0x4000]
        .into_iter()
        .flat_map(u16::to_le_bytes)
        .collect::<Vec<_>>();
    file.write_all_at(&encoded, 16384).unwrap();
    file.seek(SeekFrom::Start(17)).unwrap();
    let mut observer = file.try_clone().unwrap();
    let mut reader = NativeTensorReader::open_positioned(file).unwrap();
    assert_eq!(reader.index().kind, Kind::Vision);
    assert_eq!(observer.stream_position().unwrap(), 17);
    observer.seek(SeekFrom::Start(23)).unwrap();
    assert_eq!(reader.read_fp32("a", 0, 2).unwrap(), [1.5, 2.0]);
    assert!(reader.read_fp32("a", 2, 1).is_err());
    assert_eq!(observer.stream_position().unwrap(), 23);
    assert_eq!(
        reader.into_inner().into_file().stream_position().unwrap(),
        23
    );
}
