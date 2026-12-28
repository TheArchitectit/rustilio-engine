// spec: product-core-03, product-core-04
//! The real STRATA native index feeds the same checked artifact view.

#![cfg(feature = "strata-native-index")]

use rustilio_engine::artifact::{
    ArtifactAdapter, ArtifactStore, DescriptorStager, FileLabel, GgufAdapter, HeldArtifact,
    IngestError, LoadRequest, NativeAdapter, NativeDirectory,
};
use rustilio_engine::strata_native_index::NativeIndex;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const PAGE: u64 = 4096;

fn raw_zstd(src: &[u8]) -> Vec<u8> {
    let mut out = vec![0x28, 0xb5, 0x2f, 0xfd];
    if src.len() < 256 {
        out.extend([0x20, src.len() as u8]);
    } else {
        out.push(0x60);
        out.extend(u16::try_from(src.len() - 256).unwrap().to_le_bytes());
    }
    out.extend(&((src.len() as u32) << 3 | 1).to_le_bytes()[..3]);
    out.extend(src);
    out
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

/// One vision-format native pack: header, compressed manifest and a single
/// bfloat16 tensor at Section 1.
fn native_pack(dir: &Path) -> PathBuf {
    let raw = raw_zstd(
        br#"{"arch":"inkling2_vision","format":"strata-v1.1-vision","num_tensors":1,"tensors":[{"name":"a","dtype":"bfloat16","shape":[2],"offset":0,"bytes":4}]}"#,
    );
    let mut header = vec![0u8; PAGE as usize];
    header[..8].copy_from_slice(b"STRATA\0\x01");
    header[8] = 1;
    header[12] = 2;
    header[14] = 6;
    for id in 0..6 {
        section(&mut header, 32, id, 0, 0, 0, [0; 32]);
    }
    section(
        &mut header,
        32,
        0,
        PAGE * 8,
        raw.len() as u64,
        0,
        Sha256::digest(&raw).into(),
    );
    section(&mut header, 32, 1, PAGE * 4, 4, 0, [0; 32]);
    let mut pack = vec![0u8; (PAGE * 12) as usize];
    pack[..PAGE as usize].copy_from_slice(&header);
    pack[(PAGE * 4) as usize..(PAGE * 4) as usize + 4].copy_from_slice(&[0x00, 0x3c, 0x00, 0x40]);
    pack[(PAGE * 8) as usize..(PAGE * 8) as usize + raw.len()].copy_from_slice(&raw);
    let path = dir.join("vision-native.pack");
    fs::write(&path, &pack).unwrap();
    path
}

fn unique_dir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "rustilio-artifact-strata-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn the_native_index_maps_to_the_same_view_schema() {
    let dir = unique_dir();
    let path = native_pack(&dir);
    let held_for_parse = HeldArtifact::open(&path).unwrap();
    let index = NativeIndex::read(&mut held_for_parse.reader()).unwrap();
    let directory = NativeDirectory::from_strata(
        &index,
        FileLabel {
            filename: Some("vision-native.pack".to_owned()),
            declared_file_type: Some("BF16".to_owned()),
        },
    )
    .unwrap();
    assert_eq!(directory.data_base, PAGE * 4);

    let held = HeldArtifact::open(&path).unwrap();
    let view = NativeAdapter::new(directory.clone()).read(&held).unwrap();
    assert_eq!(view.tensors.len(), 1);
    let tensor = &view.tensors[0];
    assert_eq!(tensor.name, "a");
    assert_eq!(tensor.dtype, rustilio_engine::artifact::DType::Bf16);
    assert_eq!(tensor.shape, vec![2]);
    assert_eq!(tensor.offset, PAGE * 4);
    assert_eq!(tensor.span, 4);
    assert_eq!(view.identity.residency(), held.identity().residency());

    // The same view publishes through the common store, and a duplicate
    // registration is a typed failure rather than a silent replace.
    let mut store = ArtifactStore::new();
    let request = LoadRequest {
        name: "native",
        adapter: &NativeAdapter::new(directory.clone()),
        bindings: &[],
        components: &[],
        budget: None,
    };
    let prepared = store.load(&held, &request, &mut DescriptorStager).unwrap();
    assert_eq!(prepared.payload("a").unwrap(), &[0x00, 0x3c, 0x00, 0x40]);
    assert_eq!(
        store
            .load(&held, &request, &mut DescriptorStager)
            .unwrap_err(),
        IngestError::AlreadyRegistered {
            name: "native".to_owned()
        }
    );

    // The GGUF adapter refuses this container instead of guessing.
    assert!(GgufAdapter.read(&held).is_err());
    fs::remove_dir_all(&dir).unwrap();
}
