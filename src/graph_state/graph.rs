// spec: product-core-06
//! The immutable prepared graph and the admission gate that precedes any read.
//!
//! Every field of `PreparedGraph` is private and never changes after
//! construction: weights, matched operator bindings and the admitted state
//! sizes are immutable, and no method takes `&mut self`. Request-owned state
//! lives in `Session` and borrows this graph immutably.

use crate::artifact::{ArtifactView, HeldArtifact};
use crate::graph_state::GraphError;
use crate::graph_state::admission::{Budget, Demand, Occupancy, Term, close};
use crate::graph_state::capability::{
    BackendKind, Kernel, MatchError, OperatorCapability, TensorRequirement, match_tensor,
};
use crate::graph_state::dispatch;
use crate::graph_state::session::check_step_buffers;
use crate::{Backend, Error, ModelSpec, Result};

/// A byte source for matched tensors. `HeldArtifact` is the production source;
/// admission runs before the first call here, so a refused plan reads nothing.
pub trait TensorSource {
    fn read_tensor(&self, offset: u64, buf: &mut [u8]) -> std::result::Result<(), String>;
}

impl TensorSource for HeldArtifact {
    fn read_tensor(&self, offset: u64, buf: &mut [u8]) -> std::result::Result<(), String> {
        self.read_at(offset, buf).map_err(|error| error.to_string())
    }
}

/// The request-state sizes admission grants. State terms that the contract
/// leaves undeclared are carried as `Term::Unknown`, never as zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StatePlan {
    pub kv_tokens: u64,
    pub kv_bytes_per_token: u64,
    pub recurrent: Term,
    pub scratch: Term,
    pub read_ahead: Term,
    pub output: Term,
    pub sliding_window: Term,
    pub engram: Term,
    pub nextn: Term,
    pub safety: Term,
}

impl StatePlan {
    /// A plan whose request-owned state terms are declared. The read-ahead term
    /// is passed as a `Term` so a caller states it: `Term::Unknown` when the
    /// contract gives no figure, never an implicit zero.
    ///
    /// The four model-state terms of the resource contract stay `Unknown`
    /// here, so this plan alone is refused at admission. State them with
    /// [`Self::with_model_terms`].
    pub fn declared(
        kv_tokens: u64,
        kv_bytes_per_token: u64,
        recurrent_bytes: u64,
        scratch_bytes: u64,
        read_ahead: Term,
        output_bytes: u64,
    ) -> Self {
        Self {
            kv_tokens,
            kv_bytes_per_token,
            recurrent: Term::known(recurrent_bytes),
            scratch: Term::known(scratch_bytes),
            read_ahead,
            output: Term::known(output_bytes),
            sliding_window: Term::Unknown("sliding-window attention not declared"),
            engram: Term::Unknown("engram tables not declared"),
            nextn: Term::Unknown("nextn state not declared"),
            safety: Term::Unknown("safety margin not declared"),
        }
    }

    /// States the contract's four remaining demand terms: sliding-window
    /// attention, engram tables, nextn state and the declared safety margin.
    /// A graph that has none of the first three passes `Term::known(0)` for
    /// each. The margin is a declared figure, never an implicit zero.
    pub fn with_model_terms(
        mut self,
        sliding_window: Term,
        engram: Term,
        nextn: Term,
        safety: Term,
    ) -> Self {
        self.sliding_window = sliding_window;
        self.engram = engram;
        self.nextn = nextn;
        self.safety = safety;
        self
    }
}

/// Everything the caller declares about the graph. The operator set is the
/// whole matcher input; there is no implicit default operator.
#[derive(Clone, Debug)]
pub struct GraphPlan {
    pub spec: ModelSpec,
    pub primary: String,
    pub backend: BackendKind,
    pub operators: Vec<OperatorCapability>,
    pub state: StatePlan,
}

struct PreparedWeight {
    name: String,
    dtype: crate::artifact::DType,
    shape: Vec<u64>,
    operator: &'static str,
    kernel: Kernel,
    bytes: Vec<u8>,
}

/// The immutable prepared graph.
pub struct PreparedGraph<'b> {
    backend: &'b dyn Backend,
    spec: ModelSpec,
    primary: String,
    weights: Vec<PreparedWeight>,
    state: StatePlan,
    occupancy: Occupancy,
}

impl<'b> PreparedGraph<'b> {
    pub fn spec(&self) -> ModelSpec {
        self.spec
    }

    pub fn primary(&self) -> &str {
        &self.primary
    }

    pub fn state_plan(&self) -> StatePlan {
        self.state
    }

    pub fn occupancy(&self) -> Occupancy {
        self.occupancy
    }

    /// The operator name each declared tensor was matched to.
    pub fn operator_for(&self, tensor: &str) -> Option<&'static str> {
        self.weights
            .iter()
            .find(|weight| weight.name == tensor)
            .map(|weight| weight.operator)
    }

    /// The declared shape of one matched tensor.
    pub fn tensor_shape(&self, tensor: &str) -> Option<&[u64]> {
        self.weights
            .iter()
            .find(|weight| weight.name == tensor)
            .map(|weight| weight.shape.as_slice())
    }

    /// Execute the matched operator of one tensor on `input`.
    pub fn project(&self, tensor: &str, input: &[f32]) -> Result<Vec<f32>> {
        let weight = self
            .weights
            .iter()
            .find(|weight| weight.name == tensor)
            .ok_or_else(|| Error::Backend(format!("graph has no tensor {tensor}")))?;
        dispatch::project(
            self.backend,
            weight.kernel,
            weight.operator,
            &weight.name,
            &weight.shape,
            &weight.bytes,
            input,
        )
    }

    /// A SHA-256 over every matched tensor's identity and stored bytes. It is
    /// the graph's byte digest for the independence checks.
    pub fn weights_digest(&self) -> [u8; 32] {
        use sha2::{Digest, Sha256};
        let mut hasher = Sha256::new();
        // Every field is hashed with its byte length first, so two adjacent
        // fields can never be read as one.
        fn field(hasher: &mut Sha256, bytes: &[u8]) {
            hasher.update((bytes.len() as u64).to_le_bytes());
            hasher.update(bytes);
        }
        for weight in &self.weights {
            field(&mut hasher, weight.name.as_bytes());
            field(&mut hasher, weight.dtype.label().as_bytes());
            field(&mut hasher, weight.kernel.label().as_bytes());
            field(&mut hasher, &(weight.shape.len() as u64).to_le_bytes());
            for dim in &weight.shape {
                field(&mut hasher, &dim.to_le_bytes());
            }
            field(&mut hasher, &weight.bytes);
        }
        hasher.finalize().into()
    }
}

/// Match every tensor, admit the plan, then read the matched weight bodies.
/// No byte is read before the match, the closure and the step-buffer check
/// have all passed.
pub fn prepare<'b>(
    backend: &'b dyn Backend,
    source: &dyn TensorSource,
    view: &ArtifactView,
    plan: &GraphPlan,
    budget: &Budget,
) -> std::result::Result<PreparedGraph<'b>, GraphError> {
    if plan.operators.is_empty() {
        return Err(GraphError::Plan(
            "graph declares no operator capability".to_owned(),
        ));
    }
    if view.tensor(&plan.primary).is_none() {
        return Err(GraphError::Plan(format!(
            "primary tensor {} is not in the artifact view",
            plan.primary
        )));
    }
    // The plan declares which backend kind the operators were matched for. A
    // backend of another kind is refused here: nothing may run a host path under
    // a device plan, or the reverse, without a typed error.
    let kind = backend.kind();
    if kind != plan.backend {
        return Err(GraphError::Match(MatchError::PlanKind {
            tensor: plan.primary.clone(),
            declared: plan.backend,
            found: kind,
            operators: plan.operators.iter().map(|cap| cap.name).collect(),
        }));
    }
    let matched = match_all(view, plan.backend, &plan.operators)?;
    // A matched operator is bound to one kernel. A backend that does not
    // provide it refuses the tensor here, before any weight byte is read.
    for (tensor, capability) in view.tensors.iter().zip(&matched) {
        if !dispatch::kernel_available(backend, capability.kernel) {
            return Err(GraphError::Match(MatchError::Kernel {
                tensor: tensor.name.clone(),
                operator: capability.name,
                kernel: capability.kernel,
                backend: kind,
            }));
        }
    }
    let occupancy = admit(view, plan, budget)?;
    // The session's logit buffers and activation input are sized by the
    // primary tensor, which is known here. A plan whose terms cannot hold
    // them is refused before any weight byte is read.
    let primary = view.tensor(&plan.primary).expect("checked above");
    session::check_step_buffers(&primary.shape, &plan.state)?;

    let mut weights = Vec::with_capacity(view.tensors.len());
    for (tensor, capability) in view.tensors.iter().zip(&matched) {
        let mut bytes = vec![0u8; tensor.span as usize];
        source
            .read_tensor(tensor.offset, &mut bytes)
            .map_err(|error| GraphError::Read {
                tensor: tensor.name.clone(),
                detail: error,
            })?;
        weights.push(PreparedWeight {
            name: tensor.name.clone(),
            dtype: tensor.dtype,
            shape: tensor.shape.clone(),
            operator: capability.name,
            kernel: capability.kernel,
            bytes,
        });
    }
    Ok(PreparedGraph {
        backend,
        spec: plan.spec,
        primary: plan.primary.clone(),
        weights,
        state: plan.state,
        occupancy,
    })
}

fn match_all(
    view: &ArtifactView,
    backend: BackendKind,
    operators: &[OperatorCapability],
) -> std::result::Result<Vec<OperatorCapability>, MatchError> {
    view.tensors
        .iter()
        .map(|tensor| {
            let requirement = TensorRequirement::from_view(tensor, backend);
            match_tensor(&requirement, operators).copied()
        })
        .collect()
}

/// Close the demand at the full admitted state, in one tier, under one
/// budget. The contract defines the peak as the maximum over every declared
/// step; this is the per-step primitive, and a caller that declares several
/// steps closes each. The KV term is the whole admitted token capacity, which
/// is the most any request can hold, so one closure covers every step a
/// request can reach. `Budget.step_tokens` labels the result; it derives no
/// term here.
fn admit(
    view: &ArtifactView,
    plan: &GraphPlan,
    budget: &Budget,
) -> std::result::Result<Occupancy, GraphError> {
    let weights = view
        .tensor_bytes()
        .map_err(|error| GraphError::Plan(error.to_string()))?;
    let kv = plan
        .state
        .kv_tokens
        .checked_mul(plan.state.kv_bytes_per_token)
        .map(Term::known)
        .ok_or_else(|| GraphError::Plan("kv demand overflows".to_owned()))?;
    let demand = Demand {
        weights: Term::known(weights),
        kv,
        recurrent: plan.state.recurrent,
        scratch: plan.state.scratch,
        read_ahead: plan.state.read_ahead,
        output: plan.state.output,
        sliding_window: plan.state.sliding_window,
        engram: plan.state.engram,
        nextn: plan.state.nextn,
        safety: plan.state.safety,
    };
    Ok(close(budget, &demand)?)
}
