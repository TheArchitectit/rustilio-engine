// spec: product-core-02, product-core-03, product-core-04, product-core-05
//! P1.1 artifact lifecycle fixtures and evidence.

#![cfg(unix)]

use rustilio_engine::artifact::{
    ArtifactAdapter, ArtifactStore, ArtifactView, CompanionManifest, CompanionPart, Completeness,
    ComponentDecl, Coverage, DType, DependencyState, DescriptorStager, DigestState, EvidenceState,
    FileIdentity, FileLabel, GgufAdapter, HeldArtifact, IngestError, LabelKind, LoadRequest,
    MetaValue, NativeAdapter, NativeDirectory, NativeTensorDecl, Requirement, ShardDescriptor,
    ShardSet, SidecarRef, StagedBytes, Stager, TensorBinding, TensorView, bind_companion,
    check_bindings, check_labels, label_artifact,
};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, OpenOptions},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, SystemTime},
};

// ---------------------------------------------------------------------------
// Fixtures
// ---------------------------------------------------------------------------

enum MetaVal<'a> {
    U32(u32),
    Text(&'a str),
}

struct TensorSpec {
    name: String,
    tag: u32,
    shape: Vec<u64>,
    data: Vec<u8>,
}

impl TensorSpec {
    fn f32(name: &str, shape: &[u64], data: Vec<u8>) -> Self {
        Self {
            name: name.to_owned(),
            tag: 0,
            shape: shape.to_vec(),
            data,
        }
    }

    fn tagged(name: &str, tag: u32, shape: &[u64], data: Vec<u8>) -> Self {
        Self {
            name: name.to_owned(),
            tag,
            shape: shape.to_vec(),
            data,
        }
    }
}

fn put_str(out: &mut Vec<u8>, value: &str) {
    out.extend((value.len() as u64).to_le_bytes());
    out.extend(value.as_bytes());
}

fn align32(value: u64) -> u64 {
    value.div_ceil(32) * 32
}

fn gguf_bytes(metadata: &[(&str, MetaVal<'_>)], tensors: &[TensorSpec]) -> Vec<u8> {
    let mut rel = 0u64;
    let mut offsets = Vec::with_capacity(tensors.len());
    for tensor in tensors {
        rel = align32(rel);
        offsets.push(rel);
        rel += tensor.data.len() as u64;
    }
    let mut out = Vec::new();
    out.extend(b"GGUF");
    out.extend(3u32.to_le_bytes());
    out.extend((tensors.len() as u64).to_le_bytes());
    out.extend((metadata.len() as u64).to_le_bytes());
    for (key, value) in metadata {
        put_str(&mut out, key);
        match value {
            MetaVal::U32(number) => {
                out.extend(4u32.to_le_bytes());
                out.extend(number.to_le_bytes());
            }
            MetaVal::Text(text) => {
                out.extend(8u32.to_le_bytes());
                put_str(&mut out, text);
            }
        }
    }
    for (tensor, &offset) in tensors.iter().zip(&offsets) {
        put_str(&mut out, &tensor.name);
        out.extend((tensor.shape.len() as u32).to_le_bytes());
        for dim in &tensor.shape {
            out.extend(dim.to_le_bytes());
        }
        out.extend(tensor.tag.to_le_bytes());
        out.extend(offset.to_le_bytes());
    }
    let padding = (32 - out.len() % 32) % 32;
    out.resize(out.len() + padding, 0);
    let data_offset = out.len();
    out.resize(data_offset + rel as usize, 0);
    for (tensor, offset) in tensors.iter().zip(offsets) {
        let at = data_offset + offset as usize;
        out[at..at + tensor.data.len()].copy_from_slice(&tensor.data);
    }
    out
}

fn write_file(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, bytes).unwrap();
    path
}

fn read_view(path: &Path) -> ArtifactView {
    let held = HeldArtifact::open(path).unwrap();
    GgufAdapter.read(&held).unwrap()
}

fn simple_f32_tensor(name: &str) -> TensorSpec {
    TensorSpec::f32(name, &[4], vec![7u8; 16])
}

fn unique_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "rustilio-artifact-{}-{}-{}",
        std::process::id(),
        tag,
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

// ---------------------------------------------------------------------------
// P1.1a.1 — identity tuple, held descriptor, aliases, inode swap
// ---------------------------------------------------------------------------

#[test]
fn hardlink_aliases_share_one_identity_and_one_digest() {
    let dir = unique_dir("alias");
    let bytes = gguf_bytes(&[], &[simple_f32_tensor("a.weight")]);
    let first = write_file(&dir, "model-F32.gguf", &bytes);
    let alias = dir.join("alias.gguf");
    fs::hard_link(&first, &alias).unwrap();

    let mut held = HeldArtifact::open(&first).unwrap();
    let other = HeldArtifact::open(&alias).unwrap();
    assert_eq!(
        held.identity().residency(),
        other.identity().residency(),
        "a hardlink alias must collapse to one inode"
    );
    assert_eq!(
        held.identity().digest,
        DigestState::NotMeasured,
        "opening an artifact must not digest it"
    );
    assert_eq!(held.identity().coverage, Coverage::SparseHeader);

    let view = GgufAdapter.read(&held).unwrap();
    let label = label_artifact(&view, &[]);
    assert_eq!(label.completeness, Completeness::Complete);

    // The store records one identity per inode; a digest measured through the
    // first alias is retained for the inode.
    let mut store = ArtifactStore::new();
    store.record_identity(&held).unwrap();
    let digest = held.measure_whole_file(&label).unwrap();
    store.record_identity(&held).unwrap();
    store.record_identity(&other).unwrap();
    assert_eq!(store.recorded_identities(), 1);
    let (dev, ino) = held.identity().residency();
    assert_eq!(
        store.identity(dev, ino).unwrap().digest,
        DigestState::WholeFile(digest)
    );
    assert_eq!(digest, <[u8; 32]>::from(Sha256::digest(&bytes)));
    assert_eq!(
        held.identity().digest,
        DigestState::WholeFile(<[u8; 32]>::from(Sha256::digest(&bytes)))
    );
    assert_eq!(held.identity().coverage, Coverage::WholeFile);
    let refreshed = GgufAdapter.read(&held).unwrap();
    assert_eq!(
        label_artifact(&refreshed, &[]).evidence,
        EvidenceState::WholeFile,
        "a label taken from the measured identity records whole-file evidence"
    );

    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn same_size_same_time_different_inode_is_rejected() {
    let dir = unique_dir("swap");
    let bytes = gguf_bytes(&[], &[simple_f32_tensor("a.weight")]);
    let original = write_file(&dir, "model-F32.gguf", &bytes);
    let replacement = write_file(&dir, "replacement.gguf", &bytes);
    let held = HeldArtifact::open(&original).unwrap();

    // Make the replacement carry the same size and the same mtime. Its ctime
    // still differs in the kernel, but the inode must win regardless.
    let target = SystemTime::UNIX_EPOCH
        + Duration::new(
            held.identity().mtime.seconds as u64,
            held.identity().mtime.nanos as u32,
        );
    OpenOptions::new()
        .write(true)
        .open(&replacement)
        .unwrap()
        .set_modified(target)
        .unwrap();
    assert_eq!(
        fs::metadata(&original).unwrap().len(),
        fs::metadata(&replacement).unwrap().len()
    );
    assert_eq!(
        fs::metadata(&original).unwrap().modified().unwrap(),
        fs::metadata(&replacement).unwrap().modified().unwrap()
    );

    let error = held.verify_reopen(&replacement).unwrap_err();
    assert_eq!(
        error,
        IngestError::Identity {
            field: rustilio_engine::artifact::IdentityField::Inode
        }
    );

    // Even a forged tuple that matches every other field is rejected by inode.
    let mut forged = held.identity().clone();
    forged.ino ^= 1;
    assert_eq!(
        held.identity().verify_same(&forged).unwrap_err(),
        IngestError::Identity {
            field: rustilio_engine::artifact::IdentityField::Inode
        }
    );

    // The recorded path still resolves to the recorded inode.
    held.verify_reopen(&original).unwrap();
    held.verify_held().unwrap();

    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_missing_shard_cannot_be_digested_as_a_complete_candidate() {
    let dir = unique_dir("digest-partial");
    let bytes = gguf_bytes(&[], &[simple_f32_tensor("a.weight")]);
    let path = write_file(&dir, "model-F32.gguf", &bytes);
    let mut held = HeldArtifact::open(&path).unwrap();
    let view = GgufAdapter.read(&held).unwrap();
    let decls = [ComponentDecl::new(
        "engram_embd",
        "engram_embd",
        Requirement::Required,
    )];
    let label = label_artifact(&view, &decls);
    assert_eq!(label.completeness, Completeness::Partial);
    assert_eq!(
        held.measure_whole_file(&label).unwrap_err(),
        IngestError::DigestOnPartial
    );
    assert_eq!(held.identity().digest, DigestState::NotMeasured);

    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn identity_checks_refuse_a_directory() {
    let dir = unique_dir("not-file");
    assert_eq!(
        HeldArtifact::open(&dir).unwrap_err(),
        IngestError::NotRegularFile
    );
    fs::remove_dir_all(&dir).unwrap();
}

// ---------------------------------------------------------------------------
// P1.1a.2 — shard count, index and tensor-table joins
// ---------------------------------------------------------------------------

fn shard_views(dir: &Path, specs: &[(&str, Vec<TensorSpec>)]) -> Vec<ArtifactView> {
    specs
        .iter()
        .enumerate()
        .map(|(index, (name, tensors))| {
            let bytes = gguf_bytes(&[], tensors);
            let path = write_file(dir, &format!("{name}-{index}.gguf"), &bytes);
            read_view(&path)
        })
        .collect()
}

#[test]
fn shard_join_accepts_a_complete_declared_set() {
    let dir = unique_dir("join-ok");
    let views = shard_views(
        &dir,
        &[
            ("s0", vec![simple_f32_tensor("a")]),
            ("s1", vec![simple_f32_tensor("b")]),
            ("s2", vec![simple_f32_tensor("c")]),
        ],
    );
    let set = ShardSet::new(
        3,
        views
            .into_iter()
            .enumerate()
            .map(|(index, view)| ShardDescriptor::new(index as u32, view))
            .collect(),
    );
    let joined = set.join().unwrap();
    assert_eq!(joined.tensors.len(), 3);
    let label = set.label(&[]);
    assert_eq!(label.completeness, Completeness::Complete);
    assert_eq!(label.evidence, EvidenceState::SparseHeader);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn shard_join_reports_missing_duplicate_and_out_of_range_indices() {
    let dir = unique_dir("join-bad");
    let views = shard_views(
        &dir,
        &[
            ("s0", vec![simple_f32_tensor("a")]),
            ("s1", vec![simple_f32_tensor("b")]),
            ("s2", vec![simple_f32_tensor("c")]),
            ("s3", vec![simple_f32_tensor("d")]),
        ],
    );
    let view = |index: usize| views[index].clone();

    let missing = ShardSet::new(
        3,
        vec![
            ShardDescriptor::new(0, view(0)),
            ShardDescriptor::new(2, view(2)),
        ],
    );
    assert_eq!(
        missing.join().unwrap_err(),
        IngestError::MissingShard { index: 1 }
    );

    let duplicate = ShardSet::new(
        3,
        vec![
            ShardDescriptor::new(0, view(0)),
            ShardDescriptor::new(0, view(1)),
            ShardDescriptor::new(1, view(2)),
        ],
    );
    assert_eq!(
        duplicate.join().unwrap_err(),
        IngestError::DuplicateShard { index: 0 }
    );

    let out_of_range = ShardSet::new(
        3,
        vec![
            ShardDescriptor::new(0, view(0)),
            ShardDescriptor::new(1, view(1)),
            ShardDescriptor::new(3, view(3)),
        ],
    );
    assert_eq!(
        out_of_range.join().unwrap_err(),
        IngestError::ShardIndexOutOfRange {
            index: 3,
            declared: 3
        }
    );

    let too_many = ShardSet::new(
        2,
        vec![
            ShardDescriptor::new(0, view(0)),
            ShardDescriptor::new(1, view(1)),
            ShardDescriptor::new(2, view(2)),
        ],
    );
    assert_eq!(
        too_many.join().unwrap_err(),
        IngestError::ShardCount {
            declared: 2,
            observed: 3
        }
    );

    let partial = ShardSet::new(
        3,
        vec![
            ShardDescriptor::new(0, view(0)),
            ShardDescriptor::new(1, view(1)),
        ],
    );
    let label = partial.label(&[]);
    assert_eq!(label.completeness, Completeness::Partial);
    assert!(label.reasons.iter().any(|reason| matches!(
        reason,
        rustilio_engine::artifact::PartialReason::MissingShard(2)
    )));

    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn shard_join_rejects_duplicate_and_conflicting_tensor_tables() {
    let dir = unique_dir("join-tensor");
    let views = shard_views(
        &dir,
        &[
            ("s0", vec![simple_f32_tensor("shared")]),
            ("s1", vec![simple_f32_tensor("shared")]),
            (
                "s2",
                vec![TensorSpec::tagged("shared", 14, &[256], vec![0u8; 210])],
            ),
        ],
    );
    let duplicate = ShardSet::new(
        2,
        vec![
            ShardDescriptor::new(0, views[0].clone()),
            ShardDescriptor::new(1, views[1].clone()),
        ],
    );
    assert_eq!(
        duplicate.join().unwrap_err(),
        IngestError::DuplicateTensor {
            name: "shared".to_owned(),
            first_shard: 0,
            second_shard: 1
        }
    );

    let conflict = ShardSet::new(
        2,
        vec![
            ShardDescriptor::new(0, views[0].clone()),
            ShardDescriptor::new(1, views[2].clone()),
        ],
    );
    assert_eq!(
        conflict.join().unwrap_err(),
        IngestError::ConflictingTensor {
            name: "shared".to_owned(),
            field: "dtype",
            first: "F32".to_owned(),
            second: "Q6_K".to_owned()
        }
    );

    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_complete_set_records_whole_file_evidence_only_when_every_shard_is_digested() {
    let dir = unique_dir("set-evidence");
    let views = shard_views(
        &dir,
        &[
            ("s0", vec![simple_f32_tensor("a")]),
            ("s1", vec![simple_f32_tensor("b")]),
        ],
    );
    let mut set = ShardSet::new(
        2,
        views
            .into_iter()
            .enumerate()
            .map(|(index, mut view)| {
                view.identity.coverage = Coverage::WholeFile;
                view.identity.digest = DigestState::WholeFile([index as u8; 32]);
                ShardDescriptor::new(index as u32, view)
            })
            .collect(),
    );
    assert_eq!(set.label(&[]).evidence, EvidenceState::WholeFile);
    set.shards[1].view.identity.coverage = Coverage::SparseHeader;
    assert_eq!(set.label(&[]).evidence, EvidenceState::SparseHeader);
    fs::remove_dir_all(&dir).unwrap();
}

// ---------------------------------------------------------------------------
// P1.1a.3 — labels without reading weight bodies
// ---------------------------------------------------------------------------

#[test]
fn candidate_labelling_reads_only_the_header_prefix() {
    let dir = unique_dir("header-only");
    // One 1 MiB F32 tensor: the header is tiny, the body dominates the file.
    let bytes = gguf_bytes(
        &[],
        &[TensorSpec::f32("big", &[262_144], vec![0u8; 1_048_576])],
    );
    let path = write_file(&dir, "big-F32.gguf", &bytes);
    let held = HeldArtifact::open(&path).unwrap();
    let view = GgufAdapter.read(&held).unwrap();
    let label = label_artifact(&view, &[]);
    assert_eq!(label.completeness, Completeness::Complete);
    assert_eq!(label.evidence, EvidenceState::SparseHeader);
    assert_eq!(view.identity.digest, DigestState::NotMeasured);
    assert!(
        held.bytes_read() < held.identity().len,
        "adapter read {} of {} bytes",
        held.bytes_read(),
        held.identity().len
    );
    assert!(
        held.bytes_read() < 256 * 1024,
        "header inspection must not stream the body: {} bytes",
        held.bytes_read()
    );
    fs::remove_dir_all(&dir).unwrap();
}

// ---------------------------------------------------------------------------
// P1.1b.1 — tensor truth, labels, binding declarations
// ---------------------------------------------------------------------------

#[test]
fn tensor_types_come_from_each_table_entry_not_the_file_label() {
    let dir = unique_dir("mixed");
    let bytes = gguf_bytes(
        &[("general.file_type", MetaVal::U32(12))],
        &[
            TensorSpec::tagged("blk.0.q4", 12, &[256], vec![0u8; 144]),
            TensorSpec::tagged("blk.1.q6", 14, &[256], vec![1u8; 210]),
        ],
    );
    let path = write_file(&dir, "model-Q6_K.gguf", &bytes);
    let view = read_view(&path);
    assert_eq!(view.tensor("blk.0.q4").unwrap().dtype, DType::Q4K);
    assert_eq!(view.tensor("blk.1.q6").unwrap().dtype, DType::Q6K);
    assert!(view.labels.has(LabelKind::MixedTypes));
    assert!(
        view.labels.has(LabelKind::FilenameMismatch),
        "{:?}",
        view.labels
    );
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_label_no_tensor_matches_is_reported_as_misleading() {
    let dir = unique_dir("label");
    let bytes = gguf_bytes(
        &[("general.file_type", MetaVal::U32(12))],
        &[TensorSpec::tagged("blk.0.q6", 14, &[256], vec![1u8; 210])],
    );
    let path = write_file(&dir, "model-Q6_K.gguf", &bytes);
    let view = read_view(&path);
    assert!(
        view.labels.has(LabelKind::AggregateMismatch),
        "{:?}",
        view.labels
    );
    let finding = view
        .labels
        .findings
        .iter()
        .find(|finding| finding.kind == LabelKind::AggregateMismatch)
        .unwrap();
    assert_eq!(finding.label, "Q4_K");
    assert_eq!(finding.actual, "Q6_K");
    // The table still wins: the tensor is Q6_K.
    assert_eq!(view.tensor("blk.0.q6").unwrap().dtype, DType::Q6K);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn contradictory_binding_declarations_are_rejected_with_both_facts() {
    let dir = unique_dir("binding");
    let bytes = gguf_bytes(
        &[],
        &[TensorSpec::tagged("blk.0.q6", 14, &[256], vec![1u8; 210])],
    );
    let path = write_file(&dir, "model-Q6_K.gguf", &bytes);
    let view = read_view(&path);

    let wrong_dtype = [TensorBinding::new("blk.0.q6", DType::Q4K, vec![256])];
    assert_eq!(
        check_bindings(&view.tensors, &wrong_dtype).unwrap_err(),
        IngestError::BindingContradiction {
            name: "blk.0.q6".to_owned(),
            field: "dtype",
            declared: "Q4_K".to_owned(),
            observed: "Q6_K".to_owned()
        }
    );

    let wrong_shape = [TensorBinding::new("blk.0.q6", DType::Q6K, vec![128])];
    assert_eq!(
        check_bindings(&view.tensors, &wrong_shape).unwrap_err(),
        IngestError::BindingContradiction {
            name: "blk.0.q6".to_owned(),
            field: "shape",
            declared: "[128]".to_owned(),
            observed: "[256]".to_owned()
        }
    );

    let absent = [TensorBinding::new("blk.9.q6", DType::Q6K, vec![256])];
    assert!(matches!(
        check_bindings(&view.tensors, &absent).unwrap_err(),
        IngestError::BindingContradiction {
            field: "presence",
            ..
        }
    ));
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn an_unsupported_tensor_type_is_a_typed_failure() {
    let dir = unique_dir("dtype");
    let bytes = gguf_bytes(&[], &[TensorSpec::tagged("odd", 99, &[4], Vec::new())]);
    let path = write_file(&dir, "odd.gguf", &bytes);
    let held = HeldArtifact::open(&path).unwrap();
    assert_eq!(
        GgufAdapter.read(&held).unwrap_err(),
        IngestError::UnsupportedDtype {
            tensor: "odd".to_owned(),
            dtype: "99".to_owned()
        }
    );
    fs::remove_dir_all(&dir).unwrap();
}

// ---------------------------------------------------------------------------
// P1.1b.2 — one view from both adapters
// ---------------------------------------------------------------------------

#[test]
fn gguf_and_native_adapters_produce_the_same_checked_view() {
    let dir = unique_dir("parity");
    let gguf_dir = dir.join("gguf");
    let native_dir = dir.join("native");
    fs::create_dir_all(&gguf_dir).unwrap();
    fs::create_dir_all(&native_dir).unwrap();
    let metadata = [
        ("general.architecture", MetaVal::Text("llama")),
        ("general.file_type", MetaVal::U32(0)),
        ("tokenizer.ggml.model", MetaVal::Text("gpt2")),
        ("tokenizer.chat_template", MetaVal::Text("{{prompt}}")),
    ];
    let bytes = gguf_bytes(
        &metadata,
        &[
            TensorSpec::f32("model.embed.weight", &[4, 2], vec![1u8; 32]),
            TensorSpec::f32("model.norm.weight", &[4], vec![2u8; 16]),
        ],
    );
    let gguf_path = write_file(&gguf_dir, "model-F32.gguf", &bytes);
    let native_path = write_file(&native_dir, "model-F32.gguf", &bytes);
    let gguf_view = read_view(&gguf_path);

    let mut native_metadata = std::collections::BTreeMap::new();
    native_metadata.insert(
        "general.architecture".to_owned(),
        MetaValue::Text("llama".to_owned()),
    );
    native_metadata.insert("general.file_type".to_owned(), MetaValue::Unsigned(0));
    native_metadata.insert(
        "tokenizer.ggml.model".to_owned(),
        MetaValue::Text("gpt2".to_owned()),
    );
    native_metadata.insert(
        "tokenizer.chat_template".to_owned(),
        MetaValue::Text("{{prompt}}".to_owned()),
    );
    let mut directory = NativeDirectory {
        metadata: native_metadata,
        tensors: gguf_view
            .tensors
            .iter()
            .map(|tensor| {
                NativeTensorDecl::new(
                    tensor.name.clone(),
                    "F32",
                    tensor.shape.clone(),
                    tensor.offset,
                    tensor.span,
                )
            })
            .collect(),
        sidecars: gguf_view.sidecars.clone(),
        tokenizer: gguf_view.tokenizer.clone(),
        templates: gguf_view.templates.clone(),
        label: FileLabel {
            filename: Some("model-F32.gguf".to_owned()),
            declared_file_type: Some("F32".to_owned()),
        },
        data_base: 0,
    };
    directory.tensors.sort_by(|a, b| a.name.cmp(&b.name));
    let native_held = HeldArtifact::open(&native_path).unwrap();
    let native_view = NativeAdapter::new(directory.clone())
        .read(&native_held)
        .unwrap();

    assert_eq!(gguf_view.tensors, native_view.tensors);
    assert_eq!(gguf_view.metadata, native_view.metadata);
    assert_eq!(gguf_view.tokenizer, native_view.tokenizer);
    assert_eq!(gguf_view.templates, native_view.templates);
    assert_eq!(gguf_view.sidecars, native_view.sidecars);
    assert_eq!(gguf_view.labels, native_view.labels);
    assert_ne!(
        gguf_view.identity.residency(),
        native_view.identity.residency(),
        "the two containers are different files, not one inode"
    );

    // Both adapters can publish through the same store and the same runtime
    // view type; `PreparedArtifact` carries no container tag.
    let mut store = ArtifactStore::new();
    let native_adapter = NativeAdapter::new(directory);
    let adapters: [(&str, &Path, &dyn ArtifactAdapter); 2] = [
        ("gguf", &gguf_path, &GgufAdapter),
        ("native", &native_path, &native_adapter),
    ];
    for (name, path, adapter) in adapters {
        let held = HeldArtifact::open(path).unwrap();
        let request = LoadRequest {
            name,
            adapter,
            bindings: &[],
            components: &[],
            budget: None,
        };
        store.load(&held, &request, &mut DescriptorStager).unwrap();
    }
    let gguf_prepared = store.published("gguf").unwrap();
    assert_eq!(gguf_prepared.view().tensors, gguf_view.tensors);
    assert_eq!(gguf_prepared.staged_len(), 48);
    assert_eq!(
        gguf_prepared.view().tensors,
        store.published("native").unwrap().view().tensors
    );

    fs::remove_dir_all(&dir).unwrap();
}

// ---------------------------------------------------------------------------
// P1.1b.3 — staged load transaction
// ---------------------------------------------------------------------------

struct FailingStager {
    fail_at: usize,
    calls: usize,
    drops: Arc<AtomicUsize>,
}

impl Stager for FailingStager {
    fn stage(
        &mut self,
        tensor: &TensorView,
        held: &HeldArtifact,
    ) -> Result<StagedBytes, IngestError> {
        let call = self.calls;
        self.calls += 1;
        if call == self.fail_at {
            return Err(IngestError::Staging {
                tensor: tensor.name.clone(),
                detail: "injected staging failure".to_owned(),
            });
        }
        let mut bytes = vec![0u8; tensor.span as usize];
        held.read_at(tensor.offset, &mut bytes)?;
        Ok(StagedBytes::with_drop_counter(
            bytes,
            Arc::clone(&self.drops),
        ))
    }
}

struct MutatingStager {
    path: PathBuf,
    calls: usize,
    total: usize,
    drops: Arc<AtomicUsize>,
}

impl Stager for MutatingStager {
    fn stage(
        &mut self,
        tensor: &TensorView,
        held: &HeldArtifact,
    ) -> Result<StagedBytes, IngestError> {
        let mut bytes = vec![0u8; tensor.span as usize];
        held.read_at(tensor.offset, &mut bytes)?;
        self.calls += 1;
        if self.calls == self.total {
            // Same inode, same size, deliberately different mtime: the
            // post-staging re-verification must notice.
            OpenOptions::new()
                .write(true)
                .open(&self.path)
                .unwrap()
                .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000))
                .unwrap();
        }
        Ok(StagedBytes::with_drop_counter(
            bytes,
            Arc::clone(&self.drops),
        ))
    }
}

fn load_request<'a>(name: &'a str, adapter: &'a dyn ArtifactAdapter) -> LoadRequest<'a> {
    LoadRequest {
        name,
        adapter,
        bindings: &[],
        components: &[],
        budget: None,
    }
}

#[test]
fn a_staging_failure_drops_every_staged_buffer_and_leaves_no_artifact() {
    let dir = unique_dir("rollback");
    let bytes = gguf_bytes(
        &[],
        &[
            simple_f32_tensor("a"),
            simple_f32_tensor("b"),
            simple_f32_tensor("c"),
        ],
    );
    let path = write_file(&dir, "model-F32.gguf", &bytes);
    let held = HeldArtifact::open(&path).unwrap();
    let mut store = ArtifactStore::new();
    let drops = Arc::new(AtomicUsize::new(0));
    let mut stager = FailingStager {
        fail_at: 2,
        calls: 0,
        drops: Arc::clone(&drops),
    };
    let error = store
        .load(&held, &load_request("model", &GgufAdapter), &mut stager)
        .unwrap_err();
    assert!(matches!(error, IngestError::Staging { ref tensor, .. } if tensor == "c"));
    assert!(store.is_empty(), "no artifact may survive a failed load");
    assert!(store.published("model").is_none());
    assert_eq!(
        drops.load(Ordering::SeqCst),
        2,
        "both earlier staged buffers must drop"
    );

    // Retry starts clean and succeeds.
    let prepared = store
        .load(
            &held,
            &load_request("model", &GgufAdapter),
            &mut DescriptorStager,
        )
        .unwrap();
    assert!(store.published("model").is_some());
    assert_eq!(prepared.staged_len(), 48);
    assert_eq!(prepared.payload("a").unwrap().len(), 16);
    assert_eq!(prepared.payload("c").unwrap(), &[7u8; 16]);
    assert_eq!(drops.load(Ordering::SeqCst), 2);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_failure_after_staging_leaves_nothing_registered() {
    let dir = unique_dir("post-stage");
    let bytes = gguf_bytes(
        &[],
        &[
            simple_f32_tensor("a"),
            simple_f32_tensor("b"),
            simple_f32_tensor("c"),
        ],
    );
    let path = write_file(&dir, "model-F32.gguf", &bytes);
    let held = HeldArtifact::open(&path).unwrap();
    let mut store = ArtifactStore::new();
    let drops = Arc::new(AtomicUsize::new(0));
    let mut stager = MutatingStager {
        path: path.clone(),
        calls: 0,
        total: 3,
        drops: Arc::clone(&drops),
    };
    let error = store
        .load(&held, &load_request("model", &GgufAdapter), &mut stager)
        .unwrap_err();
    assert!(
        matches!(error, IngestError::Identity { .. }),
        "post-staging verification must fail closed: {error:?}"
    );
    assert!(store.is_empty());
    assert_eq!(
        drops.load(Ordering::SeqCst),
        3,
        "all staged buffers must drop after the late failure"
    );
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn an_over_budget_load_is_refused_before_any_staging() {
    let dir = unique_dir("budget");
    let bytes = gguf_bytes(
        &[],
        &[
            simple_f32_tensor("a"),
            simple_f32_tensor("b"),
            simple_f32_tensor("c"),
        ],
    );
    let path = write_file(&dir, "model-F32.gguf", &bytes);
    let held = HeldArtifact::open(&path).unwrap();
    let mut store = ArtifactStore::new();
    let drops = Arc::new(AtomicUsize::new(0));
    let mut stager = FailingStager {
        fail_at: usize::MAX,
        calls: 0,
        drops,
    };
    let request = LoadRequest {
        name: "model",
        adapter: &GgufAdapter,
        bindings: &[],
        components: &[],
        budget: Some(47),
    };
    assert_eq!(
        store.load(&held, &request, &mut stager).unwrap_err(),
        IngestError::BudgetExceeded {
            budget: 47,
            required: 48
        }
    );
    assert_eq!(stager.calls, 0, "budget is checked before staging");
    assert!(store.is_empty());
    fs::remove_dir_all(&dir).unwrap();
}

// ---------------------------------------------------------------------------
// P1.1b.4 — absent component tables are declared dependencies
// ---------------------------------------------------------------------------

fn component_decls() -> Vec<ComponentDecl> {
    vec![
        ComponentDecl::new("engram_gate", "engram_gate", Requirement::Required),
        ComponentDecl::new("engram_kv", "engram_kv", Requirement::Required),
        ComponentDecl::new("engram_embd", "engram_embd", Requirement::Required),
    ]
}

fn base_view(dir: &Path) -> ArtifactView {
    let bytes = gguf_bytes(
        &[],
        &[
            simple_f32_tensor("engram_gate.weight"),
            simple_f32_tensor("engram_kv.weight"),
            simple_f32_tensor("blk.0.attn.weight"),
        ],
    );
    let path = write_file(dir, "base-F32.gguf", &bytes);
    read_view(&path)
}

#[test]
fn an_absent_required_component_records_dependency_unknown_and_fails_closed() {
    let dir = unique_dir("component");
    let view = base_view(&dir);
    let mut store = ArtifactStore::new();
    let record = store.observe("deepseek", &view, &component_decls());
    assert_eq!(record.label.completeness, Completeness::Partial);
    assert_eq!(
        record.label.dependency,
        DependencyState::MissingRequired(vec!["engram_embd".to_owned()])
    );
    assert_eq!(record.label.evidence, EvidenceState::SparseHeader);
    assert!(record.tensor_count > 0);

    let mut stager = FailingStager {
        fail_at: usize::MAX,
        calls: 0,
        drops: Arc::new(AtomicUsize::new(0)),
    };
    let request = LoadRequest {
        name: "deepseek",
        adapter: &GgufAdapter,
        bindings: &[],
        components: &component_decls(),
        budget: None,
    };
    assert_eq!(
        store
            .load(&view_path_held(&dir), &request, &mut stager)
            .unwrap_err(),
        IngestError::MissingComponents {
            components: vec!["engram_embd".to_owned()]
        }
    );
    assert_eq!(stager.calls, 0);
    assert!(store.is_empty());
    assert!(store.candidate("deepseek").is_some());
    fs::remove_dir_all(&dir).unwrap();
}

fn view_path_held(dir: &Path) -> HeldArtifact {
    HeldArtifact::open(dir.join("base-F32.gguf")).unwrap()
}

#[test]
fn the_unproven_companion_set_is_not_a_base_and_is_never_scrap() {
    let dir = unique_dir("companion");
    let base = base_view(&dir);
    let bytes = gguf_bytes(
        &[],
        &[
            simple_f32_tensor("engram_embd.blk.1.weight"),
            simple_f32_tensor("engram_embd.blk.14.weight"),
        ],
    );
    let companion_path = write_file(&dir, "engram-set-F32.gguf", &bytes);
    let companion = read_view(&companion_path);
    let decls = component_decls();
    let unproven = vec![ComponentDecl::new(
        "engram_embd",
        "engram_embd",
        Requirement::Unproven,
    )];
    let mut store = ArtifactStore::new();
    let record = store.observe("engram-set", &companion, &unproven);
    assert_eq!(record.label.completeness, Completeness::Partial);
    assert_eq!(
        record.label.dependency,
        DependencyState::Unknown(vec!["engram_embd".to_owned()])
    );

    let held = HeldArtifact::open(&companion_path).unwrap();
    let request = LoadRequest {
        name: "engram-set",
        adapter: &GgufAdapter,
        bindings: &[],
        components: &unproven,
        budget: None,
    };
    let error = store
        .load(&held, &request, &mut DescriptorStager)
        .unwrap_err();
    assert!(matches!(error, IngestError::NotBase { .. }), "{error:?}");
    assert!(store.is_empty());
    store.retain_companion("engram-set", companion.clone());
    assert!(
        store.companion("engram-set").is_some(),
        "an unpaired companion is retained, never discarded as scrap"
    );
    assert!(store.published("engram-set").is_none());

    // A proving manifest binds it by identity, index, name, shape and dtype.
    let bindings: Vec<TensorBinding> = companion
        .tensors
        .iter()
        .map(|tensor| TensorBinding::new(tensor.name.clone(), tensor.dtype, tensor.shape.clone()))
        .collect();
    let manifest = CompanionManifest {
        base: base.identity.clone(),
        components: vec!["engram_embd".to_owned()],
        parts: vec![CompanionPart {
            declared_index: 2,
            identity: companion.identity.clone(),
            tensors: bindings,
        }],
    };
    let binding = store
        .bind_companion(&base, "engram-set", &manifest)
        .unwrap();
    assert_eq!(binding.declared_index, 2);
    let combined = base.with_companion(&binding).unwrap();
    assert_eq!(combined.tensors.len(), base.tensors.len() + 2);
    let base_components =
        rustilio_engine::artifact::check_artifact(base.clone(), &decls).unwrap_err();
    assert!(matches!(
        base_components,
        IngestError::MissingComponents { .. }
    ));
    let components = rustilio_engine::artifact::ComponentTable::resolve(
        &decls,
        base.tensors.iter().map(|tensor| tensor.name.as_str()),
    )
    .unwrap()
    .bound(&binding.components)
    .unwrap();
    assert_eq!(components.dependency_state(), DependencyState::Complete);
    assert_eq!(store.bindings().len(), 1);

    // A contradictory manifest is refused rather than reinterpreted.
    let mut wrong = manifest.clone();
    wrong.parts[0].tensors[0].shape = vec![999];
    assert!(matches!(
        bind_companion(&base, &companion, &wrong).unwrap_err(),
        IngestError::UnprovenCompanion { .. }
    ));

    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_required_companion_with_no_manifest_fails_before_staging() {
    let dir = unique_dir("no-companion");
    let base = base_view(&dir);
    let mut store = ArtifactStore::new();
    let mut stager = FailingStager {
        fail_at: usize::MAX,
        calls: 0,
        drops: Arc::new(AtomicUsize::new(0)),
    };
    let request = LoadRequest {
        name: "base",
        adapter: &GgufAdapter,
        bindings: &[],
        components: &component_decls(),
        budget: None,
    };
    let held = HeldArtifact::open(dir.join("base-F32.gguf")).unwrap();
    let error = store.load(&held, &request, &mut stager).unwrap_err();
    assert_eq!(
        error,
        IngestError::MissingComponents {
            components: vec!["engram_embd".to_owned()]
        }
    );
    assert_eq!(stager.calls, 0);
    assert!(store.companion("base").is_none());
    assert!(store.is_empty());
    assert_eq!(base.tensors.len(), 3);
    fs::remove_dir_all(&dir).unwrap();
}

// ---------------------------------------------------------------------------
// Labels are pure reports, never silent rewrites
// ---------------------------------------------------------------------------

#[test]
fn a_sidecar_is_a_view_reference_not_a_runtime_dependency() {
    let dir = unique_dir("sidecar");
    let bytes = gguf_bytes(
        &[
            ("tokenizer.ggml.model", MetaVal::Text("gpt2")),
            ("tokenizer.chat_template", MetaVal::Text("{{x}}")),
        ],
        &[simple_f32_tensor("a.weight")],
    );
    let path = write_file(&dir, "model-F32.gguf", &bytes);
    let view = read_view(&path);
    assert_eq!(view.tokenizer, Some(SidecarRef::new("tokenizer", "gpt2")));
    assert!(view.templates.contains_key("chat_template"));
    assert!(view.sidecars.iter().any(|sidecar| sidecar.label == "{{x}}"));
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_label_report_never_changes_a_tensor_fact() {
    let dir = unique_dir("report-only");
    let bytes = gguf_bytes(
        &[("general.file_type", MetaVal::U32(14))],
        &[TensorSpec::tagged("q6", 14, &[256], vec![0u8; 210])],
    );
    let path = write_file(&dir, "model-Q4_K_M.gguf", &bytes);
    let view = read_view(&path);
    assert_eq!(view.tensor("q6").unwrap().dtype, DType::Q6K);
    let direct = check_labels(
        &FileLabel {
            filename: Some("model-Q4_K_M.gguf".to_owned()),
            declared_file_type: Some("Q6_K".to_owned()),
        },
        &view.tensors,
    );
    assert!(direct.has(LabelKind::FilenameMismatch));
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_identity_tuple_is_stable_across_a_plain_reopen() {
    let dir = unique_dir("stable");
    let bytes = gguf_bytes(&[], &[simple_f32_tensor("a.weight")]);
    let path = write_file(&dir, "model-F32.gguf", &bytes);
    let first = HeldArtifact::open(&path).unwrap();
    let second = HeldArtifact::open(&path).unwrap();
    first.identity().verify_same(second.identity()).unwrap();
    assert_eq!(first.identity().residency(), second.identity().residency());
    let identity: &FileIdentity = first.identity();
    assert!(identity.digest.hex().is_none());
    fs::remove_dir_all(&dir).unwrap();
}
