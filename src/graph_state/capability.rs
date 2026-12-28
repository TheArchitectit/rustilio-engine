// spec: product-core-07
//! Declared operator capabilities and the pre-execution tensor match.
//!
//! A declaration names an operator, the storage layouts it accepts (taken from
//! the container's own `DType` enum), the shapes it accepts and the backend
//! category it runs on. A tensor requirement is matched against those
//! declarations before any weight byte is read or any operator runs. A tensor
//! that no declaration covers is refused with a typed error; nothing here
//! dequantizes, changes precision or switches backend to make it fit.

use std::fmt;

use crate::artifact::DType;

/// The category of execution unit a backend provides. Declared operator
/// capabilities are matched against this answer; it is never inferred from a
/// successful call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackendKind {
    /// A plain host CPU execution path.
    Cpu,
    /// A host-mediated path whose device work is not declared here.
    Host,
    /// A native device path.
    Device,
}

impl BackendKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Cpu => "cpu",
            Self::Host => "host",
            Self::Device => "device",
        }
    }
}

/// A shape test a capability declares. Shapes are in container order, fastest
/// dimension first, exactly as `TensorView::shape`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeConstraint {
    Any,
    Rank(u8),
    Exact(&'static [u64]),
}

impl ShapeConstraint {
    pub fn accepts(self, shape: &[u64]) -> bool {
        match self {
            Self::Any => !shape.is_empty(),
            Self::Rank(rank) => shape.len() == rank as usize,
            Self::Exact(expected) => shape == expected,
        }
    }

    pub fn describe(self) -> String {
        match self {
            Self::Any => "any rank".to_owned(),
            Self::Rank(rank) => format!("rank {rank}"),
            Self::Exact(dims) => {
                let dims: Vec<String> = dims.iter().map(u64::to_string).collect();
                format!("[{}]", dims.join("x"))
            }
        }
    }
}

/// The kernel a declaration is bound to. A declaration never reaches a kernel
/// whose storage form it does not name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kernel {
    /// Dense `F32` rows through `Backend::matvec`.
    F32Matvec,
    /// `Q6_K` rows against `Q8_K` activations through the backend's Q6_K path.
    Q6KQ8KMatvec,
    /// A dense `F32` vector scaling an input element-wise through
    /// `Backend::scale_f32_vector`. A norm weight is stored this way.
    F32Vector,
}

impl Kernel {
    pub fn label(self) -> &'static str {
        match self {
            Self::F32Matvec => "f32-matvec",
            Self::Q6KQ8KMatvec => "q6k-q8k-matvec",
            Self::F32Vector => "f32-vector",
        }
    }

    /// The one storage dtype the kernel can consume. It is never widened.
    pub fn storage(self) -> DType {
        match self {
            Self::F32Matvec => DType::F32,
            Self::Q6KQ8KMatvec => DType::Q6K,
            Self::F32Vector => DType::F32,
        }
    }
}

/// One declared operator capability.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OperatorCapability {
    pub name: &'static str,
    pub layouts: &'static [DType],
    pub shapes: ShapeConstraint,
    pub backend: BackendKind,
    pub kernel: Kernel,
}

impl OperatorCapability {
    /// A declaration covers a dtype only when it names the dtype and its
    /// kernel consumes exactly that storage form. A declaration that binds
    /// one dtype to another's kernel therefore covers nothing.
    pub fn supports_dtype(self, dtype: DType) -> bool {
        self.layouts.contains(&dtype) && self.kernel.storage() == dtype
    }

    pub fn accepts_shape(self, shape: &[u64]) -> bool {
        self.shapes.accepts(shape)
    }
}

/// What one tensor needs before it may execute.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TensorRequirement {
    pub name: String,
    pub dtype: DType,
    pub shape: Vec<u64>,
    pub backend: BackendKind,
}

impl TensorRequirement {
    pub fn from_view(tensor: &crate::artifact::TensorView, backend: BackendKind) -> Self {
        Self {
            name: tensor.name.clone(),
            dtype: tensor.dtype,
            shape: tensor.shape.clone(),
            backend,
        }
    }
}

/// A refused match. It names the tensor, the operator set that was tried and
/// the unsupported fact; it carries no fallback.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MatchError {
    Dtype {
        tensor: String,
        dtype: DType,
        operators: Vec<&'static str>,
    },
    Shape {
        tensor: String,
        shape: Vec<u64>,
        operators: Vec<&'static str>,
    },
    Backend {
        tensor: String,
        backend: BackendKind,
        operators: Vec<&'static str>,
    },
    /// The plan declares one backend kind and the backend is of another.
    PlanKind {
        tensor: String,
        declared: BackendKind,
        found: BackendKind,
        operators: Vec<&'static str>,
    },
    /// The backend does not provide the kernel a matched operator is bound to.
    Kernel {
        tensor: String,
        operator: &'static str,
        kernel: Kernel,
        backend: BackendKind,
    },
}

impl MatchError {
    pub fn tensor(&self) -> &str {
        match self {
            Self::Dtype { tensor, .. }
            | Self::Shape { tensor, .. }
            | Self::Backend { tensor, .. }
            | Self::PlanKind { tensor, .. }
            | Self::Kernel { tensor, .. } => tensor,
        }
    }
}

fn names(operators: &[&'static str]) -> String {
    if operators.is_empty() {
        "none".to_owned()
    } else {
        operators.join(", ")
    }
}

impl fmt::Display for MatchError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Dtype {
                tensor,
                dtype,
                operators,
            } => write!(
                out,
                "tensor {tensor}: no declared operator accepts dtype {} (operators tried: {})",
                dtype.label(),
                names(operators)
            ),
            Self::Shape {
                tensor,
                shape,
                operators,
            } => {
                let dims: Vec<String> = shape.iter().map(u64::to_string).collect();
                write!(
                    out,
                    "tensor {tensor}: no declared operator accepts shape [{}] (operators tried: {})",
                    dims.join("x"),
                    names(operators)
                )
            }
            Self::Backend {
                tensor,
                backend,
                operators,
            } => write!(
                out,
                "tensor {tensor}: no declared operator accepts backend {} (operators tried: {})",
                backend.label(),
                names(operators)
            ),
            Self::PlanKind {
                tensor,
                declared,
                found,
                operators,
            } => write!(
                out,
                "tensor {tensor}: the plan declares backend kind {} but the backend is of kind {} (operators tried: {})",
                declared.label(),
                found.label(),
                names(operators)
            ),
            Self::Kernel {
                tensor,
                operator,
                kernel,
                backend,
            } => write!(
                out,
                "tensor {tensor}: operator {operator} is bound to kernel {}, which a backend of kind {} does not provide",
                kernel.label(),
                backend.label()
            ),
        }
    }
}

impl std::error::Error for MatchError {}

/// Match one tensor requirement against the declared operator set.
///
/// The dtype test runs before the shape test before the backend test, so the
/// reported fact is the first one no declaration covers.
pub fn match_tensor<'c>(
    requirement: &TensorRequirement,
    capabilities: &'c [OperatorCapability],
) -> Result<&'c OperatorCapability, MatchError> {
    let operators: Vec<&'static str> = capabilities.iter().map(|cap| cap.name).collect();
    let dtype_covered: Vec<&OperatorCapability> = capabilities
        .iter()
        .filter(|cap| cap.supports_dtype(requirement.dtype))
        .collect();
    if dtype_covered.is_empty() {
        return Err(MatchError::Dtype {
            tensor: requirement.name.clone(),
            dtype: requirement.dtype,
            operators,
        });
    }
    let shape_covered: Vec<&OperatorCapability> = dtype_covered
        .into_iter()
        .filter(|cap| cap.accepts_shape(&requirement.shape))
        .collect();
    if shape_covered.is_empty() {
        return Err(MatchError::Shape {
            tensor: requirement.name.clone(),
            shape: requirement.shape.clone(),
            operators,
        });
    }
    match shape_covered
        .into_iter()
        .find(|cap| cap.backend == requirement.backend)
    {
        Some(cap) => Ok(cap),
        None => Err(MatchError::Backend {
            tensor: requirement.name.clone(),
            backend: requirement.backend,
            operators,
        }),
    }
}
