// spec: product-efficiency-01
//! GGUF packed rows. The hash identifies the entire backing file, not a
//! per-tensor digest. Tensor alignment applies to the start, not every row.

use super::{GgufAdapter, container};
use crate::artifact::{
    ArtifactAdapter, DType, HeldArtifact, IngestError, MetaValue, TensorBinding,
};
use std::collections::BTreeMap;
use std::ops::Range;

/// Physical facts copied from the inspected directory, in GGUF dimension order.
#[derive(Debug, PartialEq, Eq)]
pub struct TensorDescriptor {
    name: String,
    dtype: DType,
    shape: Box<[u64]>,
    block_elements: u64,
    block_bytes: u64,
    offset: u64,
    length: u64,
    alignment: u64,
    file_sha256: [u8; 32],
}

impl TensorDescriptor {
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn dtype(&self) -> DType {
        self.dtype
    }
    pub fn shape(&self) -> &[u64] {
        &self.shape
    }
    pub fn block_elements(&self) -> u64 {
        self.block_elements
    }
    pub fn block_bytes(&self) -> u64 {
        self.block_bytes
    }
    pub fn offset(&self) -> u64 {
        self.offset
    }
    pub fn length(&self) -> u64 {
        self.length
    }
    pub fn alignment(&self) -> u64 {
        self.alignment
    }
    pub fn file_sha256(&self) -> &[u8; 32] {
        &self.file_sha256
    }

    /// Rows are contiguous, including when the packed stride is not aligned.
    pub fn row_range(&self, row: u64) -> Result<Range<u64>, IngestError> {
        // Admission established a nonzero whole-block width and checked both
        // total span and physical end. Bounding the row first bounds both sums.
        let stride = (self.shape[0] / self.block_elements) * self.block_bytes;
        if row >= self.length / stride {
            return Err(container(format!(
                "{} [{}..{}): row {row} out of range",
                self.name,
                self.offset,
                self.offset + self.length
            )));
        }
        let start = self.offset + row * stride;
        Ok(start..start + stride)
    }
}

/// Borrows the same open file for the lifetime of the admitted directory.
/// Neither the mutable binding list nor a caller-built view is retained.
#[derive(Debug)]
pub struct PackedIndex<'a> {
    held: &'a HeldArtifact,
    tensors: Box<[TensorDescriptor]>,
}

impl<'a> PackedIndex<'a> {
    /// P1.1 must already have measured the whole-file digest. Check it against
    /// the independent pin before reading even the directory. Require exactly
    /// one graph binding per entry; aggregate filename labels are advisory.
    pub fn admit(
        held: &'a HeldArtifact,
        expected: [u8; 32],
        bindings: &[TensorBinding],
    ) -> Result<Self, IngestError> {
        held.verify_held()?;
        held.identity().require_digest(expected)?;
        let view = GgufAdapter.read(held)?;
        let alignment = match view.metadata.get("general.alignment") {
            None => 32,
            Some(MetaValue::Unsigned(n)) => *n,
            _ => return Err(container("invalid GGUF tensor alignment")),
        };
        let mut required = BTreeMap::new();
        for binding in bindings {
            if required.insert(binding.name.as_str(), binding).is_some() {
                return Err(container(format!("{}: duplicate binding", binding.name)));
            }
            if required.len() > view.tensors.len() {
                return Err(container("binding count exceeds directory size"));
            }
        }
        let mut tensors = Vec::with_capacity(view.tensors.len());
        for t in view.tensors {
            let invalid = |why: &str| {
                container(format!(
                    "{} [{}..{}): {why}",
                    t.name,
                    t.offset,
                    t.offset + t.span
                ))
            };
            let binding = required
                .remove(t.name.as_str())
                .ok_or_else(|| invalid("missing binding"))?;
            if binding.dtype != t.dtype || binding.shape != t.shape {
                return Err(invalid(&format!(
                    "binding mismatch: expected {} {:?}, inspected {} {:?}",
                    binding.dtype.label(),
                    binding.shape,
                    t.dtype.label(),
                    t.shape
                )));
            }
            let (block_elements, block_bytes) = t
                .dtype
                .geometry()
                .ok_or_else(|| invalid("unknown geometry"))?;
            tensors.push(TensorDescriptor {
                name: t.name,
                dtype: t.dtype,
                shape: t.shape.into_boxed_slice(),
                block_elements,
                block_bytes,
                offset: t.offset,
                length: t.span,
                alignment,
                file_sha256: expected,
            });
        }
        held.verify_held()?;
        Ok(Self {
            held,
            tensors: tensors.into_boxed_slice(),
        })
    }

    /// Canonical name order, irrespective of request or directory order.
    pub fn descriptors(&self) -> &[TensorDescriptor] {
        &self.tensors
    }

    pub fn get(&self, name: &str) -> Option<&TensorDescriptor> {
        self.tensors
            .binary_search_by(|t| t.name().cmp(name))
            .ok()
            .map(|i| &self.tensors[i])
    }

    /// Fetch only one packed row into caller-budgeted storage. A failed
    /// post-read identity check invalidates the bytes; never expose stale data.
    pub fn read_row(&self, name: &str, row: u64, dst: &mut [u8]) -> Result<(), IngestError> {
        let tensor = self
            .get(name)
            .ok_or_else(|| container(format!("unknown tensor {name}")))?;
        let range = tensor.row_range(row)?;
        if range.end - range.start != dst.len() as u64 {
            return Err(container(format!(
                "{name} {range:?}: wrong packed row buffer length"
            )));
        }
        self.held.verify_held()?;
        let result = self
            .held
            .read_at(range.start, dst)
            .and_then(|()| self.held.verify_held());
        if result.is_err() {
            dst.fill(0);
        }
        result
    }
}
