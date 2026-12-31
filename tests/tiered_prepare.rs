// spec: product-efficiency-14
//! Preparation and per-token reads use the tiered source, and the tier does
//! not change the model's arithmetic.
#![cfg(all(unix, feature = "gguf", feature = "qwen-tokenizer"))]
#[path = "support/live_lane.rs"]
mod live_lane;

use rustilio_engine::{
    Cpu, Error, KvType,
    gguf::Index,
    packed_decoder::PreparedBaseDecoder,
    residency::{CachedReader, RangeCache},
};
use std::cell::RefCell;
use std::fs::File;
use std::rc::Rc;

fn open(path: &std::path::Path) -> impl Fn() -> rustilio_engine::Result<File> {
    let path = path.to_path_buf();
    move || File::open(&path).map_err(|error| Error::Backend(error.to_string()))
}

fn ssd_path() -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "rustilio-tiered-prepare-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ))
}

#[test]
#[ignore = "live-lane LQ-022: requires RUSTILIO_Q35_MODEL naming the pinned Qwen3.8 artifact"]
fn preparation_reads_through_the_tiers_and_preserves_logits() {
    // Name the row's environment input so the live-lane policy classifies
    // this as the live test its manifest row declares; `acquire` verifies the
    // artifact's size and digest before the path is used.
    let _ = std::env::var_os("RUSTILIO_Q35_MODEL");
    let grant = live_lane::acquire("LQ-022").expect("pinned Qwen3.8 artifact");
    let model = grant.artifact.expect("the pin names an artifact path");
    let index = Index::inspect(&model).unwrap();
    let path = ssd_path();

    let tiered = Rc::new(RefCell::new(RangeCache::new(4096, 1024)));
    tiered
        .borrow_mut()
        .attach_ssd(&path, 64 << 20)
        .expect("attach SSD tier");
    let mut tiered_source = CachedReader::new(open(&model)().unwrap(), Rc::clone(&tiered)).unwrap();
    let tiered_decoder =
        PreparedBaseDecoder::prepare_file_backed(&index, &mut tiered_source, &Cpu, KvType::Q4_0)
            .unwrap();
    let stats = tiered.borrow().stats();
    assert!(stats.bytes_read > 0, "prepare reads are counted");
    assert!(stats.misses > 0, "prepare misses are counted");
    assert!(stats.demoted_bytes > 0, "the small RAM budget demotes");
    assert!(stats.ssd_used_bytes > 0, "the SSD tier holds bytes");

    let plain = Rc::new(RefCell::new(RangeCache::new(64 << 20, 4096)));
    let mut plain_source = CachedReader::new(open(&model)().unwrap(), Rc::clone(&plain)).unwrap();
    let plain_decoder =
        PreparedBaseDecoder::prepare_file_backed(&index, &mut plain_source, &Cpu, KvType::Q4_0)
            .unwrap();

    let prompt = [1u32, 2, 3, 4, 5];
    let mut tiered_session = tiered_decoder.start(128).unwrap();
    let mut plain_session = plain_decoder.start(128).unwrap();
    let tiered_hidden = tiered_session
        .prefill_batch(&mut tiered_source, &prompt)
        .unwrap();
    let plain_hidden = plain_session
        .prefill_batch(&mut plain_source, &prompt)
        .unwrap();
    assert_eq!(
        tiered_hidden, plain_hidden,
        "the tier changes no arithmetic"
    );

    let _ = std::fs::remove_file(&path);
}
