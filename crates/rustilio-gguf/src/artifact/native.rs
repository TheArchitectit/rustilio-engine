// spec: product-core-03, product-core-04
//! Native-directory adapter for the checked artifact view.
//!
//! The native container declares a tensor directory with explicit formats,
//! shapes, relative offsets and stored byte lengths. This adapter validates
//! those declarations and maps them into the same `ArtifactView` the GGUF
//! adapter produces. It is not a loader: it never decodes a weight.
//!
//! **Trust boundary.** `NativeDirectory` is caller-supplied metadata. This
//! adapter bounds every range against the held descriptor's length, rejects
//! overlaps and re-checks fixed-width geometry, but it does not re-derive
//! names, shapes or offsets from the bytes (a bare native file has no
//! self-describing directory this module can parse). STRATA callers must use
//! `from_strata`, which reads the real index under the native container's own
//! section digests; a bare native file is admitted only from a directory the
//! caller already parsed and checked.

use super::{
    ArtifactAdapter, ArtifactView, DType, FileLabel, HeldArtifact, IngestError, LabelReport,
    MetaValue, SidecarRef, TensorView, check_labels,
};
use std::collections::{BTreeMap, BTreeSet};

fn container(detail: impl Into<String>) -> IngestError {
    IngestError::Container {
        detail: detail.into(),
    }
}

/// One native directory entry, before absolute placement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeTensorDecl {
    pub name: String,
    pub format: String,
    pub shape: Vec<u64>,
    pub offset: u64,
    pub bytes: u64,
}

impl NativeTensorDecl {
    pub fn new(
        name: impl Into<String>,
        format: impl Into<String>,
        shape: Vec<u64>,
        offset: u64,
        bytes: u64,
    ) -> Self {
        Self {
            name: name.into(),
            format: format.into(),
            shape,
            offset,
            bytes,
        }
    }
}

/// The container-parsed native directory. `data_base` is the absolute start of
/// the tensor section; entry offsets are relative to it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NativeDirectory {
    pub metadata: BTreeMap<String, MetaValue>,
    pub tensors: Vec<NativeTensorDecl>,
    pub sidecars: Vec<SidecarRef>,
    pub tokenizer: Option<SidecarRef>,
    pub templates: BTreeMap<String, SidecarRef>,
    pub label: FileLabel,
    pub data_base: u64,
}

impl NativeDirectory {
    pub fn new(tensors: Vec<NativeTensorDecl>) -> Self {
        Self {
            tensors,
            ..Self::default()
        }
    }

    fn view(&self, held: &HeldArtifact) -> Result<ArtifactView, IngestError> {
        let mut tensors = Vec::with_capacity(self.tensors.len());
        let mut names = BTreeSet::new();
        for decl in &self.tensors {
            if decl.name.is_empty() || !names.insert(decl.name.clone()) {
                return Err(container("native tensor name is empty or duplicated"));
            }
            let dtype = DType::from_native_format(&decl.format).ok_or_else(|| {
                IngestError::UnsupportedDtype {
                    tensor: decl.name.clone(),
                    dtype: decl.format.clone(),
                }
            })?;
            let offset = self
                .data_base
                .checked_add(decl.offset)
                .ok_or_else(|| container("native tensor offset overflow"))?;
            let tensor = TensorView::new(
                decl.name.clone(),
                dtype,
                decl.shape.clone(),
                offset,
                decl.bytes,
            )?;
            tensor.check_geometry()?;
            let end = tensor
                .offset
                .checked_add(tensor.span)
                .ok_or_else(|| container("native tensor end overflow"))?;
            if end > held.identity().len {
                return Err(container("native tensor extends beyond the file"));
            }
            tensors.push(tensor);
        }
        tensors.sort_by(|a, b| a.name.cmp(&b.name));
        let mut intervals: Vec<(u64, u64)> = tensors
            .iter()
            .map(|tensor| (tensor.offset, tensor.offset + tensor.span))
            .collect();
        intervals.sort_unstable();
        if intervals.windows(2).any(|pair| pair[0].1 > pair[1].0) {
            return Err(container("overlapping native tensor spans"));
        }
        let labels: LabelReport = check_labels(&self.label, &tensors);
        Ok(ArtifactView {
            identity: held.identity().clone(),
            tensors,
            metadata: self.metadata.clone(),
            tokenizer: self.tokenizer.clone(),
            templates: self.templates.clone(),
            sidecars: self.sidecars.clone(),
            labels,
        })
    }
}

/// The native adapter. Container parsing and family layout stop here.
#[derive(Clone, Debug)]
pub struct NativeAdapter {
    directory: NativeDirectory,
}

impl NativeAdapter {
    pub fn new(directory: NativeDirectory) -> Self {
        Self { directory }
    }

    pub fn directory(&self) -> &NativeDirectory {
        &self.directory
    }
}

impl ArtifactAdapter for NativeAdapter {
    fn read(&self, held: &HeldArtifact) -> Result<ArtifactView, IngestError> {
        self.directory.view(held)
    }
}

/// Bridge from the real STRATA native index into the shared view. The index has
/// already checked its header, section digests and manifest; this mapping adds
/// the same tensor-span check the GGUF adapter applies.
#[cfg(feature = "strata-native-index")]
impl NativeDirectory {
    pub fn from_strata(
        index: &crate::strata_native_index::NativeIndex,
        label: FileLabel,
    ) -> Result<Self, IngestError> {
        let tensors = index
            .tensors
            .iter()
            .map(|tensor| {
                NativeTensorDecl::new(
                    tensor.name.clone(),
                    tensor.format.clone(),
                    tensor.shape.clone(),
                    tensor.offset,
                    tensor.bytes,
                )
            })
            .collect();
        let mut metadata = BTreeMap::new();
        if let crate::strata_native_index::Kind::Text {
            build,
            physical_layers,
            experts_per_layer,
        } = &index.kind
        {
            metadata.insert("native.build".to_owned(), MetaValue::Text(build.clone()));
            metadata.insert(
                "native.physical_layers".to_owned(),
                MetaValue::Unsigned(*physical_layers as u64),
            );
            metadata.insert(
                "native.experts_per_layer".to_owned(),
                MetaValue::Unsigned(*experts_per_layer as u64),
            );
        }
        Ok(Self {
            metadata,
            tensors,
            sidecars: Vec::new(),
            tokenizer: None,
            templates: BTreeMap::new(),
            label,
            data_base: index.header.sections[1].offset,
        })
    }
}
