// spec: product-core-01
//! The family seam: the one place a model family plugs into the runtime.
//!
//! A family is chosen in `prepare`, from the plan's metadata and the tensor
//! facts of the artifact view, and its tensor declarations are checked there
//! before any tensor byte is read. The runtime (`Session`) keeps only what no
//! family changes: the token list and its capacity, the vocabulary check, the
//! logit buffer, failure state and the greedy loop. It holds no branch for a
//! family and no arithmetic of one; turning tokens into logits is the
//! executor's work. A mismatch is refused with a typed error. It is never
//! retried, relabelled or covered by a wider bound.

use std::fmt;

use crate::Token;
use crate::artifact::{ArtifactView, DType};
use crate::graph_state::executors;
use crate::graph_state::{GraphError, GraphPlan, GraphResult, PreparedGraph};

/// The model families the runtime can run. A plan names the one it declares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FamilyId {
    /// The toy bigram projection: one `F32` matrix whose columns are the
    /// token ids and whose rows are the next-token logits.
    Bigram,
}

impl FamilyId {
    pub fn label(self) -> &'static str {
        match self {
            Self::Bigram => "bigram",
        }
    }

    /// The factory that opens this family.
    pub fn factory(self) -> &'static dyn FamilyFactory {
        match self {
            Self::Bigram => &executors::bigram::FACTORY,
        }
    }
}

/// A family factory. It reads the plan's metadata and the tensor facts of the
/// artifact view, and either returns the family's executor or refuses the
/// graph with the reason. It is given no tensor byte. The runtime never
/// chooses a family by inference: it opens the one the plan names.
pub trait FamilyFactory {
    /// Check the graph's tensor facts against what this family declares and
    /// return its executor.
    fn open(
        &self,
        plan: &GraphPlan,
        view: &ArtifactView,
    ) -> std::result::Result<Box<dyn FamilyExecutor>, FamilyError>;
}

/// What one family needs from the state plan.
pub trait FamilyExecutor {
    /// The family this executor runs.
    fn family(&self) -> FamilyId;
    /// The lengths of one step's buffers: the logit output the session keeps
    /// and the activation input, both in `f32` entries. `prepare` checks them
    /// against the admitted output and scratch terms.
    fn step_lengths(&self) -> StepLengths;
    /// The request-owned state terms the family needs at one admitted token
    /// capacity. `prepare` checks that the plan admits at least this much.
    fn state_terms(&self, kv_tokens: u64) -> FamilyTerms;
    /// Turn the tokens a session holds into the logits of the next token.
    /// The executor reads only what the prepared graph exposes and keeps no
    /// state of its own, so two sessions of one graph cannot share a buffer.
    fn evaluate(&self, graph: &PreparedGraph<'_>, tokens: &[Token]) -> GraphResult<Vec<f32>>;
}

/// The lengths, in `f32` entries, of the buffers of one step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StepLengths {
    /// The logit entries one step returns.
    pub logits: usize,
    /// The entries of the activation input one step builds.
    pub activation: usize,
}

/// The request-owned state terms a family needs at one admitted token
/// capacity, in bytes. Every field is a stated figure; a family that has no
/// such state states zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FamilyTerms {
    /// State that grows with each held token.
    pub kv_bytes_per_token: u64,
    /// State carried across steps independent of the token count.
    pub recurrent_bytes: u64,
    /// Sliding-window attention state at the admitted token capacity.
    pub sliding_window_bytes: u64,
    /// Engram tables.
    pub engram_bytes: u64,
    /// Next-token-prediction head state.
    pub nextn_bytes: u64,
}

/// A family's refusal of a graph. It names the family, the tensor and the
/// fact that does not fit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FamilyError {
    /// A tensor the family declares is not in the artifact view.
    Missing { family: FamilyId, tensor: String },
    /// A tensor is not stored as the family declares it.
    Tensor {
        family: FamilyId,
        tensor: String,
        dtype: DType,
        shape: Vec<u64>,
        requires: &'static str,
    },
}

impl FamilyError {
    pub fn family(&self) -> FamilyId {
        match self {
            Self::Missing { family, .. } | Self::Tensor { family, .. } => *family,
        }
    }
}

impl fmt::Display for FamilyError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing { family, tensor } => write!(
                out,
                "family {} does not take the graph: tensor {tensor} is not in the artifact view",
                family.label()
            ),
            Self::Tensor {
                family,
                tensor,
                dtype,
                shape,
                requires,
            } => {
                let dims: Vec<String> = shape.iter().map(u64::to_string).collect();
                write!(
                    out,
                    "family {} does not take the graph: tensor {tensor} is stored as {} [{}], but the family requires {requires}",
                    family.label(),
                    dtype.label(),
                    dims.join("x")
                )
            }
        }
    }
}

impl std::error::Error for FamilyError {}

impl From<FamilyError> for GraphError {
    fn from(error: FamilyError) -> Self {
        Self::Family(error)
    }
}

/// Open the family the plan names. The refusal is the family's own.
pub fn open_family(
    plan: &GraphPlan,
    view: &ArtifactView,
) -> std::result::Result<Box<dyn FamilyExecutor>, FamilyError> {
    plan.family.factory().open(plan, view)
}
