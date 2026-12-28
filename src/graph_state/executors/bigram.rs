//! The toy bigram family.
//!
//! The graph's primary tensor is an `F32` matrix with one row per vocabulary
//! entry and one column per token id it can score. A step builds a one-hot
//! input at the last token's column and reads the logits off the projection,
//! through the tensor's matched operator. The family needs no state beyond the
//! token list the session holds, so its request state is empty.

use crate::Token;
use crate::artifact::{ArtifactView, DType, TensorView};
use crate::graph_state::family::{
    FamilyError, FamilyExecutor, FamilyFactory, FamilyId, FamilyTerms, RequestState, StepLengths,
};
use crate::graph_state::{GraphError, GraphPlan, GraphResult, PreparedGraph};

/// The bigram family's factory.
pub struct BigramFamily;

/// The one factory instance the family registry hands out.
pub(crate) static FACTORY: BigramFamily = BigramFamily;

const REQUIRES: &str = "an F32 matrix with one row per vocabulary entry";

impl FamilyFactory for BigramFamily {
    fn open(
        &self,
        plan: &GraphPlan,
        view: &ArtifactView,
    ) -> std::result::Result<Box<dyn FamilyExecutor>, FamilyError> {
        let family = FamilyId::Bigram;
        let Some(primary) = view.tensor(&plan.primary) else {
            return Err(FamilyError::Missing {
                family,
                tensor: plan.primary.clone(),
            });
        };
        // Container order: the token columns are the fastest dimension.
        let [columns, rows] = primary.shape.as_slice() else {
            return Err(mismatch(&plan.primary, primary));
        };
        if primary.dtype != DType::F32 || *rows != plan.spec.vocab as u64 {
            return Err(mismatch(&plan.primary, primary));
        }
        Ok(Box::new(Bigram {
            logits: *rows as usize,
            columns: *columns,
        }))
    }
}

/// The primary tensor refused with the facts that do not fit the family.
fn mismatch(tensor: &str, primary: &TensorView) -> FamilyError {
    FamilyError::Tensor {
        family: FamilyId::Bigram,
        tensor: tensor.to_owned(),
        dtype: primary.dtype,
        shape: primary.shape.clone(),
        requires: REQUIRES,
    }
}

/// The bigram executor. It holds the primary tensor's declared shape only.
pub struct Bigram {
    logits: usize,
    columns: u64,
}

impl FamilyExecutor for Bigram {
    fn family(&self) -> FamilyId {
        FamilyId::Bigram
    }

    fn step_lengths(&self) -> StepLengths {
        StepLengths {
            logits: self.logits,
            activation: usize::try_from(self.columns).unwrap_or(usize::MAX),
        }
    }

    fn state_terms(&self, _kv_tokens: u64) -> FamilyTerms {
        FamilyTerms {
            kv_bytes_per_token: std::mem::size_of::<Token>() as u64,
            recurrent_bytes: 0,
            sliding_window_bytes: 0,
            engram_bytes: 0,
            nextn_bytes: 0,
        }
    }

    fn new_state(&self, _kv_tokens: u64) -> Box<dyn RequestState> {
        Box::new(())
    }

    fn evaluate(
        &self,
        graph: &PreparedGraph<'_>,
        tokens: &[Token],
        _state: &mut dyn RequestState,
    ) -> GraphResult<Vec<f32>> {
        let Some(&token) = tokens.last() else {
            return Err(GraphError::Session("no token to score".to_owned()));
        };
        if token as u64 >= self.columns {
            return Err(GraphError::Plan(format!(
                "token {token} has no column in the primary tensor of {} columns",
                self.columns
            )));
        }
        let mut input = vec![0.0f32; self.columns as usize];
        input[token as usize] = 1.0;
        let logits = graph.project(graph.primary(), &input)?;
        Ok(logits)
    }
}
