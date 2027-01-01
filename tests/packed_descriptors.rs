// completion audit wiring (2027-01-01): requirements this file proves.
// spec: recover-packed-dense-04
//   recover-packed-dense-04 - A replay row must match the declared tensor length

// spec: product-efficiency-01
//! Synthetic GGUF only. The independently serialized little-endian fixture
//! has a 143-byte directory padded to 192, two 210-byte rows and an F32 bias.
#![cfg(unix)]

use rustilio_engine::artifact::{
    ArtifactAdapter, DType, GgufAdapter, HeldArtifact, IngestError, TensorBinding,
    gguf::PackedIndex, label_artifact,
};
use std::io::Write;
use tempfile::NamedTempFile;

const PIN: &str = "fe779ab3e47208939c8a6a9ba0dc389387dc5ab03f975b7e26097e811f408ad1";
const BASE: u64 = 192;

fn string(out: &mut Vec<u8>, s: &str) {
    out.extend((s.len() as u64).to_le_bytes());
    out.extend(s.as_bytes());
}

fn fixture(shape: [u64; 2], bias_offset: u64) -> Vec<u8> {
    let mut out = b"GGUF".to_vec();
    out.extend(3_u32.to_le_bytes());
    out.extend(2_u64.to_le_bytes());
    out.extend(1_u64.to_le_bytes());
    string(&mut out, "general.alignment");
    out.extend(4_u32.to_le_bytes());
    out.extend(64_u32.to_le_bytes());
    for (name, dims, tag, offset) in [
        ("projection", shape.as_slice(), 14_u32, 0_u64),
        ("bias", &[2][..], 0, bias_offset),
    ] {
        string(&mut out, name);
        out.extend((dims.len() as u32).to_le_bytes());
        for dim in dims {
            out.extend(dim.to_le_bytes());
        }
        out.extend(tag.to_le_bytes());
        out.extend(offset.to_le_bytes());
    }
    assert_eq!(out.len(), 143);
    out.resize(BASE as usize, 0);
    out.extend([3; 210]);
    out.extend([7; 210]);
    out.extend([0; 36]);
    out
}

fn opened(bytes: &[u8]) -> (NamedTempFile, HeldArtifact) {
    let mut file = NamedTempFile::new().unwrap();
    file.write_all(bytes).unwrap();
    let held = HeldArtifact::open(file.path()).unwrap();
    (file, held)
}

fn measured(file: &NamedTempFile) -> (HeldArtifact, [u8; 32]) {
    let mut held = HeldArtifact::open(file.path()).unwrap();
    let view = GgufAdapter.read(&held).unwrap();
    assert_eq!(held.bytes_read(), BASE);
    let digest = held
        .measure_whole_file(&label_artifact(&view, &[]))
        .unwrap();
    assert_eq!(held.identity().digest.hex().as_deref(), Some(PIN));
    (held, digest)
}

fn bindings() -> Vec<TensorBinding> {
    vec![
        TensorBinding::new("projection", DType::Q6K, vec![256, 2]),
        TensorBinding::new("bias", DType::F32, vec![2]),
    ]
}

#[test]
fn stable_complete_set_owns_its_layout_across_requests_and_two_loads() {
    let (file, _) = opened(&fixture([256, 2], 448));
    let (a, pin) = measured(&file);
    let (b, _) = measured(&file);
    let mut request = bindings();
    let first = PackedIndex::admit(&a, pin, &request).unwrap();
    request.reverse();
    let second = PackedIndex::admit(&b, pin, &request).unwrap();
    request[1].shape[0] = 1;
    request[1].dtype = DType::F32;
    request.clear();
    assert_eq!(first.descriptors(), second.descriptors());
    assert_eq!(first.descriptors().len(), 2);
    assert_eq!(first.descriptors()[0].name(), "bias");
    let t = first.get("projection").unwrap();
    assert_eq!(t.dtype(), DType::Q6K);
    assert_eq!(t.shape(), &[256, 2]);
    assert_eq!((t.block_elements(), t.block_bytes()), (256, 210));
    assert_eq!((t.offset(), t.length(), t.alignment()), (192, 420, 64));
    assert_eq!(t.file_sha256(), &pin);
    assert_eq!(t.row_range(1).unwrap(), 402..612);
    let before = a.bytes_read();
    let mut row = [0; 210];
    first.read_row("projection", 1, &mut row).unwrap();
    assert_eq!(row, [7; 210]);
    assert_eq!(a.bytes_read() - before, 210);
    assert_eq!(first.descriptors(), second.descriptors());
}

#[test]
fn bad_ranges_and_partial_rows_fail_without_reading_payload() {
    let mut short = fixture([256, 2], 448);
    short.pop();
    for (bytes, facts) in [
        (short, ["bias", "640..648", "beyond"]),
        (
            fixture([256, 2], 384),
            ["projection [192..612)", "bias [576..584)", "overlapping"],
        ),
        (fixture([256, 2], 421), ["bias", "613..621", "unaligned"]),
        (
            fixture([128, 4], 448),
            ["projection", "128", "whole number of blocks"],
        ),
        (
            fixture([256, u64::MAX], 448),
            ["projection", "element count", "overflow"],
        ),
        (
            fixture([256, 2], u64::MAX),
            ["bias", "start overflow", "span 8"],
        ),
        (
            fixture([256, 2], u64::MAX - 192),
            ["bias", "end overflow", "+8"],
        ),
    ] {
        let (_file, held) = opened(&bytes);
        let error = GgufAdapter.read(&held).unwrap_err().to_string();
        for fact in facts {
            assert!(error.contains(fact), "{fact}: {error}");
        }
        assert!(held.bytes_read() <= BASE);
    }
}

#[test]
fn reject_missing_wrong_duplicate_or_extra_graph_bindings_before_rows() {
    let (file, _) = opened(&fixture([256, 2], 448));
    let (held, pin) = measured(&file);
    let mut wrong = bindings();
    wrong[0].dtype = DType::Q4K;
    let mut shape = bindings();
    shape[0].shape = vec![512, 1];
    let mut duplicate = bindings();
    duplicate[1] = duplicate[0].clone();
    let mut extra = bindings();
    extra.push(TensorBinding::new("other", DType::F32, vec![2]));
    for (list, reason) in [
        (wrong, "projection [192..612): binding mismatch"),
        (shape, "expected Q6_K [512, 1]"),
        (duplicate, "duplicate"),
        (extra, "count exceeds"),
        (vec![bindings().remove(0)], "bias [640..648): missing"),
    ] {
        let before = held.bytes_read();
        let error = PackedIndex::admit(&held, pin, &list)
            .unwrap_err()
            .to_string();
        assert!(error.contains(reason), "{error}");
        assert_eq!(held.bytes_read() - before, BASE);
    }
}

#[test]
fn require_measured_pin_and_recheck_held_file_before_io() {
    let (file, fresh) = opened(&fixture([256, 2], 448));
    let (held, pin) = measured(&file);
    assert!(matches!(
        PackedIndex::admit(&fresh, pin, &bindings()),
        Err(IngestError::DigestUnmeasured { .. })
    ));
    assert_eq!(fresh.bytes_read(), 0);
    let before = held.bytes_read();
    assert!(matches!(
        PackedIndex::admit(&held, [0; 32], &bindings()),
        Err(IngestError::DigestMismatch { .. })
    ));
    assert_eq!(held.bytes_read(), before);
    let index = PackedIndex::admit(&held, pin, &bindings()).unwrap();
    let before = held.bytes_read();
    let mut row = [0; 210];
    assert!(index.read_row("projection", 2, &mut row).is_err());
    assert!(index.read_row("projection", u64::MAX, &mut row).is_err());
    assert!(index.read_row("unknown", 0, &mut row).is_err());
    assert!(index.read_row("projection", 0, &mut row[..209]).is_err());
    file.as_file().set_len(647).unwrap();
    assert!(matches!(
        index.read_row("projection", 0, &mut row),
        Err(IngestError::Identity { .. })
    ));
    assert_eq!(held.bytes_read(), before);
}

#[cfg(feature = "gguf")]
#[test]
fn independent_index_agrees_on_each_physical_range_and_type() {
    use rustilio_engine::gguf::{Index, Kind};
    let bytes = fixture([256, 2], 448);
    let (file, _) = opened(&bytes);
    let (held, pin) = measured(&file);
    let checked = PackedIndex::admit(&held, pin, &bindings()).unwrap();
    let other = Index::parse_prefix(&bytes[..BASE as usize], bytes.len() as u64).unwrap();
    assert_eq!(other.tensors.len(), checked.descriptors().len());
    for t in checked.descriptors() {
        let s = &other.tensors[t.name()];
        assert_eq!(s.shape(), t.shape());
        assert_eq!(s.offset(), t.offset());
        assert_eq!(s.nbytes(), t.length());
        assert_eq!(other.alignment, t.alignment());
        assert!(matches!(
            (s.kind(), t.dtype()),
            (Kind::F32, DType::F32) | (Kind::Q6K, DType::Q6K)
        ));
    }
}
