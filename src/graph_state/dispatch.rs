//! Kernel execution after a tensor has been matched.
//!
//! A kernel runs only the storage form its declaration named. It reads the
//! matched tensor's own bytes; it never reinterprets, dequantizes or falls back
//! to another path.

use crate::graph_state::capability::{BackendKind, Kernel, MatchError};
use crate::{Backend, Error, Matrix, Result};

/// Whether the backend provides a kernel. A kernel is never substituted.
pub fn kernel_available(backend: &dyn Backend, kernel: Kernel) -> bool {
    match kernel {
        Kernel::F32Matvec => true,
        Kernel::Q6KQ8KMatvec => backend.kind() == BackendKind::Cpu && backend.supports_q6k_q8k(),
        Kernel::F32Vector => backend.kind() == BackendKind::Cpu && backend.supports_f32_vector(),
    }
}

/// Project one matched weight block against `input`.
pub fn project(
    backend: &dyn Backend,
    kernel: Kernel,
    operator: &'static str,
    tensor: &str,
    shape: &[u64],
    packed: &[u8],
    input: &[f32],
) -> Result<Vec<f32>> {
    let (rows, cols) = matrix_shape(tensor, shape)?;
    match kernel {
        Kernel::F32Matvec => {
            let values = f32_values(tensor, packed)?;
            backend.matvec(Matrix::new(rows, cols, &values)?, input)
        }
        Kernel::Q6KQ8KMatvec => {
            if !kernel_available(backend, kernel) {
                return Err(refused_backend(tensor, operator, backend));
            }
            backend.matvec_q6k_q8k(rows, cols, packed, input)
        }
        Kernel::F32Vector => Err(Error::Backend(format!(
            "tensor {tensor}: a vector kernel is not a projection"
        ))),
    }
}

/// Scale `input` element-wise by one matched vector tensor.
pub fn scale(
    backend: &dyn Backend,
    kernel: Kernel,
    operator: &'static str,
    tensor: &str,
    packed: &[u8],
    input: &[f32],
) -> Result<Vec<f32>> {
    if kernel != Kernel::F32Vector {
        return Err(Error::Backend(format!(
            "tensor {tensor}: the matched operator is bound to kernel {}, which does not scale by a vector",
            kernel.label()
        )));
    }
    let values = f32_values(tensor, packed)?;
    if !kernel_available(backend, kernel) {
        return Err(refused_backend(tensor, operator, backend));
    }
    backend.scale_f32_vector(&values, input)
}

/// The `f32` elements of one tensor's stored F32 bytes.
fn f32_values(tensor: &str, packed: &[u8]) -> Result<Vec<f32>> {
    let mut values = Vec::with_capacity(packed.len() / 4);
    for chunk in packed.as_chunks::<4>().0 {
        values.push(f32::from_le_bytes(*chunk));
    }
    if values.len() * 4 != packed.len() {
        return Err(Error::Backend(format!(
            "tensor {tensor}: stored F32 bytes are not whole elements"
        )));
    }
    Ok(values)
}

fn refused_backend(tensor: &str, operator: &'static str, backend: &dyn Backend) -> Error {
    Error::Backend(
        MatchError::Backend {
            tensor: tensor.to_owned(),
            backend: backend.kind(),
            operators: vec![operator],
        }
        .to_string(),
    )
}

/// The kernel's row and column counts of one matrix tensor. A tensor's shape
/// is in container order, fastest dimension first: the first dimension is the
/// length of a stored row, which is the input the projection takes, and the
/// second is the number of stored rows, one per output value.
fn matrix_shape(tensor: &str, shape: &[u64]) -> Result<(u32, u32)> {
    let [cols, rows] = shape else {
        return Err(Error::Backend(format!(
            "tensor {tensor}: a projection must be declared two-dimensional"
        )));
    };
    let rows = u32::try_from(*rows).map_err(|_| {
        Error::Backend(format!(
            "tensor {tensor}: row count does not fit a kernel index"
        ))
    })?;
    let cols = u32::try_from(*cols).map_err(|_| {
        Error::Backend(format!(
            "tensor {tensor}: column count does not fit a kernel index"
        ))
    })?;
    if rows == 0 || cols == 0 {
        return Err(Error::Backend(format!(
            "tensor {tensor}: a projection needs nonzero dimensions"
        )));
    }
    Ok((rows, cols))
}
