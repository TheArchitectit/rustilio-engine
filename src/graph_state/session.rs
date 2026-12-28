// spec: product-core-06
//! A request session: it borrows the prepared graph immutably and owns every
//! mutable byte a request can touch.

use crate::graph_state::admission::{AdmissionError, Term};
use crate::graph_state::{GraphError, GraphResult, PreparedGraph, StatePlan};
use crate::{Token, greedy_id};

/// Whether the terms the plan admits can hold the buffers of one step: two
/// logit buffers and one activation input, all sized by the primary tensor's
/// shape `[rows, columns]`. `prepare` runs this check before any weight byte
/// is read, so a prepared graph always passes it.
pub(crate) fn check_step_buffers(
    shape: &[u64],
    plan: &StatePlan,
) -> std::result::Result<(), GraphError> {
    let Some(&cols) = shape.get(1) else {
        return Err(GraphError::Plan(
            "primary tensor must be two-dimensional".to_owned(),
        ));
    };
    // Two buffers hold the logits after a step: the state's copy and the value
    // returned to the caller. Both count against the output term.
    let logits = shape[0].saturating_mul(8);
    if logits > admitted(plan.output) {
        return Err(GraphError::Admission(AdmissionError::SessionTerm {
            term: "output",
            needed_bytes: logits,
            admitted_bytes: admitted(plan.output),
        }));
    }
    let input = cols.saturating_mul(std::mem::size_of::<f32>() as u64);
    if input > admitted(plan.scratch) {
        return Err(GraphError::Admission(AdmissionError::SessionTerm {
            term: "scratch",
            needed_bytes: input,
            admitted_bytes: admitted(plan.scratch),
        }));
    }
    Ok(())
}

/// The bytes a term admits. An unknown term admits nothing.
fn admitted(term: Term) -> u64 {
    term.value().unwrap_or(0)
}

/// All mutable state one request owns. It is created from the admitted state
/// plan and replaced (not shrunk) when the session is poisoned.
struct RequestState {
    /// Grows with each accepted token, up to the admitted token capacity.
    kv: Vec<Token>,
    /// Repeat state carried across steps for the toy scoring rule.
    odd_ones: bool,
    /// Activation scratch for the current step only. Its size is checked
    /// against the admitted scratch term when the graph is prepared.
    scratch: Vec<f32>,
    /// Logits of the last completed step. Empty until one completes and
    /// empty again once the session is poisoned, so no refused or failed step
    /// can be read as a result.
    output: Vec<f32>,
    /// Sampler bookkeeping. Only the deterministic greedy rule is used.
    sampler_steps: u64,
    last: Option<Token>,
}

impl RequestState {
    fn new(kv_tokens: u64) -> Self {
        Self {
            kv: Vec::with_capacity(kv_tokens.min(4096) as usize),
            odd_ones: false,
            scratch: Vec::new(),
            output: Vec::new(),
            sampler_steps: 0,
            last: None,
        }
    }
}

/// A live request. Nothing here reaches the prepared graph mutably.
pub struct Session<'g, 'b> {
    graph: &'g PreparedGraph<'b>,
    state: RequestState,
    failed: bool,
}

impl<'g, 'b> Session<'g, 'b> {
    pub fn new(graph: &'g PreparedGraph<'b>) -> Self {
        Self {
            graph,
            state: RequestState::new(graph.state_plan().kv_tokens),
            failed: false,
        }
    }

    /// Whether an earlier error made this session unusable.
    pub fn is_failed(&self) -> bool {
        self.failed
    }

    /// The request state's token count, for independence checks.
    pub fn held_tokens(&self) -> usize {
        self.state.kv.len()
    }

    /// The last completed step's logits. Empty before the first step and
    /// after an error.
    pub fn last_logits(&self) -> &[f32] {
        &self.state.output
    }

    /// The request's repeat/parity state.
    pub fn repeat_odd(&self) -> bool {
        self.state.odd_ones
    }

    /// How many steps the greedy sampler has scored in this request.
    pub fn sampled_steps(&self) -> u64 {
        self.state.sampler_steps
    }

    /// Evaluate the whole prompt and return the next-token logits.
    pub fn prefill(&mut self, prompt: &[Token]) -> GraphResult<Vec<f32>> {
        self.enter()?;
        let result = self.run_prefill(prompt);
        self.finish(result)
    }

    /// Accept one token and return the following step's logits.
    pub fn step(&mut self, token: Token) -> GraphResult<Vec<f32>> {
        self.enter()?;
        let result = self.run_step(token);
        self.finish(result)
    }

    /// Deterministic greedy generation under the admitted capacities.
    pub fn generate(&mut self, prompt: &[Token], max_new: usize) -> GraphResult<Vec<Token>> {
        self.enter()?;
        let result = self.run_generate(prompt, max_new);
        self.finish(result)
    }

    fn enter(&self) -> GraphResult<()> {
        if self.failed {
            return Err(GraphError::Session(
                "session is unusable after an earlier error".to_owned(),
            ));
        }
        if self.graph.spec().vocab == 0 {
            return Err(GraphError::Plan("graph has no vocabulary".to_owned()));
        }
        Ok(())
    }

    fn finish<T>(&mut self, result: GraphResult<T>) -> GraphResult<T> {
        match result {
            Ok(value) => Ok(value),
            Err(error) => {
                self.failed = true;
                self.state = RequestState::new(self.graph.state_plan().kv_tokens);
                Err(error)
            }
        }
    }

    fn run_prefill(&mut self, prompt: &[Token]) -> GraphResult<Vec<f32>> {
        if prompt.is_empty() {
            return Err(GraphError::Session("prompt must be nonempty".to_owned()));
        }
        self.state.kv.clear();
        self.state.odd_ones = false;
        self.state.last = None;
        for &token in prompt {
            self.accept(token)?;
        }
        self.score()
    }

    fn run_step(&mut self, token: Token) -> GraphResult<Vec<f32>> {
        if self.state.last.is_none() {
            return Err(GraphError::Session(
                "prefill must run before a step".to_owned(),
            ));
        }
        self.accept(token)?;
        self.score()
    }

    fn run_generate(&mut self, prompt: &[Token], max_new: usize) -> GraphResult<Vec<Token>> {
        let spec = self.graph.spec();
        let mut tokens = Vec::new();
        let mut logits = self.run_prefill(prompt)?;
        while tokens.len() < max_new {
            let best = greedy_id(&logits, spec.vocab)?;
            if best == spec.eos {
                break;
            }
            tokens.push(best);
            if tokens.len() == max_new {
                break;
            }
            logits = self.run_step(best)?;
        }
        Ok(tokens)
    }

    fn accept(&mut self, token: Token) -> GraphResult<()> {
        if token >= self.graph.spec().vocab {
            return Err(GraphError::Session(format!(
                "token {token} is outside the graph vocabulary"
            )));
        }
        let capacity = self.graph.state_plan().kv_tokens;
        if self.state.kv.len() as u64 >= capacity {
            return Err(GraphError::Session(format!(
                "request would hold more than the {capacity} admitted kv tokens"
            )));
        }
        self.state.kv.push(token);
        self.state.odd_ones ^= token == 1;
        self.state.last = Some(token);
        Ok(())
    }

    fn score(&mut self) -> GraphResult<Vec<f32>> {
        let token = self
            .state
            .last
            .ok_or_else(|| GraphError::Session("no token to score".to_owned()))?;
        let shape = self
            .graph
            .tensor_shape(self.graph.primary())
            .ok_or_else(|| GraphError::Plan("primary tensor has no shape".to_owned()))?;
        let Some(&cols) = shape.get(1) else {
            return Err(GraphError::Plan(
                "primary tensor must be two-dimensional".to_owned(),
            ));
        };
        if token as u64 >= cols {
            return Err(GraphError::Plan(format!(
                "token {token} has no column in the primary tensor of {cols} columns"
            )));
        }
        self.state.scratch.clear();
        self.state.scratch.resize(cols as usize, 0.0);
        if let Some(slot) = self.state.scratch.get_mut(token as usize) {
            *slot = 1.0;
        }
        let logits = self
            .graph
            .project(self.graph.primary(), &self.state.scratch)?;
        self.state.sampler_steps = self.state.sampler_steps.saturating_add(1);
        self.state.output.clear();
        self.state.output.extend_from_slice(&logits);
        Ok(logits)
    }
}
