// spec: product-efficiency-01
//! GGUF packed rows. The hash identifies the entire backing file, not a
//! per-tensor digest. Tensor alignment applies to the start, not every row.

use super::{GgufAdapter, container};
use crate::artifact::{
    ArtifactAdapter, DType, HeldArtifact, IngestError, MetaValue, TensorBinding,
};
use crate::quant_codecs::f16_to_f32;
use std::collections::BTreeMap;
use std::mem::size_of;
use std::ops::Range;

const Q6K_BLOCK_ELEMENTS: usize = 256;
const Q6K_BLOCK_BYTES: usize = 210;
const Q6K_SCRATCH_BYTES: usize = 16 * size_of::<f32>();

#[derive(Clone, Copy, Debug)]
enum PackedKernel {
    F32,
    Q6K,
}

/// Immutable per-tensor dispatch facts. There is no model-wide quant switch.
#[derive(Clone, Copy, Debug)]
pub struct OperatorCapability {
    dtype: DType,
    block_elements: u64,
    block_bytes: u64,
    scratch_bytes: usize,
    kernel: PackedKernel,
}

impl OperatorCapability {
    pub fn dtype(self) -> DType {
        self.dtype
    }
    pub fn block_elements(self) -> u64 {
        self.block_elements
    }
    pub fn block_bytes(self) -> u64 {
        self.block_bytes
    }
    /// Maximum temporary bytes for any row of this shape. Q6_K reuses sixteen
    /// group factors one block at a time; F32 needs no temporary storage.
    pub fn scratch_bytes(self) -> usize {
        self.scratch_bytes
    }
}

pub const PACKED_OPERATOR_CAPABILITIES: [OperatorCapability; 2] = [
    OperatorCapability {
        dtype: DType::F32,
        block_elements: 1,
        block_bytes: 4,
        scratch_bytes: 0,
        kernel: PackedKernel::F32,
    },
    OperatorCapability {
        dtype: DType::Q6K,
        block_elements: Q6K_BLOCK_ELEMENTS as u64,
        block_bytes: Q6K_BLOCK_BYTES as u64,
        scratch_bytes: Q6K_SCRATCH_BYTES,
        kernel: PackedKernel::Q6K,
    },
];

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

    /// Resolve one immutable operator from the inspected tensor's own dtype.
    /// Unsupported families fail here, before a packed weight row is read.
    pub fn operator(&self, name: &str) -> Result<PackedOperator<'_>, IngestError> {
        let tensor = self
            .get(name)
            .ok_or_else(|| container(format!("unknown tensor {name}")))?;
        let capability = PACKED_OPERATOR_CAPABILITIES
            .iter()
            .copied()
            .find(|candidate| candidate.dtype == tensor.dtype)
            .ok_or_else(|| IngestError::UnsupportedDtype {
                tensor: tensor.name.clone(),
                dtype: tensor.dtype.label().to_owned(),
            })?;
        if capability.block_elements != tensor.block_elements
            || capability.block_bytes != tensor.block_bytes
        {
            return Err(container(format!(
                "{}: capability layout {}/{} does not match descriptor {}/{}",
                tensor.name,
                capability.block_elements,
                capability.block_bytes,
                tensor.block_elements,
                tensor.block_bytes
            )));
        }
        Ok(PackedOperator {
            held: self.held,
            tensor,
            capability,
        })
    }

    /// Fetch only one packed row into caller-budgeted storage. A failed
    /// post-read identity check invalidates the bytes; never expose stale data.
    pub fn read_row(&self, name: &str, row: u64, dst: &mut [u8]) -> Result<(), IngestError> {
        let tensor = self
            .get(name)
            .ok_or_else(|| container(format!("unknown tensor {name}")))?;
        read_tensor_row(self.held, tensor, row, dst)
    }
}

/// A checked, immutable binding between one tensor and its declared decoder.
/// Every data buffer belongs to the caller; decoding performs no allocation.
#[derive(Debug)]
pub struct PackedOperator<'a> {
    held: &'a HeldArtifact,
    tensor: &'a TensorDescriptor,
    capability: OperatorCapability,
}

impl PackedOperator<'_> {
    pub fn capability(&self) -> OperatorCapability {
        self.capability
    }

    pub fn scratch_bytes(&self) -> usize {
        self.capability.scratch_bytes
    }

    /// Decode one checked row. Every shape, capability and budget rejection
    /// happens before identity I/O or a weight read. `tier_budget` limits only
    /// temporary scratch; packed input and FP32 output are already caller-owned.
    pub fn decode_row(
        &self,
        row: u64,
        packed: &mut [u8],
        output: &mut [f32],
        scratch: &mut [u8],
        tier_budget: u64,
    ) -> Result<(), IngestError> {
        let required = self.capability.scratch_bytes;
        if tier_budget < required as u64 {
            return Err(IngestError::BudgetExceeded {
                budget: tier_budget,
                required: required as u64,
            });
        }
        if scratch.len() < required {
            return Err(IngestError::BudgetExceeded {
                budget: scratch.len() as u64,
                required: required as u64,
            });
        }
        let range = self.tensor.row_range(row)?;
        let packed_len = usize::try_from(range.end - range.start).map_err(|_| {
            container(format!(
                "{}: packed row length does not fit this host",
                self.tensor.name
            ))
        })?;
        let output_len = (packed_len / self.capability.block_bytes as usize)
            * self.capability.block_elements as usize;
        if packed.len() != packed_len || output.len() != output_len {
            return Err(container(format!(
                "{} {range:?}: row buffers are packed {}/{} and output {}/{}",
                self.tensor.name,
                packed.len(),
                packed_len,
                output.len(),
                output_len
            )));
        }
        read_tensor_row(self.held, self.tensor, row, packed)?;
        match self.capability.kernel {
            PackedKernel::F32 => {
                for (value, bytes) in output.iter_mut().zip(packed.as_chunks::<4>().0) {
                    *value = f32::from_le_bytes(*bytes);
                }
            }
            PackedKernel::Q6K => {
                for (block, values) in packed
                    .as_chunks::<Q6K_BLOCK_BYTES>()
                    .0
                    .iter()
                    .zip(output.as_chunks_mut::<Q6K_BLOCK_ELEMENTS>().0)
                {
                    decode_q6k_block(block, values, &mut scratch[..Q6K_SCRATCH_BYTES]);
                }
            }
        }
        Ok(())
    }
}

fn read_tensor_row(
    held: &HeldArtifact,
    tensor: &TensorDescriptor,
    row: u64,
    dst: &mut [u8],
) -> Result<(), IngestError> {
    let range = tensor.row_range(row)?;
    if range.end - range.start != dst.len() as u64 {
        return Err(container(format!(
            "{} {range:?}: wrong packed row buffer length",
            tensor.name
        )));
    }
    held.verify_held()?;
    let result = held
        .read_at(range.start, dst)
        .and_then(|()| held.verify_held());
    if result.is_err() {
        dst.fill(0);
    }
    result
}

/// GGML `dequantize_row_q6_K`, one 210-byte block at a time. The sixteen
/// `d * signed_scale` products occupy the caller's scratch and are reused for
/// both 128-value halves, preserving the reference's floating-point order.
fn decode_q6k_block(block: &[u8], output: &mut [f32], scratch: &mut [u8]) {
    debug_assert_eq!(block.len(), Q6K_BLOCK_BYTES);
    debug_assert_eq!(output.len(), Q6K_BLOCK_ELEMENTS);
    debug_assert_eq!(scratch.len(), Q6K_SCRATCH_BYTES);
    let d = f16_to_f32(u16::from_le_bytes([block[208], block[209]]));
    for (index, slot) in scratch.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let factor = d * f32::from(block[192 + index] as i8);
        slot.copy_from_slice(&factor.to_le_bytes());
    }
    let scale = |index: usize| {
        f32::from_le_bytes(
            scratch[index * 4..index * 4 + 4]
                .try_into()
                .expect("scale slot"),
        )
    };
    for half in 0..2 {
        let ql = half * 64;
        let qh = 128 + half * 32;
        let y = half * 128;
        for l in 0..32 {
            let low = block[ql + l];
            let high = block[ql + l + 32];
            let high_bits = block[qh + l];
            let is = half * 8 + l / 16;
            let q1 = i32::from((low & 0x0f) | ((high_bits & 0x03) << 4)) - 32;
            let q2 = i32::from((high & 0x0f) | (((high_bits >> 2) & 0x03) << 4)) - 32;
            let q3 = i32::from((low >> 4) | (((high_bits >> 4) & 0x03) << 4)) - 32;
            let q4 = i32::from((high >> 4) | (((high_bits >> 6) & 0x03) << 4)) - 32;
            output[y + l] = scale(is) * q1 as f32;
            output[y + l + 32] = scale(is + 2) * q2 as f32;
            output[y + l + 64] = scale(is + 4) * q3 as f32;
            output[y + l + 96] = scale(is + 6) * q4 as f32;
        }
    }
}
